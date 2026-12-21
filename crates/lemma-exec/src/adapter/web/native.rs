use std::fmt::Debug;

use scraper::{Html, Node, Selector};
use serde_json::json;

use crate::adapter::http_transport::HttpTransport;
use crate::adapter::redactor::Redactor;
use crate::tool::{BoxWebFuture, CancelToken, ToolError, WebFetchBackend};

const MAX_HTML_BYTES: usize = 4 * 1024 * 1024;

/// Native fetch using a capped GET and HTML5 DOM text extraction.
#[derive(Debug, Clone)]
pub struct NativeWebBackend<T> {
    transport: T,
}

impl<T: HttpTransport> NativeWebBackend<T> {
    /// Creates a native backend over `transport`.
    #[must_use]
    pub fn new(transport: T) -> Self {
        Self { transport }
    }
}

impl<T: HttpTransport + Debug> WebFetchBackend for NativeWebBackend<T> {
    fn name(&self) -> &'static str {
        "native"
    }

    fn fetch<'exec>(&'exec self, url: String, cancel: &'exec CancelToken) -> BoxWebFuture<'exec> {
        Box::pin(async move {
            let redactor = Redactor::new(&url, "");
            let raw = tokio::select! {
                biased;
                () = cancel.cancelled() => return Err(ToolError::Execution("aborted".to_owned())),
                res = self.transport.get_bytes(url.clone(), Vec::new(), MAX_HTML_BYTES) => {
                    res.map_err(|error| ToolError::Execution(redactor.apply_text(&error.to_string())))?
                }
            };
            let html = String::from_utf8_lossy(&raw);
            let (title, content) = extract_html(&html);
            Ok(json!({
                "provider": self.name(),
                "url": url,
                "title": title,
                "content": content,
            }))
        })
    }
}

fn extract_html(html: &str) -> (String, String) {
    let document = Html::parse_document(html);
    let title = Selector::parse("title")
        .ok()
        .and_then(|sel| document.select(&sel).next())
        .map_or_default(|el| normalize(&el.text().collect::<String>()));
    let mut raw = String::new();
    let mut stack = vec![Some(document.tree.root())];
    while let Some(step) = stack.pop() {
        let Some(node) = step else {
            raw.push(' ');
            continue;
        };
        match node.value() {
            Node::Text(text) => raw.push_str(text.as_ref()),
            Node::Element(el) => {
                let tag = el.name();
                if is_suppressed_tag(tag) {
                    continue;
                }
                let block = is_block_tag(tag);
                if block {
                    raw.push(' ');
                    stack.push(None);
                }
                let children: Vec<_> = node.children().collect();
                for child in children.into_iter().rev() {
                    stack.push(Some(child));
                }
            }
            Node::Document | Node::Fragment => {
                let children: Vec<_> = node.children().collect();
                for child in children.into_iter().rev() {
                    stack.push(Some(child));
                }
            }
            _ => {}
        }
    }
    (title, normalize(&raw))
}

fn is_suppressed_tag(name: &str) -> bool {
    matches!(
        name,
        "nav" | "noscript" | "script" | "style" | "svg" | "template" | "title"
    )
}

fn is_block_tag(name: &str) -> bool {
    matches!(
        name,
        "article"
            | "aside"
            | "blockquote"
            | "br"
            | "dd"
            | "div"
            | "dl"
            | "dt"
            | "figcaption"
            | "figure"
            | "footer"
            | "form"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "header"
            | "hr"
            | "li"
            | "main"
            | "ol"
            | "p"
            | "pre"
            | "section"
            | "table"
            | "td"
            | "th"
            | "tr"
            | "ul"
    )
}

fn normalize(text: &str) -> String {
    let mut normalized = String::new();
    for word in text.split_whitespace() {
        if !normalized.is_empty() {
            normalized.push(' ');
        }
        normalized.push_str(word);
    }
    normalized
}
