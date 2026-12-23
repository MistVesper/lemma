use lemma_core::FailureReason;
use lemma_core::wire::{Message, MessageStatus, SessionEventKind};
use lemma_surface::{ClientFailure, ReplyView, TurnState};

use crate::host::Host;
use crate::messages::{
    MODEL, PROVIDER, aborted, answer, assistant, call, failed, failure, result, settled, snapshot,
    step_started, text, text_delta, thinking, thinking_delta, tool_output, tool_started,
    turn_started, user,
};

fn update(host: &Host) -> Option<(i32, usize)> {
    let update = host.output.turns.as_ref()?;
    Some((update.keep, update.tail.len()))
}

/// Three turns, the last of which question `u3` just started.
fn third_turn_running() -> (Host, i32) {
    let mut host = Host::running(
        vec![
            user("u1", None, "q1"),
            answer("a1", "u1", "r1"),
            user("u2", Some("a1"), "q2"),
            answer("a2", "u2", "r2"),
            user("u3", Some("a2"), "q3"),
        ],
        "u3",
    );
    assert_eq!(update(&host), Some((0, 3)), "the snapshot shows every turn");
    let (ticket, _) = host.watch();
    (host, ticket)
}

#[test]
fn streaming_replaces_only_the_last_turn() {
    let (mut host, ticket) = third_turn_running();

    host.frame(ticket, vec![step_started("a3", "u3"), text_delta(0, "Hel")]);
    assert_eq!(update(&host), Some((2, 1)));
    host.frame(ticket, vec![text_delta(0, "lo")]);

    assert_eq!(update(&host), Some((2, 1)));
    assert_eq!(host.last_reply(), "Hello");
    assert!(!host.last_turn().pending, "the reply has content");
}

#[test]
fn changes_the_turns_do_not_show_leave_them_out() {
    let (mut host, ticket) = third_turn_running();
    host.frame(
        ticket,
        vec![step_started("a3", "u3"), thinking_delta(0, "Plan")],
    );

    host.frame(ticket, vec![thinking_delta(0, " A\n")]);
    assert_eq!(update(&host), Some((2, 1)), "the first line grows");
    host.frame(ticket, vec![thinking_delta(0, "details")]);
    assert_eq!(update(&host), None, "later lines are not shown");
    let calls = vec![
        thinking("Plan A\ndetails", Some(1_007), Some(1_010)),
        call("c1", "bash", "{}"),
    ];
    host.frame(ticket, vec![settled(assistant("a3", "u3", calls))]);
    assert_eq!(update(&host), Some((2, 1)));
    host.frame(ticket, vec![tool_started(1, "c1", "{}")]);
    assert_eq!(update(&host), None, "the call already runs");
    host.frame(ticket, vec![tool_output("c1", "ok")]);
    assert_eq!(update(&host), None, "output shows in the detail alone");
    host.frame(ticket, vec![SessionEventKind::QueueUpdated(Vec::new())]);
    assert_eq!(update(&host), None);
    host.fail_watch(ticket, ClientFailure::RequestTimeout);
    assert_eq!(update(&host), None, "the status tells of reconnecting");
}

#[test]
fn a_new_question_and_its_removal_keep_the_turns_before_it() {
    let mut host = Host::idle(vec![user("u1", None, "q1"), answer("a1", "u1", "r1")]);

    host.submit("q2");
    assert_eq!(update(&host), Some((1, 1)));
    let (ticket, _) = host.sent();
    host.fail_call(ticket, ClientFailure::RequestTimeout);

    assert_eq!(update(&host), Some((1, 0)));
}

#[test]
fn loading_the_same_messages_again_changes_no_turn() {
    let (mut host, ticket) = third_turn_running();
    let shown = host.turns.clone();

    host.reset(ticket);
    let messages = vec![
        user("u1", None, "q1"),
        answer("a1", "u1", "r1"),
        user("u2", Some("a1"), "q2"),
        answer("a2", "u2", "r2"),
        user("u3", Some("a2"), "q3"),
    ];
    host.reply_messages(snapshot(messages, Some("u3")));

    assert_eq!(update(&host), None);
    assert_eq!(host.turns, shown);
}

#[test]
fn replaying_a_run_leaves_the_messages_of_the_snapshot_in_place() {
    let calls = || assistant("a1", "u1", vec![call("c1", "bash", "{}")]);
    let messages = vec![
        user("u1", None, "q1"),
        calls(),
        result("r1", "a1", "c1", "ok"),
    ];
    let mut host = Host::running(messages, "u1");
    let (ticket, _) = host.watch();
    let shown = host.turns.clone();

    host.frame(
        ticket,
        vec![
            turn_started("u1", None, "q1"),
            settled(user("u1", None, "q1")),
            step_started("a1", "u1"),
            text_delta(0, "ignored"),
            settled(calls()),
            tool_started(0, "c1", "{}"),
            tool_output("c1", "ignored"),
            settled(result("r1", "a1", "c1", "ok")),
        ],
    );
    assert_eq!(host.turns, shown);
    host.frame(
        ticket,
        vec![step_started("a2", "r1"), text_delta(0, "Done.")],
    );

    assert_eq!(host.last_reply(), "Done.");
    assert_eq!(host.tree_ids(), ["u1", "r1"]);
}

#[test]
fn a_turn_ends_the_way_its_last_reply_did() {
    let cause = failure(FailureReason::RateLimited);
    let unexplained = Message {
        status: MessageStatus::Error,
        ..answer("a1", "u1", "")
    };
    for (reply, expected) in [
        (None, TurnState::Unanswered),
        (Some(answer("a1", "u1", "r1")), TurnState::Done),
        (Some(aborted("a1", "u1")), TurnState::Aborted),
        (
            Some(failed("a1", "u1", cause.clone())),
            TurnState::Failed(ClientFailure::Answered(cause)),
        ),
        (
            Some(unexplained),
            TurnState::Failed(ClientFailure::Answered(lemma_core::Failure::new(
                FailureReason::Internal,
                String::new(),
            ))),
        ),
    ] {
        let mut messages = vec![user("u1", None, "q1")];
        messages.extend(reply);

        let host = Host::idle(messages);

        assert_eq!(host.last_turn().state, expected);
    }
}

#[test]
fn a_reply_shows_its_last_message_with_its_model_and_duration() {
    let mut last = assistant(
        "a2",
        "r1",
        vec![
            thinking("hm", Some(4_000), Some(5_000)),
            text("Part one."),
            text(""),
            text("Part two."),
        ],
    );
    last.created_at = 3_500;
    last.content_filtered = true;
    let host = Host::idle(vec![
        user("u1", None, "q1"),
        assistant(
            "a1",
            "u1",
            vec![text("Checking."), call("c1", "bash", "{}")],
        ),
        result("r1", "a1", "c1", "ok"),
        last,
    ]);

    assert_eq!(
        host.last_turn().reply,
        Some(ReplyView {
            message_id: "a2".to_owned(),
            text: "Part one.\n\nPart two.".to_owned(),
            provider_id: Some(PROVIDER.to_owned()),
            model: Some(MODEL.to_owned()),
            elapsed_ms: Some(4_000),
            content_filtered: true,
        })
    );
}

#[test]
fn messages_before_the_first_question_belong_to_no_turn() {
    let orphan = answer("a0", "missing", "lost");

    let host = Host::idle(vec![orphan, user("u1", Some("a0"), "q1")]);

    assert_eq!(host.questions(), ["q1"]);
}
