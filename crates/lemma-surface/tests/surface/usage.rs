use lemma_core::wire::{ListMessagesReply, Message, Reply, SessionEventKind};
use lemma_surface::SurfaceInput;

use crate::host::Host;
use crate::messages::{
    answer, call, metered, result, session_at, settled, snapshot, step_started, tokens, user,
};

/// A question whose reply called a tool before the final one, each with its own usage.
fn two_step_turn() -> Vec<Message> {
    let calling = Message {
        blocks: vec![call("c1", "bash", "{}")],
        ..metered("a1", "u1", 100)
    };
    vec![
        user("u1", None, "q1"),
        calling,
        result("t1", "a1", "c1", "ok"),
        metered("a2", "t1", 150),
    ]
}

/// [`two_step_turn`] followed by one turn at each of two branches, the last one active.
fn two_branches() -> Vec<Message> {
    let mut messages = two_step_turn();
    messages.extend([
        user("u2", Some("a2"), "q2"),
        metered("a3", "u2", 1_000),
        user("u3", Some("a2"), "q2 again"),
        metered("a4", "u3", 300),
    ]);
    messages
}

#[test]
fn a_turn_adds_up_the_usage_of_its_steps() {
    let mut messages = two_step_turn();
    messages.extend([user("u2", Some("a2"), "q2"), answer("a3", "u2", "r2")]);
    let host = Host::idle(messages);

    let usages: Vec<_> = host.turns.iter().map(|turn| turn.usage).collect();
    assert_eq!(usages, [Some(tokens(250, 2)), None]);
}

#[test]
fn a_running_turn_counts_a_step_once_it_settled() {
    let mut host = Host::running(vec![user("u1", None, "q1")], "u1");
    let (watch, _) = host.watch();
    host.frame(watch, vec![step_started("a1", "u1")]);
    assert_eq!(host.last_turn().usage, None);
    assert_eq!(host.status().context_tokens, None);
    assert_eq!(host.status().total_usage, None);

    host.frame(
        watch,
        vec![
            settled(metered("a1", "u1", 100)),
            step_started("a2", "a1"),
            SessionEventKind::QueueUpdated(Vec::new()),
        ],
    );

    assert_eq!(host.last_turn().usage, Some(tokens(100, 1)));
    assert_eq!(host.status().context_tokens, Some(100));
    assert_eq!(host.status().total_usage, Some(tokens(100, 1)));
}

#[test]
fn the_context_follows_the_active_path_and_the_total_covers_every_branch() {
    let total = Some(tokens(1_550, 4));
    let mut host = Host::idle(two_branches());
    assert_eq!(host.status().context_tokens, Some(300));
    assert_eq!(host.status().total_usage, total);

    host.rewind("u3", "");
    assert_eq!(host.status().context_tokens, Some(150));
    assert_eq!(host.status().total_usage, total);
    host.rewind("u1", "");
    assert_eq!(host.status().context_tokens, None, "nothing precedes it");
    host.apply(SurfaceInput::CancelRewind);

    host.apply(SurfaceInput::SelectLeaf("a3".to_owned()));
    let (ticket, _) = host.call();
    host.reply(ticket, Reply::SetSessionLeaf(session_at("a3")));
    assert_eq!(host.status().context_tokens, Some(1_000));
    assert_eq!(host.status().total_usage, total);
}

#[test]
fn a_reply_without_usage_leaves_the_context_of_the_one_before_it() {
    let mut messages = two_step_turn();
    messages.extend([user("u2", Some("a2"), "q2"), answer("a3", "u2", "r2")]);
    let host = Host::idle(messages);

    assert_eq!(host.status().context_tokens, Some(150));
    assert_eq!(host.status().total_usage, Some(tokens(250, 2)));
}

#[test]
fn loading_the_messages_again_counts_each_reply_once() {
    let mut host = Host::idle(two_branches());

    host.apply(SurfaceInput::Load);
    host.reply_messages(ListMessagesReply {
        leaf_id: Some("a2".to_owned()),
        ..snapshot(two_branches(), None)
    });

    assert_eq!(host.status().context_tokens, Some(150));
    assert_eq!(host.status().total_usage, Some(tokens(1_550, 4)));
}
