//! Built-in web search offers and the web search mode of a turn, per API format.

use lemma_core::{
    ApiFormat, CapabilityKey, ParamDomain, ParamSpec, WebSearchMode, offers_builtin_web_search,
    web_search_mode_for,
};

const FORMATS: [ApiFormat; 4] = [
    ApiFormat::OpenAiChatCompletions,
    ApiFormat::OpenAiResponses,
    ApiFormat::AnthropicMessages,
    ApiFormat::GoogleGenerativeAi,
];

const TOOLS: &[CapabilityKey] = &[CapabilityKey::Tools];

type OfferCase<'case> = (
    &'case str,
    &'case [CapabilityKey],
    Vec<ParamSpec>,
    &'case [ApiFormat],
);

fn mounting(key: &str) -> Vec<ParamSpec> {
    vec![ParamSpec {
        key: key.to_owned(),
        domain: ParamDomain::Bool {
            default_value: None,
        },
    }]
}

#[test]
fn each_format_offers_only_the_searches_its_api_accepts() {
    use ApiFormat::{
        AnthropicMessages, GoogleGenerativeAi, OpenAiChatCompletions, OpenAiResponses,
    };

    let cases: [OfferCase<'_>; 8] = [
        ("nothing mounted", TOOLS, Vec::new(), &[]),
        ("another parameter", TOOLS, mounting("temperature"), &[]),
        (
            "context size",
            &[],
            mounting("web_search_context_size"),
            &[OpenAiChatCompletions, OpenAiResponses],
        ),
        (
            "max uses",
            &[],
            mounting("web_search_max_uses"),
            &[AnthropicMessages],
        ),
        (
            "deepseek",
            &[CapabilityKey::DeepseekWebSearch],
            Vec::new(),
            &[OpenAiChatCompletions, AnthropicMessages],
        ),
        (
            "glm",
            &[CapabilityKey::GlmWebSearch],
            Vec::new(),
            &[OpenAiChatCompletions],
        ),
        (
            "google search",
            &[CapabilityKey::GoogleSearch],
            Vec::new(),
            &[GoogleGenerativeAi],
        ),
        (
            "url context",
            &[CapabilityKey::UrlContext],
            Vec::new(),
            &[GoogleGenerativeAi],
        ),
    ];

    for (case, capabilities, specs, offering) in cases {
        for format in FORMATS {
            let offered = offers_builtin_web_search(format, capabilities, &specs);
            assert_eq!(offered, offering.contains(&format), "{case} on {format:?}");
        }
    }
}

#[test]
fn a_supported_choice_is_kept_and_anything_else_falls_back_by_tool_calling() {
    use WebSearchMode::{Builtin, Off, Tool};

    let mounts = [
        (ApiFormat::OpenAiChatCompletions, "web_search_context_size"),
        (ApiFormat::OpenAiResponses, "web_search_context_size"),
        (ApiFormat::AnthropicMessages, "web_search_max_uses"),
    ];
    let none: &[CapabilityKey] = &[];
    let offering = mounts.map(|(format, key)| (format, none, mounting(key)));
    let gemini = (
        ApiFormat::GoogleGenerativeAi,
        [CapabilityKey::GoogleSearch].as_slice(),
        Vec::new(),
    );
    for (format, capabilities, specs) in offering.into_iter().chain([gemini]) {
        let resolved = [Some(Off), Some(Builtin), Some(Tool), None]
            .map(|chosen| web_search_mode_for(chosen, format, capabilities, &specs));
        assert_eq!(resolved, [Off, Builtin, Tool, Off], "{format:?}");
    }

    for format in FORMATS {
        for (capabilities, fallback) in [(TOOLS, Tool), (none, Off)] {
            let resolved = [Some(Off), Some(Builtin), Some(Tool), None]
                .map(|chosen| web_search_mode_for(chosen, format, capabilities, &[]));
            assert_eq!(
                resolved,
                [Off, fallback, Tool, fallback],
                "{format:?} with {capabilities:?}"
            );
        }
    }
}

#[test]
fn a_search_of_another_format_does_not_keep_the_builtin_choice() {
    let glm = &[CapabilityKey::Tools, CapabilityKey::GlmWebSearch];

    let modes =
        FORMATS.map(|format| web_search_mode_for(Some(WebSearchMode::Builtin), format, glm, &[]));

    assert_eq!(
        modes,
        [
            WebSearchMode::Builtin,
            WebSearchMode::Tool,
            WebSearchMode::Tool,
            WebSearchMode::Tool
        ]
    );
}
