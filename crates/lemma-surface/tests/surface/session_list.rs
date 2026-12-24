use lemma_core::FailureReason;
use lemma_core::wire::{EndedRun, Session, SessionListFrame, TurnOutcome};
use lemma_surface::{ListedSession, SessionList, SessionMarker};

use crate::messages::{failure, session_at};

fn session(id: &str, updated_at: i64) -> Session {
    Session {
        id: id.to_owned(),
        updated_at,
        ..session_at("m")
    }
}

fn running(id: &str) -> Session {
    Session {
        active_message_id: Some("m".to_owned()),
        ..session(id, 1)
    }
}

fn ended(id: &str, outcome: TurnOutcome, ended_at: i64) -> Session {
    Session {
        last_run: Some(EndedRun { outcome, ended_at }),
        ..session(id, 1)
    }
}

fn error() -> TurnOutcome {
    TurnOutcome::Error(failure(FailureReason::RateLimited))
}

fn all(sessions: Vec<Session>) -> SessionListFrame {
    SessionListFrame {
        reset: true,
        sessions,
        deleted: Vec::new(),
    }
}

fn changed(sessions: Vec<Session>) -> SessionListFrame {
    SessionListFrame {
        reset: false,
        ..all(sessions)
    }
}

fn markers(rows: &[ListedSession]) -> Vec<(&str, Option<SessionMarker>)> {
    rows.iter()
        .map(|row| (row.session.id.as_str(), row.marker))
        .collect()
}

#[test]
fn rows_are_ordered_by_their_last_change_then_by_id() {
    let mut list = SessionList::new();

    let first = list.apply(all(vec![session("a", 5), session("c", 7), session("b", 7)]));
    assert_eq!(markers(&first), [("c", None), ("b", None), ("a", None)]);
    let second = list.apply(SessionListFrame {
        reset: false,
        sessions: vec![session("a", 9), session("d", 8)],
        deleted: vec!["c".to_owned(), "unknown".to_owned()],
    });

    assert_eq!(markers(&second), [("a", None), ("d", None), ("b", None)]);
}

#[test]
fn runs_that_ended_before_the_first_frame_mark_nothing() {
    let mut list = SessionList::new();

    let rows = list.apply(all(vec![
        running("a"),
        ended("b", TurnOutcome::Done, 3),
        ended("c", error(), 3),
    ]));

    assert_eq!(
        markers(&rows),
        [
            ("c", None),
            ("b", None),
            ("a", Some(SessionMarker::Running))
        ]
    );
}

#[test]
fn a_run_that_ends_marks_its_session_until_it_is_opened() {
    let mut list = SessionList::new();
    list.apply(all(vec![running("a"), running("b"), running("c")]));

    let rows = list.apply(changed(vec![
        ended("a", TurnOutcome::Done, 4),
        ended("b", error(), 4),
        ended("c", TurnOutcome::Aborted, 4),
    ]));
    assert_eq!(
        markers(&rows),
        [
            ("c", None),
            ("b", Some(SessionMarker::Failed)),
            ("a", Some(SessionMarker::Finished))
        ]
    );
    let renamed = Session {
        title: "renamed".to_owned(),
        ..ended("a", TurnOutcome::Done, 4)
    };
    let rows = list.apply(changed(vec![renamed]));
    assert_eq!(
        rows[2].marker,
        Some(SessionMarker::Finished),
        "still unread"
    );

    let rows = list.select(Some("a".to_owned()));

    assert_eq!(rows[2].marker, None);
    assert_eq!(rows[1].marker, Some(SessionMarker::Failed));
}

#[test]
fn a_run_that_starts_and_ends_between_two_frames_is_marked() {
    let mut list = SessionList::new();
    list.apply(all(vec![ended("a", TurnOutcome::Done, 3)]));

    let rows = list.apply(changed(vec![
        ended("a", error(), 6),
        ended("b", TurnOutcome::Done, 6),
    ]));

    assert_eq!(
        markers(&rows),
        [
            ("b", Some(SessionMarker::Finished)),
            ("a", Some(SessionMarker::Failed))
        ]
    );
}

#[test]
fn the_open_session_shows_a_run_but_never_an_ended_one() {
    let mut list = SessionList::new();
    list.apply(all(vec![session("a", 1)]));
    list.select(Some("a".to_owned()));

    let running_rows = list.apply(changed(vec![running("a")]));
    assert_eq!(running_rows[0].marker, Some(SessionMarker::Running));
    let selected = list.select(Some("a".to_owned()));
    assert_eq!(selected[0].marker, Some(SessionMarker::Running));
    let ended_rows = list.apply(changed(vec![ended("a", error(), 4)]));
    assert_eq!(ended_rows[0].marker, None);

    list.select(None);
    let next = list.apply(changed(vec![ended("a", TurnOutcome::Done, 8)]));
    assert_eq!(next[0].marker, Some(SessionMarker::Finished));
}

#[test]
fn a_reconnected_watch_keeps_marks_and_adds_what_ended_meanwhile() {
    let mut list = SessionList::new();
    list.apply(all(vec![session("a", 1), running("b"), running("c")]));
    list.apply(changed(vec![ended("a", TurnOutcome::Done, 4)]));

    let rows = list.apply(all(vec![
        ended("a", TurnOutcome::Done, 4),
        ended("b", error(), 5),
    ]));
    assert_eq!(
        markers(&rows),
        [
            ("b", Some(SessionMarker::Failed)),
            ("a", Some(SessionMarker::Finished))
        ],
        "the deleted session is gone"
    );

    let restarted = list.apply(all(vec![session("a", 1), session("b", 1)]));
    assert_eq!(
        markers(&restarted),
        [
            ("b", Some(SessionMarker::Failed)),
            ("a", Some(SessionMarker::Finished))
        ],
        "a restarted engine knows no runs, but the marks are still unread"
    );
}
