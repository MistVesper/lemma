//! Web backend requests, normalized results, failures, and HTML extraction.

use lemma_engine::adapter::{DeepSeekWebBackend, ExaWebBackend, NativeWebBackend};
use lemma_engine::tool::{Tool, ToolError, WebFetchBackend, WebSearchBackend, WebSearchTool};
use serde_json::{Value, json};

use super::scripted_transport::{Reply, ScriptedTransport, Sent};

fn exa(transport: &ScriptedTransport) -> ExaWebBackend<ScriptedTransport> {
    ExaWebBackend::new("https://exa.example/".to_owned(), "exa-key".to_owned(), transport.clone())
}

fn deepseek(transport: &ScriptedTransport) -> DeepSeekWebBackend<ScriptedTransport> {
    DeepSeekWebBackend::new("https://deepseek.example/".to_owned(), "deepseek-key".to_owned(), transport.clone())
}

fn post(url: &str, header: (&str, &str), body: Value) -> Sent {
    Sent { url: url.to_owned(), headers: vec![(header.0.to_owned(), header.1.to_owned())], body: Some(body) }
}

#[tokio::test]
async fn exa_search_applies_defaults_and_normalizes_highlights() {
    let transport = ScriptedTransport::new([Reply::body(&json!({"results": [{
        "title": "Lemma", "url": "https://example.com/lemma", "publishedDate": "2026-11-01", "highlights": ["first", "second"]
    }]}))]);
    let backend = exa(&transport);
    assert_eq!((WebSearchBackend::name(&backend), WebFetchBackend::name(&backend)), ("exa", "exa"));
    assert_eq!(backend.spec().parameters["properties"]["numResults"]["maximum"], 100);
    let translated = backend.fallback_args(&json!({"query": "lemma", "count": 4, "localization": "en-US"}));
    assert_eq!(translated, json!({"query": "lemma", "numResults": 4}));
    assert_eq!(backend.fallback_args(&json!({"query": "lemma"})), json!({"query": "lemma"}));

    let result = backend.search(json!({"query": "lemma"})).await.unwrap();

    let normalized =
        json!({"title": "Lemma", "url": "https://example.com/lemma", "date": "2026-11-01", "text": "first\nsecond"});
    assert_eq!(result, json!({"provider": "exa", "results": [normalized]}));
    let body = json!({"query": "lemma", "type": "auto", "contents": {"highlights": true}});
    assert_eq!(transport.sent(), [post("https://exa.example/search", ("x-api-key", "exa-key"), body)]);
}

#[tokio::test]
async fn deepseek_search_forwards_its_full_parameters() {
    let transport = ScriptedTransport::new([Reply::body(&json!({"results": [
        {"title": "Lemma", "url": "https://example.com", "date": null, "summary": "summary"}
    ]}))]);
    let backend = deepseek(&transport);
    assert_eq!((WebSearchBackend::name(&backend), WebFetchBackend::name(&backend)), ("deepseek", "deepseek"));
    assert_eq!(backend.spec().parameters["properties"]["count"]["maximum"], 50);
    let translated = backend.fallback_args(&json!({"query": "lemma", "numResults": 7, "contents": {}}));
    assert_eq!(translated, json!({"query": "lemma", "count": 7}));
    assert_eq!(backend.fallback_args(&json!({"query": "lemma"})), json!({"query": "lemma"}));
    let args = json!({"query": "lemma", "count": 7, "ori_question": "What is Lemma?", "localization": "en-US"});

    let result = backend.search(args.clone()).await.unwrap();

    let normalized = json!({"title": "Lemma", "url": "https://example.com", "date": null, "text": "summary"});
    assert_eq!(result, json!({"provider": "deepseek", "results": [normalized]}));
    let header = ("authorization", "Bearer deepseek-key");
    assert_eq!(transport.sent(), [post("https://deepseek.example/v1/tools/search", header, args)]);
}

#[tokio::test]
async fn search_fallback_translates_arguments_for_the_next_backend() {
    let cases = [
        (
            true,
            json!({"query": "lemma", "numResults": 2, "type": "deep", "contents": {"text": true}}),
            json!({"query": "lemma", "count": 2}),
            "deepseek",
        ),
        (
            false,
            json!({"query": "lemma", "count": 3, "freshness": "week"}),
            json!({"query": "lemma", "numResults": 3, "type": "auto", "contents": {"highlights": true}}),
            "exa",
        ),
    ];
    for (exa_first, args, translated, provider) in cases {
        let transport =
            ScriptedTransport::new([Reply::Refused("unavailable".to_owned()), Reply::body(&json!({"results": []}))]);
        let mut backends: Vec<Box<dyn WebSearchBackend>> =
            vec![Box::new(exa(&transport)), Box::new(deepseek(&transport))];
        if !exa_first {
            backends.reverse();
        }

        let result = WebSearchTool::new(backends).execute(args.clone(), &()).await.unwrap();

        assert_eq!(result["provider"], provider);
        let bodies: Vec<_> = transport.sent().into_iter().map(|sent| sent.body).collect();
        assert_eq!(bodies, [Some(args), Some(translated)], "{provider} fallback");
    }
}

#[tokio::test]
async fn exa_and_deepseek_fetch_normalize_pages() {
    let exa_transport = ScriptedTransport::new([Reply::body(&json!({
        "results": [{"title": "Exa page", "url": "https://example.com/exa", "text": "exa text"}],
        "statuses": [{"status": "success", "error": null}]
    }))]);
    let deepseek_transport =
        ScriptedTransport::new([Reply::body(&json!({"title": "Deep page", "content": "markdown"}))]);

    let exa_page = exa(&exa_transport).fetch("https://example.com/exa".to_owned()).await.unwrap();
    let deepseek_page = deepseek(&deepseek_transport).fetch("https://example.com/deep".to_owned()).await.unwrap();

    let exa_body = json!({"ids": ["https://example.com/exa"], "text": {}});
    assert_eq!(exa_transport.sent(), [post("https://exa.example/contents", ("x-api-key", "exa-key"), exa_body)]);
    assert_eq!(
        exa_page,
        json!({"provider": "exa", "url": "https://example.com/exa", "title": "Exa page", "content": "exa text"})
    );
    let deepseek_body = json!({"url": "https://example.com/deep"});
    let header = ("authorization", "Bearer deepseek-key");
    assert_eq!(deepseek_transport.sent(), [post("https://deepseek.example/v1/tools/fetch", header, deepseek_body)]);
    assert_eq!(
        deepseek_page,
        json!({"provider": "deepseek", "url": "https://example.com/deep", "title": "Deep page", "content": "markdown"})
    );
}

#[derive(Debug, Clone, Copy)]
enum Call {
    ExaSearch,
    ExaFetch,
    DeepSeekSearch,
    DeepSeekFetch,
    NativeFetch,
}

async fn call(call: Call, reply: Reply) -> Result<Value, ToolError> {
    let transport = ScriptedTransport::new([reply]);
    let url = "https://example.com/page".to_owned();
    match call {
        Call::ExaSearch => exa(&transport).search(json!({"query": "lemma"})).await,
        Call::ExaFetch => exa(&transport).fetch(url).await,
        Call::DeepSeekSearch => deepseek(&transport).search(json!({"query": "lemma"})).await,
        Call::DeepSeekFetch => deepseek(&transport).fetch(url).await,
        Call::NativeFetch => NativeWebBackend::new(transport).fetch(url).await,
    }
}

#[tokio::test(start_paused = true)]
async fn web_failures_are_execution_errors() {
    let cases = [
        (
            Call::ExaFetch,
            Reply::body(&json!({"results": [], "statuses": [{"status": "error", "error": {"message": "not found"}}]})),
            r#"execution error: Exa fetch failed: {"message":"not found"}"#,
        ),
        (
            Call::ExaFetch,
            Reply::body(&json!({"results": [], "statuses": [{"status": "error", "error": null}]})),
            r#"execution error: Exa fetch failed: "error""#,
        ),
        (
            Call::ExaFetch,
            Reply::body(&json!({"results": [{"title": null, "url": null, "text": ""}]})),
            "execution error: Exa fetch returned empty content",
        ),
        (Call::ExaFetch, Reply::body(&json!({"results": []})), "execution error: Exa fetch returned no result"),
        (Call::ExaSearch, Reply::body("not json"), "execution error: bad web response: "),
        (Call::ExaSearch, Reply::body(&json!({"results": [{"url": 1}]})), "execution error: bad Exa search response: "),
        (Call::ExaFetch, Reply::body(&json!({"results": "wrong"})), "execution error: bad Exa fetch response: "),
        (
            Call::DeepSeekSearch,
            Reply::body(&json!({"results": [{"title": 1}]})),
            "execution error: bad DeepSeek search response: ",
        ),
        (
            Call::DeepSeekFetch,
            Reply::body(&json!({"unexpected": true})),
            "execution error: bad DeepSeek fetch response: ",
        ),
        (Call::ExaSearch, Reply::Chunks(vec![Err("connection lost".to_owned())]), "execution error: connection lost"),
        (Call::ExaSearch, Reply::Hang, "execution error: web request timed out after 60 seconds"),
        (Call::NativeFetch, Reply::Refused("GET failed".to_owned()), "execution error: GET failed"),
    ];
    for (kind, reply, expected) in cases {
        let error = call(kind, reply).await.unwrap_err().to_string();
        assert!(error.starts_with(expected), "{kind:?}: {error}");
    }
}

#[tokio::test]
async fn native_fetch_extracts_page_text() {
    let page = r#"<html><head><title>A &amp; B</title><style>hidden</style></head>
        <body><nav>Menu</nav><script>alert('hidden')</script><!-- hidden -->
        <main><h1>Heading</h1><p>Hello&nbsp;<b>world</b> &lt;3 &#33;</p>
        <div>Next<br>line &unknown;</div></main></body></html>"#;
    let cases = [
        (page, "A & B", "Heading Hello world <3 ! Next line &unknown;"),
        ("<p>plain</p>", "", "plain"),
        ("<p>shown</p><!--", "", "shown <!--"),
        ("<p>shown</p><", "", "shown <"),
        ("<title", "", "<title"),
        ("<title>x<p>body</p>", "", ""),
        ("<p>A & B</p>", "", "A & B"),
        ("<p>&apos; &gt; &quot; &#x41; &#X42;</p>", "", "' > \" A B"),
    ];
    for (html, title, content) in cases {
        let transport = ScriptedTransport::new([Reply::body(html)]);
        let url = "https://example.com/page";

        let result = NativeWebBackend::new(transport.clone()).fetch(url.to_owned()).await.unwrap();

        assert_eq!(result, json!({"provider": "native", "url": url, "title": title, "content": content}), "{html}");
        assert_eq!(transport.sent(), [Sent { url: url.to_owned(), headers: Vec::new(), body: None }], "plain GET");
    }
}
