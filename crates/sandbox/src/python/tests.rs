use std::fs::{self, File};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, SystemTime};

use synevyr_protocol::python::{ARCHIVE, FETCHED_IN, UNPACKED_FOR_TESTS, VERSION};
use tokio_util::sync::CancellationToken;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use super::{Python, Ran, Source, install};
use crate::folder::Limits;
use crate::run::{Ending, RunLimits, Sandbox};
use crate::{Folder, SandboxError};

const LIMITS: RunLimits =
    RunLimits { time: Duration::from_secs(60), memory_bytes: 256 << 20, output_bytes: 4096 };

/// The repository's root.
fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The archive `cargo xtask python` fetched, which `cargo xtask check` fetches first.
fn archive() -> PathBuf {
    repo().join(FETCHED_IN).join(ARCHIVE)
}

/// One runtime for every test, unpacked and compiled beside the archive so later test runs
/// load the compiled form instead of compiling again.
fn python() -> &'static Python {
    static PYTHON: OnceLock<Python> = OnceLock::new();
    PYTHON.get_or_init(|| {
        let runtimes = repo().join(UNPACKED_FOR_TESTS);
        Python::load(&Sandbox::new().unwrap(), &archive(), &runtimes).unwrap()
    })
}

async fn run_in(workspace: &Folder, source: Source, limits: RunLimits) -> Ran {
    python().run(workspace, &source, limits, &CancellationToken::new()).await.unwrap()
}

/// Limits that allow only `files` files.
fn few_files(files: usize) -> Limits {
    Limits { file_bytes: 1 << 20, files, bytes: 1 << 20 }
}

async fn run(code: &str) -> (Ran, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let ran = run_in(&Folder::at(dir.path()), Source::Code(code.to_owned()), LIMITS).await;
    (ran, dir)
}

#[test]
fn load_without_the_archive_is_runtime_missing() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join(ARCHIVE);
    let failed = Python::load(&Sandbox::new().unwrap(), &missing, &dir.path().join("runtimes"));
    assert!(matches!(failed, Err(SandboxError::RuntimeMissing(path)) if path == missing));
}

#[test]
fn load_of_an_archive_with_other_bytes_is_runtime_altered_and_unpacks_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let altered = dir.path().join(ARCHIVE);
    fs::write(&altered, b"not the pinned archive").unwrap();
    let runtimes = dir.path().join("runtimes");
    let failed = Python::load(&Sandbox::new().unwrap(), &altered, &runtimes);
    assert!(matches!(failed, Err(SandboxError::RuntimeAltered(_))), "{:?}", failed.err());
    assert!(!runtimes.exists());
}

#[test]
fn unpack_of_an_entry_naming_a_place_outside_refuses_it() {
    let dir = tempfile::tempdir().unwrap();
    let crafted = dir.path().join("crafted.zip");
    let mut zip = ZipWriter::new(File::create(&crafted).unwrap());
    zip.start_file("../escaped.txt", SimpleFileOptions::default()).unwrap();
    zip.write_all(b"out").unwrap();
    zip.finish().unwrap();
    let failed = install::unpack(&crafted, &dir.path().join("into"));
    assert!(matches!(failed, Err(SandboxError::Unpack(_))), "{failed:?}");
    assert!(!dir.path().join("escaped.txt").exists());
}

#[test]
fn load_of_the_pinned_archive_unpacks_the_runtime_and_keeps_it_compiled() {
    let home = python().home();
    assert!(home.join("python.wasm").is_file());
    assert!(home.join("lib/python3.15/os.py").is_file());
    assert!(home.join("python.cwasm").is_file());
}

#[test]
fn scratch_names_two_loads_in_one_process_apart() {
    let (first, second) = (install::scratch("python.cwasm"), install::scratch("python.cwasm"));
    assert_ne!(first, second);
    assert!(first.starts_with(&format!("python.cwasm.{}-", std::process::id())), "{first}");
}

#[test]
fn sweep_removes_scratch_left_for_over_an_hour_and_keeps_the_rest() {
    let dir = tempfile::tempdir().unwrap();
    let two_hours_ago = SystemTime::now() - Duration::from_hours(2);
    for name in [".unpacking.1-0", ".unpacking.2-0", "python.cwasm"] {
        fs::write(dir.path().join(name), "x").unwrap();
    }
    for name in [".unpacking.1-0", "python.cwasm"] {
        let file = File::options().write(true).open(dir.path().join(name)).unwrap();
        file.set_modified(two_hours_ago).unwrap();
    }
    install::sweep(dir.path(), ".unpacking");
    assert!(!dir.path().join(".unpacking.1-0").exists());
    assert!(dir.path().join(".unpacking.2-0").exists());
    assert!(dir.path().join("python.cwasm").exists());
}

#[test]
fn installed_over_a_folder_an_unfinished_install_left_replaces_it() {
    let dir = tempfile::tempdir().unwrap();
    let left = dir.path().join(format!("python-{VERSION}"));
    fs::create_dir_all(&left).unwrap();
    fs::write(left.join("half.txt"), "x").unwrap();
    let home = install::installed(&archive(), dir.path()).unwrap();
    assert_eq!(home, left);
    assert!(home.join("python.wasm").is_file());
    assert!(!home.join("half.txt").exists());
    let mut names: Vec<_> =
        fs::read_dir(dir.path()).unwrap().map(|e| e.unwrap().file_name()).collect();
    names.sort();
    assert_eq!(names, [".installing", &format!("python-{VERSION}")]);
}

#[test]
fn verify_of_a_relative_archive_path_says_missing_without_looking_in_the_working_folder() {
    let relative = Path::new("../..").join(FETCHED_IN).join(ARCHIVE);
    assert!(relative.is_file(), "{}", relative.display());
    let refused = install::verify(&relative);
    assert!(matches!(refused, Err(SandboxError::RuntimeMissing(_))), "{refused:?}");
}

#[test]
fn installed_by_loads_racing_over_an_unfinished_folder_all_get_one_finished_runtime() {
    const LOADS: usize = 8;
    let dir = tempfile::tempdir().unwrap();
    let left = dir.path().join(format!("python-{VERSION}"));
    fs::create_dir_all(&left).unwrap();
    fs::write(left.join("half.txt"), "x").unwrap();
    let homes: Vec<_> = std::thread::scope(|scope| {
        let loads: Vec<_> = (0..LOADS)
            .map(|_| scope.spawn(|| install::installed(&archive(), dir.path())))
            .collect();
        loads.into_iter().map(|load| load.join().unwrap()).collect()
    });
    for home in homes {
        assert_eq!(home.unwrap(), left);
    }
    assert!(left.join("python.wasm").is_file());
    assert!(!left.join("half.txt").exists());
}

#[tokio::test]
async fn run_of_code_hands_back_what_it_printed() {
    let (ran, _dir) = run("print(2 + 3)").await;
    assert_eq!(ran.outcome.ending, Ending::Exited(0), "{}", ran.outcome.stderr.text());
    assert_eq!(ran.outcome.stdout.text(), "5\n");
    assert_eq!(ran.over_limits, None);
}

#[tokio::test]
async fn run_of_code_that_exits_reports_its_code() {
    let (ran, _dir) = run("import sys; sys.exit(4)").await;
    assert_eq!(ran.outcome.ending, Ending::Exited(4));
}

#[tokio::test]
async fn run_of_code_that_raises_reports_the_traceback_on_standard_error() {
    let (ran, _dir) = run("raise ValueError('no good')").await;
    assert_eq!(ran.outcome.ending, Ending::Exited(1));
    assert!(ran.outcome.stderr.text().contains("ValueError: no good"));
}

#[tokio::test]
async fn run_writes_files_into_the_workspace_by_relative_and_rooted_paths() {
    const WRITES: &str = "import os\nos.makedirs('out', exist_ok=True)\n\
        open('out/a.txt', 'w').write('a')\nopen('/b.txt', 'w').write('b')\n\
        print(sorted(os.listdir('/')))";
    let (ran, dir) = run(WRITES).await;
    assert_eq!(ran.outcome.stdout.text(), "['b.txt', 'out']\n", "{}", ran.outcome.stderr.text());
    assert_eq!(fs::read_to_string(dir.path().join("out/a.txt")).unwrap(), "a");
    assert_eq!(fs::read_to_string(dir.path().join("b.txt")).unwrap(), "b");
}

#[tokio::test]
async fn run_of_a_workspace_file_runs_it_and_imports_its_neighbors() {
    let dir = tempfile::tempdir().unwrap();
    let workspace = Folder::at(dir.path());
    workspace.write("tools/helper.py", "def double(n):\n    return n * 2\n").unwrap();
    workspace.write("tools/main.py", "from helper import double\nprint(double(21))\n").unwrap();
    let ran = run_in(&workspace, Source::File("tools/main.py".to_owned()), LIMITS).await;
    assert_eq!(ran.outcome.stdout.text(), "42\n", "{}", ran.outcome.stderr.text());
}

#[tokio::test]
async fn run_of_a_file_path_the_rules_refuse_runs_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let source = Source::File("../outside.py".to_owned());
    let failed =
        python().run(&Folder::at(dir.path()), &source, LIMITS, &CancellationToken::new()).await;
    assert!(matches!(failed, Err(SandboxError::Refused(_))), "{:?}", failed.err());
}

#[tokio::test]
async fn run_cannot_read_or_write_outside_the_workspace() {
    const ESCAPES: &str = "for path in ['/etc/hosts', '../escaped.txt', '/../escaped.txt']:\n    \
        try:\n        open(path, 'w').write('out')\n        print('wrote', path)\n    \
        except OSError as error:\n        print('refused', type(error).__name__)";
    let (ran, dir) = run(ESCAPES).await;
    assert!(!ran.outcome.stdout.text().contains("wrote"), "{}", ran.outcome.stdout.text());
    assert_eq!(ran.outcome.stdout.text().matches("refused").count(), 3);
    assert!(!dir.path().parent().unwrap().join("escaped.txt").exists());
}

#[tokio::test]
async fn run_cannot_change_the_runtime() {
    const CHANGES: &str = "try:\n    open('/.python/lib/python3.15/os.py', 'a').write('#')\n    \
        print('changed')\nexcept OSError:\n    print('refused')";
    let (ran, _dir) = run(CHANGES).await;
    assert_eq!(ran.outcome.stdout.text(), "refused\n", "{}", ran.outcome.stderr.text());
}

#[tokio::test]
async fn run_has_no_network() {
    let (ran, _dir) = run(
        "try:\n    import socket\n    socket.create_connection(('127.0.0.1', 80), timeout=1)\n    \
         print('connected')\nexcept Exception as error:\n    print('refused')",
    )
    .await;
    assert_eq!(ran.outcome.stdout.text(), "refused\n", "{}", ran.outcome.stderr.text());
}

#[tokio::test]
async fn run_of_code_that_never_ends_is_stopped_at_its_time_limit() {
    let dir = tempfile::tempdir().unwrap();
    let limits = RunLimits { time: Duration::from_secs(2), ..LIMITS };
    let source = Source::Code("while True:\n    pass".to_owned());
    let ran = run_in(&Folder::at(dir.path()), source, limits).await;
    assert_eq!(ran.outcome.ending, Ending::TimedOut);
}

#[tokio::test]
async fn run_of_code_wanting_more_memory_than_its_limit_is_refused_it() {
    let (ran, _dir) = run("data = bytearray(512 * 1024 * 1024)").await;
    assert!(ran.outcome.memory_refused);
    assert!(ran.outcome.stderr.text().contains("MemoryError"), "{}", ran.outcome.stderr.text());
}

#[tokio::test]
async fn run_that_pushes_the_workspace_past_a_limit_is_reported() {
    let dir = tempfile::tempdir().unwrap();
    let workspace = Folder::at(dir.path()).with_limits(few_files(3));
    let source = Source::Code("for n in range(10):\n    open(f'{n}.txt', 'w').write('x')".into());
    let ran = run_in(&workspace, source, LIMITS).await;
    assert_eq!(ran.over_limits.as_deref(), Some("more than 3 files"));
}

#[tokio::test]
async fn run_in_a_workspace_already_past_a_limit_runs_nothing() {
    let dir = tempfile::tempdir().unwrap();
    for n in 0..3 {
        fs::write(dir.path().join(format!("{n}.txt")), "x").unwrap();
    }
    let workspace = Folder::at(dir.path()).with_limits(few_files(2));
    let source = Source::Code("open('ran.txt', 'w').write('x')".to_owned());
    let failed = python().run(&workspace, &source, LIMITS, &CancellationToken::new()).await;
    assert!(matches!(failed, Err(SandboxError::Refused(_))), "{:?}", failed.err());
    assert!(!dir.path().join("ran.txt").exists());
}
