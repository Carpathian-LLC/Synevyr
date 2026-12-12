//! `playbook.suggest`, `suggestion.list`, `suggestion.keep` and `suggestion.discard`: a model
//! reviews a playbook, and a finished run that used it when a person picks one, and suggests
//! changes to its description, instructions or skills. Each suggestion waits for a person.
//! Nothing here changes a playbook's tools, pre-authorizations, grades or model, and only
//! `suggestion.keep`, which a person sends, changes a playbook at all.

mod review;

use serde_json::Value;
use synevyr_protocol::methods::{
    self, ListSuggestionsParams, PlaybookInfo, RunInfo, SuggestParams, SuggestionInfo,
    SuggestionParams, SuggestionsResult,
};
use synevyr_protocol::{ErrorCode, RpcError};
use tokio_util::sync::CancellationToken;

use crate::context::{Call, Shared, result};
use crate::model_log::Caller;
use crate::state::{Keep, SuggestionDraft, editable_text};
use crate::tool_loop::ask_plain;
use review::{Reviewed, review_request, suggestion};

/// Asks a model to review the playbook, with the run when one is named, and records what it
/// suggests for a person to keep or discard.
///
/// # Errors
///
/// Fails with `PLAYBOOK_NOT_FOUND`, or `RUN_NOT_FOUND`, or `INVALID_PARAMS` at `/run` when the
/// run hasn't finished or no step of it used the playbook. Fails with the routing and provider
/// errors of any model call, with `PROVIDER_FAILED` when the reply isn't a suggestion the
/// playbook can take, and with `CANCELLED`.
pub async fn suggest(call: &Call, params: SuggestParams) -> Result<Value, RpcError> {
    let missing = || crate::playbooks::not_found("/playbook", &params.playbook);
    let playbook = call.shared.store.playbook(&params.playbook).await?.ok_or_else(missing)?;
    let run = match params.run {
        Some(id) => Some(reviewable_run(call, id, &params.playbook).await?),
        None => None,
    };
    let ask = ReviewAsk {
        run: run.as_ref(),
        model: params.model.as_deref(),
        focus: "",
        caller: Caller { client: call.client.clone(), step: None },
        cancel: &call.cancel,
    };
    let recorded = review_and_record(&call.shared, &playbook, ask).await?;
    result(methods::PLAYBOOK_SUGGEST, &recorded)
}

/// What a review of a playbook reads besides the playbook, and who asks for it.
pub struct ReviewAsk<'a> {
    /// The run the model reads, finished or still going, when there is one.
    pub run: Option<&'a RunInfo>,
    /// The model to ask, or `None` for the playbook's own model.
    pub model: Option<&'a str>,
    /// What the person asked the review to look at. Empty when they didn't say.
    pub focus: &'a str,
    /// Who the model log names for the call.
    pub caller: Caller,
    /// Stops the model call.
    pub cancel: &'a CancellationToken,
}

/// Asks a model to review `playbook`, as `ask` says, and records what it suggests for a person
/// to keep or discard. Both `playbook.suggest` and a run's review step come here.
///
/// # Errors
///
/// Fails with the routing and provider errors of the model call, with `PROVIDER_FAILED` when
/// the reply isn't a suggestion the playbook can take, with `CANCELLED`, and with
/// `PLAYBOOK_NOT_FOUND` when the playbook is deleted meanwhile.
pub async fn review_and_record(
    shared: &Shared,
    playbook: &PlaybookInfo,
    ask: ReviewAsk<'_>,
) -> Result<SuggestionInfo, RpcError> {
    let name = &playbook.playbook.name;
    let saved_skills: Vec<String> =
        shared.store.skills().await?.into_iter().map(|skill| skill.skill.name).collect();
    let was = editable_text(playbook);
    let reviewed =
        Reviewed { name, text: &was, saved_skills: &saved_skills, run: ask.run, focus: ask.focus };
    let model = ask.model.or(playbook.playbook.model.as_deref());
    let request = review_request(&reviewed);
    let reply = ask_plain(shared, model, ask.caller, &request, ask.cancel).await?;
    let (change, reason) = suggestion(&reply, &was).map_err(|why| unreadable(&why))?;
    let unsaved = change.skills.iter().flatten().find(|skill| !saved_skills.contains(skill));
    if let Some(skill) = unsaved {
        return Err(unreadable(&format!("it named {skill}, which isn't a saved skill")));
    }
    let draft = SuggestionDraft {
        playbook: name.clone(),
        run: ask.run.map(|run| run.summary.id),
        reason,
        was,
        saved_at: playbook.updated_at,
        change,
    };
    let recorded = shared.store.record_suggestion(draft).await?;
    recorded.ok_or_else(|| crate::playbooks::not_found("/playbook", name))
}

/// The suggestions waiting for a person, newest first.
///
/// # Errors
///
/// Fails with `PLAYBOOK_NOT_FOUND` at `/playbook` when the playbook named isn't saved.
pub async fn list(call: &Call, params: ListSuggestionsParams) -> Result<Value, RpcError> {
    let named = params.playbook.clone();
    let suggestions = call.shared.store.suggestions(params.playbook).await?;
    let suggestions = suggestions.ok_or_else(|| {
        crate::playbooks::not_found("/playbook", named.as_deref().unwrap_or_default())
    })?;
    result(methods::SUGGESTION_LIST, &SuggestionsResult { suggestions })
}

/// Applies the suggestion to its playbook, and answers with the playbook as saved.
///
/// # Errors
///
/// Fails with `SUGGESTION_NOT_FOUND`, with `SUGGESTION_STALE` when the playbook was saved
/// since the model reviewed it, or with `SKILL_NOT_FOUND` when a skill the suggestion includes
/// was deleted since.
pub async fn keep(call: &Call, params: SuggestionParams) -> Result<Value, RpcError> {
    let kept: PlaybookInfo = match call.shared.store.keep_suggestion(params.id).await? {
        Keep::Kept(kept) => *kept,
        Keep::NotFound => return Err(not_found(params.id)),
        Keep::Stale => {
            let why = "The playbook changed since this suggestion was made, so keeping it could \
                       undo that change. Discard it and ask for a new suggestion.";
            return Err(RpcError::with_field(ErrorCode::SUGGESTION_STALE, "/id", why));
        }
        Keep::NoSkill(skill) => {
            let why = format!(
                "The suggestion includes the skill {skill}, which isn't saved any more. Discard \
                 it, or save the skill again and keep it."
            );
            return Err(RpcError::new(ErrorCode::SKILL_NOT_FOUND, why));
        }
    };
    result(methods::SUGGESTION_KEEP, &kept)
}

/// Discards the suggestion, leaving its playbook as it is.
///
/// # Errors
///
/// Fails with `SUGGESTION_NOT_FOUND` at `/id` when no suggestion has that id.
pub async fn discard(call: &Call, params: SuggestionParams) -> Result<Value, RpcError> {
    if !call.shared.store.discard_suggestion(params.id).await? {
        return Err(not_found(params.id));
    }
    result(methods::SUGGESTION_DISCARD, &Value::Null)
}

/// Run `id`, once it has finished, when a step of it used `playbook`.
async fn reviewable_run(
    call: &Call,
    id: u64,
    playbook: &str,
) -> Result<methods::RunInfo, RpcError> {
    let run = crate::runs::load(call, id).await?;
    if run.summary.finished_at.is_none() {
        let why = format!("Run {id} hasn't finished. Pick a finished run, or wait for this one.");
        return Err(RpcError::invalid_field("/run", why));
    }
    if !run.steps.iter().any(|step| step.playbook.as_deref() == Some(playbook)) {
        let why = format!("No step of run {id} used {playbook}. Pick a run that used it.");
        return Err(RpcError::invalid_field("/run", why));
    }
    Ok(run)
}

/// `PROVIDER_FAILED` for a reply that isn't a suggestion, with `why`.
fn unreadable(why: &str) -> RpcError {
    let message = format!("The model's reply wasn't a suggestion the playbook can take: {why}.");
    RpcError::new(ErrorCode::PROVIDER_FAILED, message)
}

/// `SUGGESTION_NOT_FOUND` for suggestion `id`.
fn not_found(id: u64) -> RpcError {
    let why = format!("No suggestion has the id {id}. Pick one from the suggestion list.");
    RpcError::with_field(ErrorCode::SUGGESTION_NOT_FOUND, "/id", why)
}
