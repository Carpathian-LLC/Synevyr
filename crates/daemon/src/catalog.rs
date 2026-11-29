//! The AI platforms Synevyr knows how to reach. Adding a platform that speaks one of the
//! supported wire formats is one row here.

#[cfg(test)]
mod tests;

use synevyr_protocol::methods::{CatalogEntry, Wire};

/// One platform.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Preset {
    /// What `provider.add` takes.
    pub id: &'static str,
    /// The platform's name as people write it.
    pub label: &'static str,
    /// The format its API speaks.
    pub wire: Wire,
    /// Where it's reached; empty when every account has its own address.
    pub base_url: &'static str,
    /// Whether it refuses requests without a key.
    pub needs_key: bool,
    /// Whether it runs on this machine.
    pub local: bool,
}

const fn hosted(id: &'static str, label: &'static str, wire: Wire, url: &'static str) -> Preset {
    Preset { id, label, wire, base_url: url, needs_key: true, local: false }
}

const fn local(id: &'static str, label: &'static str, url: &'static str) -> Preset {
    Preset { id, label, wire: Wire::OpenAi, base_url: url, needs_key: false, local: true }
}

/// Every platform, hosted first, then local runtimes, then the catch-all.
pub const PRESETS: &[Preset] = &[
    hosted("openai", "OpenAI", Wire::OpenAi, "https://api.openai.com/v1"),
    hosted("anthropic", "Anthropic", Wire::Anthropic, "https://api.anthropic.com"),
    hosted("gemini", "Google Gemini", Wire::Gemini, "https://generativelanguage.googleapis.com"),
    hosted("azure-openai", "Azure OpenAI", Wire::AzureOpenAi, ""),
    hosted("mistral", "Mistral", Wire::OpenAi, "https://api.mistral.ai/v1"),
    hosted("groq", "Groq", Wire::OpenAi, "https://api.groq.com/openai/v1"),
    hosted("deepseek", "DeepSeek", Wire::OpenAi, "https://api.deepseek.com/v1"),
    hosted("xai", "xAI", Wire::OpenAi, "https://api.x.ai/v1"),
    hosted("openrouter", "OpenRouter", Wire::OpenAi, "https://openrouter.ai/api/v1"),
    hosted("together", "Together AI", Wire::OpenAi, "https://api.together.xyz/v1"),
    hosted("fireworks", "Fireworks AI", Wire::OpenAi, "https://api.fireworks.ai/inference/v1"),
    hosted("cohere", "Cohere", Wire::OpenAi, "https://api.cohere.ai/compatibility/v1"),
    hosted("carpathian", "Carpathian AI", Wire::OpenAi, "https://api.carpathian.ai/ai/v1"),
    local("ollama", "Ollama", "http://127.0.0.1:11434/v1"),
    local("lm-studio", "LM Studio", "http://127.0.0.1:1234/v1"),
    local("llama-cpp", "llama.cpp server", "http://127.0.0.1:8080/v1"),
    local("vllm", "vLLM", "http://127.0.0.1:8000/v1"),
    Preset {
        id: "openai-compatible",
        label: "Any OpenAI-compatible server",
        wire: Wire::OpenAi,
        base_url: "",
        needs_key: false,
        local: false,
    },
];

/// The preset with `id`.
#[must_use]
pub fn find(id: &str) -> Option<&'static Preset> {
    PRESETS.iter().find(|preset| preset.id == id)
}

/// Every preset as the protocol carries it.
#[must_use]
pub fn entries() -> Vec<CatalogEntry> {
    PRESETS
        .iter()
        .map(|p| CatalogEntry {
            id: p.id.to_owned(),
            label: p.label.to_owned(),
            wire: p.wire,
            base_url: p.base_url.to_owned(),
            needs_key: p.needs_key,
            local: p.local,
        })
        .collect()
}
