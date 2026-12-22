//! Vendor-agnostic Custom Provider & Smart Model Registry.
//!
//! Supports arbitrary user-supplied providers, base URLs, wire API formats,
//! optional API key references (for OS keyring / env resolution, never plaintext),
//! and custom model specs with automatic metadata/capability configuration plus
//! full user override (including custom reasoning levels & parameter mappings).

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::{BrainError, is_loopback_url};

/// Wire-protocol API format selector (protocol-agnostic, zero vendor lock-in).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApiFormat {
    /// Anthropic Messages API (`/v1/messages`).
    AnthropicMessages,
    /// OpenAI-compatible Chat Completions (`/chat/completions`).
    ChatCompletions,
    /// OpenAI Responses API (`/responses`).
    Responses,
    /// Google Interactions API (`/interactions`).
    GoogleInteractions,
    /// Google GenerateContent streaming API (`/models/{model}:streamGenerateContent`).
    GoogleGenerateContent,
}

impl ApiFormat {
    /// All supported wire API formats in canonical UI order.
    pub const ALL: [Self; 5] = [
        Self::AnthropicMessages,
        Self::ChatCompletions,
        Self::Responses,
        Self::GoogleInteractions,
        Self::GoogleGenerateContent,
    ];

    /// Human-readable label matching the provider configuration UI.
    pub const fn display_label(self) -> &'static str {
        match self {
            Self::AnthropicMessages => "Anthropic messages (/v1/messages)",
            Self::ChatCompletions => "Chat completions (/chat/completions)",
            Self::Responses => "Responses (/responses)",
            Self::GoogleInteractions => "Google Interactions (/interactions)",
            Self::GoogleGenerateContent => {
                "Google generateContent (/models/{model}:streamGenerateContent)"
            }
        }
    }

    /// Relative endpoint path for a given model ID, avoiding duplicate `/v1` segments.
    pub fn endpoint_path(self, base_url: &str, model_id: &str) -> String {
        let base_has_v1 = base_url.trim_end_matches('/').ends_with("/v1");
        match self {
            Self::AnthropicMessages => {
                if base_has_v1 {
                    "/messages".to_owned()
                } else {
                    "/v1/messages".to_owned()
                }
            }
            Self::ChatCompletions => "/chat/completions".to_owned(),
            Self::Responses => "/responses".to_owned(),
            Self::GoogleInteractions => "/interactions".to_owned(),
            Self::GoogleGenerateContent => {
                let clean_model = model_id.strip_prefix("models/").unwrap_or(model_id);
                format!("/models/{clean_model}:streamGenerateContent")
            }
        }
    }

    /// Builds and validates the full request URL for a model.
    pub fn build_url(self, base_url: &str, model_id: &str) -> Result<String, BrainError> {
        let trimmed = base_url.trim().trim_end_matches('/');
        if trimmed.is_empty() {
            return Err(BrainError::InvalidConfig(
                "provider base_url cannot be empty".to_owned(),
            ));
        }
        if !trimmed.starts_with("https://") && !is_loopback_url(trimmed) {
            return Err(BrainError::InvalidConfig(
                "non-loopback provider base_url must use https://".to_owned(),
            ));
        }
        let path = self.endpoint_path(trimmed, model_id);
        Ok(format!("{trimmed}{path}"))
    }

    /// Returns the provider's model-discovery URL (`/models`).
    pub fn models_list_url(self, base_url: &str) -> Result<String, BrainError> {
        let trimmed = base_url.trim().trim_end_matches('/');
        if trimmed.is_empty() {
            return Err(BrainError::InvalidConfig(
                "provider base_url cannot be empty".to_owned(),
            ));
        }
        if !trimmed.starts_with("https://") && !is_loopback_url(trimmed) {
            return Err(BrainError::InvalidConfig(
                "non-loopback provider base_url must use https://".to_owned(),
            ));
        }
        let suffix = match self {
            Self::AnthropicMessages | Self::ChatCompletions | Self::Responses
                if !trimmed.ends_with("/v1") =>
            {
                "/v1/models"
            }
            _ => "/models",
        };
        Ok(format!("{trimmed}{suffix}"))
    }

    /// Default reasoning parameter JSON mapping for this wire API format.
    pub fn default_reasoning_mapping(self) -> serde_json::Value {
        match self {
            Self::AnthropicMessages => json!({
                "low": { "thinking": { "type": "enabled", "budget_tokens": 2048 } },
                "medium": { "thinking": { "type": "enabled", "budget_tokens": 8192 } },
                "high": { "thinking": { "type": "enabled", "budget_tokens": 24576 } }
            }),
            Self::ChatCompletions => json!({
                "low": { "reasoning_effort": "low" },
                "medium": { "reasoning_effort": "medium" },
                "high": { "reasoning_effort": "high" }
            }),
            Self::Responses => json!({
                "low": { "reasoning": { "effort": "low" } },
                "medium": { "reasoning": { "effort": "medium" } },
                "high": { "reasoning": { "effort": "high" } }
            }),
            Self::GoogleInteractions | Self::GoogleGenerateContent => json!({
                "low": { "generationConfig": { "thinkingConfig": { "thinkingBudget": 2048 } } },
                "medium": { "generationConfig": { "thinkingConfig": { "thinkingBudget": 8192 } } },
                "high": { "generationConfig": { "thinkingConfig": { "thinkingBudget": 24576 } } }
            }),
        }
    }
}

/// Supported input modalities for a custom model (`text` is always enabled).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelInputTypes {
    #[serde(default = "always_true")]
    pub text: bool,
    #[serde(default)]
    pub image: bool,
    #[serde(default)]
    pub video: bool,
    #[serde(default)]
    pub pdf: bool,
}

const fn always_true() -> bool {
    true
}

impl Default for ModelInputTypes {
    fn default() -> Self {
        Self {
            text: true,
            image: false,
            video: false,
            pdf: false,
        }
    }
}

impl ModelInputTypes {
    /// Ensures `text` input stays enabled (matches UI locked checkbox).
    pub fn ensure_invariants(&mut self) {
        self.text = true;
    }
}

/// Optional feature capability flags for a custom model.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelCapabilities {
    #[serde(default)]
    pub structured_output: bool,
    #[serde(default)]
    pub native_web_search: bool,
    #[serde(default)]
    pub mid_conversation_system_messages: bool,
}

/// Complete custom model specification with Smart Configuration support.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CustomModelSpec {
    #[serde(default = "always_true")]
    pub smart_configuration: bool,
    pub model_id: String,
    #[serde(default)]
    pub context_window: Option<u32>,
    #[serde(default)]
    pub max_output_tokens: Option<u32>,
    #[serde(default)]
    pub input_types: ModelInputTypes,
    #[serde(default)]
    pub capabilities: ModelCapabilities,
    #[serde(default)]
    pub reasoning_levels: Vec<String>,
    #[serde(default)]
    pub reasoning_param_mapping: Option<serde_json::Value>,
}

impl CustomModelSpec {
    /// Creates a new model spec with smart configuration enabled and auto-populated.
    pub fn new_smart(model_id: impl Into<String>, api_format: ApiFormat) -> Self {
        let mut spec = Self {
            smart_configuration: true,
            model_id: model_id.into(),
            context_window: None,
            max_output_tokens: None,
            input_types: ModelInputTypes::default(),
            capabilities: ModelCapabilities::default(),
            reasoning_levels: Vec::new(),
            reasoning_param_mapping: None,
        };
        spec.auto_configure(api_format);
        spec
    }

    /// Automatically populates context window, max output tokens, input types,
    /// capabilities, reasoning levels, and reasoning parameter mapping from
    /// the model ID pattern and selected wire `ApiFormat`.
    ///
    /// Existing explicitly provided token limits are preserved unless `None`.
    pub fn auto_configure(&mut self, api_format: ApiFormat) {
        self.input_types.ensure_invariants();
        let id = self.model_id.trim().to_ascii_lowercase();

        let is_vision_family = id.contains("vision")
            || id.contains("-vl")
            || id.contains("gpt-4o")
            || id.contains("gpt-4.1")
            || id.contains("gpt-5")
            || id.contains("o3")
            || id.contains("o4")
            || id.contains("claude-3")
            || id.contains("claude-4")
            || id.contains("sonnet")
            || id.contains("opus")
            || id.contains("haiku")
            || id.contains("gemini")
            || id.contains("pixtral")
            || id.contains("llava")
            || id.contains("qwen2.5-vl")
            || id.contains("qwen3-vl");

        let is_gemini_family = id.contains("gemini");
        let is_claude_family = id.contains("claude")
            || id.contains("sonnet")
            || id.contains("opus")
            || id.contains("haiku");
        let is_reasoning_family = id.contains("thinking")
            || id.contains("reason")
            || id.contains("-r1")
            || id.contains("/r1")
            || id.contains("o1")
            || id.contains("o3")
            || id.contains("o4")
            || id.contains("gpt-5")
            || id.contains("gemini-2.5")
            || id.contains("gemini-3")
            || id.contains("claude-3-7")
            || id.contains("claude-4")
            || id.contains("opus-4")
            || id.contains("sonnet-4");

        // Context window & max output token defaults when absent.
        let (default_ctx, default_max_out) = if is_gemini_family {
            (1_048_576, 65_536)
        } else if is_claude_family {
            (200_000, 64_000)
        } else if id.contains("gpt-4.1") || id.contains("gpt-5") {
            (1_000_000, 32_768)
        } else if id.contains("gpt-4o") || id.contains("o3") || id.contains("o4") {
            (200_000, 16_384)
        } else if id.contains("deepseek") {
            (128_000, 16_384)
        } else {
            (128_000, 8_192)
        };

        if self.context_window.is_none() {
            self.context_window = Some(default_ctx);
        }
        if self.max_output_tokens.is_none() {
            self.max_output_tokens = Some(default_max_out);
        }

        // Input modalities.
        if is_vision_family {
            self.input_types.image = true;
        }
        if is_gemini_family {
            self.input_types.video = true;
            self.input_types.pdf = true;
        } else if is_claude_family || id.contains("gpt-4o") || id.contains("gpt-5") {
            self.input_types.pdf = true;
        }

        // Capabilities.
        if is_gemini_family
            || is_claude_family
            || id.contains("gpt-4")
            || id.contains("gpt-5")
            || id.contains("o3")
            || id.contains("o4")
            || id.contains("deepseek")
            || id.contains("qwen")
        {
            self.capabilities.structured_output = true;
        }
        if is_gemini_family || id.contains("gpt-4o") || id.contains("gpt-5") || is_claude_family {
            self.capabilities.native_web_search = true;
        }
        if is_gemini_family
            || id.contains("gpt-4")
            || id.contains("gpt-5")
            || matches!(
                api_format,
                ApiFormat::ChatCompletions | ApiFormat::Responses
            )
        {
            self.capabilities.mid_conversation_system_messages = true;
        }

        // Reasoning levels & parameter mapping.
        if is_reasoning_family && self.reasoning_levels.is_empty() {
            self.reasoning_levels = vec!["low".to_owned(), "medium".to_owned(), "high".to_owned()];
        }
        if is_reasoning_family && self.reasoning_param_mapping.is_none() {
            self.reasoning_param_mapping = Some(api_format.default_reasoning_mapping());
        }
    }

    /// Adds a custom reasoning level (deduplicated, trimmed).
    pub fn add_reasoning_level(&mut self, level: &str) -> bool {
        let trimmed = level.trim();
        if trimmed.is_empty() {
            return false;
        }
        if self
            .reasoning_levels
            .iter()
            .any(|existing| existing.eq_ignore_ascii_case(trimmed))
        {
            return false;
        }
        self.reasoning_levels.push(trimmed.to_owned());
        true
    }

    /// Removes a reasoning level by name (case-insensitive).
    pub fn remove_reasoning_level(&mut self, level: &str) -> bool {
        let before = self.reasoning_levels.len();
        self.reasoning_levels
            .retain(|existing| !existing.eq_ignore_ascii_case(level.trim()));
        self.reasoning_levels.len() != before
    }

    /// Overrides the custom reasoning parameter JSON mapping.
    pub fn set_reasoning_param_mapping(&mut self, mapping: serde_json::Value) {
        self.reasoning_param_mapping = Some(mapping);
    }

    /// Validates model specification invariants.
    pub fn validate(&self) -> Result<(), BrainError> {
        if self.model_id.trim().is_empty() {
            return Err(BrainError::InvalidConfig(
                "model_id cannot be empty".to_owned(),
            ));
        }
        if !self.input_types.text {
            return Err(BrainError::InvalidConfig(
                "text input type must remain enabled".to_owned(),
            ));
        }
        if let (Some(ctx), Some(max_out)) = (self.context_window, self.max_output_tokens)
            && (ctx == 0 || max_out == 0 || max_out > ctx)
        {
            return Err(BrainError::InvalidConfig(
                "context_window and max_output_tokens must be positive with max_output_tokens <= context_window"
                    .to_owned(),
            ));
        }
        Ok(())
    }
}

/// User-configured custom AI provider (zero hardcoded vendors).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CustomProvider {
    pub id: String,
    pub name: String,
    #[serde(default = "always_true")]
    pub enabled: bool,
    pub base_url: String,
    pub api_format: ApiFormat,
    /// Keyring key or environment variable name (never plaintext secret).
    #[serde(default)]
    pub api_key_ref: Option<String>,
    #[serde(default)]
    pub models: Vec<CustomModelSpec>,
}

impl CustomProvider {
    /// Validates provider configuration and all attached models.
    pub fn validate(&self) -> Result<(), BrainError> {
        if self.id.trim().is_empty() || self.name.trim().is_empty() {
            return Err(BrainError::InvalidConfig(
                "provider id and name cannot be empty".to_owned(),
            ));
        }
        // Validate base URL using a placeholder model ID.
        let _ = self.api_format.build_url(&self.base_url, "model-check")?;
        for model in &self.models {
            model.validate()?;
        }
        Ok(())
    }

    /// Adds or replaces a model in this provider.
    /// Automatically runs `auto_configure` if `smart_configuration` is `true`.
    pub fn add_model(&mut self, mut model: CustomModelSpec) -> Result<(), BrainError> {
        model.input_types.ensure_invariants();
        if model.smart_configuration {
            model.auto_configure(self.api_format);
        }
        model.validate()?;
        if let Some(existing) = self
            .models
            .iter_mut()
            .find(|m| m.model_id == model.model_id)
        {
            *existing = model;
        } else {
            self.models.push(model);
        }
        Ok(())
    }

    /// Removes a model by ID.
    pub fn remove_model(&mut self, model_id: &str) -> bool {
        let before = self.models.len();
        self.models.retain(|m| m.model_id != model_id);
        self.models.len() != before
    }

    /// Builds the full request URL for a configured model.
    pub fn endpoint_for_model(&self, model_id: &str) -> Result<String, BrainError> {
        self.api_format.build_url(&self.base_url, model_id)
    }

    /// Resolves `api_key_ref` from the provided [`smp_policy::SecretStore`] (OS keyring),
    /// falling back to the environment variable named by `api_key_ref` if missing.
    /// Returns `Ok(None)` when no key reference is configured (e.g. local servers).
    pub fn resolve_api_key(
        &self,
        store: &dyn smp_policy::SecretStore,
    ) -> Result<Option<String>, BrainError> {
        let Some(key_ref) = self.api_key_ref.as_deref().map(str::trim) else {
            return Ok(None);
        };
        if key_ref.is_empty() {
            return Ok(None);
        }
        match store.get(key_ref) {
            Ok(secret) => Ok(Some(secret)),
            Err(
                smp_policy::SecretStoreError::NotFound(_)
                | smp_policy::SecretStoreError::Unavailable,
            ) => Ok(std::env::var(key_ref).ok().filter(|v| !v.is_empty())),
            Err(err) => Err(BrainError::InvalidConfig(format!(
                "keyring error while reading '{key_ref}': {err}"
            ))),
        }
    }
}

/// Persistent collection of custom providers and their models.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ProviderRegistry {
    #[serde(default)]
    pub providers: Vec<CustomProvider>,
}

impl ProviderRegistry {
    /// Adds or replaces a provider after validating it.
    pub fn add_provider(&mut self, provider: CustomProvider) -> Result<(), BrainError> {
        provider.validate()?;
        if let Some(existing) = self.providers.iter_mut().find(|p| p.id == provider.id) {
            *existing = provider;
        } else {
            self.providers.push(provider);
        }
        Ok(())
    }

    /// Toggles a provider on or off by ID.
    pub fn toggle_provider(&mut self, id: &str, enabled: bool) -> bool {
        if let Some(p) = self.providers.iter_mut().find(|p| p.id == id) {
            p.enabled = enabled;
            true
        } else {
            false
        }
    }

    /// Lists all models belonging to enabled providers.
    pub fn enabled_models(&self) -> Vec<(&CustomProvider, &CustomModelSpec)> {
        let mut out = Vec::new();
        for p in &self.providers {
            if p.enabled {
                for m in &p.models {
                    out.push((p, m));
                }
            }
        }
        out
    }

    /// Parses the registry from TOML config.
    pub fn from_toml(src: &str) -> Result<Self, BrainError> {
        let reg: Self = toml::from_str(src)
            .map_err(|err| BrainError::InvalidConfig(format!("invalid registry TOML: {err}")))?;
        for p in &reg.providers {
            p.validate()?;
        }
        Ok(reg)
    }

    /// Serializes the registry to TOML config (contains zero plaintext API keys).
    pub fn to_toml(&self) -> Result<String, BrainError> {
        toml::to_string_pretty(self).map_err(|err| {
            BrainError::InvalidConfig(format!("failed to serialize registry: {err}"))
        })
    }
}

/// Parses a provider's `/models` JSON response (OpenAI/Anthropic `data[]` or Google `models[]`)
/// and applies Smart Auto-Configuration while preserving explicit server-reported limits.
pub fn parse_provider_models_response(
    json_body: &str,
    api_format: ApiFormat,
) -> Result<Vec<CustomModelSpec>, BrainError> {
    let root: serde_json::Value = serde_json::from_str(json_body)
        .map_err(|err| BrainError::InvalidResponse(format!("invalid /models JSON: {err}")))?;

    let mut specs = Vec::new();

    if let Some(arr) = root.get("data").and_then(serde_json::Value::as_array) {
        for item in arr {
            let Some(id) = item.get("id").and_then(serde_json::Value::as_str) else {
                continue;
            };
            let mut spec = CustomModelSpec {
                smart_configuration: true,
                model_id: id.to_owned(),
                context_window: item
                    .get("context_length")
                    .or_else(|| item.get("context_window"))
                    .and_then(serde_json::Value::as_u64)
                    .and_then(|v| u32::try_from(v).ok()),
                max_output_tokens: item
                    .get("max_output_tokens")
                    .or_else(|| {
                        item.get("top_provider")
                            .and_then(|t| t.get("max_completion_tokens"))
                    })
                    .and_then(serde_json::Value::as_u64)
                    .and_then(|v| u32::try_from(v).ok()),
                input_types: ModelInputTypes::default(),
                capabilities: ModelCapabilities::default(),
                reasoning_levels: Vec::new(),
                reasoning_param_mapping: None,
            };
            spec.auto_configure(api_format);
            specs.push(spec);
        }
    } else if let Some(arr) = root.get("models").and_then(serde_json::Value::as_array) {
        for item in arr {
            let Some(raw_name) = item
                .get("name")
                .or_else(|| item.get("id"))
                .and_then(serde_json::Value::as_str)
            else {
                continue;
            };
            let clean_id = raw_name.strip_prefix("models/").unwrap_or(raw_name);
            let mut spec = CustomModelSpec {
                smart_configuration: true,
                model_id: clean_id.to_owned(),
                context_window: item
                    .get("inputTokenLimit")
                    .or_else(|| item.get("context_window"))
                    .and_then(serde_json::Value::as_u64)
                    .and_then(|v| u32::try_from(v).ok()),
                max_output_tokens: item
                    .get("outputTokenLimit")
                    .or_else(|| item.get("max_output_tokens"))
                    .and_then(serde_json::Value::as_u64)
                    .and_then(|v| u32::try_from(v).ok()),
                input_types: ModelInputTypes::default(),
                capabilities: ModelCapabilities::default(),
                reasoning_levels: Vec::new(),
                reasoning_param_mapping: None,
            };
            spec.auto_configure(api_format);
            specs.push(spec);
        }
    }

    Ok(specs)
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn all_five_api_formats_build_valid_urls() {
        assert_eq!(ApiFormat::ALL.len(), 5);
        assert_eq!(
            ApiFormat::AnthropicMessages
                .build_url("https://api.example.com/v1", "claude-sonnet-4")
                .expect("anthropic"),
            "https://api.example.com/v1/messages"
        );
        assert_eq!(
            ApiFormat::AnthropicMessages
                .build_url("https://api.example.com", "claude-sonnet-4")
                .expect("anthropic no v1"),
            "https://api.example.com/v1/messages"
        );
        assert_eq!(
            ApiFormat::ChatCompletions
                .build_url("https://api.example.com/v1", "custom-model")
                .expect("chat"),
            "https://api.example.com/v1/chat/completions"
        );
        assert_eq!(
            ApiFormat::Responses
                .build_url("https://api.example.com/v1", "gpt-5")
                .expect("responses"),
            "https://api.example.com/v1/responses"
        );
        assert_eq!(
            ApiFormat::GoogleInteractions
                .build_url("https://api.example.com/v1", "gemini-2.5-pro")
                .expect("interactions"),
            "https://api.example.com/v1/interactions"
        );
        assert_eq!(
            ApiFormat::GoogleGenerateContent
                .build_url("https://api.example.com/v1beta", "models/gemini-2.5-pro")
                .expect("generate"),
            "https://api.example.com/v1beta/models/gemini-2.5-pro:streamGenerateContent"
        );
        // Loopback http is allowed, remote http is rejected.
        assert!(
            ApiFormat::ChatCompletions
                .build_url("http://127.0.0.1:11434/v1", "local")
                .is_ok()
        );
        assert!(
            ApiFormat::ChatCompletions
                .build_url("http://evil.example.com/v1", "x")
                .is_err()
        );
    }

    #[test]
    fn smart_configuration_auto_populates_and_allows_custom_reasoning() {
        let mut model =
            CustomModelSpec::new_smart("gemini-2.5-pro", ApiFormat::GoogleGenerateContent);
        assert_eq!(model.context_window, Some(1_048_576));
        assert_eq!(model.max_output_tokens, Some(65_536));
        assert!(model.input_types.text);
        assert!(model.input_types.image);
        assert!(model.input_types.video);
        assert!(model.input_types.pdf);
        assert!(model.capabilities.structured_output);
        assert!(model.capabilities.native_web_search);
        assert!(model.capabilities.mid_conversation_system_messages);
        assert_eq!(model.reasoning_levels, vec!["low", "medium", "high"]);
        assert!(model.reasoning_param_mapping.is_some());

        // User can add custom reasoning levels & override mapping.
        assert!(model.add_reasoning_level("max"));
        assert!(!model.add_reasoning_level("MAX")); // deduplicated
        assert!(model.remove_reasoning_level("low"));
        assert_eq!(model.reasoning_levels, vec!["medium", "high", "max"]);
        model.set_reasoning_param_mapping(json!({ "max": { "thinkingBudget": 65536 } }));
        assert!(model.validate().is_ok());
    }

    #[test]
    fn provider_registry_roundtrips_toml_without_secrets() {
        let mut provider = CustomProvider {
            id: "custom-1".to_owned(),
            name: "My Custom Provider".to_owned(),
            enabled: true,
            base_url: "https://api.example.com/v1".to_owned(),
            api_format: ApiFormat::ChatCompletions,
            api_key_ref: Some("SMP_CUSTOM_1_KEY".to_owned()),
            models: Vec::new(),
        };
        provider
            .add_model(CustomModelSpec::new_smart(
                "deepseek-r1",
                ApiFormat::ChatCompletions,
            ))
            .expect("add model");

        let mut reg = ProviderRegistry::default();
        reg.add_provider(provider).expect("add provider");
        assert_eq!(reg.enabled_models().len(), 1);
        assert!(reg.toggle_provider("custom-1", false));
        assert_eq!(reg.enabled_models().len(), 0);
        assert!(reg.toggle_provider("custom-1", true));

        let serialized = reg.to_toml().expect("serialize");
        let parsed = ProviderRegistry::from_toml(&serialized).expect("parse");
        assert_eq!(parsed, reg);
    }

    #[test]
    fn custom_provider_resolves_api_key_from_secret_store() {
        use smp_policy::{MemorySecretStore, SecretStore};

        let store = MemorySecretStore::default();
        store
            .set("smp/provider/my-key", "super-secret-value")
            .expect("store key");

        let provider = CustomProvider {
            id: "byok".to_owned(),
            name: "BYOK".to_owned(),
            enabled: true,
            base_url: "https://api.example.com/v1".to_owned(),
            api_format: ApiFormat::AnthropicMessages,
            api_key_ref: Some("smp/provider/my-key".to_owned()),
            models: Vec::new(),
        };
        assert_eq!(
            provider.resolve_api_key(&store).expect("resolve"),
            Some("super-secret-value".to_owned())
        );

        let local = CustomProvider {
            api_key_ref: None,
            ..provider
        };
        assert_eq!(local.resolve_api_key(&store).expect("local"), None);
    }

    #[test]
    fn parses_openai_and_google_models_discovery_responses() {
        let openai_json = r#"{"data":[{"id":"my-custom-vlm-vision","context_length":256000,"max_output_tokens":32000}]}"#;
        let models = parse_provider_models_response(openai_json, ApiFormat::ChatCompletions)
            .expect("parse openai");
        assert_eq!(models.len(), 1);
        assert_eq!(models[0].context_window, Some(256_000));
        assert_eq!(models[0].max_output_tokens, Some(32_000));
        assert!(models[0].input_types.image);

        let google_json = r#"{"models":[{"name":"models/gemini-2.5-flash","inputTokenLimit":1048576,"outputTokenLimit":65536}]}"#;
        let gmodels = parse_provider_models_response(google_json, ApiFormat::GoogleGenerateContent)
            .expect("parse google");
        assert_eq!(gmodels.len(), 1);
        assert_eq!(gmodels[0].model_id, "gemini-2.5-flash");
        assert_eq!(gmodels[0].context_window, Some(1_048_576));
        assert!(gmodels[0].input_types.video);
        assert!(gmodels[0].input_types.pdf);
    }
}
