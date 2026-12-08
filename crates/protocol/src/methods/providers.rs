//! Connecting AI platforms and listing their models.

use serde::{Deserialize, Serialize};

/// The format a provider's API speaks. Most platforms speak the OpenAI format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Wire {
    /// `POST /chat/completions` with a bearer key: OpenAI and every compatible server.
    #[serde(rename = "openai")]
    OpenAi,
    /// The OpenAI format with Azure's `api-key` header.
    #[serde(rename = "azure-openai")]
    AzureOpenAi,
    /// Anthropic's `POST /v1/messages`.
    #[serde(rename = "anthropic")]
    Anthropic,
    /// Google's Gemini `generateContent`.
    #[serde(rename = "gemini")]
    Gemini,
}

/// One AI platform the daemon knows how to reach.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatalogEntry {
    /// What `provider.add` takes, such as `openai`.
    pub id: String,
    /// The platform's name as people write it.
    pub label: String,
    /// The format its API speaks.
    pub wire: Wire,
    /// Where it's reached, empty when the user must supply it.
    pub base_url: String,
    /// Whether it needs an API key.
    pub needs_key: bool,
    /// Whether it runs on this machine.
    pub local: bool,
}

/// Result of `provider.catalog`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatalogResult {
    /// Every platform, in the order a person would look for them.
    pub entries: Vec<CatalogEntry>,
}

/// Parameters of `provider.add`.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AddProviderParams {
    /// The catalog entry to connect.
    pub catalog: String,
    /// The name to know it by. Defaults to the catalog id.
    #[serde(default)]
    pub name: Option<String>,
    /// Overrides the catalog's address; required when the catalog has none.
    #[serde(default)]
    pub base_url: Option<String>,
    /// The API key. Stored only in the OS keychain.
    #[serde(default)]
    pub api_key: Option<String>,
}

impl std::fmt::Debug for AddProviderParams {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AddProviderParams")
            .field("catalog", &self.catalog)
            .field("name", &self.name)
            .field("base_url", &self.base_url)
            .field("api_key", &self.api_key.as_ref().map(|_| "<redacted>"))
            .finish()
    }
}

/// A configured provider.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderInfo {
    /// Its name.
    pub name: String,
    /// The catalog entry it was added from.
    pub catalog: String,
    /// The format its API speaks.
    pub wire: Wire,
    /// Where it's reached.
    pub base_url: String,
    /// The models it offered when last asked.
    pub models: Vec<String>,
}

/// Result of `provider.list`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProvidersResult {
    /// Every configured provider, by name.
    pub providers: Vec<ProviderInfo>,
}

/// Parameters of `provider.remove`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoveProviderParams {
    /// The provider to disconnect.
    pub name: String,
}

/// A model and the provider that serves it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelInfo {
    /// The model's id at its provider.
    pub id: String,
    /// The provider's name.
    pub provider: String,
    /// The model refused the tools it was offered, so it answers without them (protocol 1.4).
    #[serde(default)]
    pub no_tools: bool,
}

/// A provider that couldn't be asked for its models.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderFailure {
    /// The provider's name.
    pub provider: String,
    /// What went wrong.
    pub reason: String,
}

/// Result of `model.list`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelsResult {
    /// Every model, by provider then id.
    pub models: Vec<ModelInfo>,
    /// Providers that didn't answer. Their last known models are still listed.
    pub unreachable: Vec<ProviderFailure>,
}
