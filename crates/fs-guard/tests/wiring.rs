//! How a guard gets in: once, routed through the contract, and without one the safe default.

mod common;

use std::sync::Arc;

use common::{World, args, encrypted, engine_on};
use fs_module_message_contract::refusal::DecisionRefusal;
use fs_objects::TursoStore;

#[tokio::test]
async fn a_second_guard_cannot_be_installed() {
    let w = World::open().await;
    let store = Arc::new(
        TursoStore::open_with(w.dir.path().join("other.db"), encrypted())
            .await
            .unwrap(),
    );
    let (intruder, _) = engine_on(&store, &w.clock, &w.dir.path().join("other.stopped"));
    assert!(intruder.attach(&w.world).is_err());
    assert!(
        w.engine.attach(&w.world).is_err(),
        "and the same one not twice"
    );
}

#[tokio::test]
async fn the_decide_route_goes_to_the_guard_and_needs_a_proof() {
    let w = World::working().await;
    let q = w.ask("message.delete", args("/m")).await;
    let mut d = w
        .owner
        .decide(&w.identity, q.message, &q.call, "allow-once");
    d.proof = vec![0; 64];
    let result = w.world.decide(q.conversation, q.message, d).await;
    assert!(matches!(&result, Err(e) if DecisionRefusal::of(e) == Some(DecisionRefusal::Invalid)));
}

#[tokio::test]
async fn without_a_guard_decide_and_stop_are_refused() {
    let world = common::MessageWorld::default();
    let account = world.add_account("me@example.org");
    let (conv, note) = world.deliver(&account, "x@y", vec![]).await;
    let d = fs_module_message_contract::ToolCallDecision::default();
    assert!(world.decide(conv, note, d).await.is_err());
    assert!(world.stop(conv).await.is_err());
}
