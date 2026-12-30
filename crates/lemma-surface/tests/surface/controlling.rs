use lemma_core::FailureReason;
use lemma_core::wire::{
    InputDisposition, ListMessagesReply, Message, Reply, Request, Session, SessionControl,
    SessionEventKind,
};
use lemma_surface::{
    CallEffect, ClientFailure, ComposerControl, DockView, EditAvailability, InputRejection,
    SurfaceEffect, SurfaceInput, SurfacePhase, TurnState,
};

use crate::host::{Host, refusal};
use crate::messages::{
    answer, failed, failure, session_at, settled, snapshot, step_started, turn_started, user,
};

fn one_turn() -> Vec<Message> {
    vec![user("u1", None, "q1"), answer("a1", "u1", "r1")]
}

fn two_turns() -> Vec<Message> {
    let mut messages = one_turn();
    messages.extend([user("u2", Some("a1"), "q2"), answer("a2", "u2", "r2")]);
    messages
}

fn elsewhere(messages: Vec<Message>, active_id: Option<&str>, draft: &str) -> ListMessagesReply {
    ListMessagesReply {
        control: SessionControl::Elsewhere,
        draft: draft.to_owned(),
        ..snapshot(messages, active_id)
    }
}

/// A surface showing [`one_turn`] of a session another client controls.
fn observing() -> Host {
    let mut host = Host::loaded(elsewhere(one_turn(), None, ""));
    host.effects();
    host
}

/// The row of a session another client controls.
fn listed(leaf_id: &str, draft: &str) -> Session {
    Session {
        control: SessionControl::Elsewhere,
        draft: draft.to_owned(),
        ..session_at(leaf_id)
    }
}

fn running(message_id: &str) -> Session {
    Session {
        active_message_id: Some(message_id.to_owned()),
        ..listed(message_id, "")
    }
}

fn list(host: &mut Host, session: Session) -> Vec<SurfaceEffect> {
    host.apply(SurfaceInput::Listed(session));
    host.effects()
}

fn replaces(draft: &str) -> SurfaceEffect {
    SurfaceEffect::ReplaceDraft(draft.to_owned())
}

fn controlled_elsewhere() -> ClientFailure {
    ClientFailure::Answered(failure(FailureReason::SessionControlledElsewhere))
}

fn is_load(effects: &[SurfaceEffect]) -> bool {
    matches!(
        effects,
        [SurfaceEffect::Call(CallEffect {
            request: Request::ListMessages(_),
            ..
        })]
    )
}

fn is_release(effect: Option<&SurfaceEffect>) -> bool {
    matches!(
        effect,
        Some(SurfaceEffect::Call(CallEffect { request: Request::ReleaseControl(request), .. }))
            if request.session_id == "s1"
    )
}

#[test]
fn a_session_another_client_controls_opens_locked_with_the_draft_of_that_client() {
    let mut host = Host::loaded(elsewhere(two_turns(), None, "their draft"));

    assert_eq!(host.status().control, ComposerControl::Observing);
    assert_eq!(host.effects(), [replaces("their draft")]);
    host.refuses_edits(
        InputRejection::NotInControl,
        Some(FailureReason::SessionControlledElsewhere),
    );
    host.set_label("a1", "pinned");
    assert_eq!(host.output.rejected, Some(InputRejection::NotInControl));
    assert_eq!(
        host.effects(),
        [refusal(FailureReason::SessionControlledElsewhere)]
    );
    assert_eq!(host.questions(), ["q1", "q2"]);
    host.submit("mine");
    assert_eq!(
        host.effects(),
        [SurfaceEffect::RestoreDraft("mine".to_owned())]
    );
    assert_eq!(host.output.rejected, None, "the text is back already");
}

#[test]
fn the_locked_composer_follows_the_draft_as_it_is_written() {
    let mut host = observing();

    assert_eq!(list(&mut host, listed("a1", "h")), [replaces("h")]);
    assert_eq!(list(&mut host, listed("a1", "hello")), [replaces("hello")]);
    let other = Session {
        id: "s2".to_owned(),
        ..listed("x9", "other")
    };
    assert_eq!(list(&mut host, other), []);
    let freed = Session {
        control: SessionControl::Free,
        ..listed("a1", "")
    };
    assert_eq!(list(&mut host, freed), [replaces("")]);
    assert_eq!(host.status().control, ComposerControl::Observing);
}

#[test]
fn a_turn_of_the_other_client_is_loaded_watched_and_not_loaded_twice() {
    let mut host = observing();

    assert!(is_load(&list(&mut host, running("u2"))));
    let mut messages = one_turn();
    messages.push(user("u2", Some("a1"), "q2"));
    host.apply(SurfaceInput::Load);
    assert_eq!(host.effects(), [], "the load is on its way");
    host.reply(2, Reply::ListMessages(elsewhere(messages, Some("u2"), "")));
    let (watch, _) = host.watch();
    assert_eq!(host.questions(), ["q1", "q2"]);

    assert_eq!(list(&mut host, running("u2")), [], "the watch follows it");
    host.frame(
        watch,
        vec![
            turn_started("u2", Some("a1"), "q2"),
            step_started("a2", "u2"),
            settled(answer("a2", "u2", "r2")),
            SessionEventKind::TurnDone,
        ],
    );
    assert_eq!(host.effects(), [SurfaceEffect::StopWatch(watch)]);
    assert_eq!(list(&mut host, listed("a2", "")), []);
    assert_eq!(host.last_reply(), "r2");
}

#[test]
fn a_turn_that_starts_before_the_last_one_is_seen_to_end_is_loaded_after_it() {
    let mut host = Host::loaded(elsewhere(vec![user("u1", None, "q1")], Some("u1"), ""));
    let (watch, _) = host.watch();
    host.effects();

    assert_eq!(list(&mut host, running("u2")), []);
    host.frame(
        watch,
        vec![
            step_started("a1", "u1"),
            settled(answer("a1", "u1", "r1")),
            SessionEventKind::TurnDone,
        ],
    );

    let effects = host.effects();
    assert_eq!(effects.first(), Some(&SurfaceEffect::StopWatch(watch)));
    assert!(is_load(&effects[1..]), "{effects:?}");
}

#[test]
fn another_leaf_or_a_label_of_the_other_client_is_loaded_once() {
    let mut host = Host::loaded(elsewhere(two_turns(), None, ""));
    host.effects();
    assert_eq!(list(&mut host, listed("a2", "")), []);

    assert!(is_load(&list(&mut host, listed("a1", ""))));
    let moved = ListMessagesReply {
        leaf_id: Some("a1".to_owned()),
        ..elsewhere(two_turns(), None, "")
    };
    host.reply(2, Reply::ListMessages(moved.clone()));
    assert_eq!(host.questions(), ["q1"]);
    assert_eq!(host.effects(), []);

    assert!(is_load(&list(&mut host, listed("a1", ""))), "a label");
    host.reply(3, Reply::ListMessages(moved));
    assert_eq!(
        list(&mut host, listed("a1", "typing")),
        [replaces("typing")]
    );
    let renamed = Session {
        title: "Plans".to_owned(),
        ..listed("a1", "typing")
    };
    assert_eq!(list(&mut host, renamed), []);
}

#[test]
fn a_row_that_arrives_during_a_load_is_compared_with_its_messages() {
    let mut host = observing();
    list(&mut host, running("u2"));

    assert_eq!(list(&mut host, listed("a2", "")), []);
    let mut stale = one_turn();
    stale.push(user("u2", Some("a1"), "q2"));
    host.reply(2, Reply::ListMessages(elsewhere(stale, None, "")));
    assert!(is_load(&host.effects()), "the reply came after u2 alone");
    host.reply(3, Reply::ListMessages(elsewhere(two_turns(), None, "")));

    assert_eq!(host.effects(), []);
    assert_eq!(host.last_reply(), "r2");
}

#[test]
fn a_row_older_than_the_load_that_took_control_loads_nothing() {
    let mut host = Host::loading();
    let (ticket, _) = host.call();
    let older = Session {
        control: SessionControl::Free,
        ..listed("a1", "")
    };

    assert_eq!(list(&mut host, older), []);
    host.reply(ticket, Reply::ListMessages(snapshot(two_turns(), None)));

    assert_eq!(host.effects(), []);
    assert_eq!(host.status().control, ComposerControl::Active);
    assert_eq!(host.last_reply(), "r2");
}

#[test]
fn taking_control_unlocks_the_composer_with_the_latest_draft() {
    let mut host = observing();
    list(&mut host, listed("a1", "half"));

    host.apply(SurfaceInput::TakeControl);
    assert_eq!(host.status().control, ComposerControl::TakingControl);
    let (ticket, request) = host.call();
    assert!(
        matches!(&request, Request::TakeControl(request) if request.session_id == "s1"),
        "{request:?}"
    );
    host.apply(SurfaceInput::TakeControl);
    assert_eq!(host.effects(), [], "one request is enough");
    assert_eq!(
        list(&mut host, listed("a1", "half a")),
        [replaces("half a")],
        "the other client writes until it loses control"
    );
    let taken = Session {
        draft: "half a thought".to_owned(),
        ..session_at("a1")
    };
    host.reply(ticket, Reply::TakeControl(taken.clone()));

    assert_eq!(host.status().control, ComposerControl::Active);
    assert_eq!(host.effects(), [replaces("half a thought")]);
    assert_eq!(list(&mut host, taken), [], "the user writes from here on");
    host.submit("q2");
    assert_eq!(host.sent().1.content, "q2");
}

#[test]
fn control_the_list_reports_first_is_not_reported_again_over_what_the_user_typed() {
    let mut host = observing();
    host.apply(SurfaceInput::TakeControl);
    let (ticket, _) = host.call();

    list(&mut host, session_at("a1"));
    assert_eq!(host.status().control, ComposerControl::Active);
    host.reply(ticket, Reply::TakeControl(session_at("a1")));

    assert_eq!(host.effects(), []);
}

#[test]
fn control_that_is_not_granted_leaves_the_composer_locked() {
    let mut refused = observing();
    refused.apply(SurfaceInput::TakeControl);
    let (ticket, _) = refused.call();
    refused.fail_call(ticket, ClientFailure::EngineDisconnected);
    assert_eq!(refused.status().control, ComposerControl::Observing);
    assert_eq!(
        refused.effects(),
        [SurfaceEffect::Notify(ClientFailure::EngineDisconnected)]
    );

    let mut outrun = observing();
    outrun.apply(SurfaceInput::TakeControl);
    let (ticket, _) = outrun.call();
    outrun.reply(ticket, Reply::TakeControl(listed("a1", "faster")));
    assert_eq!(outrun.status().control, ComposerControl::Observing);
    assert_eq!(outrun.effects(), [replaces("faster")]);
}

/// The idle session at `leaf_id` once the connection that controlled it has closed.
fn freed(leaf_id: &str, draft: &str) -> Session {
    Session {
        control: SessionControl::Free,
        ..listed(leaf_id, draft)
    }
}

/// Lists the open session as free and returns the ticket of the call that takes it back.
fn reclaim(host: &mut Host, draft: &str) -> i32 {
    let effects = list(host, freed("a1", draft));
    match &effects[..] {
        [
            SurfaceEffect::Call(CallEffect {
                ticket,
                request: Request::TakeControl(request),
            }),
        ] if request.session_id == "s1" => *ticket,
        other => panic!("{other:?} is not one request for control"),
    }
}

#[test]
fn a_writer_whose_connection_closed_keeps_its_text_and_takes_control_again() {
    let mut host = Host::idle(one_turn());

    let ticket = reclaim(&mut host, "older");
    assert_eq!(host.status().control, ComposerControl::Active);
    assert_eq!(
        list(&mut host, freed("a1", "older")),
        [],
        "one request is enough"
    );
    let mine = Session {
        draft: "older".to_owned(),
        ..session_at("a1")
    };
    host.reply(ticket, Reply::TakeControl(mine.clone()));

    assert_eq!(host.status().control, ComposerControl::Active);
    assert_eq!(host.effects(), []);
    assert_eq!(list(&mut host, mine), []);
}

#[test]
fn a_writer_outrun_while_it_takes_control_again_shows_the_other_draft() {
    let mut answered = Host::idle(one_turn());
    let ticket = reclaim(&mut answered, "older");
    answered.reply(ticket, Reply::TakeControl(listed("a1", "theirs")));
    assert_eq!(answered.status().control, ComposerControl::Observing);
    assert_eq!(answered.effects(), [replaces("theirs")]);

    let mut reported = Host::idle(one_turn());
    let ticket = reclaim(&mut reported, "older");
    assert_eq!(
        list(&mut reported, listed("a1", "theirs")),
        [replaces("theirs")]
    );
    assert_eq!(reported.status().control, ComposerControl::Observing);
    let late = Session {
        draft: "theirs, longer".to_owned(),
        ..session_at("a1")
    };
    reported.reply(ticket, Reply::TakeControl(late));
    assert_eq!(reported.status().control, ComposerControl::Active);
    assert_eq!(reported.effects(), [replaces("theirs, longer")]);
}

#[test]
fn a_failed_attempt_to_take_control_again_locks_the_composer_only_when_another_client_has_it() {
    let mut host = Host::idle(one_turn());

    let ticket = reclaim(&mut host, "older");
    host.fail_call(ticket, ClientFailure::EngineDisconnected);
    assert_eq!(host.status().control, ComposerControl::Active);
    assert_eq!(host.effects(), []);

    let ticket = reclaim(&mut host, "older");
    host.fail_call(ticket, controlled_elsewhere());
    assert_eq!(host.status().control, ComposerControl::Observing);
    assert_eq!(host.effects(), []);
}

#[test]
fn a_client_that_loses_control_drops_its_rewind_and_shows_the_other_draft() {
    let mut host = Host::idle(two_turns());
    host.rewind("u2", "unsent thought");
    host.effects();

    assert_eq!(
        list(&mut host, listed("a2", "theirs")),
        [replaces("theirs")]
    );

    assert_eq!(host.status().control, ComposerControl::Observing);
    assert_eq!(host.status().dock, None);
    assert_eq!(host.questions(), ["q1", "q2"]);
}

#[test]
fn a_message_refused_because_control_is_lost_is_reported_and_locks_the_composer() {
    let mut host = Host::idle(two_turns());
    host.rewind("u2", "");
    host.effects();
    host.submit("q2 again");
    let (ticket, _) = host.sent();

    host.fail_call(ticket, controlled_elsewhere());

    assert_eq!(host.status().control, ComposerControl::Observing);
    assert_eq!(
        host.effects(),
        [
            SurfaceEffect::RestoreDraft("q2 again".to_owned()),
            SurfaceEffect::Notify(controlled_elsewhere()),
        ]
    );
    assert_eq!(host.questions(), ["q1", "q2"], "no rewind is left");
    assert_eq!(
        list(&mut host, listed("a2", "theirs")),
        [replaces("theirs")]
    );
}

#[test]
fn a_message_held_for_a_load_that_finds_another_client_is_not_sent() {
    let mut host = Host::loading();
    host.submit("early");

    host.reply_messages(elsewhere(one_turn(), None, ""));

    let effects = host.effects();
    let [
        draft,
        returned,
        SurfaceEffect::Notify(ClientFailure::Answered(reason)),
    ] = &effects[..]
    else {
        panic!("{effects:?}");
    };
    assert_eq!(draft, &replaces(""));
    assert_eq!(returned, &SurfaceEffect::RestoreDraft("early".to_owned()));
    assert_eq!(reason.reason, FailureReason::SessionControlledElsewhere);
}

#[test]
fn the_controlling_client_loads_nothing_for_its_own_changes() {
    let mut host = Host::idle(one_turn());
    host.submit("q2");
    let (ticket, _) = host.sent();
    let own = |session: Session| Session {
        control: SessionControl::Yours,
        draft: "typed meanwhile".to_owned(),
        ..session
    };

    assert_eq!(list(&mut host, own(running("u2"))), []);
    host.accept(ticket, "u2", InputDisposition::Started);
    let (watch, _) = host.watch();
    host.frame(
        watch,
        vec![
            turn_started("u2", Some("a1"), "q2"),
            settled(user("u2", Some("a1"), "q2")),
            settled(answer("a2", "u2", "r2")),
            SessionEventKind::TurnDone,
        ],
    );
    host.effects();

    assert_eq!(list(&mut host, own(listed("a2", ""))), []);
    assert_eq!(host.status().control, ComposerControl::Active);
}

#[test]
fn rows_and_replies_older_than_a_change_of_control_do_not_undo_it() {
    let mut opened = Host::loading();
    opened.apply(SurfaceInput::Listed(Session {
        control: SessionControl::Free,
        ..session_at("a1")
    }));
    opened.reply_messages(snapshot(one_turn(), None));
    assert_eq!(opened.status().control, ComposerControl::Active);
    assert_eq!(opened.effects(), []);

    let mut taken = observing();
    list(&mut taken, running("u2"));
    taken.apply(SurfaceInput::TakeControl);
    let (ticket, _) = taken.call();
    taken.reply(ticket, Reply::TakeControl(session_at("a2")));
    taken.reply(2, Reply::ListMessages(elsewhere(two_turns(), None, "old")));
    assert_eq!(taken.status().control, ComposerControl::Active);
    assert_eq!(taken.effects(), []);
    assert_eq!(taken.questions(), ["q1", "q2"]);
}

#[test]
fn an_observer_can_stop_the_running_turn_but_not_retry_a_failed_one() {
    let mut host = Host::loaded(elsewhere(vec![user("u1", None, "q1")], Some("u1"), ""));
    host.effects();
    host.apply(SurfaceInput::Stop);
    let (_, request) = host.call();
    assert!(matches!(request, Request::AbortSession(_)), "{request:?}");

    let reply = failed("a1", "u1", failure(FailureReason::RateLimited));
    let messages = vec![user("u1", None, "q1"), reply];
    let mut idle = Host::loaded(elsewhere(messages, None, ""));
    assert!(matches!(idle.last_turn().state, TurnState::Failed(_)));
    assert_eq!(idle.status().dock, None);
    list(&mut idle, session_at("a1"));
    assert!(matches!(idle.status().dock, Some(DockView::TurnFailed(_))));
}

#[test]
fn closing_frees_the_session_unless_another_client_controls_it() {
    let mut active = Host::idle(one_turn());
    active.rewind("u1", "unsent");
    active.effects();
    active.apply(SurfaceInput::Close);
    let effects = active.effects();
    assert_eq!(effects.first(), Some(&replaces("unsent")));
    assert!(is_release(effects.last()), "{effects:?}");

    let mut taking = observing();
    taking.apply(SurfaceInput::TakeControl);
    taking.effects();
    taking.apply(SurfaceInput::Close);
    assert!(is_release(taking.effects().last()));

    let mut observer = observing();
    observer.apply(SurfaceInput::Close);
    assert_eq!(observer.effects(), []);
}

#[test]
fn editing_waits_until_control_is_granted() {
    let mut host = observing();
    host.apply(SurfaceInput::TakeControl);
    let (ticket, _) = host.call();
    host.refuses_edits(
        InputRejection::NotInControl,
        Some(FailureReason::SessionControlledElsewhere),
    );

    host.reply(ticket, Reply::TakeControl(session_at("a1")));

    assert_eq!(host.status().edit, EditAvailability::Available);
}

#[test]
fn closing_before_the_first_load_is_answered_frees_only_a_session_it_gave_control_of() {
    for (control, is_freed) in [
        (SessionControl::Yours, true),
        (SessionControl::Elsewhere, false),
        (SessionControl::Free, false),
    ] {
        let mut host = Host::loading();
        let (ticket, _) = host.call();

        host.apply(SurfaceInput::Close);
        assert_eq!(host.effects(), [], "nobody knows yet who has control");
        let late = ListMessagesReply {
            control,
            ..snapshot(one_turn(), None)
        };
        host.reply(ticket, Reply::ListMessages(late));

        assert_eq!(is_release(host.effects().first()), is_freed, "{control:?}");
        assert!(host.turns.is_empty(), "the session stays closed");
        assert_eq!(host.status().phase, SurfacePhase::Loading);
    }
}

#[test]
fn a_load_left_unanswered_by_a_close_does_not_free_a_session_opened_again() {
    let mut host = Host::loading();
    let (left, _) = host.call();
    host.apply(SurfaceInput::Close);
    host.apply(SurfaceInput::Load);
    let (current, _) = host.call();

    host.reply(left, Reply::ListMessages(snapshot(one_turn(), None)));
    assert_eq!(host.effects(), []);
    host.reply(current, Reply::ListMessages(snapshot(one_turn(), None)));

    assert_eq!(host.effects(), []);
    assert_eq!(host.questions(), ["q1"]);
    host.apply(SurfaceInput::Close);
    assert!(is_release(host.effects().last()));
}

#[test]
fn closing_after_a_failed_load_frees_the_session() {
    let mut failed = Host::loading();
    let (ticket, _) = failed.call();
    failed.fail_call(ticket, ClientFailure::RequestTimeout);
    failed.apply(SurfaceInput::Close);
    assert!(is_release(failed.effects().last()));

    let mut retrying = Host::loading();
    let (ticket, _) = retrying.call();
    retrying.fail_call(ticket, ClientFailure::RequestTimeout);
    retrying.apply(SurfaceInput::Load);
    retrying.effects();
    retrying.apply(SurfaceInput::Close);
    assert!(is_release(retrying.effects().last()));
}
