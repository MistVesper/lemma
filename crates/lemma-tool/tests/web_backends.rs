//! Web backend requests, normalized responses, and HTML extraction.

use std::collections::VecDeque;
use std::error::Error;
use std::future::pending;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use bytes::Bytes;
use futures::stream;
use lemma_core::{Failure, FailureReason};
use lemma_http::{
    BoxResponse, ByteStream, FakeTransport, HttpTransport, Revalidated, TransportError,
};
use lemma_tool::{
    DeepSeekWebBackend, ExaWebBackend, NativeWebBackend, Tool, ToolError, WebFetchBackend,
    WebSearchBackend, WebSearchTool,
};
use lemma_workspace::CancelToken;
use serde_json::{Value, json};

#[derive(Debug, Clone, PartialEq)]
struct Sent {
    url: String,
    headers: Vec<(String, String)>,
    body: Option<Value>,
}

type PostChunks = Vec<Result<String, String>>;
type PostResponse = Result<PostChunks, Failure>;

#[derive(Debug, Clone, Default)]
struct ScriptedTransport {
    posts: Arc<Mutex<VecDeque<PostResponse>>>,
    texts: Arc<Mutex<VecDeque<Result<String, Failure>>>>,
    sent: Arc<Mutex<Vec<Sent>>>,
}

fn upstream(detail: &str) -> Failure {
    Failure::new(FailureReason::ProviderFailure, detail.to_owned())
}

impl ScriptedTransport {
    fn posting(response: &Value) -> Self {
        let transport = Self::default();
        transport.push_post(response);
        transport
    }

    fn push_post(&self, response: &Value) {
        lock(&self.posts).push_back(Ok(vec![Ok(response.to_string())]));
    }

    fn push_post_error(&self, message: &str) {
        lock(&self.posts).push_back(Err(upstream(message)));
    }

    fn getting(text: Result<&str, &str>) -> Self {
        let transport = Self::default();
        lock(&transport.texts).push_back(text.map(str::to_owned).map_err(upstream));
        transport
    }

    fn sent(&self) -> Vec<Sent> {
        lock(&self.sent).clone()
    }
}

impl FakeTransport for ScriptedTransport {
    fn post_stream(
        &self,
        url: String,
        headers: Vec<(String, String)>,
        body: Bytes,
    ) -> BoxResponse<'_, ByteStream> {
        Box::pin(async move {
            lock(&self.sent).push(Sent {
                url,
                headers,
                body: serde_json::from_slice(&body).ok(),
            });
            let chunks = lock(&self.posts)
                .pop_front()
                .unwrap_or_else(|| Err(upstream("no scripted POST response")))
                .map_err(TransportError::Classified)?;
            let chunks = chunks.into_iter().map(|chunk| {
                chunk
                    .map(Bytes::from)
                    .map_err(|detail| Failure::new(FailureReason::ReplyInterrupted, detail))
            });
            let body: ByteStream = Box::pin(stream::iter(chunks));
            Ok(body)
        })
    }

    fn get_json(&self, _url: String, _headers: Vec<(String, String)>) -> BoxResponse<'_, Value> {
        Box::pin(async move { Err(TransportError::Classified(upstream("unexpected JSON GET"))) })
    }

    fn get_bytes(
        &self,
        url: String,
        headers: Vec<(String, String)>,
        max_bytes: usize,
    ) -> BoxResponse<'_, Bytes> {
        Box::pin(async move {
            lock(&self.sent).push(Sent {
                url,
                headers,
                body: None,
            });
            let text = lock(&self.texts)
                .pop_front()
                .unwrap_or_else(|| Err(upstream("no scripted text response")))
                .map_err(TransportError::Classified)?;
            if text.len() > max_bytes {
                return Err(TransportError::Classified(upstream(&format!(
                    "response exceeds {max_bytes}-byte limit"
                ))));
            }
            Ok(Bytes::from(text))
        })
    }

    fn get_revalidated(
        &self,
        _url: String,
        _headers: Vec<(String, String)>,
        _max_bytes: usize,
        _etag: Option<String>,
    ) -> BoxResponse<'_, Revalidated> {
        Box::pin(async move {
            Err(TransportError::Classified(upstream(
                "unexpected conditional GET",
            )))
        })
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Debug, Clone)]
struct HangingTransport;

impl FakeTransport for HangingTransport {
    fn post_stream(
        &self,
        _url: String,
        _headers: Vec<(String, String)>,
        _body: Bytes,
    ) -> BoxResponse<'_, ByteStream> {
        Box::pin(async move { pending().await })
    }

    fn get_json(&self, _url: String, _headers: Vec<(String, String)>) -> BoxResponse<'_, Value> {
        Box::pin(async move { pending().await })
    }

    fn get_bytes(
        &self,
        _url: String,
        _headers: Vec<(String, String)>,
        _max_bytes: usize,
    ) -> BoxResponse<'_, Bytes> {
        Box::pin(async move { pending().await })
    }

    fn get_revalidated(
        &self,
        _url: String,
        _headers: Vec<(String, String)>,
        _max_bytes: usize,
        _etag: Option<String>,
    ) -> BoxResponse<'_, Revalidated> {
        Box::pin(async move { pending().await })
    }
}

fn exa(transport: ScriptedTransport) -> ExaWebBackend {
    ExaWebBackend::new(
        "https://exa.example/".to_owned(),
        "exa-key".to_owned(),
        HttpTransport::fake(transport),
    )
}

fn deepseek(transport: ScriptedTransport) -> DeepSeekWebBackend {
    DeepSeekWebBackend::new(
        "https://deepseek.example/".to_owned(),
        "deepseek-key".to_owned(),
        HttpTransport::fake(transport),
    )
}

#[tokio::test]
async fn exa_search_applies_defaults_and_normalizes_highlights() -> Result<(), Box<dyn Error>> {
    let transport = ScriptedTransport::posting(&json!({
        "results": [{
            "title": "Lemma",
            "url": "https://example.com/lemma",
            "publishedDate": "2026-11-01",
            "highlights": ["first", "second"]
        }]
    }));
    let backend = exa(transport.clone());
    assert_eq!(WebSearchBackend::name(&backend), "exa");
    assert_eq!(WebFetchBackend::name(&backend), "exa");
    assert_eq!(
        backend.spec().parameters["properties"]["numResults"]["maximum"],
        100
    );
    assert_eq!(
        backend.fallback_args(&json!({"query": "lemma", "count": 4, "localization": "en-US"})),
        json!({"query": "lemma", "numResults": 4})
    );
    assert_eq!(
        backend.fallback_args(&json!({"query": "lemma"})),
        json!({"query": "lemma"}),
        "no count to translate"
    );

    let cancel = CancelToken::new();
    let result = backend.search(json!({"query": "lemma"}), &cancel).await?;

    assert_eq!(
        result,
        json!({"provider": "exa", "results": [{
            "title": "Lemma",
            "url": "https://example.com/lemma",
            "date": "2026-11-01",
            "text": "first\nsecond"
        }]})
    );
    assert_eq!(
        transport.sent(),
        [Sent {
            url: "https://exa.example/search".to_owned(),
            headers: vec![("x-api-key".to_owned(), "exa-key".to_owned())],
            body: Some(json!({
                "query": "lemma",
                "type": "auto",
                "contents": {"highlights": true}
            })),
        }]
    );
    Ok(())
}

#[tokio::test]
async fn deepseek_search_forwards_its_full_parameters() -> Result<(), Box<dyn Error>> {
    let transport = ScriptedTransport::posting(&json!({
        "results": [{"title": "Lemma", "url": "https://example.com", "date": null, "summary": "summary"}]
    }));
    let backend = deepseek(transport.clone());
    assert_eq!(WebSearchBackend::name(&backend), "deepseek");
    assert_eq!(WebFetchBackend::name(&backend), "deepseek");
    assert_eq!(
        backend.spec().parameters["properties"]["count"]["maximum"],
        50
    );
    assert_eq!(
        backend.fallback_args(&json!({"query": "lemma", "numResults": 7, "contents": {}})),
        json!({"query": "lemma", "count": 7})
    );
    assert_eq!(
        backend.fallback_args(&json!({"query": "lemma"})),
        json!({"query": "lemma"}),
        "no numResults to translate"
    );
    let args = json!({
        "query": "lemma",
        "count": 7,
        "ori_question": "What is Lemma?",
        "localization": "en-US"
    });

    let cancel = CancelToken::new();
    let result = backend.search(args.clone(), &cancel).await?;

    assert_eq!(result["results"][0]["text"], "summary");
    assert_eq!(result["results"][0]["date"], Value::Null);
    assert_eq!(transport.sent()[0].body, Some(args));
    assert_eq!(
        transport.sent()[0].headers,
        [("authorization".to_owned(), "Bearer deepseek-key".to_owned())]
    );
    assert_eq!(
        transport.sent()[0].url,
        "https://deepseek.example/v1/tools/search"
    );
    Ok(())
}

#[tokio::test]
async fn a_search_backend_refuses_arguments_without_a_query_before_sending() {
    let transport = ScriptedTransport::default();
    let http = HttpTransport::fake(transport.clone());
    let (url, key) = ("https://search.example.com", "key");
    let exa = ExaWebBackend::new(url.to_owned(), key.to_owned(), http.clone());
    let deepseek = DeepSeekWebBackend::new(url.to_owned(), key.to_owned(), http);
    let backends: [&dyn WebSearchBackend; 2] = [&exa, &deepseek];
    for backend in backends {
        for args in [
            json!(null),
            json!("lemma"),
            json!(["lemma"]),
            json!({}),
            json!({ "query": null }),
            json!({ "query": 1 }),
            json!({ "query": " \t" }),
        ] {
            let result = backend.search(args.clone(), &CancelToken::new()).await;
            assert!(
                matches!(result, Err(ToolError::Validation(_))),
                "{} accepted {args}: {result:?}",
                backend.name()
            );
        }
    }
    assert_eq!(transport.sent(), []);
}

#[tokio::test]
async fn concrete_search_fallback_translates_exa_arguments_for_deepseek()
-> Result<(), Box<dyn Error>> {
    let transport = ScriptedTransport::default();
    transport.push_post_error("Exa unavailable");
    transport.push_post(&json!({"results": []}));
    let tool = WebSearchTool::new(
        vec![
            Box::new(exa(transport.clone())),
            Box::new(deepseek(transport.clone())),
        ],
        CancelToken::new(),
    );
    let args = json!({
        "query": "lemma",
        "numResults": 2,
        "type": "deep",
        "contents": {"text": true}
    });

    let result = tool.execute(args.clone(), &(), &|_| {}).await?;

    assert_eq!(
        result.details.as_ref().map(|d| &d["provider"]),
        Some(&json!("deepseek")),
        "fallback provider details"
    );
    let sent = transport.sent();
    assert_eq!(sent[0].body, Some(args));
    assert_eq!(sent[1].body, Some(json!({"query": "lemma", "count": 2})));
    Ok(())
}

#[tokio::test]
async fn concrete_search_fallback_translates_deepseek_arguments_for_exa()
-> Result<(), Box<dyn Error>> {
    let transport = ScriptedTransport::default();
    transport.push_post_error("DeepSeek unavailable");
    transport.push_post(&json!({"results": []}));
    let tool = WebSearchTool::new(
        vec![
            Box::new(deepseek(transport.clone())),
            Box::new(exa(transport.clone())),
        ],
        CancelToken::new(),
    );
    let args = json!({
        "query": "lemma",
        "count": 3,
        "freshness": "week"
    });

    let result = tool.execute(args.clone(), &(), &|_| {}).await?;

    assert_eq!(
        result.details.as_ref().map(|d| &d["provider"]),
        Some(&json!("exa")),
        "fallback provider details"
    );
    let sent = transport.sent();
    assert_eq!(sent[0].body, Some(args));
    assert_eq!(
        sent[1].body,
        Some(json!({
            "query": "lemma",
            "numResults": 3,
            "type": "auto",
            "contents": {"highlights": true}
        }))
    );
    Ok(())
}

#[tokio::test]
async fn exa_and_deepseek_fetch_normalize_markdown() -> Result<(), Box<dyn Error>> {
    let exa_transport = ScriptedTransport::posting(&json!({
        "results": [{"title": "Exa page", "url": "https://example.com/exa", "text": "exa text"}],
        "statuses": [{"status": "success", "error": null}]
    }));
    let cancel = CancelToken::new();
    let exa_result = exa(exa_transport.clone())
        .fetch("https://example.com/exa".to_owned(), &cancel)
        .await?;
    assert_eq!(
        exa_result,
        json!({"provider": "exa", "url": "https://example.com/exa", "title": "Exa page", "content": "exa text"})
    );
    assert_eq!(
        exa_transport.sent()[0].body,
        Some(json!({"ids": ["https://example.com/exa"], "text": {}}))
    );

    let deepseek_transport =
        ScriptedTransport::posting(&json!({"title": "Deep page", "content": "markdown"}));
    let deepseek_result = deepseek(deepseek_transport.clone())
        .fetch("https://example.com/deep".to_owned(), &cancel)
        .await?;
    assert_eq!(
        deepseek_result,
        json!({"provider": "deepseek", "url": "https://example.com/deep", "title": "Deep page", "content": "markdown"})
    );
    assert_eq!(
        deepseek_transport.sent()[0].url,
        "https://deepseek.example/v1/tools/fetch"
    );
    Ok(())
}

#[tokio::test]
async fn exa_fetch_rejects_error_statuses_and_missing_content() {
    let status_transport = ScriptedTransport::posting(&json!({
        "results": [],
        "statuses": [{"status": "error", "error": {"message": "not found"}}]
    }));
    let cancel = CancelToken::new();
    let error = exa(status_transport)
        .fetch("https://example.com/missing".to_owned(), &cancel)
        .await
        .err()
        .unwrap_or_else(|| panic!("error status fails"));
    assert!(error.to_string().contains("not found"), "{error}");

    let bare_status_transport = ScriptedTransport::posting(
        &json!({"results": [], "statuses": [{"status": "error", "error": null}]}),
    );
    let error = exa(bare_status_transport)
        .fetch("https://example.com/error".to_owned(), &cancel)
        .await
        .err()
        .unwrap_or_else(|| panic!("bare error status fails"));
    assert!(error.to_string().contains("\"error\""), "{error}");

    let empty_transport = ScriptedTransport::posting(&json!({
        "results": [{"title": null, "url": null, "text": ""}]
    }));
    let error = exa(empty_transport)
        .fetch("https://example.com/empty".to_owned(), &cancel)
        .await
        .err()
        .unwrap_or_else(|| panic!("empty text fails"));
    assert!(error.to_string().contains("empty content"), "{error}");

    let missing_transport = ScriptedTransport::posting(&json!({"results": []}));
    let error = exa(missing_transport)
        .fetch("https://example.com/none".to_owned(), &cancel)
        .await
        .err()
        .unwrap_or_else(|| panic!("missing result fails"));
    assert!(error.to_string().contains("no result"), "{error}");
}

#[tokio::test]
async fn malformed_web_responses_are_execution_errors() {
    let cancel = CancelToken::new();
    let invalid_json = ScriptedTransport::default();
    lock(&invalid_json.posts).push_back(Ok(vec![Ok("not json".to_owned())]));
    let error = exa(invalid_json)
        .search(json!({"query": "lemma"}), &cancel)
        .await
        .err()
        .unwrap_or_else(|| panic!("invalid JSON fails"));
    assert!(error.to_string().contains("bad web response"), "{error}");

    let invalid_schema = ScriptedTransport::posting(&json!({"unexpected": true}));
    let error = deepseek(invalid_schema)
        .fetch("https://example.com".to_owned(), &cancel)
        .await
        .err()
        .unwrap_or_else(|| panic!("invalid schema fails"));
    assert!(
        error.to_string().contains("bad DeepSeek fetch response"),
        "{error}"
    );

    let invalid_exa_search = ScriptedTransport::posting(&json!({"results": [{"url": 1}]}));
    let error = exa(invalid_exa_search)
        .search(json!({"query": "lemma"}), &cancel)
        .await
        .err()
        .unwrap_or_else(|| panic!("invalid Exa search schema fails"));
    assert!(
        error.to_string().contains("bad Exa search response"),
        "{error}"
    );

    let invalid_exa_fetch = ScriptedTransport::posting(&json!({"results": "wrong"}));
    let error = exa(invalid_exa_fetch)
        .fetch("https://example.com".to_owned(), &cancel)
        .await
        .err()
        .unwrap_or_else(|| panic!("invalid Exa fetch schema fails"));
    assert!(
        error.to_string().contains("bad Exa fetch response"),
        "{error}"
    );

    let invalid_deepseek_search = ScriptedTransport::posting(&json!({"results": [{"title": 1}]}));
    let error = deepseek(invalid_deepseek_search)
        .search(json!({"query": "lemma"}), &cancel)
        .await
        .err()
        .unwrap_or_else(|| panic!("invalid DeepSeek search schema fails"));
    assert!(
        error.to_string().contains("bad DeepSeek search response"),
        "{error}"
    );

    let interrupted = ScriptedTransport::default();
    lock(&interrupted.posts).push_back(Ok(vec![Err("connection lost".to_owned())]));
    let error = exa(interrupted)
        .search(json!({"query": "lemma"}), &cancel)
        .await
        .err()
        .unwrap_or_else(|| panic!("stream failure fails"));
    assert!(error.to_string().contains("connection lost"), "{error}");
}

#[tokio::test(start_paused = true)]
async fn a_hanging_web_post_times_out_after_sixty_seconds() {
    let backend = ExaWebBackend::new(
        "https://exa.example".to_owned(),
        "key".to_owned(),
        HttpTransport::fake(HangingTransport),
    );

    let cancel = CancelToken::new();
    let result = backend.search(json!({"query": "lemma"}), &cancel).await;

    let error = result
        .err()
        .unwrap_or_else(|| panic!("hanging POST must time out"));
    assert!(
        error.to_string().contains("timed out after 60 seconds"),
        "{error}"
    );
}

#[tokio::test]
async fn native_fetch_extracts_text_without_navigation_or_script() -> Result<(), Box<dyn Error>> {
    let transport = ScriptedTransport::getting(Ok(
        r#"<html><head><title>A &amp; B</title><style>hidden</style></head>
        <body><nav>Menu</nav><script>alert('hidden')</script><!-- hidden -->
        <main><h1>Heading</h1><p>Hello&nbsp;<b>world</b> &lt;3 &#33;</p>
        <div>Next<br>line &unknown;</div></main></body></html>"#,
    ));
    let backend = NativeWebBackend::new(HttpTransport::fake(transport.clone()));

    let cancel = CancelToken::new();
    let result = backend
        .fetch("https://example.com/page".to_owned(), &cancel)
        .await?;

    assert_eq!(
        result,
        json!({
            "provider": "native",
            "url": "https://example.com/page",
            "title": "A & B",
            "content": "Heading Hello world <3 ! Next line &unknown;"
        })
    );
    assert_eq!(transport.sent()[0].headers, Vec::<(String, String)>::new());
    assert_eq!(transport.sent()[0].body, None);

    let empty = NativeWebBackend::new(HttpTransport::fake(ScriptedTransport::getting(Ok(
        "<p>plain</p>",
    ))))
    .fetch("https://example.com/plain".to_owned(), &cancel)
    .await?;
    assert_eq!(empty["title"], "");
    assert_eq!(empty["content"], "plain");

    let error = NativeWebBackend::new(HttpTransport::fake(ScriptedTransport::getting(Err(
        "GET failed",
    ))))
    .fetch("https://example.com/error".to_owned(), &cancel)
    .await
    .err()
    .unwrap_or_else(|| panic!("GET failure fails"));
    assert!(error.to_string().contains("GET failed"), "{error}");
    Ok(())
}

#[tokio::test]
async fn native_fetch_handles_html5_attributes_suppressed_elements_size_limit_and_cancellation()
-> Result<(), Box<dyn Error>> {
    let cancel = CancelToken::new();
    let cases = [
        (
            r#"<div data-cmp="a > b">Visible</div><noscript>fallback</noscript><svg><text>vec</text></svg><template><p>tpl</p></template>"#,
            "",
            "Visible",
        ),
        ("<p>shown</p><!-- unclosed comment", "", "shown"),
        ("<p>shown</p><", "", "shown <"),
        ("<title", "", ""),
        ("<p>A & B</p>", "", "A & B"),
        ("<p>&apos; &gt; &quot; &#x41; &#X42;</p>", "", "' > \" A B"),
    ];
    for (html, title, content) in cases {
        let result =
            NativeWebBackend::new(HttpTransport::fake(ScriptedTransport::getting(Ok(html))))
                .fetch("https://example.com/malformed".to_owned(), &cancel)
                .await?;
        assert_eq!(result["title"], title, "title for {html}");
        assert_eq!(result["content"], content, "content for {html}");
    }

    let oversized = "x".repeat(4 * 1024 * 1024 + 1);
    let too_large = NativeWebBackend::new(HttpTransport::fake(ScriptedTransport::getting(Ok(
        &oversized,
    ))))
    .fetch("https://example.com/huge".to_owned(), &cancel)
    .await;
    assert!(
        too_large
            .err()
            .is_some_and(|e| e.to_string().contains("exceeds")),
        "4 MB limit enforced"
    );

    let aborted_token = CancelToken::new();
    aborted_token.cancel();
    let aborted_fetch = NativeWebBackend::new(HttpTransport::fake(HangingTransport))
        .fetch("https://example.com/hang".to_owned(), &aborted_token)
        .await;
    assert!(
        aborted_fetch
            .err()
            .is_some_and(|e| e.to_string().contains("aborted"))
    );

    let aborted_post = ExaWebBackend::new(
        "https://exa.example".to_owned(),
        "key".to_owned(),
        HttpTransport::fake(HangingTransport),
    )
    .search(json!({"query": "lemma"}), &aborted_token)
    .await;
    assert!(
        aborted_post
            .err()
            .is_some_and(|e| e.to_string().contains("aborted"))
    );
    Ok(())
}

#[tokio::test]
async fn a_backend_failure_masks_the_key_and_stays_within_the_detail_limit()
-> Result<(), Box<dyn Error>> {
    let transport = ScriptedTransport::default();
    transport.push_post_error(&format!("exa-key rejected: {}", "x".repeat(16 * 1024)));

    let error = exa(transport)
        .search(json!({"query": "lemma"}), &CancelToken::new())
        .await
        .err()
        .ok_or("the search succeeded")?;

    let ToolError::Execution(text) = error else {
        return Err("the failure is an execution error".into());
    };
    assert!(!text.contains("exa-key"), "the key is masked: {text}");
    assert!(text.contains("***"), "masked key: {text}");
    assert!(
        text.len() <= 8192,
        "within the detail limit: {} bytes",
        text.len()
    );
    Ok(())
}
