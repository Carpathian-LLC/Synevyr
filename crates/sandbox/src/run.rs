//! Running one WebAssembly program under wasmtime with WASI preview 1.
//!
//! The program gets no network: preview 1 can't open a socket, and the context grants none.
//! It sees only the folders it's given, and it's held to a limit on time, memory and
//! output. The engine is shared, and every run gets its own store, so runs never share
//! state.
//!
//! Each run takes its own thread, with a stack big enough for the deepest program the
//! engine allows, so a long run never holds a worker the daemon needs. A second thread
//! ticks the engine's epoch, and at every tick the run checks its clock and whether it was
//! stopped.

mod capture;
#[cfg(test)]
mod tests;

use std::path::PathBuf;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use tokio::runtime::Handle;
use tokio::sync::oneshot;
use tokio_util::sync::CancellationToken;
use wasmtime::{Config, Engine, Linker, Module, ResourceLimiter, Store, UpdateDeadline};
use wasmtime_wasi::p1::WasiP1Ctx;
use wasmtime_wasi::{FsPerms, I32Exit, WasiCtxBuilder};

use self::capture::Capture;
pub use self::capture::Printed;
use crate::SandboxError;

/// The deepest stack a program may use. CPython recurses through its own C code, so the
/// engine's default of half a megabyte stops ordinary programs.
const WASM_STACK: usize = 8 << 20;

/// The stack of the thread a run takes: the program's stack, and room for the runtime.
const THREAD_STACK: usize = WASM_STACK + (4 << 20);

/// How often a run checks its clock and whether it was stopped.
const TICK: Duration = Duration::from_millis(10);

/// The most table entries a program may grow to, far past what any compiler emits.
const MAX_TABLE_ELEMENTS: usize = 1 << 20;

/// The limits one run is held to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RunLimits {
    /// The wall-clock time the run may take before it's stopped.
    pub time: Duration,
    /// The most memory the program may grow to.
    pub memory_bytes: usize,
    /// The most bytes kept from each of standard output and standard error.
    pub output_bytes: usize,
}

/// A host folder the program sees.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mount {
    /// The folder on this machine.
    pub host: PathBuf,
    /// Where the program sees it, such as `/`.
    pub guest: String,
    /// Whether the program may change it.
    pub writable: bool,
}

/// One run of a program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Job {
    /// The program's arguments, its own name first.
    pub args: Vec<String>,
    /// The program's environment.
    pub env: Vec<(String, String)>,
    /// The folders it sees. It sees nothing else.
    pub mounts: Vec<Mount>,
    /// What it's held to.
    pub limits: RunLimits,
}

/// How a run ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ending {
    /// The program exited with this code, 0 when it returned on its own.
    Exited(i32),
    /// The program ran past its time limit and was stopped.
    TimedOut,
    /// The caller stopped the run.
    Stopped,
    /// The program hit a fault, such as running out of stack, and the engine stopped it.
    Trapped(String),
}

/// What one run did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    /// How it ended.
    pub ending: Ending,
    /// What it printed to standard output.
    pub stdout: Printed,
    /// What it printed to standard error.
    pub stderr: Printed,
    /// Whether the program asked for more memory than its limit and was refused.
    pub memory_refused: bool,
    /// How long it ran.
    pub elapsed: Duration,
}

/// The engine every run shares. Cloning it shares the engine.
#[derive(Clone)]
pub struct Sandbox {
    engine: Engine,
}

impl Sandbox {
    /// An engine that compiles with Cranelift and interrupts runs by epoch.
    ///
    /// # Errors
    ///
    /// Fails when the engine can't start on this machine.
    pub fn new() -> Result<Self, SandboxError> {
        let mut config = Config::new();
        // Runs call in synchronously, so no async stack is ever made, but wasmtime requires
        // its size to cover the program's stack all the same.
        config
            .epoch_interruption(true)
            .max_wasm_stack(WASM_STACK)
            .async_stack_size(WASM_STACK + (1 << 20));
        let engine = Engine::new(&config).map_err(|error| SandboxError::engine(&error))?;
        Ok(Self { engine })
    }

    /// The shared engine.
    pub(crate) fn engine(&self) -> &Engine {
        &self.engine
    }

    /// Compiles a program from its binary form, or its text form in tests.
    ///
    /// # Errors
    ///
    /// Fails when `wasm` isn't a valid WebAssembly module.
    pub fn compile(&self, wasm: &[u8]) -> Result<Module, SandboxError> {
        Module::new(&self.engine, wasm).map_err(|error| SandboxError::engine(&error))
    }

    /// Runs `module` as a WASI command until it exits, runs out of time or `stop` is
    /// cancelled. Dropping the returned future stops the run too.
    ///
    /// # Errors
    ///
    /// Fails when a mount can't be opened, the module doesn't link against WASI preview
    /// 1, or the run's thread can't start.
    pub async fn run(
        &self,
        module: &Module,
        job: Job,
        stop: &CancellationToken,
    ) -> Result<Outcome, SandboxError> {
        let stop = stop.child_token();
        let _abandoned = stop.clone().drop_guard();
        let (send, receive) = oneshot::channel();
        let (engine, module, handle) = (self.engine.clone(), module.clone(), Handle::current());
        thread::Builder::new()
            .name("synevyr-sandbox".to_owned())
            .stack_size(THREAD_STACK)
            .spawn(move || {
                let _entered = handle.enter();
                drop(send.send(execute(&engine, &module, &job, &stop)));
            })
            .map_err(|error| SandboxError::Engine(format!("could not start a run: {error}")))?;
        receive
            .await
            .map_err(|_| SandboxError::Engine("the run ended without an answer".to_owned()))?
    }
}

/// What the store holds for one run.
struct Guest {
    wasi: WasiP1Ctx,
    ceiling: Ceiling,
}

/// Holds a run's memory under its limit and remembers whether it refused any growth.
struct Ceiling {
    memory_bytes: usize,
    refused: bool,
}

impl ResourceLimiter for Ceiling {
    fn memory_growing(
        &mut self,
        _current: usize,
        desired: usize,
        _maximum: Option<usize>,
    ) -> wasmtime::Result<bool> {
        let fits = desired <= self.memory_bytes;
        self.refused |= !fits;
        Ok(fits)
    }

    fn table_growing(
        &mut self,
        _current: usize,
        desired: usize,
        _maximum: Option<usize>,
    ) -> wasmtime::Result<bool> {
        Ok(desired <= MAX_TABLE_ELEMENTS)
    }
}

/// Runs the job on this thread.
fn execute(
    engine: &Engine,
    module: &Module,
    job: &Job,
    stop: &CancellationToken,
) -> Result<Outcome, SandboxError> {
    let started = Instant::now();
    let deadline = started + job.limits.time;
    let stdout = Capture::new(job.limits.output_bytes);
    let stderr = Capture::new(job.limits.output_bytes);
    let mut wasi = WasiCtxBuilder::new();
    wasi.args(&job.args)
        .envs(&job.env)
        .stdout(stdout.clone())
        .stderr(stderr.clone())
        .allow_tcp(false)
        .allow_udp(false)
        .allow_ip_name_lookup(false);
    for mount in &job.mounts {
        let perms = if mount.writable { FsPerms::ReadWrite } else { FsPerms::ReadOnly };
        wasi.preopened_dir(&mount.host, &mount.guest, perms).map_err(|error| {
            SandboxError::Engine(format!("could not open {}: {error}", mount.host.display()))
        })?;
    }
    let ceiling = Ceiling { memory_bytes: job.limits.memory_bytes, refused: false };
    let mut store = Store::new(engine, Guest { wasi: wasi.build_p1(), ceiling });
    store.limiter(|guest| &mut guest.ceiling);
    store.set_epoch_deadline(1);
    let watched = stop.clone();
    store.epoch_deadline_callback(move |_| {
        let over = watched.is_cancelled() || Instant::now() >= deadline;
        Ok(if over { UpdateDeadline::Interrupt } else { UpdateDeadline::Continue(1) })
    });
    let mut linker = Linker::new(engine);
    wasmtime_wasi::p1::add_to_linker_sync(&mut linker, |guest: &mut Guest| &mut guest.wasi)
        .map_err(|error| SandboxError::engine(&error))?;
    let instance =
        linker.instantiate(&mut store, module).map_err(|error| SandboxError::engine(&error))?;
    let start = instance
        .get_typed_func::<(), ()>(&mut store, "_start")
        .map_err(|error| SandboxError::engine(&error))?;
    let ticker = tick(engine)?;
    let ended = start.call(&mut store, ());
    drop(ticker);
    let ending = match ended {
        Ok(()) => Ending::Exited(0),
        Err(error) => match error.downcast_ref::<I32Exit>() {
            Some(exit) => Ending::Exited(exit.0),
            None if stop.is_cancelled() => Ending::Stopped,
            None if Instant::now() >= deadline => Ending::TimedOut,
            None => Ending::Trapped(format!("{error:#}")),
        },
    };
    Ok(Outcome {
        ending,
        stdout: stdout.printed(),
        stderr: stderr.printed(),
        memory_refused: store.data().ceiling.refused,
        elapsed: started.elapsed(),
    })
}

/// Ticks the engine's epoch until the returned sender is dropped.
fn tick(engine: &Engine) -> Result<mpsc::Sender<()>, SandboxError> {
    let (send, receive) = mpsc::channel::<()>();
    let engine = engine.clone();
    thread::Builder::new()
        .name("synevyr-sandbox-clock".to_owned())
        .spawn(move || {
            while let Err(RecvTimeoutError::Timeout) = receive.recv_timeout(TICK) {
                engine.increment_epoch();
            }
        })
        .map_err(|error| SandboxError::Engine(format!("could not start a run's clock: {error}")))?;
    Ok(send)
}
