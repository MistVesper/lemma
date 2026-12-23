use lemma_core::FailureReason;
use lemma_core::wire::{
    InputDisposition, QueueDelivery, QueuedInput, Reply, Request, SessionEventKind,
};
use lemma_surface::{
    ClientFailure, DockView, FailureAction, SurfaceEffect, SurfaceInput, TurnState,
};

use crate::host::Host;
use crate::messages::{
    MODEL, PROVIDER, aborted, answer, failed, failure, settled, step_started, text_delta,
    turn_started, user,
};

fn running() -> Host {
    Host::running(vec![user("u1", None, "q1")], "u1")
}

#[test]
fn a_run_ends_with_its_last_event_and_stops_its_watch() {
    let mut host = running();
    let (ticket, _) = host.watch();

    host.frame(
        ticket,
        vec![
            step_started("a1", "u1"),
            text_delta(0, "r1"),
            settled(answer("a1", "u1", "r1")),
            SessionEventKind::TurnDone,
        ],
    );

    assert_eq!(host.last_turn().state, TurnState::Done);
    assert_eq!(host.status().run, None);
    assert_eq!(host.effects(), [SurfaceEffect::StopWatch(ticket)]);
    assert_eq!(host.tree_ids(), ["u1", "a1"]);
}

#[test]
fn a_refused_watch_fails_the_turn_without_a_made_up_message() {
    let mut host = running();
    let (ticket, _) = host.watch();
    host.frame(ticket, vec![step_started("a1", "u1"), text_delta(0, "par")]);
    let refused = ClientFailure::Answered(failure(FailureReason::ProviderFailure));

    host.fail_watch(ticket, refused.clone());

    let Some(DockView::TurnFailed(dock)) = &host.status().dock else {
        panic!("{:?}", host.status().dock);
    };
    assert_eq!(dock.failure, refused);
    assert_eq!(
        dock.actions,
        [FailureAction::Retry, FailureAction::SwitchModel]
    );
    assert_eq!(dock.question_id.as_deref(), Some("u1"));
    assert_eq!(host.last_turn().state, TurnState::Failed(refused));
    assert_eq!(host.last_reply(), "par");
    assert_eq!(host.status().run, None);
    assert_eq!(host.tree_ids(), ["u1"]);
    assert_eq!(host.effects(), [], "nothing is retried");
}

#[test]
fn a_failed_turn_offers_the_actions_of_its_reply() {
    let mut host = running();
    let (ticket, _) = host.watch();
    let cause = failure(FailureReason::QuotaExhausted);

    host.frame(
        ticket,
        vec![
            settled(failed("a1", "u1", cause.clone())),
            SessionEventKind::TurnError(cause.clone()),
        ],
    );

    let Some(DockView::TurnFailed(dock)) = &host.status().dock else {
        panic!("{:?}", host.status().dock);
    };
    assert_eq!(dock.failure, ClientFailure::Answered(cause));
    assert_eq!(dock.actions, [FailureAction::SwitchModel]);
    let model = dock.model.as_ref().map(|choice| choice.model.as_str());
    assert_eq!(model, Some(MODEL));
}

#[test]
fn a_failure_the_engine_could_not_store_still_fails_the_turn() {
    let mut host = running();
    let (ticket, _) = host.watch();
    let cause = failure(FailureReason::Internal);

    host.frame(ticket, vec![SessionEventKind::TurnError(cause.clone())]);

    let failed = TurnState::Failed(ClientFailure::Answered(cause));
    assert_eq!(host.last_turn().state, failed);
    assert_eq!(host.tree_ids(), ["u1"]);
}

#[test]
fn a_stopped_turn_stays_open_until_the_watch_delivers_its_end() {
    let mut host = running();
    let (watch, _) = host.watch();
    host.frame(watch, vec![step_started("a1", "u1"), text_delta(0, "par")]);

    host.apply(SurfaceInput::Stop);
    let (ticket, request) = host.call();
    assert!(matches!(request, Request::AbortSession(_)), "{request:?}");
    host.apply(SurfaceInput::Stop);
    assert_eq!(host.effects(), [], "one abort is enough");
    host.reply(ticket, Reply::AbortSession);
    assert_eq!(host.last_turn().state, TurnState::Open);
    assert!(host.status().run.is_some(), "the watch goes on");

    host.frame(
        watch,
        vec![settled(aborted("a1", "u1")), SessionEventKind::TurnAborted],
    );
    assert_eq!(host.last_turn().state, TurnState::Aborted);
    assert_eq!(host.status().run, None);
}

#[test]
fn a_failed_stop_is_reported_and_the_turn_runs_on() {
    let mut host = running();
    host.watch();
    host.apply(SurfaceInput::Stop);
    let (ticket, _) = host.call();

    host.fail_call(ticket, ClientFailure::RequestTimeout);

    assert_eq!(
        host.effects(),
        [SurfaceEffect::Notify(ClientFailure::RequestTimeout)]
    );
    assert_eq!(host.last_turn().state, TurnState::Open);
}

#[test]
fn a_question_stopped_on_its_way_is_aborted_once_it_started() {
    let mut host = Host::idle(Vec::new());
    host.submit("q1");
    let (ticket, _) = host.sent();

    host.apply(SurfaceInput::Stop);
    assert_eq!(host.effects(), []);
    host.accept(ticket, "u1", InputDisposition::Started);

    host.watch();
    let (_, request) = host.call();
    assert!(matches!(request, Request::AbortSession(_)), "{request:?}");
}

#[test]
fn a_queued_turn_continues_the_run() {
    let mut host = running();
    let (ticket, _) = host.watch();
    let queued = QueuedInput {
        message_id: "u2".to_owned(),
        content: "q2".to_owned(),
        provider_id: PROVIDER.to_owned(),
        model: MODEL.to_owned(),
        delivery: QueueDelivery::FollowUp,
    };

    host.frame(ticket, vec![SessionEventKind::QueueUpdated(vec![queued])]);
    let waiting = host.status().run.as_ref().map(|run| run.queued_count);
    assert_eq!(waiting, Some(1));
    host.frame(
        ticket,
        vec![
            settled(answer("a1", "u1", "r1")),
            SessionEventKind::TurnDone,
            SessionEventKind::QueueUpdated(Vec::new()),
            turn_started("u2", Some("a1"), "q2"),
            settled(user("u2", Some("a1"), "q2")),
        ],
    );

    let states: Vec<_> = host.turns.iter().map(|turn| &turn.state).collect();
    assert_eq!(states, [&TurnState::Done, &TurnState::Open]);
    assert_eq!(host.effects(), [], "the same watch goes on");
}

#[test]
fn a_message_that_missed_the_end_of_the_run_starts_a_turn_that_is_followed() {
    let done = || {
        vec![
            settled(answer("a1", "u1", "r1")),
            SessionEventKind::TurnDone,
        ]
    };
    let mut reply_last = running();
    let (watch, _) = reply_last.watch();
    reply_last.submit("q2");
    let (ticket, _) = reply_last.sent();
    reply_last.frame(watch, done());
    reply_last.effects();
    reply_last.accept(ticket, "u2", InputDisposition::Started);

    let mut reply_first = running();
    let (watch, _) = reply_first.watch();
    reply_first.submit("q2");
    let (ticket, _) = reply_first.sent();
    reply_first.accept(ticket, "u2", InputDisposition::Started);
    reply_first.frame(watch, done());

    for mut host in [reply_last, reply_first] {
        assert_eq!(host.questions(), ["q1", "q2"]);
        assert_eq!(host.last_turn().state, TurnState::Open);
        assert_eq!(host.watch().1.after_seq, 0);
    }
}

#[test]
fn a_run_that_ends_before_its_reply_settled_shows_it_as_stopped() {
    let mut host = running();
    let (ticket, _) = host.watch();

    host.frame(
        ticket,
        vec![
            step_started("a1", "u1"),
            text_delta(0, "par"),
            SessionEventKind::TurnAborted,
        ],
    );

    assert_eq!(host.last_turn().state, TurnState::Aborted);
    assert_eq!(host.last_reply(), "par");
    assert_eq!(host.tree_ids(), ["u1"]);
    host.submit("q2");
    assert_eq!(host.questions(), ["q1", "q2"]);
    assert_eq!(host.turns[0].reply, None, "the unsettled reply is gone");
}
