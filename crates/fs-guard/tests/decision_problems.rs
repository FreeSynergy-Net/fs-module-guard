//! A refused decision answers one of the contract's named problems, changes nothing else, and on stale
//! and settled a `toolCall` event says how the call really stands.

mod common;

use common::{AI, World, args, listen, next_call, refused_as};
use fs_guard::{Arguments, Caller, Gate, Verdict};
use fs_module_message_contract::refusal::DecisionRefusal as P;
use fs_module_message_contract::{ToolCallOutcome, ToolCallState};
#[tokio::test]
async fn a_stale_digest_or_revision_answers_stale_and_the_fresh_question_follows() {
    let w = World::working().await;
    let q = w.ask("shell.run", args("ls")).await;
    let click = w
        .owner
        .decide(&w.identity, q.message, &q.call, "allow-once");
    let input = Arguments::from_value(&args("rm -rf ~")).unwrap();
    let Verdict::Ask(new) = w
        .pause()
        .engine
        .revise(&Caller::new(AI), &q.call.id, &input)
        .await
    else {
        panic!()
    };
    let seen = listen(&w);

    refused_as(&w, &q, click.clone(), P::Stale).await;
    let fresh = next_call(&w, seen, &q.call.id);
    assert_eq!(fresh.revision, new.call.revision);
    assert_eq!(fresh.arguments_digest, new.call.arguments_digest);
    assert_eq!(fresh.state, ToolCallState::Question);
    assert_eq!(
        fresh.detail,
        input.canonical().unwrap(),
        "the card can show the new question"
    );
    assert_eq!(fresh.options, new.call.options);

    // The digest put right by whoever sends it: the revision is still stale.
    let mut digest_fixed = click;
    digest_fixed
        .arguments_digest
        .clone_from(&new.call.arguments_digest);
    refused_as(&w, &q, digest_fixed, P::Stale).await;
    assert_eq!(next_call(&w, seen, &q.call.id).revision, new.call.revision);
}

#[tokio::test]
async fn a_click_on_a_call_answered_already_is_stale_and_shows_it_working() {
    let w = World::working().await;
    let q = w.ask("message.delete", args("/m")).await;
    let click = w
        .owner
        .decide(&w.identity, q.message, &q.call, "allow-once");
    w.world
        .decide(q.conversation, q.message, click.clone())
        .await
        .unwrap();
    let seen = listen(&w);
    refused_as(&w, &q, click, P::Stale).await;
    assert_eq!(
        next_call(&w, seen, &q.call.id).state,
        ToolCallState::Working
    );
}

#[tokio::test]
async fn a_settled_call_answers_settled_and_its_end_follows() {
    let w = World::working().await;
    let q = w.ask("message.delete", args("/m")).await;
    let refuse = w.owner.decide(&w.identity, q.message, &q.call, "refuse");
    let click = w
        .owner
        .decide(&w.identity, q.message, &q.call, "allow-once");
    w.world
        .decide(q.conversation, q.message, refuse)
        .await
        .unwrap();
    let seen = listen(&w);
    refused_as(&w, &q, click, P::Settled).await;
    let end = next_call(&w, seen, &q.call.id);
    assert_eq!(end.state, ToolCallState::Settled);
    assert_eq!(end.outcome, ToolCallOutcome::Refused);
    assert!(end.options.is_empty(), "expected empty");
}
