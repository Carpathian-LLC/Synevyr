use std::time::Duration;

use tokio_util::sync::CancellationToken;

use super::{Ending, Job, Mount, Outcome, RunLimits, Sandbox};
use crate::SandboxError;

const LIMITS: RunLimits =
    RunLimits { time: Duration::from_secs(20), memory_bytes: 4 << 20, output_bytes: 64 };

/// A WASI command whose `_start` runs `body`, with `fd_write` and `proc_exit` imported and
/// the bytes of `text` at address 16 of its one-page memory.
fn command(body: &str, text: &str) -> String {
    format!(
        r#"(module
            (import "wasi_snapshot_preview1" "fd_write"
                (func $fd_write (param i32 i32 i32 i32) (result i32)))
            (import "wasi_snapshot_preview1" "proc_exit" (func $proc_exit (param i32)))
            (memory (export "memory") 1)
            (data (i32.const 16) "{text}")
            (func (export "_start") {body}))"#
    )
}

/// Writes the `length` bytes at address 16 to standard output, once.
fn print(length: usize) -> String {
    format!(
        "(i32.store (i32.const 0) (i32.const 16))
         (i32.store (i32.const 4) (i32.const {length}))
         (drop (call $fd_write (i32.const 1) (i32.const 0) (i32.const 1) (i32.const 8)))"
    )
}

async fn run(source: &str, limits: RunLimits, stop: &CancellationToken) -> Outcome {
    let sandbox = Sandbox::new().unwrap();
    let module = sandbox.compile(source.as_bytes()).unwrap();
    let job = Job { args: vec!["program".to_owned()], env: vec![], mounts: vec![], limits };
    sandbox.run(&module, job, stop).await.unwrap()
}

#[tokio::test]
async fn run_program_that_returns_exits_with_zero() {
    let outcome = run(&command("", ""), LIMITS, &CancellationToken::new()).await;
    assert_eq!(outcome.ending, Ending::Exited(0));
    assert!(!outcome.memory_refused);
}

#[tokio::test]
async fn run_program_that_calls_exit_reports_its_code() {
    let outcome =
        run(&command("(call $proc_exit (i32.const 3))", ""), LIMITS, &CancellationToken::new())
            .await;
    assert_eq!(outcome.ending, Ending::Exited(3));
}

#[tokio::test]
async fn run_program_that_prints_hands_back_what_it_printed() {
    let outcome = run(&command(&print(6), "hello\\0a"), LIMITS, &CancellationToken::new()).await;
    assert_eq!(outcome.stdout.text(), "hello\n");
    assert!(!outcome.stdout.truncated);
    assert_eq!(outcome.stderr.text(), "");
}

#[tokio::test]
async fn run_program_that_prints_past_the_cap_keeps_the_first_bytes_and_still_exits() {
    let printing = command(&format!("(loop $again {} (br $again))", print(10)), "0123456789");
    let limits = RunLimits { time: Duration::from_millis(300), ..LIMITS };
    let outcome = run(&printing, limits, &CancellationToken::new()).await;
    assert_eq!(outcome.stdout.bytes.len(), 64);
    assert!(outcome.stdout.truncated);
    assert!(outcome.stdout.text().starts_with("0123456789012"));
}

#[tokio::test]
async fn run_program_that_never_ends_is_stopped_at_its_time_limit() {
    let limits = RunLimits { time: Duration::from_millis(200), ..LIMITS };
    let outcome =
        run(&command("(loop $again (br $again))", ""), limits, &CancellationToken::new()).await;
    assert_eq!(outcome.ending, Ending::TimedOut);
    assert!(outcome.elapsed >= Duration::from_millis(200), "{:?}", outcome.elapsed);
    assert!(outcome.elapsed < Duration::from_secs(10), "{:?}", outcome.elapsed);
}

#[tokio::test]
async fn run_stopped_by_its_caller_ends_as_stopped() {
    let stop = CancellationToken::new();
    let cancel = stop.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(100)).await;
        cancel.cancel();
    });
    let outcome = run(&command("(loop $again (br $again))", ""), LIMITS, &stop).await;
    assert_eq!(outcome.ending, Ending::Stopped);
    assert!(outcome.elapsed < Duration::from_secs(10), "{:?}", outcome.elapsed);
}

#[tokio::test]
async fn run_program_that_grows_past_its_memory_limit_is_refused_the_memory() {
    let grow = "(if (i32.eq (memory.grow (i32.const 256)) (i32.const -1))
                    (then (call $proc_exit (i32.const 9))))";
    let outcome = run(&command(grow, ""), LIMITS, &CancellationToken::new()).await;
    assert_eq!(outcome.ending, Ending::Exited(9));
    assert!(outcome.memory_refused);
}

#[tokio::test]
async fn run_program_that_grows_within_its_memory_limit_gets_the_memory() {
    let grow = "(if (i32.eq (memory.grow (i32.const 8)) (i32.const -1))
                    (then (call $proc_exit (i32.const 9))))";
    let outcome = run(&command(grow, ""), LIMITS, &CancellationToken::new()).await;
    assert_eq!(outcome.ending, Ending::Exited(0));
    assert!(!outcome.memory_refused);
}

#[tokio::test]
async fn run_program_that_faults_ends_as_trapped() {
    let outcome = run(&command("unreachable", ""), LIMITS, &CancellationToken::new()).await;
    assert!(matches!(outcome.ending, Ending::Trapped(_)), "{:?}", outcome.ending);
}

#[tokio::test]
async fn run_program_needing_more_than_wasi_fails_to_link() {
    let sandbox = Sandbox::new().unwrap();
    let source = r#"(module (import "env" "launch" (func)) (func (export "_start")))"#;
    let module = sandbox.compile(source.as_bytes()).unwrap();
    let job = Job { args: vec![], env: vec![], mounts: vec![], limits: LIMITS };
    let failed = sandbox.run(&module, job, &CancellationToken::new()).await;
    assert!(matches!(failed, Err(SandboxError::Engine(_))), "{failed:?}");
}

#[tokio::test]
async fn run_with_a_missing_mount_fails_before_the_program_starts() {
    let sandbox = Sandbox::new().unwrap();
    let module = sandbox.compile(command("", "").as_bytes()).unwrap();
    let gone = tempfile::tempdir().unwrap().path().join("gone");
    let mount = Mount { host: gone, guest: "/".to_owned(), writable: true };
    let job = Job { args: vec![], env: vec![], mounts: vec![mount], limits: LIMITS };
    let failed = sandbox.run(&module, job, &CancellationToken::new()).await;
    assert!(matches!(failed, Err(SandboxError::Engine(_))), "{failed:?}");
}

#[test]
fn compile_of_something_that_is_not_webassembly_fails() {
    let failed = Sandbox::new().unwrap().compile(b"not a module");
    assert!(matches!(failed, Err(SandboxError::Engine(_))), "{failed:?}");
}
