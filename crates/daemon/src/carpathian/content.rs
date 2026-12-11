//! `GET {issuer}/synevyr/v1/content`: the playbooks and skills on the levels the person holds.

use reqwest::StatusCode;
use reqwest::header::IF_NONE_MATCH;
use serde::Deserialize;

use super::{Carpathian, CarpathianError, REQUEST_LIMIT, json_of};
use crate::secrets::Secret;

/// What Carpathian sends for the levels the person holds, and the revision naming all of it.
#[derive(Debug, Clone, Deserialize)]
pub struct Content {
    /// Changes whenever anything sent changes.
    pub revision: String,
    /// The playbooks, each naming the level it was sent for.
    #[serde(default)]
    pub playbooks: Vec<SentPlaybook>,
    /// The skills, each naming the level it was sent for.
    #[serde(default)]
    pub skills: Vec<SentSkill>,
}

/// A playbook as Carpathian sends it. It never pre-authorizes a tool and never names a model,
/// so the person's own grades and default model apply.
#[derive(Debug, Clone, Deserialize)]
pub struct SentPlaybook {
    /// The level it was sent for.
    pub level: String,
    /// Its name.
    pub name: String,
    /// One line on what it's for.
    #[serde(default)]
    pub description: String,
    /// The category it's filed under.
    #[serde(default)]
    pub category: String,
    /// What the model does in this role.
    pub instructions: String,
    /// The skills it includes, by name.
    #[serde(default)]
    pub skills: Vec<String>,
    /// The tools it offers, by name.
    #[serde(default)]
    pub tools: Vec<String>,
    /// Its Plays, in the order they run. None when Carpathian leaves the field out.
    #[serde(default)]
    pub plays: Vec<SentPlay>,
}

/// A Play as Carpathian sends it. Its kind stays text until the daemon checks it, so a kind
/// Synevyr doesn't know leaves out its playbook alone rather than the whole download.
#[derive(Debug, Clone, Deserialize)]
pub struct SentPlay {
    /// Its name, unique within the playbook.
    pub name: String,
    /// What it does: `model` or `approval`.
    pub kind: String,
    /// What the model works toward, for a model Play. Empty for an approval.
    #[serde(default)]
    pub instructions: String,
    /// Whether every run goes through it without stopping. Off when Carpathian leaves the
    /// field out.
    #[serde(default)]
    pub automatic: bool,
}

/// A skill as Carpathian sends it.
#[derive(Debug, Clone, Deserialize)]
pub struct SentSkill {
    /// The level it was sent for.
    pub level: String,
    /// Its name.
    pub name: String,
    /// One line on what it's for.
    #[serde(default)]
    pub description: String,
    /// The category it's filed under.
    #[serde(default)]
    pub category: String,
    /// What a model does when it uses the skill.
    pub instructions: String,
}

impl Carpathian {
    /// The content for the levels the person holds, or `None` when `revision` still names it.
    ///
    /// # Errors
    ///
    /// Fails as [`Self::entitlements`] does.
    pub async fn content(
        &self,
        access: &Secret,
        revision: Option<&str>,
    ) -> Result<Option<Content>, CarpathianError> {
        let mut request = self.http.get(self.issuer.api("content"));
        request = request.bearer_auth(access.expose()).timeout(REQUEST_LIMIT);
        if let Some(revision) = revision {
            request = request.header(IF_NONE_MATCH, format!("\"{revision}\""));
        }
        let response = request.send().await.map_err(CarpathianError::from_http)?;
        if response.status() == StatusCode::NOT_MODIFIED {
            return Ok(None);
        }
        json_of(response).await.map(Some)
    }
}
