//! Ordered fallback, argument translation, and validation for web tools.

use std::env;
use std::error::Error;
use std::sync::{Arc, Mutex, PoisonError};

use lemma_engine::model::ToolSpec;
use lemma_engine::tool::{
    BoxToolFuture, CancelToken, LocalExecEnv, Tool, ToolError, WebFetchBackend, WebFetchTool, WebSearchBackend,
    WebSearchTool,
};
use serde_json::{Value, json};

type Calls<T> = Arc<Mutex<Vec<T>>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    Answers,
    Unavailable,
    Rejects,
}

/// Records its calls; translates `count` and `numResults` like the vendor backends.
#[derive(Debug)]
struct SearchStub(&'static str, Outcome, Calls<Value>);

impl WebSearchBackend for SearchStub {
    fn name(&self) -> &'static str {
        self.0
    }

    fn spec(&self) -> ToolSpec {
        let parameters = json!({ "type": "object", "provider": self.0 });
        ToolSpec { name: "web_search".to_owned(), description: format!("{} search schema", self.0), parameters }
    }

    fn search<'exec>(&'exec self, args: Value) -> BoxToolFuture<'exec> {
        Box::pin(async move {
            self.2.lock().unwrap_or_else(PoisonError::into_inner).push(args);
            match self.1 {
                Outcome::Answers => Ok(json!({ "provider": self.0, "results": [] })),
                Outcome::Unavailable => Err(ToolError::Execution(format!("{} unavailable", self.0))),
                Outcome::Rejects => Err(ToolError::Validation(format!("{} rejected arguments", self.0))),
            }
        })
    }

    fn fallback_args(&self, args: &Value) -> Value {
        let mut translated = json!({ "query": args["query"] });
        if let Some(count) = args.get("count").or_else(|| args.get("numResults")) {
            translated[if self.0 == "exa" { "numResults" } else { "count" }] = count.clone();
        }
        translated
    }
}

#[derive(Debug)]
struct FetchStub(&'static str, Outcome, Calls<String>);

impl WebFetchBackend for FetchStub {
    fn name(&self) -> &'static str {
        self.0
    }

    fn fetch<'exec>(&'exec self, url: String) -> BoxToolFuture<'exec> {
        Box::pin(async move {
            self.2.lock().unwrap_or_else(PoisonError::into_inner).push(format!("{} {url}", self.0));
            match self.1 {
                Outcome::Answers => Ok(json!({ "provider": self.0, "url": url, "title": "", "content": "ok" })),
                _ => Err(ToolError::Execution(format!("{} unavailable", self.0))),
            }
        })
    }
}

fn search(backends: &[(&'static str, Outcome)], calls: &Calls<Value>) -> WebSearchTool {
    let backends = backends.iter().map(|&(name, outcome)| -> Box<dyn WebSearchBackend> {
        Box::new(SearchStub(name, outcome, Arc::clone(calls)))
    });
    WebSearchTool::new(backends.collect())
}

fn fetch(backends: &[(&'static str, Outcome)], calls: &Calls<String>) -> WebFetchTool {
    let backends = backends
        .iter()
        .map(|&(name, outcome)| -> Box<dyn WebFetchBackend> { Box::new(FetchStub(name, outcome, Arc::clone(calls))) });
    WebFetchTool::new(backends.collect())
}

fn taken<T>(calls: &Calls<T>) -> Vec<T> {
    calls.lock().unwrap_or_else(PoisonError::into_inner).drain(..).collect()
}

#[tokio::test]
async fn search_offers_the_primary_spec_and_falls_back_with_translated_arguments() -> Result<(), Box<dyn Error>> {
    let calls = Calls::default();
    let tool = Tool::WebSearch(search(&[("deepseek", Outcome::Unavailable), ("exa", Outcome::Answers)], &calls));
    let dir = LocalExecEnv::open(&env::temp_dir(), CancelToken::new()).await?;
    let spec = tool.spec();
    assert_eq!(
        (tool.name(), spec.description.as_str(), &spec.parameters["provider"]),
        ("web_search", "deepseek search schema", &json!("deepseek"))
    );

    let found = tool.execute(json!({ "query": "lemma", "count": 3, "need_content": true }), &dir).await?;
    assert_eq!(found["provider"], "exa");
    let sent =
        [json!({ "query": "lemma", "count": 3, "need_content": true }), json!({ "query": "lemma", "numResults": 3 })];
    assert_eq!(taken(&calls), sent, "the first backend gets the arguments, later ones a translation");

    for (backends, args, expected) in [
        (
            [("deepseek", Outcome::Unavailable), ("exa", Outcome::Unavailable)],
            json!({ "query": "lemma", "count": 2 }),
            "execution error: all search backends failed: deepseek: execution error: deepseek unavailable; exa: execution error: exa unavailable",
        ),
        (
            [("exa", Outcome::Unavailable), ("deepseek", Outcome::Rejects)],
            json!({ "query": "lemma", "numResults": 2 }),
            "validation error: all search backends failed: exa: execution error: exa unavailable; deepseek: validation error: deepseek rejected arguments",
        ),
    ] {
        let failed = search(&backends, &calls).execute(args).await.map_err(|e| e.to_string());
        assert_eq!(failed, Err(expected.to_owned()), "every failure, with the kind of the last");
    }
    Ok(())
}

#[tokio::test]
async fn fetch_falls_back_only_after_an_error_and_returns_the_last_one() -> Result<(), Box<dyn Error>> {
    let calls = Calls::default();
    let fallback = Tool::WebFetch(fetch(&[("exa", Outcome::Unavailable), ("native", Outcome::Answers)], &calls));
    let dir = LocalExecEnv::open(&env::temp_dir(), CancelToken::new()).await?;
    let direct = fetch(&[("exa", Outcome::Answers), ("native", Outcome::Answers)], &calls);
    let failing = fetch(&[("native", Outcome::Unavailable), ("exa", Outcome::Unavailable)], &calls);
    assert_eq!((fallback.name(), fallback.spec().name.as_str()), ("web_fetch", "web_fetch"));

    assert_eq!(fallback.execute(json!({ "url": "https://example.com" }), &dir).await?["provider"], "native");
    assert_eq!(taken(&calls), ["exa https://example.com", "native https://example.com"], "fell back after the error");
    assert_eq!(direct.execute(json!({ "url": "https://example.com/direct" })).await?["provider"], "exa");
    assert_eq!(taken(&calls), ["exa https://example.com/direct"], "no fallback after a success");
    let failed = failing.execute(json!({ "url": "https://example.com" })).await.map_err(|e| e.to_string());
    assert_eq!(failed, Err("execution error: exa unavailable".to_owned()), "the last error");
    Ok(())
}

#[tokio::test]
async fn search_queries_and_fetch_urls_must_be_nonempty_strings() -> Result<(), Box<dyn Error>> {
    let search = search(&[("exa", Outcome::Answers)], &Calls::default());
    let fetch = fetch(&[("native", Outcome::Answers)], &Calls::default());
    for args in [json!({}), json!({ "query": " " }), json!({ "query": 4 })] {
        let rejected = search.execute(args.clone()).await.map_err(|e| e.to_string());
        assert_eq!(rejected, Err("validation error: query must be a nonempty string".to_owned()), "{args}");
    }
    for args in [json!({}), json!({ "url": "" }), json!({ "url": 7 })] {
        let rejected = fetch.execute(args.clone()).await.map_err(|e| e.to_string());
        assert_eq!(rejected, Err("validation error: url must be a nonempty string".to_owned()), "{args}");
    }
    assert_eq!(search.execute(json!({ "query": "lemma" })).await?["provider"], "exa", "a valid query runs");
    Ok(())
}

#[test]
#[should_panic(expected = "web_search requires a backend")]
fn search_cannot_be_constructed_without_a_backend() {
    let _ = WebSearchTool::new(Vec::new());
}

#[test]
#[should_panic(expected = "web_fetch requires a backend")]
fn fetch_cannot_be_constructed_without_a_backend() {
    let _ = WebFetchTool::new(Vec::new());
}
