//! A stop that comes in while a reopen is under way wins: latch, mark and marker stay, and no way in
//! lets anything through in between. Slow stores are made with held loads, saves and log entries.

mod common;

use std::sync::atomic::Ordering;
use std::time::Duration;

use common::rigs::{Rig, eventually};
use common::{AI, World};
use fs_guard::{
    Gate, Guard, GuardConfig, GuardError, GuardRepository as _, Method, Refusal, Verdict,
};

async fn stopped_rig() -> Rig {
    stopped_rig_with(|_| {}).await
}

async fn stopped_rig_with(tune: impl FnOnce(&mut GuardConfig)) -> Rig {
    let r = Rig::open_tuned(tune).await;
    r.engine.stop(&r.proof(Method::Stop)).await.unwrap();
    r
}

#[tokio::test]
async fn a_stop_behind_a_slow_reopen_is_not_lost_when_the_wait_for_the_lock_ends() {
    // The waits are scaled up (`WAIT`): the test lets time pass against them, and what it needs is a MARGIN that is a share of the
    // wait, so a runner that is late by 100 ms (Windows CI was) cannot turn the order of the events. The stop waits 2 x WAIT for the
    // lock; each held step of the reopen lasts 0.8 x WAIT (under the 1 x WAIT its own step may take) and there are three of them.
    const WAIT: Duration = Duration::from_millis(1500);
    const STEP: Duration = Duration::from_millis(1200);
    // The first hold starts about 40 ms after the stop did (the two short sleeps above).
    const FIRST: Duration = Duration::from_millis(1160);
    let r = stopped_rig_with(|c| c.store_wait = WAIT).await;
    // A holds the lock at a slow read; the reopen waits behind it, then reads and writes slowly too.
    r.faulty.hold_load.store(true, Ordering::SeqCst);
    let (engine, invite) = (
        r.engine.clone(),
        r.owner.proof(&r.identity, Method::Invite, &[b"x"]),
    );
    let busy = tokio::spawn(async move { engine.invite("x", &invite).await });
    r.faulty.entered.notified().await;
    let (engine, reopen) = (r.engine.clone(), r.proof(Method::Reopen));
    let reopening = tokio::spawn(async move { engine.reopen(&reopen).await });
    tokio::time::sleep(Duration::from_millis(20)).await;
    let (engine, stop) = (r.engine.clone(), r.proof(Method::Stop));
    let stopping = tokio::spawn(async move { engine.stop(&stop).await });
    tokio::time::sleep(Duration::from_millis(20)).await;
    // Each step takes STEP: together more than the stop waits for the lock (2 x WAIT).
    r.faulty.hold_load.store(true, Ordering::SeqCst);
    r.faulty.hold_save.store(true, Ordering::SeqCst);
    tokio::time::sleep(FIRST).await;
    r.faulty.go.notify_one();
    r.faulty.entered.notified().await;
    tokio::time::sleep(STEP).await;
    r.faulty.go.notify_one();
    r.faulty.entered.notified().await;
    tokio::time::sleep(STEP).await;
    r.faulty.go.notify_one();

    let _ = busy.await.unwrap();
    let reopened = reopening.await.unwrap();
    let report = stopping.await.unwrap().unwrap();
    assert!(
        matches!(reopened, Err(GuardError::Refused(Refusal::Stopped))),
        "{reopened:?} {report:?}"
    );
    // The premise: the wait of the stop for the lock really ended before the reopen was done (else the test proves nothing).
    assert!(
        report
            .not_persisted
            .as_deref()
            .is_some_and(|why| why.contains("lock did not come free")),
        "the stop's wait for the lock did not end: {report:?}"
    );
    assert_eq!(
        r.read_check().await,
        Verdict::Refuse(Refusal::Stopped),
        "{report:?}"
    );
    assert!(r.dir.path().join("guard.stopped").exists(), "the marker");
    eventually("the stop is written", async || !r.engine.stop_unwritten()).await;
    let record = r.faulty.real.load().await.unwrap().unwrap();
    assert_eq!(World::doc_mode(&record), "stopped");
}

#[tokio::test]
async fn nothing_gets_in_between_the_end_of_a_reopen_and_the_stop_that_came_during_it() {
    let r = stopped_rig().await;
    r.faulty.hold_save.store(true, Ordering::SeqCst);
    let (engine, reopen) = (r.engine.clone(), r.proof(Method::Reopen));
    let reopening = tokio::spawn(async move { engine.reopen(&reopen).await });
    r.faulty.entered.notified().await;
    let (engine, stop) = (r.engine.clone(), r.proof(Method::Stop));
    let stopping = tokio::spawn(async move { engine.stop(&stop).await });
    tokio::time::sleep(Duration::from_millis(100)).await;
    // The reopen goes on to its log entry, where it waits: the stop has not been written yet.
    r.faulty.hold_append.store(true, Ordering::SeqCst);
    r.faulty.go.notify_one();
    r.faulty.entered.notified().await;
    let way_in = r.engine.admit_message(AI).await;
    let verdict = r.read_check().await;
    r.faulty.go.notify_one();
    let _ = reopening.await.unwrap();
    stopping.await.unwrap().unwrap();
    assert_eq!(
        way_in,
        Err(Refusal::Stopped),
        "a participant's way in is shut once a stop has arrived"
    );
    assert!(
        !matches!(verdict, Verdict::Allow(_)),
        "a check between the end of the reopen and the write of the stop: {verdict:?}"
    );
}
