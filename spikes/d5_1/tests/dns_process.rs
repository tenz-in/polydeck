#![cfg(windows)]

use std::path::Path;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use polydeck_d5_1_spike::{configured_agent, feed_refresh_pool, resolve_dns_with_helper};

fn helper() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_d5_dns_helper"))
}

#[test]
fn owned_helper_resolves_and_is_reaped() {
    let start = Instant::now();
    let result =
        resolve_dns_with_helper(helper(), "localhost", 443, Duration::from_secs(4)).unwrap();
    assert!(!result.is_empty());
    assert!(result.iter().all(|address| address.ip().is_loopback()));
    assert!(start.elapsed() < Duration::from_secs(4));
}

#[test]
fn configured_pinned_resolver_uses_local_helper_and_blocks_local_destination() {
    let start = Instant::now();
    let result = configured_agent().get("https://localhost/").call();
    assert!(
        result.is_err(),
        "loopback DNS answers must be rejected before connect"
    );
    assert!(
        start.elapsed() < Duration::from_secs(5),
        "local resolution/rejection exceeded resolver bound: {:?}",
        start.elapsed()
    );
}

#[test]
fn delayed_helper_is_terminated_and_reaped_by_deadline() {
    let start = Instant::now();
    for _ in 0..5 {
        let last =
            resolve_dns_with_helper(helper(), "--test-delay", 443, Duration::from_millis(300))
                .unwrap_err();
        assert!(last.contains("child killed and reaped"), "{last}");
        assert!(
            last.contains("Ok(())") && last.contains("Ok(ExitStatus"),
            "kill and wait results: {last}"
        );
    }
    assert!(
        start.elapsed() < Duration::from_secs(4),
        "five owned child timeouts elapsed {:?}",
        start.elapsed()
    );
}

#[test]
fn worker_pool_shutdown_with_pending_resolvers_is_bounded_and_cancels_queued_work() {
    let workers = feed_refresh_pool();
    let (started_tx, started_rx) = mpsc::channel();
    let (done_tx, done_rx) = mpsc::channel();
    for _ in 0..2 {
        let helper = helper().to_owned();
        let started = started_tx.clone();
        let done = done_tx.clone();
        workers
            .try_execute(move || {
                started.send(()).unwrap();
                let result =
                    resolve_dns_with_helper(&helper, "--test-delay", 443, Duration::from_secs(4));
                done.send(result.is_err()).unwrap();
            })
            .unwrap();
    }
    started_rx.recv_timeout(Duration::from_secs(2)).unwrap();
    started_rx.recv_timeout(Duration::from_secs(2)).unwrap();
    let queued = workers.try_execute(|| {}).unwrap();
    let second_queued = workers.try_execute(|| {}).unwrap();
    let third_queued = workers.try_execute(|| {}).unwrap();
    let fourth_queued = workers.try_execute(|| {}).unwrap();
    assert!(
        workers.try_execute(|| {}).is_err(),
        "queue capacity is bounded at four"
    );
    let start = Instant::now();
    let shutdown = thread::spawn(move || drop(workers));
    shutdown.join().unwrap();
    let elapsed = start.elapsed();
    assert!(
        elapsed < Duration::from_secs(5),
        "pool shutdown after resolver deadlines: {elapsed:?}"
    );
    assert!(done_rx.recv_timeout(Duration::from_millis(100)).unwrap());
    assert!(done_rx.recv_timeout(Duration::from_millis(100)).unwrap());
    assert!(
        done_rx.try_recv().is_err(),
        "queued work was cancelled before shutdown"
    );
    drop(queued);
    drop(second_queued);
    drop(third_queued);
    drop(fourth_queued);
}
