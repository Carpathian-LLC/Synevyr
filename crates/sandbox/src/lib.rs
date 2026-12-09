//! Where Synevyr runs code a model wrote, and the folders that code may touch.
//!
//! Code runs as WebAssembly under wasmtime with WASI, inside the daemon's process, the same way
//! on every system Synevyr ships for. A run gets no network, sees only the folders it's given,
//! and stops at its wall-clock, memory and output limits. [`Folder`] confines every path a
//! person or a model names to one folder, [`Sandbox`] runs a program, and [`Python`] runs
//! Python code on the pinned CPython build for WASI.

mod error;
pub mod folder;
pub mod path;
pub mod python;
pub mod run;

pub use error::SandboxError;
pub use folder::Folder;
pub use python::Python;
pub use run::{Ending, Job, Mount, Outcome, Printed, RunLimits, Sandbox};
