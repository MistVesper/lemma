use lemma_core::FailureReason;
use lemma_core::wire::{BranchTarget, InputDelivery, Reply, Request, Session};
use lemma_surface::{
    ClientFailure, DockView, LabelInput, RegenerateInput, SurfaceEffect, SurfaceInput,
};

use crate::host::Host;
use crate::messages::{answer, failed, failure, snapshot, user};

fn two_turns() -> Host {
    Host::idle(vec![
        user("u1", None, "q1"),
        answer("a1", "u1", "r1"),
        user("u2", Some("a1"), "q2"),
        answer("a2", "u2", "r2"),
    ])
}

fn replaces(draft: &str) -> SurfaceEffect {
    SurfaceEffect::ReplaceDraft(draft.to_owned())
}

fn busy() -> ClientFailure {
    ClientFailure::Answered(failure(FailureReason::SessionBusy))
}

fn session_at(leaf_id: &str) -> Session {
    Session {
        id: "s1".to_owned(),
        title: String::new(),
        leaf_id: Some(leaf_id.to_owned()),
        updated_at: 1,
        directory: None,
        active_message_id: None,
    }
}

#[test]
fn consecutive_rewinds_keep_the_draft_from_before_the_first() {
    let mut host = two_turns();

    host.rewind("u2", "unsent thought");
    assert_eq!(host.effects(), [replaces("q2")]);
    assert_eq!(host.questions(), ["q1"]);
    assert_eq!(host.status().dock, Some(DockView::Rewinding));
    host.rewind("u1", "q2 edited");
    assert_eq!(host.effects(), [replaces("q1")]);
    assert!(host.turns.is_empty(), "the question is a root");
    host.apply(SurfaceInput::CancelRewind);

    assert_eq!(host.effects(), [replaces("unsent thought")]);
    assert_eq!(host.questions(), ["q1", "q2"]);
    assert_eq!(host.status().dock, None);
}

#[test]
fn a_message_sent_while_rewound_branches_above_the_question() {
    let mut below_a_reply = two_turns();
    below_a_reply.rewind("u2", "");
    below_a_reply.submit("q2 again");
    let mut at_the_root = two_turns();
    at_the_root.rewind("u1", "");
    at_the_root.submit("q1 again");

    let (_, sent) = below_a_reply.sent();
    assert_eq!(sent.branch, BranchTarget::Message("a1".to_owned()));
    assert_eq!(sent.delivery, InputDelivery::Start);
    assert_eq!(below_a_reply.questions(), ["q1", "q2 again"]);
    assert_eq!(below_a_reply.status().dock, None);
    assert_eq!(at_the_root.sent().1.branch, BranchTarget::Root);
    assert_eq!(at_the_root.questions(), ["q1 again"]);
}

#[test]
fn a_refused_branch_brings_the_rewind_back() {
    let mut host = two_turns();
    host.rewind("u2", "unsent thought");
    host.effects();
    host.submit("q2 again");
    let (ticket, _) = host.sent();

    host.fail_call(ticket, busy());

    assert_eq!(host.questions(), ["q1"]);
    assert_eq!(host.status().dock, Some(DockView::Rewinding));
    host.effects();
    host.apply(SurfaceInput::CancelRewind);
    assert_eq!(host.effects(), [replaces("unsent thought")]);
    assert_eq!(host.questions(), ["q1", "q2"]);
}

#[test]
fn a_rewind_survives_loading_an_idle_session_again() {
    let mut host = two_turns();
    host.rewind("u2", "unsent thought");
    host.submit("q2 again");
    let (ticket, _) = host.sent();
    host.fail_call(ticket, ClientFailure::EngineDisconnected);

    host.reply_messages(snapshot(
        vec![
            user("u1", None, "q1"),
            answer("a1", "u1", "r1"),
            user("u2", Some("a1"), "q2"),
            answer("a2", "u2", "r2"),
        ],
        None,
    ));

    assert_eq!(host.questions(), ["q1"]);
    host.apply(SurfaceInput::CancelRewind);
    assert_eq!(host.questions(), ["q1", "q2"]);
}

#[test]
fn closing_or_leaving_the_branch_restores_the_draft_first() {
    let mut closed = two_turns();
    closed.rewind("u2", "unsent thought");
    closed.effects();
    closed.apply(SurfaceInput::Close);
    assert_eq!(closed.effects(), [replaces("unsent thought")]);

    let mut switched = two_turns();
    switched.rewind("u2", "unsent thought");
    switched.effects();
    switched.apply(SurfaceInput::SelectLeaf("a1".to_owned()));
    assert_eq!(switched.questions(), ["q1", "q2"], "the leaf moves later");
    let effects = switched.effects();
    let [draft, SurfaceEffect::Call(call)] = &effects[..] else {
        panic!("{effects:?}");
    };
    assert_eq!(draft, &replaces("unsent thought"));
    assert!(
        matches!(&call.request, Request::SetSessionLeaf(request)
            if request.leaf_id.as_deref() == Some("a1")),
        "{call:?}"
    );
    switched.reply(call.ticket, Reply::SetSessionLeaf(session_at("a1")));
    assert_eq!(switched.questions(), ["q1"]);
    assert_eq!(switched.status().dock, None);
}

#[test]
fn a_message_waits_for_the_branch_switch_it_follows() {
    let mut host = two_turns();
    host.apply(SurfaceInput::SelectLeaf("a1".to_owned()));
    let (ticket, _) = host.call();

    host.submit("q3");
    assert_eq!(host.effects(), []);
    host.reply(ticket, Reply::SetSessionLeaf(session_at("a1")));
    assert_eq!(host.questions(), ["q1", "q3"]);
    assert_eq!(host.sent().1.branch, BranchTarget::ActiveLeaf);

    let mut refused = two_turns();
    refused.apply(SurfaceInput::SelectLeaf("a1".to_owned()));
    let (ticket, _) = refused.call();
    refused.submit("q3");
    refused.fail_call(ticket, busy());
    assert_eq!(
        refused.effects(),
        [
            SurfaceEffect::RestoreDraft("q3".to_owned()),
            SurfaceEffect::Notify(busy()),
        ]
    );
    assert_eq!(refused.questions(), ["q1", "q2"]);
}

#[test]
fn any_closed_turn_can_be_regenerated_after_restoring_the_draft() {
    let mut host = two_turns();
    host.rewind("u2", "unsent thought");
    host.effects();

    host.regenerate("u1");

    assert_eq!(host.questions(), ["q1"]);
    assert_eq!(host.last_turn().question_id, None);
    let (ticket, sent) = host.sent();
    assert_eq!(
        (sent.content.as_str(), sent.branch),
        ("q1", BranchTarget::Root)
    );
    assert_eq!(host.effects(), [replaces("unsent thought")]);
    host.fail_call(ticket, busy());
    assert_eq!(host.questions(), ["q1", "q2"]);
    assert_eq!(
        host.effects(),
        [SurfaceEffect::Notify(busy())],
        "the user typed nothing"
    );
}

#[test]
fn a_failed_turn_is_retried_by_regenerating_it() {
    let mut host = Host::idle(vec![
        user("u1", None, "q1"),
        answer("a1", "u1", "r1"),
        user("u2", Some("a1"), "q2"),
        failed("a2", "u2", failure(FailureReason::ProviderTimeout)),
    ]);

    host.regenerate("u2");

    let (_, sent) = host.sent();
    assert_eq!(sent.content, "q2");
    assert_eq!(sent.branch, BranchTarget::Message("a1".to_owned()));
}

#[test]
fn regenerating_without_a_model_changes_nothing() {
    let mut host = two_turns();
    host.rewind("u2", "unsent thought");
    host.effects();

    host.apply(SurfaceInput::Regenerate(RegenerateInput {
        question_id: "u1".to_owned(),
        target: None,
    }));

    assert_eq!(host.effects(), []);
    assert_eq!(host.status().dock, Some(DockView::Rewinding));
}

#[test]
fn branches_stay_put_while_a_turn_runs() {
    let mut host = Host::running(vec![user("u1", None, "q1")], "u1");
    host.effects();

    host.rewind("u1", "draft");
    host.regenerate("u1");
    host.apply(SurfaceInput::SelectLeaf("u1".to_owned()));
    host.apply(SurfaceInput::Load);

    assert_eq!(host.effects(), []);
    assert_eq!(host.questions(), ["q1"]);
}

#[test]
fn a_saved_label_shows_in_the_session_tree() {
    let mut host = two_turns();
    host.apply(SurfaceInput::SetLabel(LabelInput {
        message_id: "a2".to_owned(),
        label: " pinned ".to_owned(),
    }));
    let (ticket, request) = host.call();
    assert!(
        matches!(&request, Request::SetMessageLabel(request) if request.label == "pinned"),
        "{request:?}"
    );
    let revision = host.status().tree_revision;

    let mut labelled = answer("a2", "u2", "r2");
    labelled.label = Some("pinned".to_owned());
    host.reply(ticket, Reply::SetMessageLabel(labelled));

    let labels: Vec<_> = host
        .surface
        .tree()
        .into_iter()
        .map(|row| row.label)
        .collect();
    assert_eq!(labels, [None, None, None, Some("pinned".to_owned())]);
    assert!(host.status().tree_revision > revision, "the tree changed");
    assert_eq!(host.output.turns, None);
}

#[test]
fn ids_the_session_does_not_have_change_nothing() {
    let mut host = two_turns();
    let shown = host.output.status.clone();

    host.rewind("a1", "a reply is no question");
    host.regenerate("gone");
    host.apply(SurfaceInput::SelectLeaf("gone".to_owned()));
    host.apply(SurfaceInput::SetLabel(LabelInput {
        message_id: "gone".to_owned(),
        label: "pinned".to_owned(),
    }));

    assert_eq!(host.effects(), []);
    assert_eq!(host.status(), &shown);
}
