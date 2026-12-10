//! Playbook suggestions: asking a model for one, and keeping or discarding what it suggests.

use synevyr_protocol::methods::{PlaybookInfo, SuggestParams, SuggestionInfo};

use super::Backend;
use crate::error::CommandError;

impl Backend {
    /// Asks a model to review the playbook, with the run `params` names, and returns the
    /// suggestion it recorded, or stops asking when [`Self::cancel`] gets the same `request`.
    pub async fn suggest(
        &self,
        request: String,
        params: &SuggestParams,
    ) -> Result<SuggestionInfo, CommandError> {
        let (mut client, stopped) = self.connect_stoppable(&request).await?;
        let suggested = client.suggest(params, stopped).await;
        self.forget_stream(&request);
        Ok(suggested?)
    }

    /// The suggestions waiting for a person, newest first, for `playbook` or every one.
    pub async fn suggestions(
        &self,
        playbook: Option<&str>,
    ) -> Result<Vec<SuggestionInfo>, CommandError> {
        Ok(self.client().await?.suggestions(playbook).await?.suggestions)
    }

    /// Applies suggestion `id` and returns its playbook as saved.
    pub async fn keep_suggestion(&self, id: u64) -> Result<PlaybookInfo, CommandError> {
        Ok(self.client().await?.keep_suggestion(id).await?)
    }

    /// Discards suggestion `id`.
    pub async fn discard_suggestion(&self, id: u64) -> Result<(), CommandError> {
        Ok(self.client().await?.discard_suggestion(id).await?)
    }
}
