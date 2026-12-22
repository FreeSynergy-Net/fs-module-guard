//! A stalled guard store and the messenger; the last look before anything is allowed.

mod common;

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use common::rigs::Rig;
use fs_guard::{Guard, Method, Refusal, Verdict};
use fs_module_message_contract::SenderKind;
#[tokio::test]
async fn a_stalled_guard_store_does_not_stall_messenger_writes() {
    let r = Rig::open().await;
    let mail = r.world.add_account("me@x");
    r.faulty.hang_loads.store(true, Ordering::SeqCst);
    let started = Instant::now();
    let (conv, id) = r.world.deliver(&mail, common::AI, vec![]).await;
    assert!(
        started.elapsed() < Duration::from_secs(1),
        "{:?}",
        started.elapsed()
    );
    assert_eq!(
        r.world.message(conv, id).await.unwrap().sender_kind,
        SenderKind::Unknown,
        "no answer reads as not known"
    );
}

#[tokio::test]
async fn sender_lookup_needs_no_lock_of_the_engine_so_nothing_deadlocks() {
    // An operation of the engine holds its lock at a read that waits, and a message comes in.
    let r = Rig::open().await;
    let mail = r.world.add_account("me@x");
    r.faulty.hold_load.store(true, Ordering::SeqCst);
    let engine = r.engine.clone();
    // A read that names an unmarked object takes the class path; `check` would ask, and put a
    // question conversation beside the mail.
    let holding = tokio::spawn(async move {
        common::program::read_unmarked(&engine, "message.open", &serde_json::json!({"path": "/"}))
            .await
    });
    r.faulty.entered.notified().await;
    let (conv, id) = tokio::time::timeout(
        Duration::from_secs(1),
        r.world.deliver(&mail, common::AI, vec![]),
    )
    .await
    .expect("no deadlock");
    r.faulty.go.notify_one();
    holding.await.unwrap();
    assert_eq!(
        r.world.message(conv, id).await.unwrap().sender_kind,
        SenderKind::Ai
    );
}

#[tokio::test]
async fn the_last_look_before_a_class_allow() {
    let r = Rig::open().await;
    // A check has read an open state and waits. The stop comes in.
    r.faulty.hold_load.store(true, Ordering::SeqCst);
    let engine = r.engine.clone();
    let checking = tokio::spawn(async move {
        common::program::read_unmarked(&engine, "message.open", &serde_json::json!({"path": "/"}))
            .await
    });
    r.faulty.entered.notified().await;
    let (engine, proof) = (r.engine.clone(), r.proof(Method::Stop));
    let stopping = tokio::spawn(async move { engine.stop(&proof).await });
    tokio::time::sleep(Duration::from_millis(20)).await;
    r.faulty.go.notify_one();
    assert_eq!(checking.await.unwrap(), Verdict::Refuse(Refusal::Stopped));
    stopping.await.unwrap().unwrap();
}

#[tokio::test]
async fn the_last_look_before_an_approval_is_used() {
    use fs_guard::{Arguments, Caller, Gate};
    let r = Rig::open().await;
    let input = Arguments::from_text(r#"{"path":"/m"}"#).unwrap();
    let caller = Caller::new(common::AI);
    let Verdict::Ask(q) = r.engine.check(&caller, "message.delete", &input).await else {
        panic!()
    };
    let d = r
        .owner
        .decide(&r.identity, q.message, &q.call, "allow-once");
    r.world.decide(q.conversation, q.message, d).await.unwrap();
    r.faulty.hold_load.store(true, Ordering::SeqCst);
    let (engine, moved) = (r.engine.clone(), input.clone());
    let checking =
        tokio::spawn(async move { engine.check(&caller, "message.delete", &moved).await });
    r.faulty.entered.notified().await;
    let (engine, proof) = (r.engine.clone(), r.proof(Method::Stop));
    let stopping = tokio::spawn(async move { engine.stop(&proof).await });
    tokio::time::sleep(Duration::from_millis(20)).await;
    r.faulty.go.notify_one();
    assert_eq!(checking.await.unwrap(), Verdict::Refuse(Refusal::Stopped));
    stopping.await.unwrap().unwrap();
}
