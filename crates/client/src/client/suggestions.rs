//! Playbook suggestions: a model reviews a playbook and suggests changes, which wait for a
//! person to keep or discard.

use serde_json::Value;
use synevyr_protocol::methods::{
    self, ListSuggestionsParams, PlaybookInfo, SuggestParams, SuggestionInfo, SuggestionParams,
    SuggestionsResult,
};

use super::{Client, NoNotes};
use crate::ClientError;

impl Client {
    /// Asks a model to review a playbook, with a finished run that used it when `params.run`
    /// names one, and returns the suggestion it recorded. When `cancel` resolves first, the
    /// daemon is told to stop asking.
    ///
    /// # Errors
    ///
    /// Fails with `PLAYBOOK_NOT_FOUND`, `RUN_NOT_FOUND`, `INVALID_PARAMS` at `/run` for a run
    /// that hasn't finished or didn't use the playbook, the model call's errors, `CANCELLED`,
    /// or `PROVIDER_FAILED` when the reply isn't a suggestion the playbook can take.
    pub async fn suggest(
        &mut self,
        params: &SuggestParams,
        cancel: impl Future<Output = ()>,
    ) -> Result<SuggestionInfo, ClientError> {
        self.stream::<_, NoNotes, _>(methods::PLAYBOOK_SUGGEST, params, drop, cancel).await
    }

    /// The suggestions waiting for a person, newest first, for one playbook or every one.
    ///
    /// # Errors
    ///
    /// Fails with `PLAYBOOK_NOT_FOUND` when the playbook named isn't saved.
    pub async fn suggestions(
        &mut self,
        playbook: Option<&str>,
    ) -> Result<SuggestionsResult, ClientError> {
        let params = ListSuggestionsParams { playbook: playbook.map(str::to_owned) };
        self.call(methods::SUGGESTION_LIST, &params).await
    }

    /// Applies suggestion `id` to its playbook and returns the playbook as saved.
    ///
    /// # Errors
    ///
    /// Fails with `SUGGESTION_NOT_FOUND`, `SUGGESTION_STALE` when the playbook changed since
    /// the suggestion was made, or `SKILL_NOT_FOUND` when a skill it includes was deleted.
    pub async fn keep_suggestion(&mut self, id: u64) -> Result<PlaybookInfo, ClientError> {
        self.call(methods::SUGGESTION_KEEP, &SuggestionParams { id }).await
    }

    /// Discards suggestion `id`.
    ///
    /// # Errors
    ///
    /// Fails with `SUGGESTION_NOT_FOUND` when no suggestion has that id.
    pub async fn discard_suggestion(&mut self, id: u64) -> Result<(), ClientError> {
        let params = SuggestionParams { id };
        self.call::<_, Value>(methods::SUGGESTION_DISCARD, &params).await.map(drop)
    }
}
