//! A message that arrives with a tool call in it goes through the same question as a later report
//! (`record_tool_call`): after a stop, from an AI or a stranger, the call is kept `cancelled`; before
//! the stop and after a `reopen`, it is `working`. A stop that comes in while the message is being

mod common;

use common::{AI, OTHER_AI, World};
use fs_guard::Guard;
use fs_module_message_contract::{ToolCall, ToolCallKind, ToolCallOutcome, ToolCallState};
use fs_objects::ObjectId;

fn working() -> ToolCall {
    ToolCall {
        id: "r".into(),
        name: "rm".into(),
        kind: ToolCallKind::RunsCommand,
        state: ToolCallState::Working,
        ..ToolCall::default()
    }
}

/// A message from `sender` that already carries one call in the state `working`.
async fn arrive(w: &World, account: &common::Account, sender: &str) -> (ObjectId, ObjectId) {
    w.world.deliver(account, sender, vec![working()]).await
}

async fn calls(w: &World, at: (ObjectId, ObjectId)) -> Vec<ToolCall> {
    w.world.message(at.0, at.1).await.unwrap().calls
}

fn is_cancelled(call: &ToolCall) -> bool {
    call.state == ToolCallState::Settled && call.outcome == ToolCallOutcome::Cancelled
}

#[tokio::test]
async fn ingest_before_a_stop_keeps_the_call_working() {
    let w = World::working().await;
    let account = w.account("a@local");
    let note = arrive(&w, &account, AI).await;
    let held = calls(&w, note).await;
    assert_eq!(held.len(), 1);
    assert_eq!(held[0].state, ToolCallState::Working, "{held:?}");
}

#[tokio::test]
async fn ingest_after_a_stop_is_cancelled_for_an_ai_and_for_strangers() {
    let w = World::working().await;
    let account = w.account("a@local");
    w.engine.stop(&w.stop_proof()).await.unwrap();
    for sender in [AI, OTHER_AI, "x@y"] {
        let note = arrive(&w, &account, sender).await;
        let held = calls(&w, note).await;
        assert!(held.iter().all(is_cancelled), "{sender}: {held:?}");
        assert!(held[0].options.is_empty() && held[0].asked_of.is_empty());
    }
}

#[tokio::test]
async fn ingest_after_a_reopen_is_working_again() {
    let w = World::working().await;
    let account = w.account("a@local");
    w.engine.stop(&w.stop_proof()).await.unwrap();
    w.engine.reopen(&w.reopen_proof()).await.unwrap();
    let note = arrive(&w, &account, AI).await;
    assert_eq!(calls(&w, note).await[0].state, ToolCallState::Working);
}
