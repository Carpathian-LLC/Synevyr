use std::future::{Future, ready};

use serde_json::json;
use synevyr_protocol::methods::{CallStatus, Grade, ToolCallInfo};

use super::role::unknown;
use super::settle::{finished, outcome};
use super::{Host, Place, SEPARATOR, blocked, goal, helper, pass_on};
use crate::fixtures::boosters;
use crate::state::{StateError, StoredCall, StoredRound};
use crate::tools::Registry;

/// A host that keeps the text passed to it.
#[derive(Default)]
struct Text(Vec<String>);

impl Host for Text {
    fn text(&mut self, text: &str) {
        self.0.push(text.to_owned());
    }

    fn call_id(&self, place: Place) -> String {
        format!("t-{}-{}", place.round, place.seq)
    }

    fn run(&self) -> Option<u64> {
        None
    }

    fn round(
        &mut self,
        _: usize,
        _: &StoredRound,
    ) -> impl Future<Output = Result<(), StateError>> + Send {
        ready(Ok(()))
    }

    fn changed(
        &mut self,
        _: Place,
        _: &ToolCallInfo,
    ) -> impl Future<Output = Result<(), StateError>> + Send {
        ready(Ok(()))
    }
}

fn call(status: CallStatus, result: Option<&str>) -> StoredCall {
    let info = ToolCallInfo {
        id: "t-0-0".into(),
        tool: "math.calculate".into(),
        grade: Grade::G0,
        arguments: json!({"expression": "6*7"}),
        status,
        result: result.map(str::to_owned),
        grant: None,
    };
    StoredCall { provider_id: "call_1".into(), called: "math_calculate".into(), info }
}

#[test]
fn finished_holds_for_every_settled_status_and_no_other() {
    let settled = [
        (CallStatus::Pending, false),
        (CallStatus::Waiting, false),
        (CallStatus::Running, false),
        (CallStatus::Done, true),
        (CallStatus::Failed, true),
        (CallStatus::Declined, true),
        (CallStatus::Stopped, true),
    ];
    for (status, expected) in settled {
        assert_eq!(finished(status), expected, "{status:?}");
    }
}

#[test]
fn outcome_of_a_done_call_answers_its_provider_id_with_the_result() {
    let sent = outcome(call(CallStatus::Done, Some("42")));
    let fields = (sent.call_id.as_str(), sent.name.as_str(), sent.content.as_str(), sent.is_error);
    assert_eq!(fields, ("call_1", "math_calculate", "42", false));
}

#[test]
fn outcome_of_a_declined_or_failed_call_is_an_error() {
    assert!(outcome(call(CallStatus::Declined, Some(super::DECLINED))).is_error);
    assert!(outcome(call(CallStatus::Failed, Some("Division by zero."))).is_error);
}

#[test]
fn unknown_names_the_called_tool_and_every_tool_offered_by_its_model_name() {
    let specs = Registry::default().specs().into_iter();
    let offered: Vec<_> = specs.filter(|spec| spec.name.starts_with("workspace_")).collect();
    assert_eq!(
        unknown("files_delete", &offered),
        "There's no tool named files_delete. The tools are: workspace_list, workspace_read, \
         workspace_write."
    );
}

#[test]
fn every_tool_a_model_is_offered_reads_without_shouting_or_scripted_rituals() {
    let mut specs = Registry::default().specs();
    specs.extend([goal::spec(), blocked::spec(), helper::spec()]);
    for spec in specs {
        let text = format!("{} {}", spec.description, spec.input_schema);
        assert_eq!(boosters(&text), Vec::<&str>::new(), "{}", spec.name);
    }
}

#[test]
fn unknown_with_no_tools_offered_says_none_are() {
    assert_eq!(
        unknown("files_delete", &[]),
        "There's no tool named files_delete. No tools are offered here."
    );
}

#[test]
fn pass_on_puts_a_blank_line_before_a_later_rounds_text_and_nowhere_else() {
    let (mut host, mut written) = (Text::default(), String::new());
    pass_on(&mut host, &mut written, "Let me ", true);
    pass_on(&mut host, &mut written, "check.", false);
    pass_on(&mut host, &mut written, "It is 42.", true);
    assert_eq!(written, "Let me check.\n\nIt is 42.");
    assert_eq!(host.0, ["Let me ", "check.", SEPARATOR, "It is 42."]);
}

#[test]
fn pass_on_of_the_first_text_in_the_answer_adds_no_blank_line() {
    let (mut host, mut written) = (Text::default(), String::new());
    pass_on(&mut host, &mut written, "It is 42.", true);
    assert_eq!((written.as_str(), host.0.len()), ("It is 42.", 1));
}
