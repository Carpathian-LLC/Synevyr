//! Everything `synevyr` prints, and the only place it prints.

use std::io::Write;

/// Prints one line.
#[expect(clippy::print_stdout, reason = "this module is the CLI's terminal output")]
pub fn line(text: &str) {
    println!("{text}");
}

/// Prints a piece of a streamed reply as it arrives, with no newline.
#[expect(clippy::print_stdout, reason = "this module is the CLI's terminal output")]
pub fn piece(text: &str) {
    print!("{text}");
    // A terminal that can't be flushed has gone away; the next write reports it.
    let _ = std::io::stdout().flush();
}

/// Prints rows as aligned columns, the first row as the header.
pub fn columns(rows: &[Vec<String>]) {
    let widths: Vec<usize> = (0..rows.first().map_or(0, Vec::len))
        .map(|i| {
            rows.iter()
                .filter_map(|row| row.get(i))
                .map(|cell| cell.chars().count())
                .max()
                .unwrap_or(0)
        })
        .collect();
    for row in rows {
        let cells: Vec<String> =
            row.iter().zip(&widths).map(|(cell, width)| format!("{cell:<width$}")).collect();
        line(cells.join("  ").trim_end());
    }
}

/// Reports the error that stopped the command.
#[expect(clippy::print_stderr, reason = "this module is the CLI's terminal output")]
pub fn failure(error: &anyhow::Error) {
    eprintln!("error: {error:#}");
}
