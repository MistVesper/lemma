use serde::{Deserialize, Serialize};

use crate::api_format::ApiFormat;
use crate::model_param::{ModelCapabilities, ParamSpec};
use crate::param_catalog_data::PARAM_CATALOG;
use crate::web_search_mode::offers_builtin_web_search;

/// A capability badge shown on a model row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum ModelCapabilityBadge {
    /// Image attachments in user messages.
    Image,
    /// Audio attachments in user messages.
    Audio,
    /// Video attachments in user messages.
    Video,
    /// Document/file attachments in user messages.
    File,
    /// Function tool calling.
    Tools,
    /// Model reasoning support.
    Reasoning,
    /// Vendor built-in web search.
    Web,
}

/// Whether capability `key` is enabled on `capabilities`; `false` for unknown keys.
#[must_use]
pub fn capability_enabled(capabilities: ModelCapabilities, key: &str) -> bool {
    match key {
        "tools" => capabilities.tools,
        "image_input" => capabilities.image_input,
        "audio_input" => capabilities.audio_input,
        "video_input" => capabilities.video_input,
        "file_input" => capabilities.file_input,
        "developer_role" => capabilities.developer_role,
        "stream_include_usage" => capabilities.stream_include_usage,
        "prompt_cache_key" => capabilities.prompt_cache_key,
        "encrypted_reasoning" => capabilities.encrypted_reasoning,
        "deepseek_web_search" => capabilities.deepseek_web_search,
        "glm_web_search" => capabilities.glm_web_search,
        "google_search" => capabilities.google_search,
        "url_context" => capabilities.url_context,
        "always_replay_reasoning" => capabilities.always_replay_reasoning,
        "thinking_block_binding" => capabilities.thinking_block_binding,
        "inline_instructions" => capabilities.inline_instructions,
        _ => false,
    }
}

/// Returns `capabilities` with capability `key` set to `enabled`; unknown keys leave it unchanged.
#[must_use]
pub fn with_capability(
    mut capabilities: ModelCapabilities,
    key: &str,
    enabled: bool,
) -> ModelCapabilities {
    match key {
        "tools" => capabilities.tools = enabled,
        "image_input" => capabilities.image_input = enabled,
        "audio_input" => capabilities.audio_input = enabled,
        "video_input" => capabilities.video_input = enabled,
        "file_input" => capabilities.file_input = enabled,
        "developer_role" => capabilities.developer_role = enabled,
        "stream_include_usage" => capabilities.stream_include_usage = enabled,
        "prompt_cache_key" => capabilities.prompt_cache_key = enabled,
        "encrypted_reasoning" => capabilities.encrypted_reasoning = enabled,
        "deepseek_web_search" => capabilities.deepseek_web_search = enabled,
        "glm_web_search" => capabilities.glm_web_search = enabled,
        "google_search" => capabilities.google_search = enabled,
        "url_context" => capabilities.url_context = enabled,
        "always_replay_reasoning" => capabilities.always_replay_reasoning = enabled,
        "thinking_block_binding" => capabilities.thinking_block_binding = enabled,
        "inline_instructions" => capabilities.inline_instructions = enabled,
        _ => {}
    }
    capabilities
}

/// Capability badges a model displays under `api_format`, in canonical display order.
#[must_use]
pub fn model_capability_badges(
    api_format: ApiFormat,
    capabilities: ModelCapabilities,
    specs: &[ParamSpec],
) -> Vec<ModelCapabilityBadge> {
    let reasoning = PARAM_CATALOG.iter().any(|entry| {
        entry.api_format == api_format
            && entry.key.is_reasoning()
            && specs.iter().any(|spec| spec.key == entry.key.as_str())
    });
    let checks = [
        (ModelCapabilityBadge::Image, capabilities.image_input),
        (ModelCapabilityBadge::Audio, capabilities.audio_input),
        (ModelCapabilityBadge::Video, capabilities.video_input),
        (ModelCapabilityBadge::File, capabilities.file_input),
        (ModelCapabilityBadge::Tools, capabilities.tools),
        (ModelCapabilityBadge::Reasoning, reasoning),
        (
            ModelCapabilityBadge::Web,
            offers_builtin_web_search(api_format, capabilities, specs),
        ),
    ];
    checks
        .into_iter()
        .filter_map(|(badge, present)| present.then_some(badge))
        .collect()
}

/// Inserts, replaces, or removes parameter `key` in `params`, keeping entries in
/// [`PARAM_CATALOG`] declaration order for `api_format`.
#[must_use]
pub fn with_model_param(
    api_format: ApiFormat,
    params: Vec<ParamSpec>,
    key: &str,
    next_spec: Option<ParamSpec>,
) -> Vec<ParamSpec> {
    let mut updated: Vec<ParamSpec> = params.into_iter().filter(|spec| spec.key != key).collect();
    if let Some(spec) = next_spec {
        updated.push(spec);
    }
    updated.sort_by_key(|spec| {
        PARAM_CATALOG
            .iter()
            .position(|entry| entry.api_format == api_format && entry.key.as_str() == spec.key)
            .unwrap_or(usize::MAX)
    });
    updated
}

#[cfg(test)]
mod tests {
    use crate::api_format::ApiFormat;
    use crate::model_param::{ModelCapabilities, ParamDomain, ParamSpec};
    use crate::param_catalog_data::CAPABILITY_CATALOG;

    use super::{
        ModelCapabilityBadge, capability_enabled, model_capability_badges, with_capability,
        with_model_param,
    };

    fn bool_spec(key: &str) -> ParamSpec {
        ParamSpec {
            key: key.to_owned(),
            domain: ParamDomain::Bool {
                default_value: None,
            },
        }
    }

    #[test]
    fn every_catalog_capability_round_trips_and_unknown_keys_are_ignored() {
        let base = ModelCapabilities::default();
        for entry in CAPABILITY_CATALOG {
            assert!(!capability_enabled(base, entry.key), "{}", entry.key);
            let enabled = with_capability(base, entry.key, true);
            assert!(capability_enabled(enabled, entry.key), "{}", entry.key);
            let disabled = with_capability(enabled, entry.key, false);
            assert_eq!(disabled, base, "{}", entry.key);
        }
        assert!(!capability_enabled(base, "nonexistent"));
        assert_eq!(with_capability(base, "nonexistent", true), base);
    }

    #[test]
    fn capability_badges_follow_display_order_and_api_format_rules() {
        let all = ModelCapabilities {
            image_input: true,
            audio_input: true,
            video_input: true,
            file_input: true,
            tools: true,
            deepseek_web_search: true,
            ..Default::default()
        };
        assert_eq!(
            model_capability_badges(
                ApiFormat::OpenAiChatCompletions,
                all,
                &[bool_spec("reasoning_effort")],
            ),
            vec![
                ModelCapabilityBadge::Image,
                ModelCapabilityBadge::Audio,
                ModelCapabilityBadge::Video,
                ModelCapabilityBadge::File,
                ModelCapabilityBadge::Tools,
                ModelCapabilityBadge::Reasoning,
                ModelCapabilityBadge::Web,
            ]
        );
        assert_eq!(
            model_capability_badges(
                ApiFormat::GoogleGenerativeAi,
                ModelCapabilities::default(),
                &[bool_spec("include_thoughts")],
            ),
            vec![ModelCapabilityBadge::Reasoning]
        );
        assert_eq!(
            model_capability_badges(
                ApiFormat::OpenAiChatCompletions,
                ModelCapabilities::default(),
                &[bool_spec("include_thoughts")],
            ),
            vec![]
        );
        assert_eq!(
            model_capability_badges(
                ApiFormat::AnthropicMessages,
                ModelCapabilities::default(),
                &[bool_spec("web_search_max_uses")],
            ),
            vec![ModelCapabilityBadge::Web]
        );
    }

    #[test]
    fn with_model_param_inserts_replaces_removes_and_keeps_catalog_order() {
        let format = ApiFormat::OpenAiChatCompletions;
        let stream = bool_spec("stream");
        let effort = bool_spec("reasoning_effort");
        let temp = bool_spec("temperature");
        let extra_a = bool_spec("unlisted_a");
        let extra_b = bool_spec("unlisted_b");

        let p1 = with_model_param(format, vec![], "temperature", Some(temp));
        let p2 = with_model_param(format, p1, "stream", Some(stream));
        let p3 = with_model_param(format, p2, "reasoning_effort", Some(effort));
        let p4 = with_model_param(format, p3, "unlisted_a", Some(extra_a));
        let p5 = with_model_param(format, p4, "unlisted_b", Some(extra_b));
        let keys: Vec<&str> = p5.iter().map(|s| s.key.as_str()).collect();
        assert_eq!(
            keys,
            [
                "reasoning_effort",
                "temperature",
                "stream",
                "unlisted_a",
                "unlisted_b",
            ]
        );

        let replaced_stream = ParamSpec {
            key: "stream".to_owned(),
            domain: ParamDomain::Bool {
                default_value: Some(true),
            },
        };
        let p6 = with_model_param(format, p5, "stream", Some(replaced_stream.clone()));
        assert_eq!(p6[2], replaced_stream);

        let p7 = with_model_param(format, p6, "reasoning_effort", None);
        let keys: Vec<&str> = p7.iter().map(|s| s.key.as_str()).collect();
        assert_eq!(keys, ["temperature", "stream", "unlisted_a", "unlisted_b"]);
    }
}
