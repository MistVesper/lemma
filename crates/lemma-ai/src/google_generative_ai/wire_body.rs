use bytes::Bytes;
use lemma_core::ToolSpec;
use serde::Serialize;
use serde_json::Value;

use crate::model_error::ModelError;
use crate::model_request::ModelRequest;
use crate::param_resolve::{BuiltinWebSearchWire, ResolvedWireParams};

use super::contents::{self, GeminiContent};

#[derive(Serialize)]
struct EmptyObject {}

#[derive(Serialize)]
struct SystemInstruction<'req> {
    parts: [SystemPart<'req>; 1],
}

#[derive(Serialize)]
struct SystemPart<'req> {
    text: &'req str,
}

#[derive(Serialize)]
#[serde(untagged)]
enum GeminiTool<'req> {
    GoogleSearch {
        #[serde(rename = "googleSearch")]
        google_search: EmptyObject,
    },
    UrlContext {
        #[serde(rename = "urlContext")]
        url_context: EmptyObject,
    },
    Functions {
        #[serde(rename = "functionDeclarations")]
        function_declarations: Vec<FunctionDeclaration<'req>>,
    },
}

#[derive(Serialize)]
struct FunctionDeclaration<'req> {
    name: &'req str,
    description: &'req str,
    parameters: &'req Value,
}

#[derive(Serialize)]
struct FunctionCallingConfig<'req> {
    mode: &'req str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ToolConfig<'req> {
    #[serde(skip_serializing_if = "Option::is_none")]
    include_server_side_tool_invocations: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    function_calling_config: Option<FunctionCallingConfig<'req>>,
}

impl ToolConfig<'_> {
    fn is_empty(&self) -> bool {
        self.include_server_side_tool_invocations.is_none()
            && self.function_calling_config.is_none()
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ThinkingConfig<'req> {
    #[serde(skip_serializing_if = "Option::is_none")]
    thinking_level: Option<&'req str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    thinking_budget: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    include_thoughts: Option<bool>,
}

impl ThinkingConfig<'_> {
    fn is_empty(&self) -> bool {
        self.thinking_level.is_none()
            && self.thinking_budget.is_none()
            && self.include_thoughts.is_none()
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct GenerationConfig<'req> {
    #[serde(skip_serializing_if = "Option::is_none")]
    max_output_tokens: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    top_p: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    top_k: Option<i64>,
    #[serde(skip_serializing_if = "<[String]>::is_empty")]
    stop_sequences: &'req [String],
    #[serde(skip_serializing_if = "Option::is_none")]
    presence_penalty: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    frequency_penalty: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    seed: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    media_resolution: Option<&'req str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    thinking_config: Option<ThinkingConfig<'req>>,
}

impl GenerationConfig<'_> {
    fn is_empty(&self) -> bool {
        self.max_output_tokens.is_none()
            && self.temperature.is_none()
            && self.top_p.is_none()
            && self.top_k.is_none()
            && self.stop_sequences.is_empty()
            && self.presence_penalty.is_none()
            && self.frequency_penalty.is_none()
            && self.seed.is_none()
            && self.media_resolution.is_none()
            && self.thinking_config.is_none()
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct GenerateBody<'req> {
    contents: Vec<GeminiContent<'req>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    system_instruction: Option<SystemInstruction<'req>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    tools: Vec<GeminiTool<'req>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tool_config: Option<ToolConfig<'req>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    service_tier: Option<&'req str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    store: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    generation_config: Option<GenerationConfig<'req>>,
}

pub(super) fn serialize_request(req: &ModelRequest) -> Result<Bytes, ModelError> {
    let opts = &req.wire;
    let tools = encode_tools(&req.tools, opts);
    let tool_cfg = encode_tool_config(&req.tools, opts);
    let thinking = ThinkingConfig {
        thinking_level: opts.thinking_level.as_deref(),
        thinking_budget: opts.thinking_budget,
        include_thoughts: opts.include_thoughts,
    };
    let gen_cfg = GenerationConfig {
        max_output_tokens: opts.max_output_tokens,
        temperature: opts.temperature,
        top_p: opts.top_p,
        top_k: opts.top_k,
        stop_sequences: &opts.stop_sequences,
        presence_penalty: opts.presence_penalty,
        frequency_penalty: opts.frequency_penalty,
        seed: opts.seed,
        media_resolution: opts.media_resolution.as_deref(),
        thinking_config: (!thinking.is_empty()).then_some(thinking),
    };
    let body = GenerateBody {
        contents: contents::encode(&req.messages),
        system_instruction: req.system_prompt.as_deref().map(|text| SystemInstruction {
            parts: [SystemPart { text }],
        }),
        tools,
        tool_config: (!tool_cfg.is_empty()).then_some(tool_cfg),
        service_tier: opts.service_tier.as_deref(),
        store: opts.store,
        generation_config: (!gen_cfg.is_empty()).then_some(gen_cfg),
    };
    lemma_http::serialize_body(&body).map_err(ModelError::new)
}

fn encode_tools<'req>(
    client_tools: &'req [ToolSpec],
    opts: &'req ResolvedWireParams,
) -> Vec<GeminiTool<'req>> {
    let mut tools = Vec::new();
    if let Some(BuiltinWebSearchWire::Gemini {
        google_search,
        url_context,
    }) = &opts.builtin_web_search
    {
        if *google_search {
            tools.push(GeminiTool::GoogleSearch {
                google_search: EmptyObject {},
            });
        }
        if *url_context {
            tools.push(GeminiTool::UrlContext {
                url_context: EmptyObject {},
            });
        }
    }
    if !client_tools.is_empty() {
        tools.push(GeminiTool::Functions {
            function_declarations: client_tools
                .iter()
                .map(|t| FunctionDeclaration {
                    name: &t.name,
                    description: &t.description,
                    parameters: &t.parameters,
                })
                .collect(),
        });
    }
    tools
}

fn encode_tool_config<'req>(
    client_tools: &'req [ToolSpec],
    opts: &'req ResolvedWireParams,
) -> ToolConfig<'req> {
    if client_tools.is_empty() {
        return ToolConfig {
            include_server_side_tool_invocations: None,
            function_calling_config: None,
        };
    }
    let has_server_search = matches!(
        opts.builtin_web_search,
        Some(
            BuiltinWebSearchWire::Gemini {
                google_search: true,
                ..
            } | BuiltinWebSearchWire::Gemini {
                url_context: true,
                ..
            }
        )
    );
    ToolConfig {
        include_server_side_tool_invocations: has_server_search.then_some(true),
        function_calling_config: opts
            .function_calling_mode
            .as_deref()
            .map(|mode| FunctionCallingConfig { mode }),
    }
}
