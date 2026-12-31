use serde::{Deserialize, Serialize};

use crate::api_format::ApiFormat;
use crate::capability_key::CapabilityKey;
use crate::model_param::ParamSpec;
use crate::param_catalog_data::{CAPABILITY_CATALOG, PARAM_CATALOG};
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

/// Whether `capabilities` holds capability `key`; `false` for unknown keys.
#[must_use]
pub fn capability_enabled(capabilities: &[CapabilityKey], key: &str) -> bool {
    CapabilityKey::parse(key).is_some_and(|key| capabilities.contains(&key))
}

/// Adds capability `key` to `capabilities` or removes it, keeping keys in
/// [`CAPABILITY_CATALOG`] declaration order for `api_format`; keys `api_format` does not offer
/// leave `capabilities` unchanged.
#[must_use]
pub fn with_capability(
    api_format: ApiFormat,
    capabilities: Vec<CapabilityKey>,
    key: &str,
    enabled: bool,
) -> Vec<CapabilityKey> {
    let offered = || {
        CAPABILITY_CATALOG
            .iter()
            .filter(|entry| entry.api_format == api_format)
            .map(|entry| entry.key)
    };
    let Some(changed) = offered().find(|offer| offer.as_str() == key) else {
        return capabilities;
    };
    offered()
        .filter(|offer| {
            if *offer == changed {
                enabled
            } else {
                capabilities.contains(offer)
            }
        })
        .collect()
}

/// Capability badges a model displays under `api_format`, in canonical display order.
#[must_use]
pub fn model_capability_badges(
    api_format: ApiFormat,
    capabilities: &[CapabilityKey],
    specs: &[ParamSpec],
) -> Vec<ModelCapabilityBadge> {
    let reasoning = PARAM_CATALOG.iter().any(|entry| {
        entry.api_format == api_format
            && entry.key.is_reasoning()
            && specs.iter().any(|spec| spec.key == entry.key.as_str())
    });
    let mounts = |key| capabilities.contains(&key);
    let checks = [
        (
            ModelCapabilityBadge::Image,
            mounts(CapabilityKey::ImageInput),
        ),
        (
            ModelCapabilityBadge::Audio,
            mounts(CapabilityKey::AudioInput),
        ),
        (
            ModelCapabilityBadge::Video,
            mounts(CapabilityKey::VideoInput),
        ),
        (ModelCapabilityBadge::File, mounts(CapabilityKey::FileInput)),
        (ModelCapabilityBadge::Tools, mounts(CapabilityKey::Tools)),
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
    use crate::capability_key::CapabilityKey;
    use crate::model_param::{ParamDomain, ParamSpec};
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
    fn toggling_capabilities_keeps_catalog_order_and_ignores_keys_the_format_lacks() {
        for format in [
            ApiFormat::OpenAiChatCompletions,
            ApiFormat::OpenAiResponses,
            ApiFormat::AnthropicMessages,
            ApiFormat::GoogleGenerativeAi,
        ] {
            let offered: Vec<CapabilityKey> = CAPABILITY_CATALOG
                .iter()
                .filter(|entry| entry.api_format == format)
                .map(|entry| entry.key)
                .collect();
            let mut mounted = Vec::new();
            for key in offered.iter().rev() {
                assert!(!capability_enabled(&mounted, key.as_str()), "{key:?}");
                mounted = with_capability(format, mounted, key.as_str(), true);
                assert!(capability_enabled(&mounted, key.as_str()), "{key:?}");
            }
            assert_eq!(mounted, offered, "{format:?}");
            let repeated = with_capability(format, mounted, "tools", true);
            assert_eq!(repeated, offered, "{format:?}");
            let without_tools = with_capability(format, repeated, "tools", false);
            assert_eq!(without_tools, offered[1..], "{format:?}");
        }
        let tools = vec![CapabilityKey::Tools];
        let format = ApiFormat::AnthropicMessages;
        assert!(!capability_enabled(&tools, "nonexistent"));
        for key in ["nonexistent", "google_search"] {
            let unchanged = with_capability(format, tools.clone(), key, true);
            assert_eq!(unchanged, tools, "{key}");
        }
    }

    #[test]
    fn capability_badges_follow_display_order_and_api_format_rules() {
        let all = [
            CapabilityKey::Tools,
            CapabilityKey::ImageInput,
            CapabilityKey::AudioInput,
            CapabilityKey::FileInput,
            CapabilityKey::VideoInput,
            CapabilityKey::DeepseekWebSearch,
        ];
        assert_eq!(
            model_capability_badges(
                ApiFormat::OpenAiChatCompletions,
                &all,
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
                &[],
                &[bool_spec("include_thoughts")],
            ),
            vec![ModelCapabilityBadge::Reasoning]
        );
        assert_eq!(
            model_capability_badges(
                ApiFormat::OpenAiChatCompletions,
                &[],
                &[bool_spec("include_thoughts")],
            ),
            vec![]
        );
        assert_eq!(
            model_capability_badges(
                ApiFormat::AnthropicMessages,
                &[],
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
