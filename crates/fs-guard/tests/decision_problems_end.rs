//! Decisions refused for how a call ended; those that get no event; who hears them.

mod common;

use std::fmt::Write as _;

use common::{AI, Device, FRIEND, World, args, listen, next_call, refused_as, silence};
use fs_guard::{Guard, Method};
use fs_module_message_contract::refusal::DecisionRefusal as P;
use fs_module_message_contract::{ToolCallOutcome, ToolCallState};
#[tokio::test]
async fn after_the_stop_a_click_answers_settled_with_cancelled() {
    let w = World::working().await;
    let q = w.ask("message.delete", args("/m")).await;
    let click = w
        .owner
        .decide(&w.identity, q.message, &q.call, "allow-once");
    w.engine.stop(&w.stop_proof()).await.unwrap();
    let seen = listen(&w);
    refused_as(&w, &q, click, P::Settled).await;
    assert_eq!(
        next_call(&w, seen, &q.call.id).outcome,
        ToolCallOutcome::Cancelled
    );
}

#[tokio::test]
async fn the_event_tells_the_engines_truth_not_what_an_undo_put_back_on_screen() {
    let w = World::working().await;
    let q = w.ask("message.delete", args("/m")).await;
    let click = w
        .owner
        .decide(&w.identity, q.message, &q.call, "allow-once");
    w.engine.stop(&w.stop_proof()).await.unwrap();
    w.engine.reopen(&w.reopen_proof()).await.unwrap();
    w.world.put_back(q.message, q.call.clone());
    assert_eq!(w.shown(&q).await.state, ToolCallState::Question);
    let seen = listen(&w);
    refused_as(&w, &q, click, P::Settled).await;
    assert_eq!(
        next_call(&w, seen, &q.call.id).outcome,
        ToolCallOutcome::Cancelled
    );
}

#[tokio::test]
async fn a_signer_who_was_not_asked_answers_not_asked_and_no_event_follows() {
    let w = World::working().await;
    let q = w.ask("message.delete", args("/m")).await;
    let friend = Device::new(FRIEND, 2);
    let key: String = friend.public().iter().fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    });
    let add = w.owner.proof(
        &w.identity,
        Method::AddDevice,
        &[FRIEND.as_bytes(), key.as_bytes()],
    );
    w.enrolment
        .add_device(FRIEND, &friend.public(), &add)
        .await
        .unwrap();
    let seen = listen(&w);
    let d = friend.decide(&w.identity, q.message, &q.call, "allow-once");
    refused_as(&w, &q, d, P::NotAskedOf).await;
    silence(&w, seen);
}

#[tokio::test]
async fn empty_unknown_bad_replayed_and_expired_answer_invalid_and_no_event_follows() {
    let w = World::working().await;
    let q = w.ask("message.delete", args("/m")).await;
    let seen = listen(&w);

    let good = w
        .owner
        .decide(&w.identity, q.message, &q.call, "allow-once");
    let mut empty = good.clone();
    empty.proof.clear();
    refused_as(&w, &q, empty, P::Invalid).await;
    let mut no_digest = good.clone();
    no_digest.arguments_digest.clear();
    refused_as(&w, &q, no_digest, P::Invalid).await;
    let unknown = w
        .owner
        .decide(&w.identity, q.message, &q.call, "allow-always");
    refused_as(&w, &q, unknown, P::Invalid).await;
    let mut bad = good.clone();
    bad.proof[0] ^= 1;
    refused_as(&w, &q, bad, P::Invalid).await;
    let mut no_call = good.clone();
    no_call.tool_call = "no such call".into();
    refused_as(&w, &q, no_call, P::Invalid).await;
    silence(&w, seen);

    w.world
        .decide(q.conversation, q.message, good.clone())
        .await
        .unwrap();
    w.tamper(|doc| {
        doc["calls"][0]["stage"] = serde_json::json!("question");
        doc["calls"][0]["revision"] = serde_json::json!(1);
    })
    .await;
    let seen = listen(&w);
    refused_as(&w, &q, good.clone(), P::Invalid).await; // replayed
    silence(&w, seen);

    let q2 = w.ask("message.delete", args("/n")).await;
    let seen = listen(&w);
    let late = w
        .owner
        .decide(&w.identity, q2.message, &q2.call, "allow-once");
    w.clock.advance(chrono::Duration::minutes(11));
    refused_as(&w, &q2, late, P::Invalid).await; // expired
    silence(&w, seen);
}

#[tokio::test]
async fn an_ai_as_the_person_asked_cannot_decide_even_with_a_key() {
    let w = World::working().await;
    let q = w.ask("message.delete", args("/m")).await;
    let ai = Device::new(AI, 9);
    let key: String = ai.public().iter().fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    });
    w.tamper(|doc| {
        doc["calls"][0]["askedOf"] = serde_json::json!(AI);
        doc["devices"][AI] = serde_json::json!([{ "keyType": "ed25519", "publicKey": key }]);
    })
    .await;
    let d = ai.decide(&w.identity, q.message, &q.call, "allow-once");
    let result = w.world.decide(q.conversation, q.message, d).await;
    assert!(
        matches!(&result, Err(e) if fs_module_message_contract::refusal::DecisionRefusal::of(e) == Some(fs_module_message_contract::refusal::DecisionRefusal::Invalid)),
        "{result:?}"
    );
}

#[tokio::test]
async fn stopped_refuses_a_good_decision_on_a_call_a_record_shows_as_open() {
    let w = World::working().await;
    let q = w.ask("message.delete", args("/m")).await;
    let good = w
        .owner
        .decide(&w.identity, q.message, &q.call, "allow-once");
    w.engine.stop(&w.stop_proof()).await.unwrap();
    w.tamper(|doc| {
        doc["calls"][0]["stage"] = serde_json::json!("question");
        doc["calls"][0]["revision"] = serde_json::json!(1);
        doc["calls"][0]["expiresAt"] = serde_json::json!("2999-01-01T00:00:00Z");
    })
    .await;
    refused_as(&w, &q, good, P::Invalid).await;
}
