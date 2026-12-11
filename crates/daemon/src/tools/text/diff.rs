//! Comparing two texts line by line. The lines both share at the start and the end are set
//! aside first, and the changed middle is compared by longest common subsequence, held to
//! [`MAX_CHANGED_LINES`] lines a side so the table it takes stays small.

use serde_json::{Value, json};

/// The most lines each side's changed middle may hold. The table it takes is one `u16` for
/// each pair of lines, 8 MB at this limit, and every count in it fits a `u16`.
pub(super) const MAX_CHANGED_LINES: usize = 2_000;

/// The unchanged lines shown on each side of a change, as `diff -u` shows by default.
pub(super) const CONTEXT_LINES: usize = 3;

/// One line of the comparison.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Line<'a> {
    Same(&'a str),
    Removed(&'a str),
    Added(&'a str),
}

/// How `after` differs from `before`: the lines removed and added, and the comparison with
/// `- ` before each removed line, `+ ` before each added one, and a few unchanged lines
/// around each change.
pub(super) fn diff(before: &str, after: &str) -> Result<Value, String> {
    let (old, new): (Vec<&str>, Vec<&str>) = (before.lines().collect(), after.lines().collect());
    let prefix = old.iter().zip(&new).take_while(|(one, other)| one == other).count();
    let (old_rest, new_rest) = (old.get(prefix..).unwrap_or_default(), new.get(prefix..));
    let new_rest = new_rest.unwrap_or_default();
    let shared_end = old_rest.iter().rev().zip(new_rest.iter().rev());
    let suffix = shared_end.take_while(|(one, other)| one == other).count();
    let old_middle = old_rest.get(..old_rest.len().saturating_sub(suffix)).unwrap_or_default();
    let new_middle = new_rest.get(..new_rest.len().saturating_sub(suffix)).unwrap_or_default();
    let longest = old_middle.len().max(new_middle.len());
    if longest > MAX_CHANGED_LINES {
        return Err(format!(
            "The changed part runs to {longest} lines, past the {MAX_CHANGED_LINES} a comparison \
             holds. Compare the texts a section at a time."
        ));
    }
    let mut lines: Vec<Line<'_>> = old.iter().take(prefix).map(|line| Line::Same(line)).collect();
    lines.extend(middle(old_middle, new_middle));
    lines.extend(old_rest.iter().skip(old_middle.len()).map(|line| Line::Same(line)));
    let removed = lines.iter().filter(|line| matches!(line, Line::Removed(_))).count();
    let added = lines.iter().filter(|line| matches!(line, Line::Added(_))).count();
    Ok(json!({ "removed": removed, "added": added, "diff": shown(&lines) }))
}

/// The changed middles `old` and `new` compared, keeping their longest common subsequence.
fn middle<'a>(old: &[&'a str], new: &[&'a str]) -> Vec<Line<'a>> {
    let width = new.len().saturating_add(1);
    let table = common(old, new);
    let cell = |row: usize, column: usize| {
        table.get(row.saturating_mul(width).saturating_add(column)).copied().unwrap_or(0)
    };
    let mut lines = Vec::with_capacity(old.len().saturating_add(new.len()));
    let (mut row, mut column) = (0, 0);
    while let (Some(&one), Some(&other)) = (old.get(row), new.get(column)) {
        if one == other {
            lines.push(Line::Same(one));
            (row, column) = (row.saturating_add(1), column.saturating_add(1));
        } else if cell(row.saturating_add(1), column) >= cell(row, column.saturating_add(1)) {
            lines.push(Line::Removed(one));
            row = row.saturating_add(1);
        } else {
            lines.push(Line::Added(other));
            column = column.saturating_add(1);
        }
    }
    lines.extend(old.iter().skip(row).map(|line| Line::Removed(line)));
    lines.extend(new.iter().skip(column).map(|line| Line::Added(line)));
    lines
}

/// The table of common subsequence lengths: at `row` and `column`, the longest `old[row..]`
/// and `new[column..]` share, row by row.
fn common(old: &[&str], new: &[&str]) -> Vec<u16> {
    let width = new.len().saturating_add(1);
    let mut table = vec![0_u16; old.len().saturating_add(1).saturating_mul(width)];
    for (row, one) in old.iter().enumerate().rev() {
        for (column, other) in new.iter().enumerate().rev() {
            let at = |row: usize, column: usize| row.saturating_mul(width).saturating_add(column);
            let below = table.get(at(row.saturating_add(1), column)).copied().unwrap_or(0);
            let right = table.get(at(row, column.saturating_add(1))).copied().unwrap_or(0);
            let diagonal = table.get(at(row.saturating_add(1), column.saturating_add(1)));
            let value = if one == other {
                diagonal.copied().unwrap_or(0).saturating_add(1)
            } else {
                below.max(right)
            };
            if let Some(slot) = table.get_mut(at(row, column)) {
                *slot = value;
            }
        }
    }
    table
}

/// `lines` as text, each unchanged line more than [`CONTEXT_LINES`] from a change folded into
/// one line saying how many were left out.
fn shown(lines: &[Line<'_>]) -> String {
    let mut near = vec![false; lines.len()];
    for (index, line) in lines.iter().enumerate() {
        if !matches!(line, Line::Same(_)) {
            let from = index.saturating_sub(CONTEXT_LINES);
            let span = index.saturating_add(CONTEXT_LINES).saturating_sub(from).saturating_add(1);
            near.iter_mut().skip(from).take(span).for_each(|slot| *slot = true);
        }
    }
    let mut text = String::new();
    let mut folded = 0_usize;
    for (line, &near) in lines.iter().zip(&near) {
        if matches!(line, Line::Same(_)) && !near {
            folded = folded.saturating_add(1);
            continue;
        }
        fold(&mut text, &mut folded);
        let (mark, line) = match line {
            Line::Same(line) => ("  ", line),
            Line::Removed(line) => ("- ", line),
            Line::Added(line) => ("+ ", line),
        };
        text.push_str(mark);
        text.push_str(line);
        text.push('\n');
    }
    fold(&mut text, &mut folded);
    text
}

/// Writes the line that stands for `folded` unchanged lines, if any, and starts the count again.
fn fold(text: &mut String, folded: &mut usize) {
    if *folded > 0 {
        let plural = if *folded == 1 { "line" } else { "lines" };
        text.push_str(&["@@ ", &folded.to_string(), " unchanged ", plural, " @@\n"].concat());
        *folded = 0;
    }
}
