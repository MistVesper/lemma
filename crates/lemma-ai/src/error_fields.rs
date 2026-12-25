#![deny(clippy::wildcard_enum_match_arm)]

use lemma_core::ApiFormat;
use serde_json::Value;

/// The protocol error fields an API format reports in an error object: the field naming the
/// error's kind, the field naming its code, the HTTP status the object repeats, and the reasons
/// its details carry.
#[derive(Debug, Default)]
pub(crate) struct ErrorFields {
    pub(crate) kind: Option<String>,
    pub(crate) code: Option<String>,
    pub(crate) http_status: Option<u16>,
    pub(crate) reasons: Vec<String>,
}

impl ErrorFields {
    /// Reads the error object `value` carries for `format`: the `error.type` and `error.code`
    /// of OpenAI Chat Completions answers, the `response.error` or `error` object of OpenAI
    /// Responses answers and the top-level code of its `error` event, the `error.type` and
    /// `error.details.error_code` of Anthropic Messages answers, and the `error.status`,
    /// `error.code`, and `error.details[].reason` of Google Generative AI answers.
    ///
    /// An answer delivered as an array of chunks carries its error in the first chunk that has
    /// one. `None` means the answer reports no error object.
    pub(crate) fn of(format: ApiFormat, value: &Value) -> Option<Self> {
        let container = if let Value::Array(chunks) = value {
            chunks.iter().find(|chunk| chunk.get("error").is_some())?
        } else {
            value
        };
        match format {
            ApiFormat::OpenAiChatCompletions => Some(Self::open_ai(container.get("error")?)),
            ApiFormat::OpenAiResponses => {
                let object = container
                    .get("response")
                    .and_then(|response| response.get("error"))
                    .or_else(|| container.get("error"));
                match object {
                    Some(object) => Some(Self::open_ai(object)),
                    None => Self::error_event(container),
                }
            }
            ApiFormat::AnthropicMessages => {
                let object = container.get("error")?;
                Some(Self {
                    kind: string(object, "type"),
                    code: object
                        .get("details")
                        .and_then(|details| string(details, "error_code")),
                    http_status: None,
                    reasons: Vec::new(),
                })
            }
            ApiFormat::GoogleGenerativeAi => {
                let object = container.get("error")?;
                Some(Self {
                    kind: string(object, "status"),
                    code: None,
                    http_status: object
                        .get("code")
                        .and_then(Value::as_u64)
                        .and_then(|code| u16::try_from(code).ok()),
                    reasons: object
                        .get("details")
                        .and_then(Value::as_array)
                        .map_or_default(|details| {
                            details
                                .iter()
                                .filter_map(|detail| string(detail, "reason"))
                                .collect()
                        }),
                })
            }
        }
    }

    fn open_ai(object: &Value) -> Self {
        Self {
            kind: string(object, "type"),
            code: string(object, "code"),
            http_status: None,
            reasons: Vec::new(),
        }
    }

    fn error_event(event: &Value) -> Option<Self> {
        (string(event, "type").as_deref() == Some("error")).then(|| Self {
            kind: None,
            code: string(event, "code"),
            http_status: None,
            reasons: Vec::new(),
        })
    }
}

fn string(object: &Value, field: &str) -> Option<String> {
    object
        .get(field)
        .and_then(Value::as_str)
        .map(ToOwned::to_owned)
}
