//! The stop and the providers: each answer reported, none can hold it up; a stop per conversation.

mod common;

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use common::{AI, Cannot, Turns, World, args};
use fs_guard::{Gate, Guard, GuardMode, Refusal, Verdict};
use fs_module_message_contract::{
    ToolCall, ToolCallKind, ToolCallOutcome, ToolCallState, TurnStopOutcome,
};
use tokio::sync::Notify;

struct CanStop(Arc<Notify>);

#[async_trait]
impl Turns for CanStop {
    async fn end(&self) -> Result<(), Cannot> {
        self.0.notify_one();
        Ok(())
    }
}

struct Hangs;

#[async_trait]
impl Turns for Hangs {
    async fn end(&self) -> Result<(), Cannot> {
        std::future::pending().await
    }
}

struct Panics;

#[async_trait]
impl Turns for Panics {
    async fn end(&self) -> Result<(), Cannot> {
        panic!("a provider falls over");
    }
}

struct CannotStop;

#[async_trait]
impl Turns for CannotStop {}

#[tokio::test]
async fn providers_are_asked_and_each_answer_is_in_the_report() {
    let w = World::open().await;
    let can = w.account("a@x");
    let cannot = w.account("b@x");
    let notified = Arc::new(Notify::new());
    w.world
        .register_provider(can.id, Arc::new(CanStop(notified.clone())));
    w.world.register_provider(cannot.id, Arc::new(CannotStop));
    let report = w.engine.stop(&w.stop_proof()).await.unwrap();
    tokio::time::timeout(Duration::from_secs(1), notified.notified())
        .await
        .unwrap();
    let by = |id| {
        report
            .turns
            .iter()
            .find(|t| t.account == id)
            .unwrap()
            .outcome
            .clone()
    };
    assert_eq!(by(can.id), TurnStopOutcome::Ended);
    assert!(
        matches!(by(cannot.id), TurnStopOutcome::Unsupported(_)),
        "a provider that cannot is reported, not hidden"
    );
}

#[tokio::test]
async fn a_provider_that_hangs_or_panics_cannot_hold_up_the_stop() {
    let dir_w = World::open().await;
    let w = dir_w;
    let hang = w.account("h@x");
    let panic = w.account("p@x");
    w.world.register_provider(hang.id, Arc::new(Hangs));
    w.world.register_provider(panic.id, Arc::new(Panics));
    let engine = w.engine.clone();
    let proof = w.stop_proof();
    let stop = tokio::spawn(async move { engine.stop(&proof).await });
    // Well before the provider's time is up, `check` already refuses.
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(
        w.read("message.open", args("/")).await,
        Verdict::Refuse(Refusal::Stopped)
    );
    assert_eq!(
        World::doc_mode(&w.record().await.unwrap()),
        "stopped",
        "written already"
    );
    let report = tokio::time::timeout(Duration::from_secs(10), stop)
        .await
        .expect("the stop ends")
        .unwrap()
        .unwrap();
    assert!(
        report
            .turns
            .iter()
            .all(|t| t.outcome == TurnStopOutcome::NoAnswer)
    );
    assert_eq!(report.turns.len(), 2);
}

#[tokio::test]
async fn conversation_stop_settles_the_calls_there_and_only_there() {
    let w = World::working().await;
    let mail = w.account("me@example.org");
    let notified = Arc::new(Notify::new());
    w.world
        .register_provider(mail.id, Arc::new(CanStop(notified.clone())));
    let report = ToolCall {
        id: "t1".into(),
        name: "rm".into(),
        kind: ToolCallKind::RunsCommand,
        state: ToolCallState::Working,
        ..ToolCall::default()
    };
    let (here, note) = w.world.deliver(&mail, "x@y", vec![report]).await;
    let caller = fs_guard::Caller::in_conversation(AI, here);
    let input = fs_guard::Arguments::from_value(&args("/q")).unwrap();
    let Verdict::Ask(q) = w.engine.check(&caller, "message.delete", &input).await else {
        panic!()
    };
    assert_eq!(q.conversation, here);
    let elsewhere = w.ask("message.delete", args("/elsewhere")).await;
    assert_ne!(elsewhere.conversation, here);

    w.world.stop(here).await.unwrap();
    tokio::time::timeout(Duration::from_secs(1), notified.notified())
        .await
        .unwrap();

    assert_eq!(w.shown(&q).await.outcome, ToolCallOutcome::Cancelled);
    let agents = w.world.message(here, note).await.unwrap().calls;
    assert_eq!(
        agents[0].outcome,
        ToolCallOutcome::Cancelled,
        "the agent's own report too"
    );
    assert_eq!(w.shown(&elsewhere).await.state, ToolCallState::Question);
    assert_eq!(
        w.engine.state().await.mode,
        GuardMode::Open,
        "only this conversation"
    );
    // A click on what was settled gets a problem.
    let d = w
        .owner
        .decide(&w.identity, q.message, &q.call, "allow-once");
    assert!(w.world.decide(q.conversation, q.message, d).await.is_err());
}

#[tokio::test]
async fn conversation_stop_reports_a_provider_that_cannot_end_a_turn() {
    let w = World::working().await;
    let mail = w.account("me@example.org");
    w.world.register_provider(mail.id, Arc::new(CannotStop));
    w.deliver(&mail, "x@y").await;
    let here = w.world.conversations()[0];
    let result = w.world.stop(here).await;
    assert!(
        matches!(&result, Err(e) if e.detail() == "guard-unsupported"),
        "{result:?}"
    );
    let unknown = fs_objects::ObjectId::new();
    assert!(w.world.stop(unknown).await.is_err());
}
