//! What a test looks at after something was refused or announced.

use super::World;
use fs_module_message_contract::refusal::DecisionRefusal;
use fs_module_message_contract::{ToolCall, ToolCallDecision};

/// Refused with this class, and nothing written anywhere: state, shown call, guard log, message writes.
pub async fn refused_as(
    w: &World,
    q: &fs_guard::Question,
    d: ToolCallDecision,
    class: DecisionRefusal,
) {
    let record = w.record().await;
    let shown = w.shown(q).await;
    let log = w.engine.log().await.unwrap().len();
    let writes = w.world.write_calls().len();
    let result = w.world.decide(q.conversation, q.message, d).await;
    assert!(
        matches!(&result, Err(e) if DecisionRefusal::of(e) == Some(class)),
        "expected {class:?}, got {result:?}"
    );
    assert_eq!(w.record().await, record, "the state changed");
    assert_eq!(w.shown(q).await, shown, "what is shown changed");
    assert_eq!(w.engine.log().await.unwrap().len(), log, "logged");
    assert_eq!(w.world.write_calls().len(), writes, "something was written");
}

/// Where the announcements stand now; `next_call` looks only at what comes after.
pub fn listen(w: &World) -> usize {
    w.world.announced().len()
}

/// How the guard last announced the call `id` since `since`.
pub fn next_call(w: &World, since: usize, id: &str) -> ToolCall {
    w.world
        .announced()
        .into_iter()
        .skip(since)
        .rev()
        .find(|(_, _, c)| c.id == id)
        .map(|(_, _, c)| c)
        .expect("the guard announced the call")
}

/// Nothing was announced since `since`.
pub fn silence(w: &World, since: usize) {
    assert_eq!(w.world.announced().len(), since, "expected no announcement");
}
