//! Terminal output for the xtask runner, and the only place it prints.

/// Writes one line of progress to the terminal.
#[expect(clippy::print_stdout, reason = "this module is the runner's terminal output")]
pub(crate) fn line(text: &str) {
    println!("{text}");
}

/// Reports the error that stopped the run, with every cause in its chain.
#[expect(clippy::print_stderr, reason = "this module is the runner's terminal output")]
pub(crate) fn failure(error: &anyhow::Error) {
    eprintln!("error: {error:#}");
}
