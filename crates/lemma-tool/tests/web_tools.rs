//! Ordered fallback, argument translation, dual-channel output, and validation for web tools.

use std::error::Error;
use std::sync::{Arc, Mutex, PoisonError};

use lemma_core::ToolSpec;
use lemma_tool::{
    BoxWebFuture, Tool, ToolError, WebFetchBackend, WebFetchTool, WebSearchBackend, WebSearchTool,
};
use lemma_workspace::CancelToken;
use serde_json::{Value, json};

#[derive(Debug)]
struct SearchStub {
    name: &'static str,
    description: &'static str,
    fail: bool,
    validation: bool,
    payload: Value,
    calls: Arc<Mutex<Vec<Value>>>,
}

impl SearchStub {
    fn new(name: &'static str, fail: bool, calls: Arc<Mutex<Vec<Value>>>) -> Self {
        Self {
            name,
            description: "primary search schema",
            fail,
            validation: false,
            payload: json!({"provider": name, "results": []}),
            calls,
        }
    }

    fn with_payload(name: &'static str, payload: Value, calls: Arc<Mutex<Vec<Value>>>) -> Self {
        Self {
            name,
            description: "primary search schema",
            fail: false,
            validation: false,
            payload,
            calls,
        }
    }

    fn failing_validation(name: &'static str, calls: Arc<Mutex<Vec<Value>>>) -> Self {
        Self {
            name,
            description: "fallback search schema",
            fail: true,
            validation: true,
            payload: Value::Null,
            calls,
        }
    }
}

impl WebSearchBackend for SearchStub {
    fn name(&self) -> &'static str {
        self.name
    }

    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "web_search".to_owned(),
            description: self.description.to_owned(),
            parameters: json!({"type": "object", "provider": self.name}),
        }
    }

    fn search<'exec>(&'exec self, args: Value, _cancel: &'exec CancelToken) -> BoxWebFuture<'exec> {
        Box::pin(async move {
            self.calls
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(args);
            if self.fail && self.validation {
                Err(ToolError::Validation(format!(
                    "{} rejected arguments",
                    self.name
                )))
            } else if self.fail {
                Err(ToolError::Execution(format!("{} unavailable", self.name)))
            } else {
                Ok(self.payload.clone())
            }
        })
    }

    fn fallback_args(&self, args: &Value) -> Value {
        let mut translated = json!({"query": args["query"]});
        if let Some(count) = args.get("count").or_else(|| args.get("numResults")) {
            let key = if self.name == "exa" {
                "numResults"
            } else {
                "count"
            };
            translated[key] = count.clone();
        }
        translated
    }
}

#[derive(Debug)]
struct FetchStub {
    name: &'static str,
    title: &'static str,
    fail: bool,
    validation: bool,
    calls: Arc<Mutex<Vec<String>>>,
}

impl WebFetchBackend for FetchStub {
    fn name(&self) -> &'static str {
        self.name
    }

    fn fetch<'exec>(&'exec self, url: String, _cancel: &'exec CancelToken) -> BoxWebFuture<'exec> {
        Box::pin(async move {
            self.calls
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(url.clone());
            if self.fail && self.validation {
                Err(ToolError::Validation(format!(
                    "{} rejected the URL",
                    self.name
                )))
            } else if self.fail {
                Err(ToolError::Execution(format!("{} unavailable", self.name)))
            } else {
                Ok(json!({
                    "provider": self.name,
                    "url": url,
                    "title": self.title,
                    "content": "ok"
                }))
            }
        })
    }
}

#[tokio::test]
async fn search_uses_the_primary_spec_translates_fallback_and_formats_dual_channel_output()
-> Result<(), Box<dyn Error>> {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let payload = json!({
        "provider": "exa",
        "note": "Fallback results",
        "results": [
            {
                "title": "Lemma Docs",
                "url": "https://example.com/docs",
                "text": "Architecture guide"
            },
            {
                "title": "",
                "url": "",
                "snippet": ""
            }
        ]
    });
    let tool = WebSearchTool::new(
        vec![
            Box::new(SearchStub::new("deepseek", true, Arc::clone(&calls))),
            Box::new(SearchStub::with_payload(
                "exa",
                payload.clone(),
                Arc::clone(&calls),
            )),
        ],
        CancelToken::new(),
    );
    assert_eq!(
        Tool::<()>::spec(&tool).description,
        "primary search schema",
        "primary spec description"
    );
    assert_eq!(
        Tool::<()>::spec(&tool).parameters["provider"],
        "deepseek",
        "primary spec parameters"
    );

    let output = tool
        .execute(
            json!({"query": "lemma", "count": 3, "need_content": true}),
            &(),
            &|_| {},
        )
        .await?;

    assert_eq!(
        output.content,
        "Fallback results\n\nLemma Docs\nhttps://example.com/docs\nArchitecture guide",
        "plain-text search summary for model"
    );
    assert_eq!(
        output.details,
        Some(payload),
        "UI structured search details"
    );
    assert_eq!(
        *calls.lock().unwrap_or_else(PoisonError::into_inner),
        [
            json!({"query": "lemma", "count": 3, "need_content": true}),
            json!({"query": "lemma", "numResults": 3}),
        ],
        "recorded backend calls"
    );
    Ok(())
}

#[tokio::test]
async fn search_reports_every_failed_backend_with_the_last_error_kind() {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let tool = WebSearchTool::new(
        vec![
            Box::new(SearchStub::new("deepseek", true, Arc::clone(&calls))),
            Box::new(SearchStub::new("exa", true, calls)),
        ],
        CancelToken::new(),
    );

    let error = tool
        .execute(json!({"query": "lemma", "count": 2}), &(), &|_| {})
        .await
        .err()
        .unwrap_or_else(|| panic!("both backends fail"));

    assert!(
        matches!(error, ToolError::Execution(_)),
        "execution error kind"
    );
    let message = error.to_string();
    assert!(message.contains("deepseek unavailable"), "{message}");
    assert!(message.contains("exa unavailable"), "{message}");

    let calls = Arc::new(Mutex::new(Vec::new()));
    let tool = WebSearchTool::new(
        vec![
            Box::new(SearchStub::new("exa", true, Arc::clone(&calls))),
            Box::new(SearchStub::failing_validation("deepseek", calls)),
        ],
        CancelToken::new(),
    );
    let error = tool
        .execute(json!({"query": "lemma", "numResults": 2}), &(), &|_| {})
        .await
        .err()
        .unwrap_or_else(|| panic!("both backends fail"));
    assert!(
        matches!(error, ToolError::Validation(_)),
        "validation error kind"
    );
    let message = error.to_string();
    assert!(message.contains("exa unavailable"), "{message}");
    assert!(message.contains("deepseek rejected arguments"), "{message}");
}

#[tokio::test]
async fn search_rejects_bad_arguments() {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let tool = WebSearchTool::new(
        vec![Box::new(SearchStub::new("exa", false, calls))],
        CancelToken::new(),
    );
    for args in [json!({}), json!({"query": " "}), json!({"query": 4})] {
        let error = tool
            .execute(args, &(), &|_| {})
            .await
            .err()
            .unwrap_or_else(|| panic!("invalid query must fail"));
        assert!(
            matches!(error, ToolError::Validation(_)),
            "validation failure"
        );
    }
    let output = tool
        .execute(json!({"query": "lemma"}), &(), &|_| {})
        .await
        .unwrap_or_else(|error| panic!("primary search failed: {error}"));
    assert_eq!(output.content, "", "empty results produce empty text");
    assert_eq!(
        output.details,
        Some(json!({"provider": "exa", "results": []})),
        "primary details"
    );
}

#[test]
#[should_panic(expected = "web_search requires a backend")]
fn search_cannot_be_constructed_without_a_backend() {
    let _ = WebSearchTool::new(vec![], CancelToken::new());
}

#[tokio::test]
async fn fetch_falls_back_only_after_an_error_and_formats_titled_and_untitled_pages()
-> Result<(), Box<dyn Error>> {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let tool = WebFetchTool::new(
        vec![
            Box::new(FetchStub {
                name: "exa",
                title: "",
                fail: true,
                validation: false,
                calls: Arc::clone(&calls),
            }),
            Box::new(FetchStub {
                name: "native",
                title: "",
                fail: false,
                validation: false,
                calls: Arc::clone(&calls),
            }),
        ],
        CancelToken::new(),
    );
    assert_eq!(Tool::<()>::spec(&tool).name, "web_fetch", "spec name");

    let untitled = tool
        .execute(json!({"url": "https://example.com"}), &(), &|_| {})
        .await?;

    assert_eq!(untitled.content, "ok", "untitled content");
    assert_eq!(
        untitled.details,
        Some(
            json!({"provider": "native", "url": "https://example.com", "title": "", "content": "ok"})
        ),
        "untitled details"
    );
    assert_eq!(
        *calls.lock().unwrap_or_else(PoisonError::into_inner),
        ["https://example.com", "https://example.com"],
        "fallback calls"
    );

    let primary = WebFetchTool::new(
        vec![Box::new(FetchStub {
            name: "exa",
            title: "Example Title",
            fail: false,
            validation: false,
            calls: Arc::new(Mutex::new(Vec::new())),
        })],
        CancelToken::new(),
    );
    let titled = primary
        .execute(json!({"url": "https://example.com/direct"}), &(), &|_| {})
        .await?;
    assert_eq!(
        titled.content, "Example Title\n\nok",
        "titled content combines title and body"
    );
    assert_eq!(
        titled.details,
        Some(json!({
            "provider": "exa",
            "url": "https://example.com/direct",
            "title": "Example Title",
            "content": "ok"
        })),
        "titled details"
    );
    Ok(())
}

#[tokio::test]
async fn fetch_reports_every_failed_backend_with_the_last_error_kind_and_validates_the_url() {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let tool = WebFetchTool::new(
        vec![
            Box::new(FetchStub {
                name: "native",
                title: "",
                fail: true,
                validation: false,
                calls: Arc::clone(&calls),
            }),
            Box::new(FetchStub {
                name: "exa",
                title: "",
                fail: true,
                validation: false,
                calls,
            }),
        ],
        CancelToken::new(),
    );
    let error = tool
        .execute(json!({"url": "https://example.com"}), &(), &|_| {})
        .await
        .err()
        .unwrap_or_else(|| panic!("every failing backend returns an error"));
    assert!(
        matches!(error, ToolError::Execution(_)),
        "execution error kind"
    );
    let message = error.to_string();
    assert!(message.contains("native unavailable"), "{message}");
    assert!(message.contains("exa unavailable"), "{message}");

    let validating = WebFetchTool::new(
        vec![
            Box::new(FetchStub {
                name: "native",
                title: "",
                fail: true,
                validation: false,
                calls: Arc::new(Mutex::new(Vec::new())),
            }),
            Box::new(FetchStub {
                name: "exa",
                title: "",
                fail: true,
                validation: true,
                calls: Arc::new(Mutex::new(Vec::new())),
            }),
        ],
        CancelToken::new(),
    );
    let error = validating
        .execute(json!({"url": "https://example.com"}), &(), &|_| {})
        .await
        .err()
        .unwrap_or_else(|| panic!("every failing backend returns an error"));
    assert!(
        matches!(error, ToolError::Validation(_)),
        "validation error kind"
    );
    let message = error.to_string();
    assert!(message.contains("native unavailable"), "{message}");
    assert!(message.contains("exa rejected the URL"), "{message}");

    for args in [json!({}), json!({"url": ""}), json!({"url": 7})] {
        let error = tool
            .execute(args, &(), &|_| {})
            .await
            .err()
            .unwrap_or_else(|| panic!("invalid URL must fail"));
        assert!(
            matches!(error, ToolError::Validation(_)),
            "url validation failure"
        );
    }
}

#[test]
#[should_panic(expected = "web_fetch requires a backend")]
fn fetch_cannot_be_constructed_without_a_backend() {
    let _ = WebFetchTool::new(vec![], CancelToken::new());
}

#[tokio::test]
async fn cancelled_web_tools_abort_without_trying_fallback_backends() {
    let search_calls = Arc::new(Mutex::new(Vec::new()));
    let cancel = CancelToken::new();
    cancel.cancel();
    let search_tool = WebSearchTool::new(
        vec![
            Box::new(SearchStub::new("exa", false, Arc::clone(&search_calls))),
            Box::new(SearchStub::new(
                "deepseek",
                false,
                Arc::clone(&search_calls),
            )),
        ],
        cancel.clone(),
    );
    let search_err = search_tool
        .execute(json!({"query": "rust"}), &(), &|_| {})
        .await;
    assert!(search_err.is_err());
    assert!(
        search_calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_empty()
    );

    let fetch_calls = Arc::new(Mutex::new(Vec::new()));
    let fetch_tool = WebFetchTool::new(
        vec![Box::new(FetchStub {
            name: "native",
            title: "t",
            fail: false,
            validation: false,
            calls: Arc::clone(&fetch_calls),
        })],
        cancel,
    );
    let fetch_err = fetch_tool
        .execute(json!({"url": "https://example.com"}), &(), &|_| {})
        .await;
    assert!(fetch_err.is_err());
    assert!(
        fetch_calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_empty()
    );
}
