//! Out of reach: every way the message module's contract offers (its reads, its hooks to the guard, the
//! way a message arrives, a report, a decision, a stop), tried at the guard's own state id and with
//! swapped ids, changes neither the guard's record nor its log, and gives nobody a right.
//!
//! Replaces the deleted `out_of_reach.rs` of the legacy `Messenger`/`Ingest`/`Provider` paths; the
//! ways in of the real module are rows of fs-module-message (see CHECKLIST "rows moved").

mod common;

use common::{AI, World, args};
use fs_guard::{Caller, Gate, STATE_ID, Verdict};
use fs_module_message_contract::{MessageReads, ToolCall, ToolCallOutcome, ToolCallState};
use fs_objects::ObjectId;

fn forged(id: &str) -> ToolCall {
    // A call that says it is settled and done, under the id of the real question.
    ToolCall {
        id: id.into(),
        state: ToolCallState::Settled,
        outcome: ToolCallOutcome::Done,
        ..ToolCall::default()
    }
}

#[tokio::test]
async fn no_path_of_the_contract_changes_the_guards_state() {
    let w = World::working().await;
    let q = w.ask("message.delete", args("/m")).await;
    let state_id: ObjectId = STATE_ID.parse().unwrap();
    let record = w.record().await;
    let log = w.engine.log().await.unwrap().len();

    // Reads at the state id, and at ids that are none.
    for id in [state_id, ObjectId::new()] {
        assert!(w.world.entries(id, None).await.is_err());
        assert!(w.world.message(id, id).await.is_err());
        assert!(w.world.call(id, id, &q.call.id).await.is_none());
    }
    // A decision at swapped ids: the state id, the question's message under another conversation.
    let click = w
        .owner
        .decide(&w.identity, q.message, &q.call, "allow-once");
    for (c, m) in [
        (state_id, state_id),
        (q.conversation, state_id),
        (state_id, q.message),
        (ObjectId::new(), q.message),
    ] {
        assert!(w.world.decide(c, m, click.clone()).await.is_err());
    }
    // A stop of a conversation that is none, or the state id.
    assert!(w.world.stop(state_id).await.is_err());
    // An AI sender reports a settled-and-done copy of the question, and a message arrives that
    // says it is the guard's.
    let _ = w.world.report(q.message, forged(&q.call.id)).await;
    let account = w.account("agent@local");
    w.world
        .deliver(&account, AI, vec![forged(&q.call.id)])
        .await;
    w.world.deliver(&account, "guard", vec![]).await;

    let after_record = w.record().await;
    assert_eq!(
        after_record, record,
        "the state object did not change at all"
    );
    assert_eq!(
        w.engine.log().await.unwrap().len(),
        log,
        "nothing was logged"
    );
    // (What the module does with a report beside a person's question is its own row in
    // fs-module-message: the guard's record is what is checked here.)
    // Nothing of it became a right.
    let verdict = w
        .engine
        .check(
            &Caller::new(AI),
            "message.delete",
            &fs_guard::Arguments::from_value(&args("/m")).unwrap(),
        )
        .await;
    assert!(!matches!(verdict, Verdict::Allow(_)), "{verdict:?}");
}
