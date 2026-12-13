use futures::stream;
use serde::Deserialize;

use lemma_core::{BoxEventStream, ModelError};
use lemma_core::{StopReason, StreamEvent, ToolCall, Usage, WebSearchContent, WebSearchSource};

use crate::adapter::error;
use crate::adapter::http_transport::{self, ByteStream};

use super::stream_chunk::{self, RawAnnotation, RawGlmWebSearch, RawToolCall, RawUsage};

#[derive(Deserialize)]
struct CompletionResponse {
    #[serde(default)]
    choices: Vec<CompletionChoice>,
    usage: Option<RawUsage>,
    #[serde(default)]
    web_search: Vec<RawGlmWebSearch>,
    error: Option<CompletionError>,
}

#[derive(Deserialize)]
struct CompletionChoice {
    message: Option<CompletionMessage>,
    finish_reason: Option<String>,
}

#[derive(Deserialize)]
struct CompletionMessage {
    content: Option<String>,
    reasoning_content: Option<String>,
    reasoning: Option<String>,
    #[serde(default)]
    tool_calls: Vec<RawToolCall>,
    #[serde(default)]
    annotations: Vec<RawAnnotation>,
}

#[derive(Deserialize)]
struct CompletionError {
    message: Option<String>,
}

pub(super) async fn parse(bytes: ByteStream) -> Result<BoxEventStream, ModelError> {
    let raw = http_transport::collect_bytes(bytes).await?;
    let resp: CompletionResponse = serde_json::from_slice(&raw)
        .map_err(|e| error::protocol(format!("bad completion json: {e}")))?;
    if let Some(err) = resp.error {
        let msg = err.message.unwrap_or_default();
        return Err(error::protocol(format!("openai chat error: {msg}")));
    }
    let mut events = Vec::new();
    let mut citations = Vec::new();
    for item in resp.web_search {
        push_citation(
            &mut citations,
            item.link,
            item.title,
            item.content.unwrap_or_default(),
        );
    }
    let choice = resp.choices.into_iter().next();
    let mut stop = choice
        .as_ref()
        .and_then(|c| c.finish_reason.as_deref())
        .map_or(StopReason::Stop, stream_chunk::map_finish_reason);
    let mut called_tool = false;
    if let Some(msg) = choice.and_then(|c| c.message) {
        if let Some(reasoning) = msg
            .reasoning_content
            .or(msg.reasoning)
            .filter(|s| !s.is_empty())
        {
            events.push(StreamEvent::ThinkingStart);
            events.push(StreamEvent::ThinkingDelta { delta: reasoning });
            events.push(StreamEvent::ThinkingEnd { replay: None });
        }
        if let Some(text) = msg.content.filter(|s| !s.is_empty()) {
            events.push(StreamEvent::TextStart);
            events.push(StreamEvent::TextDelta { delta: text });
            events.push(StreamEvent::TextEnd);
        }
        for ann in msg.annotations {
            if ann.kind.as_deref().is_some_and(|k| k != "url_citation") {
                continue;
            }
            let (raw_url, raw_title) = match ann.url_citation {
                Some(cite) => (cite.url.or(ann.url), cite.title.or(ann.title)),
                None => (ann.url, ann.title),
            };
            push_citation(&mut citations, raw_url, raw_title, String::new());
        }
        for call in msg.tool_calls {
            let (name, raw_args) = match call.function {
                Some(f) => (f.name.unwrap_or_default(), f.arguments.unwrap_or_default()),
                None => (String::new(), String::new()),
            };
            if matches!(
                call.kind.as_deref(),
                Some("deepseek_web_search" | "deepseek_read_url")
            ) || matches!(name.as_str(), "deepseek_web_search" | "deepseek_read_url")
            {
                continue;
            }
            let id = call.id.unwrap_or_default();
            if id.is_empty() || name.is_empty() {
                continue;
            }
            called_tool = true;
            events.push(StreamEvent::ToolCallStart {
                id: id.clone(),
                name: name.clone(),
            });
            if !raw_args.is_empty() {
                events.push(StreamEvent::ToolCallDelta {
                    delta: raw_args.clone(),
                });
            }
            let arguments =
                serde_json::from_str(&raw_args).unwrap_or(serde_json::Value::String(raw_args));
            events.push(StreamEvent::ToolCallEnd {
                call: ToolCall {
                    id,
                    name,
                    arguments,
                    replay: None,
                },
            });
        }
    }
    if !citations.is_empty() {
        let id = "web_search_0".to_owned();
        events.push(StreamEvent::WebSearchStart {
            id: id.clone(),
            query: String::new(),
        });
        events.push(StreamEvent::WebSearchEnd {
            search: WebSearchContent {
                id,
                query: String::new(),
                sources: citations,
            },
        });
    }
    if stop == StopReason::Stop && called_tool {
        stop = StopReason::ToolUse;
    }
    let usage = resp.usage.map(|u| Usage {
        input: u.prompt_tokens,
        output: u.completion_tokens,
    });
    events.push(StreamEvent::Done {
        stop_reason: stop,
        usage,
    });
    Ok(Box::pin(stream::iter(events.into_iter().map(Ok))))
}

fn push_citation(
    citations: &mut Vec<WebSearchSource>,
    raw_url: Option<String>,
    raw_title: Option<String>,
    snippet: String,
) {
    let Some(url) = raw_url.filter(|s| !s.is_empty()) else {
        return;
    };
    if citations.iter().any(|src| src.url == url) {
        return;
    }
    let title = raw_title
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| url.clone());
    citations.push(WebSearchSource {
        title,
        url,
        snippet,
    });
}
