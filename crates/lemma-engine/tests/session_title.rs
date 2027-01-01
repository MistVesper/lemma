//! An untitled session takes its title from its first message.

mod chat;
mod common;

use std::error::Error;
use std::fs;

use chat::{Chat, remaining_events, started};
use common::{call, list_sessions, next_list};
use lemma_core::wire::{RenameSessionRequest, Reply, Request, WatchRequest};
use lemma_engine::{CatalogRefresh, Engine};
use serde_json::Value;

fn log_records(chat: &Chat) -> Result<Vec<Value>, Box<dyn Error>> {
    let log = fs::read_to_string(chat.session_log())?;
    Ok(log
        .lines()
        .map(serde_json::from_str)
        .collect::<Result<_, _>>()?)
}

fn titles(records: &[Value]) -> Vec<&Value> {
    records
        .iter()
        .filter(|record| record["type"] == "session_info")
        .map(|record| &record["title"])
        .collect()
}

#[tokio::test]
async fn the_first_message_titles_an_untitled_session_in_its_own_batch()
-> Result<(), Box<dyn Error>> {
    let chat = Chat::open().await?;
    let watch = started(chat.engine.watch(WatchRequest::WatchSessions));
    assert_eq!(next_list(&watch).await.sessions[0].title, "");

    let question = "\n  \n整理\t\t 季度  report\nand send it";
    chat.send(chat.input("answer", question)).await;
    assert_eq!(
        next_list(&watch).await.sessions[0].title,
        "整理 季度 report",
        "the first change after the message carries the title"
    );
    remaining_events(&chat.watch(0, 0)).await;

    let records = log_records(&chat)?;
    let kinds: Vec<_> = records.iter().map(|record| &record["type"]).collect();
    assert_eq!(kinds, ["header", "message", "session_info", "message"]);
    assert_eq!(records[2]["title"], "整理 季度 report");
    assert_eq!(records[2]["updated_at"], records[1]["created_at"]);

    chat.run("answer").await;
    assert_eq!(titles(&log_records(&chat)?), ["整理 季度 report"]);
    chat.engine.close().await;
    let reopened = Engine::open(&chat.dir.0, CatalogRefresh::Disabled).await?;
    assert_eq!(list_sessions(&reopened).await[0].title, "整理 季度 report");
    reopened.close().await;
    Ok(())
}

#[tokio::test]
async fn a_titled_session_keeps_its_title() -> Result<(), Box<dyn Error>> {
    let chat = Chat::open().await?;
    call!(
        chat.engine,
        RenameSession(RenameSessionRequest {
            id: chat.session_id.clone(),
            title: "Plans".to_owned(),
        })
    );

    chat.run("answer").await;

    assert_eq!(list_sessions(&chat.engine).await[0].title, "Plans");
    assert_eq!(titles(&log_records(&chat)?), ["Plans"]);
    chat.engine.close().await;
    Ok(())
}
