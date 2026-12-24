use lemma_core::FailureReason;
use lemma_core::wire::{BranchTarget, InputDelivery, Request, WatchSessionRequest};
use lemma_surface::{
    CallEffect, ClientFailure, SurfaceEffect, SurfaceInput, SurfacePhase, TurnState,
};

use crate::host::Host;
use crate::messages::{answer, failure, snapshot, user};

#[test]
fn the_first_load_asks_for_the_messages_under_the_first_ticket() {
    let mut host = Host::loading();

    let effects = host.effects();

    assert!(
        matches!(
            &effects[..],
            [SurfaceEffect::Call(CallEffect { ticket: 1, request: Request::ListMessages(request) })]
                if request.session_id == "s1"
        ),
        "{effects:?}"
    );
    assert_eq!(host.status().phase, SurfacePhase::Loading);
    host.apply(SurfaceInput::Load);
    assert_eq!(host.effects(), [], "a load is already on its way");
}

#[test]
fn an_idle_session_shows_its_turns_and_a_running_one_is_watched_from_its_start() {
    let messages = || vec![user("u1", None, "q1"), answer("a1", "u1", "r1")];
    let mut idle = Host::idle(messages());
    let mut running = Host::running(vec![user("u1", None, "q1")], "u1");

    assert_eq!(idle.status().phase, SurfacePhase::Ready);
    assert_eq!(idle.status().run, None);
    assert_eq!(idle.last_reply(), "r1");
    assert_eq!(idle.last_turn().state, TurnState::Done);
    assert_eq!(idle.effects(), []);
    assert_eq!(
        running.watch().1,
        WatchSessionRequest {
            session_id: "s1".to_owned(),
            after_seq: 0,
            epoch: 0,
        }
    );
    assert_eq!(running.last_turn().state, TurnState::Open);
    assert!(running.last_turn().pending, "nothing answers yet");
}

#[test]
fn a_failed_load_offers_a_retry() {
    let mut host = Host::loading();
    let refused = ClientFailure::Answered(failure(FailureReason::SessionNotFound));
    let (ticket, _) = host.call();

    host.fail_call(ticket, refused.clone());

    assert_eq!(host.status().phase, SurfacePhase::LoadFailed(refused));
    assert_eq!(host.effects(), []);
    host.apply(SurfaceInput::Load);
    assert_eq!(host.status().phase, SurfacePhase::Loading);
    host.reply_messages(snapshot(vec![user("u1", None, "q1")], None));
    assert_eq!(host.status().phase, SurfacePhase::Ready);
    assert_eq!(host.questions(), ["q1"]);
}

#[test]
fn a_message_submitted_before_the_messages_arrive_starts_its_turn_after_them() {
    let mut host = Host::loading();

    host.submit("early");
    assert!(
        host.turns.is_empty(),
        "nothing is shown before the snapshot"
    );
    host.reply_messages(snapshot(
        vec![user("u1", None, "q1"), answer("a1", "u1", "r1")],
        None,
    ));

    assert_eq!(host.questions(), ["q1", "early"]);
    let (_, sent) = host.sent();
    assert_eq!(sent.content, "early");
    assert_eq!(sent.delivery, InputDelivery::Start);
    assert_eq!(sent.branch, BranchTarget::ActiveLeaf);
    assert_eq!(host.effects(), [], "one request is sent");
}

#[test]
fn a_message_submitted_before_a_running_turn_is_known_queues_on_it() {
    let mut host = Host::loading();

    host.submit("early");
    host.reply_messages(snapshot(vec![user("u1", None, "q1")], Some("u1")));

    let (_, sent) = host.sent();
    assert_eq!(sent.delivery, InputDelivery::FollowUp);
    assert_eq!(host.questions(), ["q1"]);
}

#[test]
fn messages_held_for_a_failed_load_return_to_the_composer_in_one_piece() {
    let mut host = Host::loading();
    host.submit("first");
    host.submit("second");
    let (ticket, _) = host.call();

    host.fail_call(ticket, ClientFailure::RequestTimeout);
    host.submit("third");

    assert_eq!(
        host.effects(),
        [
            SurfaceEffect::RestoreDraft("first\n\nsecond".to_owned()),
            SurfaceEffect::RestoreDraft("third".to_owned()),
        ]
    );
}

#[test]
fn results_for_dropped_tickets_change_nothing() {
    let mut host = Host::loading();
    let (stale, _) = host.call();

    host.apply(SurfaceInput::Close);
    host.effects();
    host.apply(SurfaceInput::Load);
    host.fail_call(stale, ClientFailure::EngineDisconnected);
    assert_eq!(host.status().phase, SurfacePhase::Loading);
    let (current, _) = host.call();

    assert!(current > stale, "tickets are never reused");
    assert_eq!(host.effects(), []);
}

#[test]
fn closing_stops_the_watch_and_ignores_what_it_still_delivers() {
    let mut host = Host::running(vec![user("u1", None, "q1")], "u1");
    let (ticket, _) = host.watch();
    let revision = host.status().tree_revision;

    host.apply(SurfaceInput::Close);

    assert_eq!(
        host.effects().first(),
        Some(&SurfaceEffect::StopWatch(ticket))
    );
    assert!(host.turns.is_empty(), "the turns are gone");
    assert!(host.status().tree_revision > revision, "the tree changed");
    host.apply(SurfaceInput::WatchEnded(ticket));
    assert_eq!(host.effects(), []);
}

#[test]
fn a_loaded_session_can_be_refreshed_while_it_is_idle() {
    let mut host = Host::idle(vec![user("u1", None, "q1"), answer("a1", "u1", "r1")]);

    host.apply(SurfaceInput::Load);
    assert_eq!(host.status().phase, SurfacePhase::Ready);
    assert_eq!(host.questions(), ["q1"], "the turns stay meanwhile");
    host.reply_messages(snapshot(
        vec![
            user("u1", None, "q1"),
            answer("a1", "u1", "r1"),
            user("u2", Some("a1"), "q2"),
        ],
        Some("u2"),
    ));

    assert_eq!(host.questions(), ["q1", "q2"]);
    host.watch();
}
