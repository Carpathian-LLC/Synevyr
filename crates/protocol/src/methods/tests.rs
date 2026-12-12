use std::collections::HashSet;

use serde_json::json;

use super::{
    AddProviderParams, CATALOG, CallGrant, CallStatus, ChatMessage, CompleteParams, CompleteResult,
    DecideCallParams, Direction, Grade, ModelInfo, PlaybookInfo, PlaybookSpec, Role, RunInfo,
    RunStatus, RunStepInfo, RunSummary, SavePlaybookParams, TOOL_DECIDE, ToolCallInfo,
    WORKFLOW_GET, WORKFLOW_LIST, WORKFLOW_REMOVE, WORKFLOW_RUN, WORKFLOW_SAVE, Wire,
};
use crate::message::decode;

#[test]
fn catalog_names_are_unique() {
    let names: HashSet<&str> = CATALOG.iter().map(|spec| spec.name).collect();
    assert_eq!(names.len(), CATALOG.len());
}

#[test]
fn catalog_notifications_have_no_result_and_requests_do() {
    for spec in CATALOG {
        let is_notification = spec.direction != Direction::Request;
        assert_eq!(spec.result == "-", is_notification, "{}", spec.name);
    }
}

#[test]
fn catalog_every_request_after_negotiation_can_fail_not_negotiated() {
    for spec in CATALOG.iter().filter(|s| s.direction == Direction::Request) {
        let first_call = spec.name == super::PROTOCOL_VERSION;
        let gated = spec.errors.contains(&crate::ErrorCode::NOT_NEGOTIATED);
        assert_eq!(gated, !first_call, "{}", spec.name);
    }
}

#[test]
fn catalog_every_request_that_calls_a_provider_can_be_cancelled() {
    for name in [super::PROVIDER_ADD, super::MODEL_LIST, super::SESSION_COMPLETE] {
        let spec = CATALOG.iter().find(|spec| spec.name == name).unwrap();
        assert!(spec.errors.contains(&crate::ErrorCode::CANCELLED), "{name}");
    }
}

#[test]
fn catalog_every_request_that_waits_on_a_run_can_be_cancelled() {
    for name in [super::RUN_WATCH, super::RUN_APPROVE, super::RUN_CANCEL] {
        let spec = CATALOG.iter().find(|spec| spec.name == name).unwrap();
        assert!(spec.errors.contains(&crate::ErrorCode::CANCELLED), "{name}");
    }
}

#[test]
fn add_provider_params_debug_never_shows_the_key() {
    let params = AddProviderParams {
        catalog: "openai".into(),
        name: None,
        base_url: None,
        api_key: Some("sk-secret-value".into()),
    };
    let shown = format!("{params:?}");
    assert!(!shown.contains("sk-secret-value") && shown.contains("<redacted>"), "{shown}");
}

#[test]
fn complete_params_model_is_optional_on_the_wire() {
    let params: CompleteParams =
        decode(super::SESSION_COMPLETE, json!({"messages": [{"role": "user", "content": "hi"}]}))
            .unwrap();
    assert_eq!(params.model, None);
    assert_eq!(params.messages[0].role, Role::User);
}

#[test]
fn wire_names_match_how_the_platforms_write_them() {
    let names: Vec<serde_json::Value> =
        [Wire::OpenAi, Wire::AzureOpenAi, Wire::Anthropic, Wire::Gemini]
            .iter()
            .map(|wire| serde_json::to_value(wire).unwrap())
            .collect();
    assert_eq!(
        names,
        [json!("openai"), json!("azure-openai"), json!("anthropic"), json!("gemini")]
    );
}

#[test]
fn catalog_has_no_hook_methods() {
    let left: Vec<&str> =
        CATALOG.iter().map(|spec| spec.name).filter(|name| name.starts_with("hook.")).collect();
    assert!(left.is_empty(), "the catalog still lists {left:?}");
}

#[test]
fn catalog_lists_each_workflow_method_once_scoped_to_a_workspace() {
    let names = [WORKFLOW_LIST, WORKFLOW_GET, WORKFLOW_SAVE, WORKFLOW_REMOVE, WORKFLOW_RUN];
    for name in names {
        let found: Vec<_> = CATALOG.iter().filter(|spec| spec.name == name).collect();
        assert_eq!(found.len(), 1, "{name}");
        assert!(found[0].errors.contains(&crate::ErrorCode::WORKSPACE_NOT_FOUND), "{name}");
    }
}

#[test]
fn run_info_carries_the_summary_fields_at_the_top_level() {
    let summary = RunSummary {
        id: 7,
        playbook: "review".into(),
        workflow: None,
        play: None,
        controller: "synevyr-app/0.1.0".into(),
        status: RunStatus::Waiting,
        steps_done: 1,
        steps_total: 2,
        error: None,
        started_at: 10,
        finished_at: None,
    };
    let info = RunInfo { summary, input: "x".into(), steps: Vec::new() };
    let value = serde_json::to_value(&info).unwrap();
    assert_eq!((value["id"].clone(), value["status"].clone()), (json!(7), json!("waiting")));
    assert_eq!(serde_json::from_value::<RunInfo>(value).unwrap(), info);
}

#[test]
fn catalog_every_request_that_waits_on_a_person_can_be_cancelled() {
    for name in [super::TOOL_DECIDE, super::RUN_APPROVE] {
        let spec = CATALOG.iter().find(|spec| spec.name == name).unwrap();
        assert!(spec.errors.contains(&crate::ErrorCode::CANCELLED), "{name}");
    }
}

#[test]
fn grade_is_written_by_its_name_and_orders_g0_lowest() {
    let names: Vec<serde_json::Value> =
        Grade::ALL.iter().map(|grade| serde_json::to_value(grade).unwrap()).collect();
    assert_eq!(names, [json!("G0"), json!("G1"), json!("G2"), json!("G3")]);
    assert!(Grade::ALL.windows(2).all(|pair| pair[0] < pair[1]));
    assert_eq!(Grade::G2.to_string(), "G2");
}

#[test]
fn grade_needs_approval_from_g2_up() {
    let waits: Vec<bool> = Grade::ALL.iter().map(|grade| grade.needs_approval()).collect();
    assert_eq!(waits, [false, false, true, true]);
}

#[test]
fn tool_call_info_writes_its_status_in_lowercase() {
    let call = ToolCallInfo {
        id: "c-1".into(),
        tool: "web.fetch".into(),
        grade: Grade::G2,
        arguments: json!({"url": "https://example.com"}),
        status: CallStatus::Waiting,
        result: None,
        grant: None,
    };
    let value = serde_json::to_value(&call).unwrap();
    assert_eq!((value["status"].clone(), value["grade"].clone()), (json!("waiting"), json!("G2")));
    assert_eq!(serde_json::from_value::<ToolCallInfo>(value).unwrap(), call);
}

/// A call that asked carries no grant, so a protocol 1.5 client reads it as it always did.
#[test]
fn tool_call_info_grant_is_left_off_the_wire_when_none() {
    let wire = json!({"id": "c-1", "tool": "web.fetch", "grade": "G2", "arguments": {},
        "status": "done", "result": "ok"});
    let call: ToolCallInfo = serde_json::from_value(wire.clone()).unwrap();
    assert_eq!(call.grant, None);
    assert_eq!(serde_json::to_value(&call).unwrap(), wire);
}

/// A client from before standing approvals decides one call, as it always did.
#[test]
fn decide_call_params_standing_is_optional_and_left_off_the_wire_when_false() {
    let wire = json!({"call": "c-1", "approve": true});
    let params: DecideCallParams = decode(TOOL_DECIDE, wire.clone()).unwrap();
    assert!(!params.standing);
    assert_eq!(serde_json::to_value(&params).unwrap(), wire);
    let standing = DecideCallParams { standing: true, ..params };
    assert_eq!(serde_json::to_value(standing).unwrap()["standing"], json!(true));
}

#[test]
fn call_grant_names_its_kind_and_what_granted_it() {
    let standing = CallGrant::Standing { call: "r1-0-0-0".into() };
    let value = serde_json::to_value(&standing).unwrap();
    assert_eq!(value, json!({"kind": "standing", "call": "r1-0-0-0"}));
    let playbook = CallGrant::Playbook { playbook: "Counter".into() };
    let value = serde_json::to_value(&playbook).unwrap();
    assert_eq!(value, json!({"kind": "playbook", "playbook": "Counter"}));
    assert_eq!(serde_json::from_value::<CallGrant>(value).unwrap(), playbook);
}

#[test]
fn results_from_a_protocol_1_3_daemon_decode_with_no_tool_fields() {
    let reply = json!({"provider": "ollama", "model": "llama3.2", "text": "hi"});
    assert!(!serde_json::from_value::<CompleteResult>(reply).unwrap().no_tools);
    let model = json!({"id": "llama3.2", "provider": "ollama"});
    assert!(!serde_json::from_value::<ModelInfo>(model).unwrap().no_tools);
    let step = json!({"name": "Draft", "kind": "model", "requested_model": null,
        "status": "done", "provider": null, "model": null, "output": "", "error": null,
        "started_at": null, "finished_at": null});
    assert_eq!(
        serde_json::from_value::<RunStepInfo>(step).unwrap().calls,
        Vec::<ToolCallInfo>::new()
    );
}

/// A step from a daemon before 2.12 has no box, and a step with none leaves it off the wire.
#[test]
fn run_step_info_workflow_box_is_optional_and_left_off_the_wire_when_absent() {
    let step = json!({"name": "Draft", "kind": "model", "requested_model": null,
        "status": "done", "provider": null, "model": null, "output": "", "error": null,
        "started_at": null, "finished_at": null});
    let decoded = serde_json::from_value::<RunStepInfo>(step).unwrap();
    assert_eq!(decoded.workflow_box, None);
    assert!(serde_json::to_value(&decoded).unwrap().get("workflow_box").is_none());
    let boxed = RunStepInfo { workflow_box: Some(3), ..decoded };
    assert_eq!(serde_json::to_value(boxed).unwrap()["workflow_box"], json!(3));
}

#[test]
fn complete_params_playbook_is_optional_and_left_off_the_wire_when_absent() {
    let params: CompleteParams =
        decode(super::SESSION_COMPLETE, json!({"messages": [{"role": "user", "content": "hi"}]}))
            .unwrap();
    assert_eq!(params.playbook, None);
    assert!(serde_json::to_value(&params).unwrap().get("playbook").is_none());
}

#[test]
fn complete_params_conversation_is_optional_and_left_off_the_wire_when_absent() {
    let message = json!([{"role": "user", "content": "hi"}]);
    let absent: CompleteParams =
        decode(super::SESSION_COMPLETE, json!({"messages": message})).unwrap();
    assert_eq!(absent.conversation, None);
    assert!(serde_json::to_value(&absent).unwrap().get("conversation").is_none());
    let given: CompleteParams =
        decode(super::SESSION_COMPLETE, json!({"messages": message, "conversation": "k-1"}))
            .unwrap();
    assert_eq!(given.conversation.as_deref(), Some("k-1"));
}

/// The daemon refuses a chat with no workspace, so the wire carries the field as given and
/// leaves the check to it.
#[test]
fn complete_params_workspace_decodes_and_is_left_off_the_wire_when_absent() {
    let message = json!([{"role": "user", "content": "hi"}]);
    let absent: CompleteParams =
        decode(super::SESSION_COMPLETE, json!({"messages": message})).unwrap();
    assert_eq!(absent.workspace, None);
    assert!(serde_json::to_value(&absent).unwrap().get("workspace").is_none());
    let given: CompleteParams =
        decode(super::SESSION_COMPLETE, json!({"messages": message, "workspace": 3})).unwrap();
    assert_eq!(given.workspace, Some(3));
}

#[test]
fn echo_is_optional_and_left_off_the_wire_when_absent() {
    let params: CompleteParams =
        decode(super::SESSION_COMPLETE, json!({"messages": [{"role": "user", "content": "hi"}]}))
            .unwrap();
    assert_eq!(params.messages[0].echo, None);
    assert!(serde_json::to_value(&params).unwrap()["messages"][0].get("echo").is_none());
    let reply = json!({"provider": "deepseek", "model": "deepseek-chat", "text": "hi"});
    let result: CompleteResult = serde_json::from_value(reply).unwrap();
    assert_eq!(result.echo, None);
    assert!(serde_json::to_value(&result).unwrap().get("echo").is_none());
}

#[test]
fn echo_goes_back_on_the_answers_message_unchanged() {
    let reply = json!({"provider": "deepseek", "model": "m", "text": "hi", "echo": "{\"a\":1}"});
    let result: CompleteResult = serde_json::from_value(reply).unwrap();
    let message = ChatMessage { role: Role::Assistant, content: result.text, echo: result.echo };
    let sent = serde_json::to_value(&message).unwrap();
    assert_eq!(sent, json!({"role": "assistant", "content": "hi", "echo": "{\"a\":1}"}));
}

#[test]
fn playbook_spec_tools_preauthorized_and_model_are_optional_on_the_wire() {
    let spec: PlaybookSpec =
        decode(super::PLAYBOOK_SAVE, json!({"name": "Writer", "instructions": "Write."})).unwrap();
    assert!(spec.tools.is_empty() && spec.preauthorized.is_empty());
    assert_eq!((spec.model, spec.description.as_str()), (None, ""));
}

/// A client from before categories sends none, and the playbook is saved uncategorized.
#[test]
fn playbook_spec_category_is_optional_on_the_wire_and_empty_when_left_out() {
    let spec: PlaybookSpec =
        decode(super::PLAYBOOK_SAVE, json!({"name": "Writer", "instructions": "Write."})).unwrap();
    assert_eq!(spec.category, "");
}

#[test]
fn playbook_info_carries_the_category_at_the_top_level() {
    let wire = json!({"name": "Recon", "category": "Defense", "instructions": "Map it."});
    let playbook: PlaybookSpec = decode(super::PLAYBOOK_SAVE, wire).unwrap();
    let info = PlaybookInfo {
        playbook,
        updated_at: 10,
        carpathian_level: None,
        workspace: None,
        copied_from: None,
        behind: false,
    };
    let value = serde_json::to_value(&info).unwrap();
    assert_eq!(value["category"], json!("Defense"));
    assert_eq!(serde_json::from_value::<PlaybookInfo>(value).unwrap(), info);
}

#[test]
fn playbook_info_carpathian_level_is_optional_and_left_off_the_wire_when_absent() {
    let wire = json!({"name": "Notes", "instructions": "Write.", "updated_at": 10});
    let info: PlaybookInfo = serde_json::from_value(wire.clone()).unwrap();
    assert_eq!(info.carpathian_level, None);
    assert_eq!(serde_json::to_value(&info).unwrap()["carpathian_level"], serde_json::Value::Null);
    let delivered = PlaybookInfo { carpathian_level: Some("red-team".into()), ..info };
    let value = serde_json::to_value(&delivered).unwrap();
    assert_eq!(value["carpathian_level"], json!("red-team"));
    assert_eq!(serde_json::from_value::<PlaybookInfo>(value).unwrap(), delivered);
}

#[test]
fn save_playbook_params_carry_replaces_beside_the_playbook_fields() {
    let playbook: PlaybookSpec =
        decode(super::PLAYBOOK_SAVE, json!({"name": "Editor", "instructions": "Edit."})).unwrap();
    let params = SavePlaybookParams { playbook, replaces: Some("Writer".into()), workspace: None };
    let value = serde_json::to_value(&params).unwrap();
    assert_eq!(
        (value["name"].clone(), value["replaces"].clone()),
        (json!("Editor"), json!("Writer"))
    );
    assert_eq!(serde_json::from_value::<SavePlaybookParams>(value).unwrap(), params);
}

#[test]
fn playbook_info_carries_the_playbook_fields_at_the_top_level() {
    let playbook: PlaybookSpec =
        decode(super::PLAYBOOK_SAVE, json!({"name": "Writer", "instructions": "Write."})).unwrap();
    let info = PlaybookInfo {
        playbook,
        updated_at: 10,
        carpathian_level: None,
        workspace: None,
        copied_from: None,
        behind: false,
    };
    let value = serde_json::to_value(&info).unwrap();
    assert_eq!((value["name"].clone(), value["updated_at"].clone()), (json!("Writer"), json!(10)));
    assert_eq!(serde_json::from_value::<PlaybookInfo>(value).unwrap(), info);
}

#[test]
fn catalog_lists_the_playbook_errors_each_method_can_return() {
    let errors = |name: &str| CATALOG.iter().find(|spec| spec.name == name).unwrap().errors;
    let (exists, in_use) = (crate::ErrorCode::PLAYBOOK_EXISTS, crate::ErrorCode::PLAYBOOK_IN_USE);
    let (missing, needs) =
        (crate::ErrorCode::PLAYBOOK_NOT_FOUND, crate::ErrorCode::PLAYBOOK_NEEDS_TOOLS);
    assert!(errors(super::PLAYBOOK_SAVE).contains(&exists));
    assert!(errors(super::PLAYBOOK_SAVE).contains(&crate::ErrorCode::TOOL_NOT_FOUND));
    assert!(errors(super::PLAYBOOK_REMOVE).contains(&missing));
    assert!(errors(super::PLAYBOOK_REMOVE).contains(&in_use));
    assert!(errors(super::SESSION_COMPLETE).contains(&missing));
    assert!(errors(super::SESSION_COMPLETE).contains(&needs));
}

#[test]
fn run_status_only_running_is_not_resting() {
    for status in
        [RunStatus::Waiting, RunStatus::Succeeded, RunStatus::Failed, RunStatus::Cancelled]
    {
        assert!(status.is_resting(), "{status:?}");
    }
    assert!(!RunStatus::Running.is_resting());
}

#[test]
fn catalog_integration_requests_that_wait_on_a_server_can_be_cancelled() {
    let errors = |name: &str| CATALOG.iter().find(|spec| spec.name == name).unwrap().errors;
    for name in [super::INTEGRATION_ADD, super::INTEGRATION_REFRESH] {
        assert!(errors(name).contains(&crate::ErrorCode::CANCELLED), "{name}");
        assert!(errors(name).contains(&crate::ErrorCode::INTEGRATION_FAILED), "{name}");
        assert!(errors(name).contains(&crate::ErrorCode::TOOL_NAME_CONFLICT), "{name}");
    }
    assert!(errors(super::INTEGRATION_ADD).contains(&crate::ErrorCode::INTEGRATION_EXISTS));
    for name in [super::INTEGRATION_REFRESH, super::INTEGRATION_REMOVE] {
        assert!(errors(name).contains(&crate::ErrorCode::INTEGRATION_NOT_FOUND), "{name}");
    }
    let progress = CATALOG.iter().find(|spec| spec.name == super::INTEGRATION_PROGRESS).unwrap();
    assert_eq!(progress.direction, Direction::ToClient);
}

#[test]
fn server_spec_is_tagged_by_kind_and_its_args_env_and_key_are_optional() {
    let stdio = json!({"name": "files", "server": {"kind": "stdio", "command": "/bin/files"}});
    let params: super::AddIntegrationParams = decode(super::INTEGRATION_ADD, stdio).unwrap();
    let super::ServerSpec::Stdio { command, args, env } = params.server else {
        panic!("decoded as the wrong kind");
    };
    assert_eq!((command.as_str(), args.len(), env.len()), ("/bin/files", 0, 0));
    let http = json!({"name": "docs", "server": {"kind": "http", "url": "https://mcp.test"}});
    let params: super::AddIntegrationParams = decode(super::INTEGRATION_ADD, http).unwrap();
    let super::ServerSpec::Http { url, key } = params.server else {
        panic!("decoded as the wrong kind");
    };
    assert_eq!((url.as_str(), key), ("https://mcp.test", None));
}

#[test]
fn add_integration_params_debug_never_shows_the_url_key_args_or_env_values() {
    let env = [("TOKEN".to_owned(), "env-secret-value".to_owned())].into_iter().collect();
    let args = vec!["--password=arg-secret-value".to_owned()];
    let stdio = super::ServerSpec::Stdio { command: "/bin/files".into(), args, env };
    let url = "https://mcp.test/u/url-secret-value".to_owned();
    let http = super::ServerSpec::Http { url, key: Some("key-secret-value".into()) };
    for server in [stdio, http] {
        let shown = format!("{:?}", super::AddIntegrationParams { name: "x".into(), server });
        assert!(!shown.contains("secret-value") && shown.contains("<redacted>"), "{shown}");
    }
}

#[test]
fn variable_field_points_at_the_variable_with_its_tilde_escaped_before_its_slash() {
    assert_eq!(super::variable_field("TOKEN"), "/server/env/TOKEN");
    assert_eq!(super::variable_field("a/b~1"), "/server/env/a~1b~01");
}

#[test]
fn is_variable_takes_ascii_letters_digits_and_underscores_not_starting_with_a_digit() {
    for name in ["TOKEN", "files_token", "_X", "A1", "_"] {
        assert!(super::is_variable(name), "{name:?}");
    }
}

/// Each one either can't be set on some platform, such as `A=B` or a NUL, or means another
/// variable on some platform, such as a non-ASCII letter Windows folds by its own rules.
#[test]
fn is_variable_refuses_a_name_some_platform_cant_read_as_written() {
    for name in ["", "1A", "FILES-TOKEN", "A=B", "A\0B", "A B", "a/b", "ÄB", "TOKEN\n"] {
        assert!(!super::is_variable(name), "{name:?}");
    }
}

#[test]
fn variable_names_repeated_exactly_tells_names_that_differ_in_case_apart() {
    let exact = super::VariableNames::Exact;
    assert_eq!(exact.repeated(["token", "TOKEN", "Token"]), None);
    assert_eq!(exact.repeated(["TOKEN", "MODE", "TOKEN"]), Some("TOKEN"));
}

#[test]
fn variable_names_repeated_ignoring_case_finds_the_later_name_as_it_was_given() {
    let ignoring = super::VariableNames::IgnoringCase;
    assert_eq!(ignoring.repeated(["token", "MODE", "Token"]), Some("Token"));
    assert_eq!(ignoring.repeated(["TOKEN", "MODE"]), None);
}

/// macOS and Linux tell `token` from `TOKEN`, and Windows doesn't.
#[test]
fn variable_names_of_this_platform_ignore_case_on_windows_alone() {
    let ignoring = super::VariableNames::OF_THIS_PLATFORM == super::VariableNames::IgnoringCase;
    assert_eq!(ignoring, cfg!(windows));
}

#[test]
fn given_twice_names_the_name_and_says_to_keep_one() {
    assert_eq!(super::given_twice("TOKEN"), "TOKEN is given more than once. Keep one.");
}

#[test]
fn not_a_variable_names_the_name_and_the_rule() {
    let why = super::not_a_variable("FILES-TOKEN");
    assert_eq!(
        why,
        "\"FILES-TOKEN\" can't name an environment variable. Use letters, digits and \
         underscores, starting with a letter or an underscore."
    );
}

#[test]
fn tool_info_integration_is_optional_and_left_off_the_wire_for_a_built_in_tool() {
    let tool = json!({"name": "time.now", "description": "Now.", "grade": "G0", "floor": "G0",
        "input_schema": {"type": "object"}});
    let info: super::ToolInfo = serde_json::from_value(tool.clone()).unwrap();
    assert_eq!(info.integration, None);
    assert_eq!(serde_json::to_value(&info).unwrap(), tool);
}

/// A tool off Auto reads as it did before Auto, so an older client sees no change.
#[test]
fn tool_info_auto_is_optional_and_left_off_the_wire_when_false() {
    let tool = json!({"name": "web.fetch", "description": "Fetches.", "grade": "G2",
        "floor": "G2", "input_schema": {"type": "object"}});
    let info: super::ToolInfo = serde_json::from_value(tool.clone()).unwrap();
    assert!(!info.auto);
    assert_eq!(serde_json::to_value(&info).unwrap(), tool);
    let auto = super::ToolInfo { auto: true, ..info };
    assert_eq!(serde_json::to_value(auto).unwrap()["auto"], json!(true));
}

#[test]
fn call_grant_auto_names_only_its_kind() {
    let value = serde_json::to_value(CallGrant::Auto).unwrap();
    assert_eq!(value, json!({"kind": "auto"}));
    assert_eq!(serde_json::from_value::<CallGrant>(value).unwrap(), CallGrant::Auto);
}

#[test]
fn auto_tool_params_name_the_tool_and_whether_it_runs_on_auto() {
    let wire = json!({"tool": "web.fetch", "auto": true});
    let params: super::AutoToolParams = decode(super::TOOL_AUTO, wire.clone()).unwrap();
    assert_eq!((params.tool.as_str(), params.auto), ("web.fetch", true));
    assert_eq!(serde_json::to_value(&params).unwrap(), wire);
}

#[test]
fn catalog_tool_auto_can_refuse_its_params_and_an_unknown_tool() {
    let auto = CATALOG.iter().find(|spec| spec.name == super::TOOL_AUTO).unwrap();
    assert_eq!((auto.params, auto.result), ("AutoToolParams", "ToolInfo"));
    assert!(auto.errors.contains(&crate::ErrorCode::INVALID_PARAMS));
    assert!(auto.errors.contains(&crate::ErrorCode::TOOL_NOT_FOUND));
}

#[test]
fn is_person_client_takes_the_app_and_the_cli_at_any_version() {
    for client in ["synevyr-app/0.1.0", "synevyr-cli/2.0.0", "synevyr-app", "synevyr-cli/"] {
        assert!(super::is_person_client(client), "{client}");
    }
}

#[test]
fn is_person_client_refuses_every_other_name() {
    for client in [
        "synevyr-testkit/0",
        "synevyr-app-helper/1",
        "SYNEVYR-APP/1",
        "x/synevyr-app",
        "synevyr-cli.1",
        "",
    ] {
        assert!(!super::is_person_client(client), "{client}");
    }
}

#[test]
fn integration_info_writes_its_kind_and_progress_its_stage_in_lowercase() {
    let info = super::IntegrationInfo {
        name: "files".into(),
        kind: super::IntegrationKind::Stdio,
        display: "files-server".into(),
        tools: Vec::new(),
        last_error: None,
    };
    let value = serde_json::to_value(&info).unwrap();
    assert_eq!(value["kind"], json!("stdio"));
    assert_eq!(serde_json::from_value::<super::IntegrationInfo>(value).unwrap(), info);
    let stage = serde_json::to_value(super::IntegrationStage::Listing).unwrap();
    assert_eq!(stage, json!("listing"));
}
