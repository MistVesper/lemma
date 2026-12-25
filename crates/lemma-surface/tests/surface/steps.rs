use lemma_core::FailureReason;
use lemma_core::wire::{
    ContentBlock, Message, SessionEventKind, WebSearchBlock, WebSearchSource, WebSearchStart,
};
use lemma_surface::{ClientFailure, StepLabel, StepState, StepView};

use crate::host::Host;
use crate::messages::{
    answer, assistant, call, failed_result, failure, result, settled, step_started, text,
    text_delta, thinking, thinking_delta, tool_started, turn_started, user,
};

const PWD: &str = r#"{"command":"pwd"}"#;

fn turn_of(answers: Vec<Message>) -> Host {
    let mut messages = vec![user("u1", None, "q1")];
    messages.extend(answers);
    Host::idle(messages)
}

fn healing(host: &Host) -> Vec<(bool, bool)> {
    let steps = host.last_turn().steps.iter();
    steps
        .map(|step| (step.is_error, step.self_healed))
        .collect()
}

fn states(host: &Host) -> Vec<(&str, StepState)> {
    let steps = host.last_turn().steps.iter();
    steps.map(|step| (step.id.as_str(), step.state)).collect()
}

fn search(query: &str, sources: Vec<WebSearchSource>) -> WebSearchBlock {
    WebSearchBlock {
        id: "ws1".to_owned(),
        query: query.to_owned(),
        sources,
    }
}

#[test]
fn steps_are_identified_by_message_and_block_in_block_order() {
    let host = turn_of(vec![
        assistant(
            "a1",
            "u1",
            vec![
                thinking("  First thought \nmore", Some(1_000), Some(1_500)),
                call("c1", "bash", PWD),
                text("prose is no step"),
                call("c1", "read_file", r#"{"path":"src/a.ts"}"#),
            ],
        ),
        result("r1", "a1", "c1", "/work"),
        assistant(
            "a2",
            "r1",
            vec![ContentBlock::WebSearch(search("lemma", Vec::new()))],
        ),
    ]);

    let steps: Vec<_> = host.last_turn().steps.iter().collect();
    let shown: Vec<_> = steps
        .iter()
        .map(|step| (step.id.as_str(), &step.label, step.argument.as_str()))
        .collect();
    assert_eq!(
        shown,
        [
            ("a1:0", &StepLabel::Thinking, "First thought"),
            ("a1:1", &StepLabel::Shell, "pwd"),
            ("a1:3", &StepLabel::Read, "src/a.ts"),
            ("a2:0", &StepLabel::Search, "lemma"),
        ]
    );
    let prose: Vec<_> = steps.iter().map(|step| step.plain_argument).collect();
    assert_eq!(prose, [true, false, false, true]);
    assert_eq!(
        (steps[1].started_at, steps[1].finished_at),
        (Some(2_000), Some(3_000))
    );
}

#[test]
fn a_call_without_an_argument_shows_the_name_of_its_tool() {
    let nameless = ContentBlock::WebSearch(search("", Vec::new()));
    let host = turn_of(vec![assistant(
        "a1",
        "u1",
        vec![nameless, call("c1", "custom", "")],
    )]);

    let arguments: Vec<_> = host
        .last_turn()
        .steps
        .iter()
        .map(|step| &step.argument)
        .collect();
    assert_eq!(arguments, ["web_search", "custom"]);
}

#[test]
fn a_failed_call_heals_only_through_a_later_call_that_succeeded() {
    let calls = || {
        let blocks = ["c1", "c2", "c3"].map(|id| call(id, "shell", PWD));
        assistant("a1", "u1", blocks.to_vec())
    };
    let healed = turn_of(vec![
        calls(),
        failed_result("r1", "a1", "c1"),
        result("r2", "r1", "c2", "ok"),
        failed_result("r3", "r2", "c3"),
        answer("a2", "r3", "Recovered anyway."),
    ]);
    let unanswered = turn_of(vec![calls(), failed_result("r1", "a1", "c1")]);
    let searched = turn_of(vec![
        assistant("a1", "u1", vec![call("c1", "shell", PWD)]),
        failed_result("r1", "a1", "c1"),
        assistant(
            "a2",
            "r1",
            vec![ContentBlock::WebSearch(search("q", Vec::new()))],
        ),
    ]);

    assert_eq!(
        healing(&healed),
        [(true, true), (false, false), (true, false)]
    );
    assert_eq!(
        healing(&unanswered),
        [(true, false), (false, false), (false, false)],
        "calls without a result do not count as successes"
    );
    assert_eq!(healing(&searched), [(true, false), (false, false)]);
}

#[test]
fn a_reused_call_id_pairs_with_the_result_of_its_own_reply() {
    let host = turn_of(vec![
        assistant("a1", "u1", vec![call("call_0", "shell", PWD)]),
        failed_result("r1", "a1", "call_0"),
        assistant("a2", "r1", vec![call("call_0", "shell", PWD)]),
        result("r2", "a2", "call_0", "ok"),
    ]);

    assert_eq!(healing(&host), [(true, true), (false, false)]);
}

#[test]
fn a_command_that_exits_non_zero_or_is_stopped_fails_until_a_later_call_succeeds() {
    let ran = |id: &str, parent_id: &str, call_id: &str, details: &str| {
        let mut answered = result(id, parent_id, call_id, "output");
        if let Some(result) = &mut answered.tool_result {
            result.details = Some(details.to_owned());
        }
        answered
    };
    let calls = || {
        let blocks = ["c1", "c2", "c3", "c4"].map(|id| call(id, "shell", PWD));
        assistant("a1", "u1", blocks.to_vec())
    };
    let host = turn_of(vec![
        calls(),
        ran("r1", "a1", "c1", r#"{"exit_code":1}"#),
        ran("r2", "r1", "c2", r#"{"stopped":"aborted"}"#),
        ran("r3", "r2", "c3", r#"{"exit_code":0}"#),
        ran("r4", "r3", "c4", r#"{"exit_code":2}"#),
    ]);
    let other_tool = turn_of(vec![
        assistant("a1", "u1", vec![call("c1", "custom", "{}")]),
        ran("r1", "a1", "c1", r#"{"exit_code":1}"#),
    ]);

    assert_eq!(
        healing(&host),
        [(true, true), (true, true), (false, false), (true, false)]
    );
    assert_eq!(healing(&other_tool), [(false, false)]);
}

#[test]
fn calls_run_until_their_result_settles_and_never_after_the_turn_closed() {
    let mut host = Host::running(vec![user("u1", None, "q1")], "u1");
    let (ticket, _) = host.watch();
    let calls = vec![call("c1", "shell", PWD), call("c2", "shell", PWD)];

    host.frame(
        ticket,
        vec![
            step_started("a1", "u1"),
            settled(assistant("a1", "u1", calls)),
            tool_started(0, "c1", PWD),
        ],
    );
    use StepState::{Done, Running};
    assert_eq!(states(&host), [("a1:0", Running), ("a1:1", Running)]);
    let tool = host
        .status()
        .run
        .as_ref()
        .and_then(|run| run.running_tool.as_deref());
    assert_eq!(tool, Some("shell"));
    host.frame(ticket, vec![settled(result("r1", "a1", "c1", "ok"))]);
    assert_eq!(states(&host), [("a1:0", Done), ("a1:1", Running)]);

    let refused = ClientFailure::Answered(failure(FailureReason::SessionNotFound));
    host.fail_watch(ticket, refused);
    assert_eq!(states(&host), [("a1:0", Done), ("a1:1", Done)]);
}

#[test]
fn thinking_runs_until_other_content_follows() {
    let mut host = Host::running(vec![user("u1", None, "q1")], "u1");
    let (ticket, _) = host.watch();

    host.frame(
        ticket,
        vec![step_started("a1", "u1"), thinking_delta(0, "Plan")],
    );
    assert_eq!(states(&host), [("a1:0", StepState::Running)]);
    host.frame(ticket, vec![text_delta(1, "Hello")]);

    assert_eq!(states(&host), [("a1:0", StepState::Done)]);
    assert_eq!(host.last_reply(), "Hello");
}

#[test]
fn a_run_replies_while_text_follows_its_latest_step() {
    let mut host = Host::running(vec![user("u1", None, "q1")], "u1");
    let (ticket, _) = host.watch();
    let activity = |host: &Host| match &host.status().run {
        Some(run) => (run.running_tool.clone(), run.replying),
        None => panic!("no run is active"),
    };
    let (thinks, replies) = ((None, false), (None, true));
    assert_eq!(activity(&host), thinks);

    host.frame(
        ticket,
        vec![step_started("a1", "u1"), thinking_delta(0, "Plan")],
    );
    assert_eq!(activity(&host), thinks);
    host.frame(ticket, vec![text_delta(1, "")]);
    assert_eq!(activity(&host), thinks, "no text has arrived");
    host.frame(ticket, vec![text_delta(1, "Checking.")]);
    assert_eq!(activity(&host), replies);

    let blocks = vec![
        thinking("Plan", Some(1_000), Some(1_500)),
        text("Checking."),
        call("c1", "shell", PWD),
    ];
    host.frame(
        ticket,
        vec![
            settled(assistant("a1", "u1", blocks)),
            tool_started(2, "c1", PWD),
        ],
    );
    assert_eq!(activity(&host), (Some("shell".to_owned()), false));
    host.frame(ticket, vec![settled(result("r1", "a1", "c1", "ok"))]);
    assert_eq!(activity(&host), thinks, "the text precedes the call");
    host.frame(
        ticket,
        vec![step_started("a2", "r1"), thinking_delta(0, "Sum up")],
    );
    assert_eq!(activity(&host), thinks);
    host.frame(ticket, vec![text_delta(1, "Done.")]);
    assert_eq!(activity(&host), replies);
    host.frame(ticket, vec![settled(answer("a2", "r1", "Done."))]);
    assert_eq!(activity(&host), replies, "the text has settled");

    host.frame(ticket, vec![SessionEventKind::TurnDone]);
    assert_eq!(host.status().run, None);
}

#[test]
fn a_provider_search_is_a_step_that_runs_until_it_finished_or_settled() {
    let start = |query: &str| {
        SessionEventKind::WebSearchStarted(WebSearchStart {
            block_index: 1,
            id: "ws1".to_owned(),
            query: query.to_owned(),
        })
    };
    let open = || {
        let mut host = Host::running(vec![user("u1", None, "q1")], "u1");
        let (ticket, _) = host.watch();
        let events = vec![
            step_started("a1", "u1"),
            start(""),
            start("lemma"),
            start(""),
        ];
        host.frame(ticket, events);
        (host, ticket)
    };

    let (mut finished, ticket) = open();
    let step = &finished.last_turn().steps[0];
    assert_eq!(
        (step.id.as_str(), step.argument.as_str()),
        ("a1:1", "lemma")
    );
    assert_eq!(step.state, StepState::Running);
    let finish = SessionEventKind::WebSearchFinished(search("", Vec::new()));
    finished.frame(ticket, vec![finish]);
    let step = &finished.last_turn().steps[0];
    assert_eq!(
        (step.argument.as_str(), step.state),
        ("lemma", StepState::Done)
    );

    let (mut interrupted, ticket) = open();
    let block = ContentBlock::WebSearch(search("lemma", Vec::new()));
    interrupted.frame(
        ticket,
        vec![settled(assistant("a1", "u1", vec![text("Hm"), block]))],
    );
    assert_eq!(states(&interrupted), [("a1:1", StepState::Done)]);
}

#[test]
fn text_after_an_unstreamed_call_stays_one_block() {
    let mut host = Host::running(Vec::new(), "u1");
    let (ticket, _) = host.watch();

    host.frame(
        ticket,
        vec![
            turn_started("u1", None, "q1"),
            settled(user("u1", None, "q1")),
            step_started("a1", "u1"),
            text_delta(0, "Calling."),
            text_delta(2, "Do"),
            text_delta(2, "ne."),
        ],
    );

    assert_eq!(host.last_reply(), "Calling.\n\nDone.");
}

#[test]
fn a_web_tool_names_the_backend_that_answered() {
    let mut answered = result("r1", "a1", "c1", "1. Docs");
    if let Some(result) = &mut answered.tool_result {
        result.details = Some(r#"{"provider":"exa","results":[]}"#.to_owned());
    }
    let search_call = call("c1", "web_search", r#"{"query":"x"}"#);
    let host = turn_of(vec![assistant("a1", "u1", vec![search_call]), answered]);

    let steps: &[StepView] = &host.last_turn().steps;
    assert_eq!(steps[0].via.as_deref(), Some("exa"));
}

#[test]
fn a_finished_provider_search_without_a_start_follows_the_other_blocks() {
    let mut host = Host::running(vec![user("u1", None, "q1")], "u1");
    let (ticket, _) = host.watch();

    host.frame(
        ticket,
        vec![
            step_started("a1", "u1"),
            text_delta(0, "Searching."),
            SessionEventKind::WebSearchFinished(search("lemma", Vec::new())),
        ],
    );

    assert_eq!(states(&host), [("a1:1", StepState::Done)]);
}
