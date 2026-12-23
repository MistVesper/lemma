use lemma_core::wire::WebSearchSource;
use serde_json::{Map, Value};

use crate::step_detail::{StepDetail, WebDetail};
use crate::tool_argument::{non_empty_text, parse_object, text};
use crate::tool_output::ToolOutput;

/// Reads the response of `web_search` from its details, or from its output without any.
pub(crate) fn read_web_search(details: &str, output: String) -> ToolOutput {
    let raw = if details.is_empty() {
        output
    } else {
        details.to_owned()
    };
    let Some(response) = parse_object(&raw) else {
        return ToolOutput::plain(raw);
    };
    let Some(Value::Array(results)) = response.get("results") else {
        return ToolOutput::plain(raw);
    };
    let sources = results.iter().filter_map(Value::as_object).map(web_source);
    ToolOutput {
        detail: StepDetail::Web(WebDetail {
            note: non_empty_text(&response, "note").map(str::to_owned),
            sources: sources.collect(),
        }),
        via: non_empty_text(&response, "provider").map(str::to_owned),
    }
}

/// Reads the page of `web_fetch`, showing its title above its text.
pub(crate) fn read_web_fetch(details: &str, output: String) -> ToolOutput {
    let raw = if details.is_empty() { &output } else { details };
    let Some(page) = parse_object(raw) else {
        return ToolOutput::plain(output);
    };
    let title = non_empty_text(&page, "title");
    let body = non_empty_text(&page, "content")
        .or_else(|| text(&page, "text"))
        .or_else(|| (!details.is_empty() && !output.is_empty()).then_some(output.as_str()));
    let shown = match (title, body) {
        (Some(title), Some(body)) => format!("{title}\n\n{body}"),
        (None, Some(only)) | (Some(only), None) => only.to_owned(),
        (None, None) => raw.to_owned(),
    };
    ToolOutput {
        detail: StepDetail::Output(shown),
        via: non_empty_text(&page, "provider").map(str::to_owned),
    }
}

fn web_source(result: &Map<String, Value>) -> WebSearchSource {
    let url = text(result, "url").unwrap_or_default();
    let snippet = non_empty_text(result, "snippet")
        .or_else(|| non_empty_text(result, "summary"))
        .or_else(|| text(result, "text"))
        .unwrap_or_default();
    WebSearchSource {
        title: non_empty_text(result, "title").unwrap_or(url).to_owned(),
        url: url.to_owned(),
        snippet: snippet.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn plain(output: &str) -> ToolOutput {
        ToolOutput::plain(output.to_owned())
    }

    fn source(title: &str, url: &str, snippet: &str) -> WebSearchSource {
        WebSearchSource {
            title: title.to_owned(),
            url: url.to_owned(),
            snippet: snippet.to_owned(),
        }
    }

    #[test]
    fn a_search_lists_its_sources_from_details_or_output() {
        let response = json!({
            "provider": "exa",
            "note": "top results",
            "results": [
                null,
                { "title": "Docs", "url": "https://a", "snippet": "", "summary": "Summary" },
                { "url": "https://b", "snippet": "Snippet" },
                { "text": "Text" },
            ],
        })
        .to_string();
        let expected = ToolOutput {
            detail: StepDetail::Web(WebDetail {
                note: Some("top results".to_owned()),
                sources: vec![
                    source("Docs", "https://a", "Summary"),
                    source("https://b", "https://b", "Snippet"),
                    source("", "", "Text"),
                ],
            }),
            via: Some("exa".to_owned()),
        };

        let from_details = read_web_search(&response, "1. Docs".to_owned());
        let from_output = read_web_search("", response);

        assert_eq!(from_details, expected);
        assert_eq!(from_output, expected);
    }

    #[test]
    fn a_search_without_results_shows_what_it_returned() {
        let without_results = r#"{"note":"none"}"#;

        assert_eq!(
            read_web_search("", "unstructured".to_owned()),
            plain("unstructured")
        );
        assert_eq!(
            read_web_search(without_results, "text".to_owned()),
            plain(without_results)
        );
    }

    #[test]
    fn a_page_shows_its_title_above_its_text() {
        let named = read_web_fetch(r#"{"provider":"native","title":"Page"}"#, "Body".to_owned());
        assert_eq!(
            named,
            ToolOutput {
                detail: StepDetail::Output("Page\n\nBody".to_owned()),
                via: Some("native".to_owned()),
            }
        );

        for (details, output, expected) in [
            (r#"{"title":"T","content":"B"}"#, "", "T\n\nB"),
            ("", r#"{"text":"Only text"}"#, "Only text"),
            ("", r#"{"title":"Only title"}"#, "Only title"),
            ("", "{}", "{}"),
            ("", "raw", "raw"),
        ] {
            let page = read_web_fetch(details, output.to_owned());
            assert_eq!(page, plain(expected), "{details} {output}");
        }
    }
}
