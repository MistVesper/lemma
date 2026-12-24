//! Built-in web search offers and the web search mode of a turn, per API format.

use lemma_core::{
    ApiFormat, ModelCapabilities, ParamDomain, ParamSpec, TurnParams, WebSearchMode,
    offers_builtin_web_search, resolve_turn_params, web_search_mode_for,
};

const FORMATS: [ApiFormat; 4] = [
    ApiFormat::OpenAiCompatible,
    ApiFormat::OpenAiResponses,
    ApiFormat::Anthropic,
    ApiFormat::Gemini,
];

const NONE: ModelCapabilities = ModelCapabilities {
    tools: false,
    image_input: false,
    audio_input: false,
    video_input: false,
    file_input: false,
    developer_role: false,
    stream_include_usage: false,
    prompt_cache_key: false,
    encrypted_reasoning: false,
    deepseek_web_search: false,
    glm_web_search: false,
    google_search: false,
    url_context: false,
};

const TOOLS: ModelCapabilities = ModelCapabilities {
    tools: true,
    ..NONE
};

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
    use ApiFormat::{Anthropic, Gemini, OpenAiCompatible, OpenAiResponses};

    let deepseek = ModelCapabilities {
        deepseek_web_search: true,
        ..NONE
    };
    let glm = ModelCapabilities {
        glm_web_search: true,
        ..NONE
    };
    let google = ModelCapabilities {
        google_search: true,
        ..NONE
    };
    let url_context = ModelCapabilities {
        url_context: true,
        ..NONE
    };
    let cases: [(&str, ModelCapabilities, Vec<ParamSpec>, &[ApiFormat]); 8] = [
        ("nothing mounted", TOOLS, Vec::new(), &[]),
        ("another parameter", TOOLS, mounting("temperature"), &[]),
        (
            "context size",
            NONE,
            mounting("web_search_context_size"),
            &[OpenAiCompatible, OpenAiResponses],
        ),
        (
            "max uses",
            NONE,
            mounting("web_search_max_uses"),
            &[Anthropic],
        ),
        (
            "deepseek",
            deepseek,
            Vec::new(),
            &[OpenAiCompatible, Anthropic],
        ),
        ("glm", glm, Vec::new(), &[OpenAiCompatible]),
        ("google search", google, Vec::new(), &[Gemini]),
        ("url context", url_context, Vec::new(), &[Gemini]),
    ];

    for (case, capabilities, specs, offering) in cases {
        for format in FORMATS {
            let offered = offers_builtin_web_search(format, capabilities, &specs);
            let sent = resolve_turn_params(
                format,
                capabilities,
                &specs,
                &TurnParams::ModelDefaults,
                WebSearchMode::Builtin,
            )
            .step_params
            .for_step(0)
            .builtin_web_search;

            assert_eq!(offered, offering.contains(&format), "{case} on {format:?}");
            assert_eq!(sent.is_some(), offered, "sent for {case} on {format:?}");
        }
    }
}

#[test]
fn a_supported_choice_is_kept_and_anything_else_falls_back_by_tool_calling() {
    use WebSearchMode::{Builtin, Off, Tool};

    let mounts = [
        (ApiFormat::OpenAiCompatible, "web_search_context_size"),
        (ApiFormat::OpenAiResponses, "web_search_context_size"),
        (ApiFormat::Anthropic, "web_search_max_uses"),
    ];
    let offering = mounts.map(|(format, key)| (format, NONE, mounting(key)));
    let gemini = (
        ApiFormat::Gemini,
        ModelCapabilities {
            google_search: true,
            ..NONE
        },
        Vec::new(),
    );
    for (format, capabilities, specs) in offering.into_iter().chain([gemini]) {
        let resolved = [Some(Off), Some(Builtin), Some(Tool), None]
            .map(|chosen| web_search_mode_for(chosen, format, capabilities, &specs));
        assert_eq!(resolved, [Off, Builtin, Tool, Off], "{format:?}");
    }

    for format in FORMATS {
        for (capabilities, fallback) in [(TOOLS, Tool), (NONE, Off)] {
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
    let glm = ModelCapabilities {
        glm_web_search: true,
        ..TOOLS
    };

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
