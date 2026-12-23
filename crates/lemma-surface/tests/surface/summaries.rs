use lemma_core::wire::{ContentBlock, WebSearchBlock};
use lemma_surface::{StepSummary, ThinkingSummary, ToolAction};

use crate::host::Host;
use crate::messages::{assistant, call, step_started, text_delta, thinking, thinking_delta, user};

#[test]
fn the_summary_adds_up_thinking_and_names_each_distinct_action_once() {
    let read = |path: &str| call("c", "read_file", &format!(r#"{{"path":"{path}"}}"#));
    let provider_search = ContentBlock::WebSearch(WebSearchBlock {
        id: "ws1".to_owned(),
        query: "y".to_owned(),
        sources: Vec::new(),
    });
    let blocks = vec![
        thinking("a", Some(1_000), Some(1_400)),
        read("src/a.ts"),
        read("other/a.ts"),
        call("c", "write_file", r#"{"path":"C:\\notes\\b.md"}"#),
        thinking("b", Some(2_000), Some(2_100)),
        thinking("c", None, None),
        call("c", "bash", r#"{"command":"pwd"}"#),
        call("c", "web_search", r#"{"query":"x"}"#),
        provider_search,
        call("c", "web_fetch", r#"{"url":"https://a"}"#),
        call("c", "custom", "{}"),
    ];

    let host = Host::idle(vec![user("u1", None, "q1"), assistant("a1", "u1", blocks)]);

    assert_eq!(
        host.last_turn().summary,
        StepSummary {
            thinking: Some(ThinkingSummary {
                running: false,
                total_ms: Some(500)
            }),
            actions: vec![
                ToolAction::Read("a.ts".to_owned()),
                ToolAction::Wrote("b.md".to_owned()),
                ToolAction::Ran("pwd".to_owned()),
                ToolAction::SearchedWeb,
                ToolAction::FetchedWeb,
                ToolAction::Used("custom".to_owned()),
            ],
        }
    );
}

#[test]
fn the_summary_tells_whether_the_model_is_thinking() {
    let mut host = Host::running(vec![user("u1", None, "q1")], "u1");
    let (ticket, _) = host.watch();
    assert_eq!(host.last_turn().summary.thinking, None);

    host.frame(
        ticket,
        vec![step_started("a1", "u1"), thinking_delta(0, "Plan")],
    );
    let thinking = ThinkingSummary {
        running: true,
        total_ms: None,
    };
    assert_eq!(host.last_turn().summary.thinking, Some(thinking));
    host.frame(ticket, vec![text_delta(1, "Hello")]);

    let thought = ThinkingSummary {
        running: false,
        total_ms: Some(1),
    };
    assert_eq!(host.last_turn().summary.thinking, Some(thought));
}
