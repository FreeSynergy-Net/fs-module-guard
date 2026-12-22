//! A report of a tool call that arrives after a stop is kept as `cancelled` when its sender is not
//! known to be a person: an invited AI, an uninvited one, and one nobody knows. Before the stop and
//! after a `reopen` a report is shown as `working`, as always. A report never carries a right.

mod common;

use common::{AI, OTHER_AI, World};
use fs_guard::Guard;
use fs_module_message_contract::{ToolCall, ToolCallKind, ToolCallOutcome, ToolCallState};
use fs_objects::ObjectId;

fn report(id: &str, state: ToolCallState) -> ToolCall {
    ToolCall {
        id: id.into(),
        name: "rm".into(),
        kind: ToolCallKind::RunsCommand,
        state,
        ..ToolCall::default()
    }
}

async fn message_from(w: &World, id: &str, sender: &str) -> (ObjectId, ObjectId) {
    let account = w.account(&format!("{id}@local"));
    w.deliver(&account, sender).await
}

async fn shown(w: &World, at: (ObjectId, ObjectId)) -> Vec<ToolCall> {
    w.world.message(at.0, at.1).await.unwrap().calls
}

/// A late report lands in the message, and is read back as stored.
async fn reported(w: &World, at: (ObjectId, ObjectId), id: &str, state: ToolCallState) -> ToolCall {
    w.world.report(at.1, report(id, state)).await.unwrap();
    w.world.call(at.0, at.1, id).await.unwrap()
}

fn is_cancelled(call: &ToolCall) -> bool {
    call.state == ToolCallState::Settled && call.outcome == ToolCallOutcome::Cancelled
}

#[tokio::test]
async fn before_a_stop_a_report_from_an_invited_ai_stays_working() {
    let w = World::working().await;
    let note = message_from(&w, "m1", AI).await;
    let stored = reported(&w, note, "r1", ToolCallState::Working).await;
    assert_eq!(stored.state, ToolCallState::Working);
}

#[tokio::test]
async fn after_a_stop_a_report_from_an_invited_ai_is_cancelled_new_or_not() {
    let w = World::working().await;
    let note = message_from(&w, "m1", AI).await;
    reported(&w, note, "old", ToolCallState::Working).await;
    w.engine.stop(&w.stop_proof()).await.unwrap();

    let new = reported(&w, note, "new", ToolCallState::Working).await;
    assert!(is_cancelled(&new), "{new:?}");
    let again = reported(&w, note, "old", ToolCallState::Forming).await;
    assert!(is_cancelled(&again), "{again:?}");
    assert!(shown(&w, note).await.iter().all(is_cancelled));
}

#[tokio::test]
async fn after_a_stop_nobody_unknown_or_uninvited_gets_a_working_report_either() {
    let w = World::working().await;
    let uninvited = message_from(&w, "m1", OTHER_AI).await;
    let unknown = message_from(&w, "m2", "x@y").await;
    w.engine.stop(&w.stop_proof()).await.unwrap();
    for note in [uninvited, unknown] {
        let stored = reported(&w, note, "r", ToolCallState::Working).await;
        assert!(is_cancelled(&stored), "{stored:?}");
        assert!(stored.options.is_empty() && stored.asked_of.is_empty());
    }
}

#[tokio::test]
async fn once_the_program_is_open_again_reports_are_working_again() {
    let w = World::working().await;
    let note = message_from(&w, "m1", AI).await;
    w.engine.stop(&w.stop_proof()).await.unwrap();
    w.engine.reopen(&w.reopen_proof()).await.unwrap();
    let stored = reported(&w, note, "r", ToolCallState::Working).await;
    assert_eq!(stored.state, ToolCallState::Working);
}
