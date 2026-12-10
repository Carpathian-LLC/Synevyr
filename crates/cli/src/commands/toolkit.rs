//! `synevyr tool`, and how `synevyr ask` decides a tool call that waits for a person and shows
//! it among the answer's text.

#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::future::Future;
use std::io::{BufRead, IsTerminal};
use std::thread;

use synevyr_protocol::Home;
use synevyr_protocol::methods::{CallStatus, Grade, ToolCallInfo};
use tokio::sync::Mutex;
use tokio::sync::mpsc::{self, UnboundedReceiver};

use super::connect;
use crate::output;

/// The lines a person types at the terminal, read on a thread of their own so a read that
/// blocks never holds up the answer.
pub type Lines = Mutex<UnboundedReceiver<String>>;

/// Where `synevyr ask` stands in what it has printed, so a call's question or notice gets a
/// line of its own and the answer goes on one blank line below it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cursor {
    /// At the start of a line.
    LineStart,
    /// Partway through a line: the answer's, or a question still waiting for its answer.
    MidLine,
    /// Partway through the answer's line, holding back the U+000D its last piece ended on
    /// until the next piece says whether a U+000A follows it.
    HeldReturn,
    /// At the start of the line below a call's question or notice.
    BelowCall,
}

/// `synevyr tool list`.
pub async fn tools(home: &Home) -> anyhow::Result<()> {
    let tools = connect(home).await?.tools().await?.tools;
    let mut rows = vec![vec!["TOOL".into(), "GRADE".into(), "FLOOR".into(), "AUTO".into()]];
    rows.extend(tools.into_iter().map(|tool| {
        let auto = if tool.auto { "on" } else { "off" };
        vec![tool.name, tool.grade.to_string(), tool.floor.to_string(), auto.into()]
    }));
    output::columns(&rows);
    output::line("Calls at G2 and G3 wait for you to approve them, unless the tool is on Auto.");
    Ok(())
}

/// `synevyr tool grade`.
pub async fn grade_tool(home: &Home, tool: &str, grade: Grade) -> anyhow::Result<()> {
    let tool = connect(home).await?.grade_tool(tool, grade).await?;
    let calls = if tool.auto {
        "It's on Auto, so its calls run without asking."
    } else {
        calls_at(tool.grade)
    };
    output::line(&format!("{} runs at {} now. {calls}", tool.name, tool.grade));
    Ok(())
}

/// `synevyr tool auto`.
pub async fn auto_tool(home: &Home, tool: &str, auto: bool) -> anyhow::Result<()> {
    let tool = connect(home).await?.auto_tool(tool, auto).await?;
    let said = if tool.auto {
        format!("{} is on Auto now. Its calls run without asking, at any grade.", tool.name)
    } else {
        let calls = calls_at(tool.grade);
        format!("{} is off Auto now and runs at {}. {calls}", tool.name, tool.grade)
    };
    output::line(&said);
    Ok(())
}

/// What happens to a call at `grade` when its tool isn't on Auto.
fn calls_at(grade: Grade) -> &'static str {
    if grade.needs_approval() {
        "Its calls wait for you to approve them."
    } else {
        "Its calls run without asking."
    }
}

/// `synevyr tool decide`.
pub async fn decide_call(home: &Home, call: &str, approve: bool) -> anyhow::Result<()> {
    let decided = connect(home).await?.decide_call(call, approve).await?;
    let verb = if approve { "Approved" } else { "Declined" };
    output::line(&format!("{verb} the {} call {}.", decided.tool, decided.id));
    Ok(())
}

/// Reads `G0` to `G3`, in either case, for `synevyr tool grade`.
///
/// # Errors
///
/// Fails, naming the grades there are, when `text` is none of them.
pub fn parse_grade(text: &str) -> Result<Grade, String> {
    let grade = Grade::ALL.into_iter().find(|grade| grade.as_str().eq_ignore_ascii_case(text));
    grade.ok_or_else(|| "Give G0, G1, G2 or G3.".to_owned())
}

/// Reads `on` or `off`, in either case, for `synevyr tool auto`.
///
/// # Errors
///
/// Fails, asking for one of them, when `text` is neither.
pub fn parse_auto(text: &str) -> Result<bool, String> {
    if text.eq_ignore_ascii_case("on") {
        Ok(true)
    } else if text.eq_ignore_ascii_case("off") {
        Ok(false)
    } else {
        Err("Give on or off.".to_owned())
    }
}

/// The lines typed at the terminal from now on, or `None` when standard input is no terminal,
/// so there's nobody to ask.
pub fn terminal_lines() -> Option<Lines> {
    if !std::io::stdin().is_terminal() {
        return None;
    }
    let (typed, lines) = mpsc::unbounded_channel();
    // Never joined: a read that blocks at exit ends with the process.
    thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            if typed.send(line).is_err() {
                break;
            }
        }
    });
    Some(Mutex::new(lines))
}

/// How `synevyr ask` decides `call`, or `None` when it isn't waiting. The question or notice
/// starts a line of its own, and `cursor` follows it. At a terminal it asks, and the first line
/// typed after the question decides: `y` or `yes` runs the call, anything else declines it.
/// Without one it declines the call and says why.
pub fn decision<'a>(
    call: &ToolCallInfo,
    terminal: Option<&'a Lines>,
    cursor: &'a Cell<Cursor>,
) -> Option<impl Future<Output = bool> + use<'a>> {
    if call.status != CallStatus::Waiting {
        return None;
    }
    end_line(cursor);
    let (tool, grade, arguments) = (&call.tool, call.grade, &call.arguments);
    if terminal.is_some() {
        output::piece(&format!(
            "{tool} wants to run at {grade} with {arguments}. Allow it? [y/N] "
        ));
        cursor.set(Cursor::MidLine);
    } else {
        output::line(&format!(
            "Declined {tool} at {grade} with {arguments}, because there's no terminal to ask \
             you. Run `synevyr ask` in a terminal to decide calls like it."
        ));
        cursor.set(Cursor::BelowCall);
    }
    Some(async move {
        let Some(lines) = terminal else {
            return false;
        };
        let mut lines = lines.lock().await;
        // A line typed before the question was asked can't be its answer.
        while lines.try_recv().is_ok() {}
        let Some(answer) = lines.recv().await else {
            // The terminal closed without a line, so nothing ended the question's line.
            return false;
        };
        // The Enter that sent the answer ended the question's line.
        cursor.set(Cursor::BelowCall);
        approves(&answer)
    })
}

/// Prints a piece of the answer from where `cursor` stands, and moves it to where the piece
/// ends.
pub fn answer_piece(cursor: &Cell<Cursor>, text: &str) {
    if text.is_empty() {
        return;
    }
    let from = cursor.get();
    let text = shown(from, text);
    let holds = output::stream_piece(from == Cursor::HeldReturn, text);
    cursor.set(if holds {
        Cursor::HeldReturn
    } else if text.is_empty() || text.ends_with('\n') {
        Cursor::LineStart
    } else {
        Cursor::MidLine
    });
}

/// Ends the line a piece or a question left open, so what's printed next starts a line of its
/// own.
pub fn end_line(cursor: &Cell<Cursor>) {
    if let Some(text) = line_end(cursor.replace(Cursor::LineStart)) {
        output::line(text);
    }
}

/// The text [`output::line`] prints to end the line from `cursor`, or `None` when it's at the
/// start of one already.
fn line_end(cursor: Cursor) -> Option<&'static str> {
    match cursor {
        // Nothing follows the U+000D held back now, so it shows as its escape.
        Cursor::HeldReturn => Some("\r"),
        Cursor::MidLine => Some(""),
        Cursor::LineStart | Cursor::BelowCall => None,
    }
}

/// What to print of `text` from `cursor`. Below a call, the newline that would end the answer's
/// line is dropped, since the call's question or notice ended it already. The daemon puts a
/// blank line between two rounds' text, so the answer goes on one blank line below the call.
fn shown(cursor: Cursor, text: &str) -> &str {
    if cursor == Cursor::BelowCall { text.strip_prefix('\n').unwrap_or(text) } else { text }
}

/// Whether a typed answer approves a call: `y` or `yes`, in any case.
fn approves(answer: &str) -> bool {
    let answer = answer.trim();
    answer.eq_ignore_ascii_case("y") || answer.eq_ignore_ascii_case("yes")
}
