use lemma_core::wire::{
    ContentBlock, SessionEventKind, WebSearchBlock, WebSearchSource, WebSearchStart,
};
use lemma_surface::{CodeDetail, DetailPatch, StepDetail, SurfaceInput, WebDetail};

use crate::host::Host;
use crate::messages::{
    answer, assistant, call, failed_result, result, settled, step_started, text, text_delta,
    thinking, thinking_delta, tool_output, tool_started, user,
};

const KIB: usize = 1024;

fn inspect(host: &mut Host, step_id: &str) -> Option<DetailPatch> {
    host.apply(SurfaceInput::Inspect(Some(step_id.to_owned())));
    host.output.detail.clone()
}

fn output(text: &str) -> Option<DetailPatch> {
    Some(DetailPatch::Replace(StepDetail::Output(text.to_owned())))
}

fn appended(text: &str) -> Option<DetailPatch> {
    Some(DetailPatch::Append(text.to_owned()))
}

/// A turn running tool call `c1`, a call to `name`, as step `a1:0`.
fn tool_running(name: &str, arguments: &str) -> (Host, i32) {
    let mut host = Host::running(vec![user("u1", None, "q1")], "u1");
    let (ticket, _) = host.watch();
    let blocks = vec![call("c1", name, arguments)];
    host.frame(
        ticket,
        vec![
            step_started("a1", "u1"),
            settled(assistant("a1", "u1", blocks)),
            tool_started(0, "c1", arguments),
        ],
    );
    (host, ticket)
}

#[test]
fn details_are_sent_only_for_the_inspected_step() {
    let mut host = Host::idle(vec![
        user("u1", None, "q1"),
        assistant(
            "a1",
            "u1",
            vec![thinking("Plan\nmore", None, None), text("done")],
        ),
    ]);
    assert_eq!(host.output.detail, None);

    let prose = StepDetail::Prose("Plan\nmore".to_owned());
    assert_eq!(
        inspect(&mut host, "a1:0"),
        Some(DetailPatch::Replace(prose))
    );
    for (step_id, why) in [
        ("a1:1", "text is no step"),
        ("a1:9", "no such block"),
        ("a9:0", "no such message"),
        ("a1", "no block index"),
    ] {
        assert_eq!(inspect(&mut host, step_id), None, "{why}");
    }
    host.apply(SurfaceInput::Inspect(None));
    assert_eq!(host.output.detail, None);
}

#[test]
fn streamed_thinking_and_output_append_to_the_shown_detail() {
    let mut host = Host::running(vec![user("u1", None, "q1")], "u1");
    let (ticket, _) = host.watch();
    host.frame(
        ticket,
        vec![step_started("a1", "u1"), thinking_delta(0, "Plan")],
    );
    let prose = StepDetail::Prose("Plan".to_owned());
    assert_eq!(
        inspect(&mut host, "a1:0"),
        Some(DetailPatch::Replace(prose))
    );
    host.frame(ticket, vec![thinking_delta(0, "\nmore")]);
    assert_eq!(host.output.detail, appended("\nmore"));
    host.frame(ticket, vec![text_delta(1, "Hello")]);
    assert_eq!(host.output.detail, None);

    let (mut host, ticket) = tool_running("bash", "{}");
    assert_eq!(inspect(&mut host, "a1:0"), output(""));
    host.frame(
        ticket,
        vec![tool_output("c1", "one\n"), tool_output("c1", "two\n")],
    );
    assert_eq!(host.output.detail, appended("one\ntwo\n"));
    host.frame(ticket, vec![tool_output("other", "x")]);
    assert_eq!(host.output.detail, None);
}

#[test]
fn a_streaming_output_keeps_32_kib_at_both_ends_on_character_boundaries() {
    let (mut host, ticket) = tool_running("bash", "{}");
    inspect(&mut host, "a1:0");
    let shows = |text: String| Some(StepDetail::Output(text));
    let head = "a".repeat(32 * KIB - 1);
    let tail = "b".repeat(32 * KIB - 1);

    host.frame(ticket, vec![tool_output("c1", &head)]);
    host.frame(
        ticket,
        vec![tool_output("c1", "中"), tool_output("c1", &tail)],
    );

    let cut = format!("{head}\n[3 bytes omitted]\n{tail}");
    assert_eq!(host.detail, shows(cut));
    host.frame(ticket, vec![tool_output("c1", "🦀")]);
    let rolled = format!("{head}\n[6 bytes omitted]\n{}🦀", "b".repeat(32 * KIB - 4));
    assert_eq!(host.detail, shows(rolled));

    let whole = "x".repeat(200 * KIB);
    host.frame(ticket, vec![settled(result("r1", "a1", "c1", &whole))]);
    assert_eq!(host.detail, shows(whole), "a settled result is whole");
}

#[test]
fn a_settled_result_joins_its_text_blocks_with_line_breaks() {
    let mut joined = result("r1", "a1", "c1", "one");
    joined.blocks.push(text("two"));
    let mut host = Host::idle(vec![
        user("u1", None, "q1"),
        assistant(
            "a1",
            "u1",
            vec![call("c1", "bash", "{}"), call("c2", "bash", "{}")],
        ),
        joined,
        answer("a2", "r1", "done"),
    ]);

    assert_eq!(inspect(&mut host, "a1:0"), output("one\ntwo"));
    assert_eq!(
        inspect(&mut host, "a1:1"),
        output(""),
        "the call has no result"
    );
}

#[test]
fn a_running_read_shows_plain_output_until_its_result_is_code() {
    let (mut host, ticket) = tool_running("read_file", r#"{"path":"src/main.rs"}"#);
    host.frame(ticket, vec![tool_output("c1", "fn ma")]);
    assert_eq!(inspect(&mut host, "a1:0"), output("fn ma"));

    host.frame(
        ticket,
        vec![settled(result("r1", "a1", "c1", "fn main() {}"))],
    );

    let code = StepDetail::Code(CodeDetail {
        code: "fn main() {}".to_owned(),
        language: Some("rust".to_owned()),
    });
    assert_eq!(host.output.detail, Some(DetailPatch::Replace(code)));
}

#[test]
fn an_inspected_provider_search_shows_its_sources_once_they_arrive() {
    let web = |sources: Vec<WebSearchSource>| {
        Some(DetailPatch::Replace(StepDetail::Web(WebDetail {
            note: None,
            sources,
        })))
    };
    let source = WebSearchSource {
        title: "Lemma".to_owned(),
        url: "https://lemma.test".to_owned(),
        snippet: String::new(),
    };
    let found = WebSearchBlock {
        id: "ws1".to_owned(),
        query: "lemma".to_owned(),
        sources: vec![source.clone()],
    };
    let mut host = Host::running(vec![user("u1", None, "q1")], "u1");
    let (ticket, _) = host.watch();
    let started = SessionEventKind::WebSearchStarted(WebSearchStart {
        block_index: 0,
        id: "ws1".to_owned(),
        query: "lemma".to_owned(),
    });
    host.frame(ticket, vec![step_started("a1", "u1"), started]);
    assert_eq!(inspect(&mut host, "a1:0"), web(Vec::new()));

    host.frame(
        ticket,
        vec![SessionEventKind::WebSearchFinished(found.clone())],
    );
    assert_eq!(host.output.detail, web(vec![source]));
    let reply = assistant("a1", "u1", vec![ContentBlock::WebSearch(found)]);
    host.frame(ticket, vec![settled(reply)]);
    assert_eq!(host.output.detail, None, "settling changes nothing");
}

#[test]
fn a_failed_call_shows_what_the_tool_printed() {
    let mut host = Host::idle(vec![
        user("u1", None, "q1"),
        assistant(
            "a1",
            "u1",
            vec![call("c1", "read_file", r#"{"path":"gone.rs"}"#)],
        ),
        failed_result("r1", "a1", "c1"),
    ]);

    assert_eq!(inspect(&mut host, "a1:0"), output("boom"));
}
