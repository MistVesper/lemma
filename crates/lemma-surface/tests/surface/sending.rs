use lemma_core::FailureReason;
use lemma_core::wire::{BranchTarget, InputDelivery, InputDisposition, Reply, Request};
use lemma_surface::{
    ClientFailure, DockView, SubmitInput, SurfaceEffect, SurfaceInput, SurfacePhase, TurnState,
};

use crate::host::{Host, NOW, target};
use crate::messages::{
    ENDPOINT, MODEL, answer, failed, failure, settled, snapshot, step_started, text_delta,
    turn_started, user,
};

fn answered() -> Host {
    Host::idle(vec![user("u1", None, "q1"), answer("a1", "u1", "r1")])
}

fn busy() -> ClientFailure {
    ClientFailure::Answered(failure(FailureReason::SessionBusy))
}

#[test]
fn a_question_is_shown_at_once_without_entering_the_session_tree() {
    let mut host = answered();
    let tree = host.surface.tree();

    host.submit("q2");

    let (_, sent) = host.sent();
    assert_eq!(sent.session_id, "s1");
    assert_eq!(
        (sent.endpoint_id, sent.model),
        (ENDPOINT.into(), MODEL.into())
    );
    assert_eq!(sent.branch, BranchTarget::ActiveLeaf);
    let turn = host.last_turn();
    assert_eq!((turn.question.as_str(), turn.asked_at), ("q2", NOW));
    assert_eq!((&turn.question_id, &turn.state), (&None, &TurnState::Open));
    assert_eq!(host.surface.tree(), tree);
    assert!(host.status().run.is_some(), "the turn can be stopped");
}

#[test]
fn a_turn_keeps_its_key_when_the_engine_accepts_and_settles_its_question() {
    let mut host = answered();
    host.submit("q2");
    let key = host.last_turn().key.clone();

    let (ticket, _) = host.sent();
    host.accept(ticket, "u2", InputDisposition::Started);
    let (watch, request) = host.watch();
    assert_eq!((request.after_seq, request.epoch), (0, 0));
    assert_eq!(host.last_turn().question_id.as_deref(), Some("u2"));
    assert_eq!(host.last_turn().key, key);

    host.frame(
        watch,
        vec![
            turn_started("u2", Some("a1"), "q2"),
            settled(user("u2", Some("a1"), "q2")),
            step_started("a2", "u2"),
            text_delta(0, "r2"),
        ],
    );
    assert_eq!(host.last_turn().key, key);
    host.frame(watch, vec![settled(answer("a2", "u2", "r2"))]);
    host.reset(watch);
    host.reply_messages(snapshot(
        vec![
            user("u1", None, "q1"),
            answer("a1", "u1", "r1"),
            user("u2", Some("a1"), "q2"),
            answer("a2", "u2", "r2"),
        ],
        None,
    ));

    assert_eq!(host.last_turn().key, key, "loading again keeps the key");
    assert_eq!(host.last_turn().state, TurnState::Done);
    assert_eq!(host.questions(), ["q1", "q2"]);
}

#[test]
fn a_refused_question_is_undone_and_returns_to_the_composer() {
    let mut host = answered();
    let before = (host.turns.clone(), host.surface.tree());
    host.submit("q2");
    let (ticket, _) = host.sent();

    host.fail_call(ticket, busy());

    assert_eq!((host.turns.clone(), host.surface.tree()), before);
    assert_eq!(host.status().run, None);
    assert_eq!(
        host.effects(),
        [
            SurfaceEffect::RestoreDraft("q2".to_owned()),
            SurfaceEffect::Notify(busy()),
        ]
    );
}

#[test]
fn a_disconnect_while_sending_loads_the_messages_to_find_out_what_arrived() {
    let mut host = answered();
    host.submit("q2");
    let (ticket, _) = host.sent();

    host.fail_call(ticket, ClientFailure::EngineDisconnected);
    let effects = host.effects();
    let [
        SurfaceEffect::RestoreDraft(draft),
        SurfaceEffect::Notify(ClientFailure::EngineDisconnected),
        SurfaceEffect::Call(load),
    ] = &effects[..]
    else {
        panic!("{effects:?}");
    };
    assert_eq!(draft, "q2");
    assert!(matches!(load.request, Request::ListMessages(_)), "{load:?}");
    host.submit("q3");
    assert_eq!(host.effects(), [], "sending waits for the messages");

    let delivered = vec![
        user("u1", None, "q1"),
        answer("a1", "u1", "r1"),
        user("u2", Some("a1"), "q2"),
    ];
    host.reply(
        load.ticket,
        Reply::ListMessages(snapshot(delivered, Some("u2"))),
    );

    assert_eq!(host.questions(), ["q1", "q2"]);
    host.watch();
    assert_eq!(host.sent().1.delivery, InputDelivery::FollowUp);
}

#[test]
fn a_failed_load_after_a_disconnect_can_be_retried() {
    let mut host = answered();
    host.submit("q2");
    let (ticket, _) = host.sent();
    host.fail_call(ticket, ClientFailure::EngineDisconnected);
    let (load, _) = host.call();

    host.fail_call(load, ClientFailure::EngineDisconnected);

    let phase = SurfacePhase::LoadFailed(ClientFailure::EngineDisconnected);
    assert_eq!(host.status().phase, phase);
    assert_eq!(host.questions(), ["q1"], "the known turns stay");
}

#[test]
fn a_queued_message_that_fails_returns_to_the_composer() {
    let mut host = Host::running(vec![user("u1", None, "q1")], "u1");
    host.effects();

    host.submit("later");
    let (follow_up, sent) = host.sent();
    assert_eq!(sent.delivery, InputDelivery::FollowUp);
    host.steer("now");
    let (steer, sent) = host.sent();
    assert_eq!(sent.delivery, InputDelivery::Steer);
    assert_eq!(sent.branch, BranchTarget::ActiveLeaf);
    host.fail_call(follow_up, busy());
    host.fail_call(steer, ClientFailure::EngineDisconnected);

    assert_eq!(
        host.effects(),
        [
            SurfaceEffect::RestoreDraft("later".to_owned()),
            SurfaceEffect::Notify(busy()),
            SurfaceEffect::RestoreDraft("now".to_owned()),
            SurfaceEffect::Notify(ClientFailure::EngineDisconnected),
        ]
    );
    assert!(host.status().run.is_some(), "the turn runs on");
}

#[test]
fn messages_typed_while_a_question_is_on_its_way_follow_it() {
    let mut host = answered();
    host.submit("q2");
    let (ticket, _) = host.sent();

    host.submit("q3");
    assert_eq!(host.effects(), []);
    let queued = host.status().run.as_ref().map(|run| run.queued_count);
    assert_eq!(queued, Some(1));
    host.accept(ticket, "u2", InputDisposition::Started);

    host.watch();
    let (_, sent) = host.sent();
    assert_eq!(
        (sent.content.as_str(), sent.delivery),
        ("q3", InputDelivery::FollowUp)
    );
}

#[test]
fn everything_unsent_returns_when_the_question_before_it_fails() {
    let mut host = answered();
    host.submit("q2");
    let (ticket, _) = host.sent();
    host.submit("q3");

    host.fail_call(ticket, busy());

    assert_eq!(
        host.effects(),
        [
            SurfaceEffect::RestoreDraft("q2\n\nq3".to_owned()),
            SurfaceEffect::Notify(busy()),
        ]
    );
}

#[test]
fn a_steer_on_an_idle_session_starts_a_turn() {
    let mut host = answered();

    host.steer("q2");

    assert_eq!(host.sent().1.delivery, InputDelivery::Start);
    assert_eq!(host.questions(), ["q1", "q2"]);
}

#[test]
fn nothing_is_sent_without_a_model_or_a_text() {
    let mut host = answered();
    let without_model = SubmitInput {
        text: "q2".to_owned(),
        target: None,
    };
    let blank = SubmitInput {
        text: " \n".to_owned(),
        target: Some(target()),
    };

    host.apply(SurfaceInput::Submit(without_model));
    host.apply(SurfaceInput::Submit(blank));

    assert_eq!(
        host.effects(),
        [SurfaceEffect::RestoreDraft("q2".to_owned())]
    );
    assert_eq!(host.questions(), ["q1"]);
}

#[test]
fn a_new_question_leaves_a_failed_turn_behind() {
    let refused = failed("a1", "u1", failure(FailureReason::RateLimited));
    let mut host = Host::idle(vec![user("u1", None, "q1"), refused]);
    assert!(
        matches!(host.status().dock, Some(DockView::TurnFailed(_))),
        "{:?}",
        host.status().dock
    );

    host.submit("q2");

    assert_eq!(host.status().dock, None);
}

#[test]
fn a_reply_to_another_request_undoes_the_call_like_a_failure() {
    let mut host = answered();
    host.submit("q2");
    let (ticket, _) = host.sent();

    host.reply(ticket, Reply::AbortSession);

    assert_eq!(host.questions(), ["q1"]);
    assert_eq!(host.status().run, None);
    let effects = host.effects();
    let [
        SurfaceEffect::RestoreDraft(draft),
        SurfaceEffect::Notify(ClientFailure::Answered(reason)),
    ] = &effects[..]
    else {
        panic!("{effects:?}");
    };
    assert_eq!(draft, "q2");
    assert_eq!(reason.reason, FailureReason::Internal);
}
