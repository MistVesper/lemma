use lemma_core::FailureReason;
use lemma_core::wire::Reply;
use lemma_surface::{ClientFailure, SurfaceEffect, SurfaceInput, TurnState};

use crate::host::{EPOCH, Host};
use crate::messages::{answer, failure, snapshot, step_started, text_delta, user};

fn running() -> Host {
    Host::running(vec![user("u1", None, "q1")], "u1")
}

fn internal() -> ClientFailure {
    ClientFailure::Answered(failure(FailureReason::Internal))
}

#[test]
fn the_three_retryable_failures_back_off_from_500_ms_to_10_s() {
    let mut host = running();
    let (mut ticket, _) = host.watch();
    let causes = [
        internal(),
        ClientFailure::EngineDisconnected,
        ClientFailure::RequestTimeout,
    ];

    let mut delays = Vec::new();
    for cause in causes.iter().cycle().take(7) {
        host.fail_watch(ticket, cause.clone());
        assert_eq!(host.is_reconnecting(), Some(true));
        let (retry, delay) = host.delay();
        delays.push(delay);
        host.apply(SurfaceInput::RetryElapsed(retry));
        ticket = host.watch().0;
    }

    assert_eq!(delays, [500, 1_000, 2_000, 4_000, 8_000, 10_000, 10_000]);
    assert_eq!(host.last_turn().state, TurnState::Open);
}

#[test]
fn a_broken_watch_resumes_after_the_last_event_and_starts_the_wait_over() {
    let mut host = running();
    let (ticket, _) = host.watch();
    host.frame(ticket, vec![step_started("a1", "u1"), text_delta(0, "He")]);

    host.fail_watch(ticket, ClientFailure::EngineDisconnected);
    let (retry, _) = host.delay();
    host.apply(SurfaceInput::RetryElapsed(retry));
    let (ticket, request) = host.watch();
    assert_eq!((request.after_seq, request.epoch), (2, EPOCH));
    host.frame(ticket, vec![text_delta(0, "llo")]);

    assert_eq!(host.last_reply(), "Hello");
    assert_eq!(host.is_reconnecting(), Some(false));
    host.fail_watch(ticket, ClientFailure::EngineDisconnected);
    assert_eq!(host.delay().1, 500);
}

#[test]
fn a_reset_loads_the_messages_and_a_later_break_still_shows_reconnecting() {
    let mut host = running();
    let (first, _) = host.watch();
    host.fail_watch(first, ClientFailure::EngineDisconnected);
    let (retry, _) = host.delay();
    host.apply(SurfaceInput::RetryElapsed(retry));
    let (second, _) = host.watch();

    host.reset(second);
    assert_eq!(host.is_reconnecting(), Some(false));
    let stopped = host.effects();
    let [SurfaceEffect::StopWatch(ticket), SurfaceEffect::Call(load)] = &stopped[..] else {
        panic!("{stopped:?}");
    };
    assert_eq!(*ticket, second);
    let messages = snapshot(vec![user("u1", None, "q1")], Some("u1"));
    host.reply(load.ticket, Reply::ListMessages(messages));
    let (third, request) = host.watch();
    assert_eq!((request.after_seq, request.epoch), (0, 0));

    host.fail_watch(third, ClientFailure::EngineDisconnected);

    assert_eq!(host.is_reconnecting(), Some(true));
}

#[test]
fn reconnecting_lasts_until_a_frame_arrives_even_when_the_messages_load_again() {
    let mut host = running();
    let (ticket, _) = host.watch();

    host.apply(SurfaceInput::WatchEnded(ticket));
    let (retry, delay) = host.delay();
    assert_eq!(delay, 500);
    host.apply(SurfaceInput::RetryElapsed(retry));
    host.reply_messages(snapshot(vec![user("u1", None, "q1")], Some("u1")));
    let (ticket, _) = host.watch();
    assert_eq!(host.is_reconnecting(), Some(true));
    host.frame(ticket, vec![step_started("a1", "u1")]);

    assert_eq!(host.is_reconnecting(), Some(false));
}

#[test]
fn messages_that_fail_to_load_during_a_run_are_retried_like_a_broken_watch() {
    let mut host = running();
    let (ticket, _) = host.watch();
    host.reset(ticket);

    let (load, _) = host.call();
    host.effects();

    host.fail_call(load, ClientFailure::EngineDisconnected);
    let (retry, delay) = host.delay();
    assert_eq!(delay, 500);
    host.apply(SurfaceInput::RetryElapsed(retry));
    let done = vec![user("u1", None, "q1"), answer("a1", "u1", "r1")];
    host.reply_messages(snapshot(done, None));

    assert_eq!(host.last_turn().state, TurnState::Done);
    assert_eq!(host.status().run, None);
    assert_eq!(host.effects(), [], "an idle session is not watched");
}

#[test]
fn frames_and_delays_of_an_earlier_watch_are_ignored() {
    let mut host = running();
    let (stale, _) = host.watch();
    host.fail_watch(stale, ClientFailure::EngineDisconnected);
    let (retry, _) = host.delay();

    host.frame(stale, vec![step_started("a1", "u1"), text_delta(0, "late")]);
    host.fail_watch(stale, ClientFailure::EngineDisconnected);
    assert_eq!(host.last_reply(), "");
    assert_eq!(host.effects(), []);
    host.apply(SurfaceInput::RetryElapsed(retry));
    host.watch();
    host.apply(SurfaceInput::RetryElapsed(retry));

    assert_eq!(host.effects(), []);
}

#[test]
fn a_watch_that_breaks_twice_before_a_frame_resumes_from_the_same_event() {
    let mut host = running();
    let (ticket, _) = host.watch();
    host.frame(ticket, vec![step_started("a1", "u1"), text_delta(0, "He")]);

    host.fail_watch(ticket, ClientFailure::EngineDisconnected);
    let (retry, _) = host.delay();
    host.apply(SurfaceInput::RetryElapsed(retry));
    let (ticket, _) = host.watch();
    host.fail_watch(ticket, ClientFailure::EngineDisconnected);
    let (retry, _) = host.delay();
    host.apply(SurfaceInput::RetryElapsed(retry));

    let (_, request) = host.watch();
    assert_eq!((request.after_seq, request.epoch), (2, EPOCH));
}
