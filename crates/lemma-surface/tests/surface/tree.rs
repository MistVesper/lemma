use lemma_core::FailureReason;
use lemma_core::wire::Message;
use lemma_surface::{TreeRail, TreeRow, TreeRowKind, TreeTitle};

use crate::host::Host;
use crate::messages::{
    MODEL, answer, assistant, call, failed, failure, result, settled, step_started, text_delta,
    user,
};

fn said(text: &str) -> TreeTitle {
    TreeTitle::Text(text.to_owned())
}

#[test]
fn an_empty_session_has_no_rows_and_no_paths() {
    let host = Host::idle(Vec::new());

    assert_eq!(host.surface.tree(), []);
    assert_eq!(host.status().path_count, 0);
}

#[test]
fn replies_and_tool_results_without_a_fork_share_a_row() {
    let calls = vec![call("c1", "bash", "{}"), call("c2", "bash", "{}")];
    let mut labelled = result("r1", "a1", "c1", "A");
    labelled.label = Some("kept".to_owned());
    let last = Message {
        created_at: 5_000,
        label: Some(" ".to_owned()),
        ..answer("a2", "r2", "Done reading.")
    };
    let host = Host::idle(vec![
        user("u1", None, "read a"),
        assistant("a1", "u1", calls),
        labelled,
        result("r2", "r1", "c2", "B"),
        last,
    ]);

    assert_eq!(
        host.surface.tree(),
        [
            TreeRow {
                id: "u1".to_owned(),
                kind: TreeRowKind::Question,
                title: said("read a"),
                label: None,
                model: None,
                created_at: 1_000,
                rails: Vec::new(),
                has_top_spine: false,
                on_path: true,
                is_leaf: false,
            },
            TreeRow {
                id: "a2".to_owned(),
                kind: TreeRowKind::Answer,
                title: said("Done reading."),
                label: Some("kept".to_owned()),
                model: Some(MODEL.to_owned()),
                created_at: 5_000,
                rails: Vec::new(),
                has_top_spine: true,
                on_path: true,
                is_leaf: true,
            },
        ]
    );
    assert_eq!(host.status().path_count, 1);
}

#[test]
fn forks_put_the_active_path_first_and_draw_rails() {
    use TreeRail::{Bar, Empty, Tee};

    let host = Host::idle(vec![
        user("u0", None, "other root"),
        user("u1", None, "root"),
        assistant("a1", "u1", vec![call("c1", "bash", "{}")]),
        result("r1", "a1", "c1", "ok"),
        user("u2", Some("r1"), "branch"),
        answer("a2", "u2", "reply"),
        user("u3", Some("r1"), "another branch"),
        user("u4", Some("r1"), "active branch"),
        answer("a4", "u4", "active leaf"),
    ]);

    let rows = host.surface.tree();
    let shown: Vec<_> = rows
        .iter()
        .map(|row| {
            let flags = (row.has_top_spine, row.on_path, row.is_leaf);
            (row.id.as_str(), &row.rails[..], flags)
        })
        .collect();
    assert_eq!(
        shown,
        [
            ("u1", &[Tee][..], (false, true, false)),
            ("r1", &[Bar], (true, true, false)),
            ("u4", &[Bar, Tee], (false, true, false)),
            ("a4", &[Bar, Bar], (true, true, true)),
            ("u2", &[Bar, Tee], (false, false, false)),
            ("a2", &[Bar, Bar], (true, false, true)),
            ("u3", &[Bar, Tee], (false, false, true)),
            ("u0", &[Tee], (false, false, true)),
        ]
    );
    let leaves = rows.iter().filter(|row| row.is_leaf).count();
    assert_eq!(usize::try_from(host.status().path_count), Ok(leaves));

    let last_branch = Host::idle(vec![
        user("u1", None, "first"),
        user("u2", None, "second"),
        answer("a2", "u2", "reply"),
        answer("b2", "u2", "sibling reply"),
        answer("b1", "u1", "reply"),
    ]);
    let rails: Vec<_> = last_branch
        .surface
        .tree()
        .into_iter()
        .map(|row| (row.id, row.rails))
        .collect();
    assert_eq!(
        rails,
        [
            ("u1".to_owned(), vec![Tee]),
            ("b1".to_owned(), vec![Bar]),
            ("u2".to_owned(), vec![Tee]),
            ("a2".to_owned(), vec![Empty, Tee]),
            ("b2".to_owned(), vec![Empty, Tee]),
        ]
    );
}

#[test]
fn a_reply_without_text_is_titled_by_its_failure_or_its_model() {
    let cause = failure(FailureReason::ProviderTimeout);
    let host = Host::idle(vec![
        user("u1", None, "ask"),
        failed("a1", "u1", cause.clone()),
        assistant("b1", "u1", Vec::new()),
        Message {
            model: None,
            ..assistant("c1", "u1", Vec::new())
        },
    ]);

    let mut rows = host.surface.tree();
    rows.sort_by(|a, b| a.id.cmp(&b.id));
    let titles: Vec<_> = rows.into_iter().map(|row| row.title).collect();
    assert_eq!(
        titles,
        [TreeTitle::Failed(cause), said(MODEL), said(""), said("ask")]
    );
}

#[test]
fn a_long_session_builds_its_rows_without_deep_recursion() {
    let mut messages = vec![user("u0", None, "q")];
    for turn in 1..20_000 {
        let (question, reply) = (format!("u{turn}"), format!("a{turn}"));
        let asked = format!("u{}", turn - 1);
        messages.push(answer(&reply, &asked, "r"));
        messages.push(user(&question, Some(&reply), "q"));
    }
    let count = messages.len();

    let host = Host::idle(messages);

    assert_eq!(host.surface.tree().len(), count);
}

#[test]
fn the_revision_follows_settled_messages_and_not_the_stream() {
    let mut host = Host::running(vec![user("u1", None, "q1")], "u1");
    let (ticket, _) = host.watch();
    let loaded = host.status().tree_revision;

    host.frame(ticket, vec![step_started("a1", "u1"), text_delta(0, "r")]);
    assert_eq!(host.status().tree_revision, loaded);
    assert_eq!(
        host.tree_ids(),
        ["u1"],
        "a streaming reply is not in the tree"
    );
    host.frame(ticket, vec![settled(answer("a1", "u1", "r"))]);

    assert!(host.status().tree_revision > loaded, "a message settled");
    assert_eq!(host.tree_ids(), ["u1", "a1"]);
}
