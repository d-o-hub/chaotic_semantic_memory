#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Unit tests for the bounded write-retry primitive (ADR-0095).
//!
//! `persistence_retry` is the guard that keeps eight concurrent local writers
//! from surfacing `database is locked`: SQLite waits up to
//! [`LOCAL_BUSY_TIMEOUT_MS`] and an idempotent upsert is retried up to
//! [`WRITE_RETRY_LIMIT`] times with the deterministic [`backoff`] schedule.
//!
//! `tests/persistence_concurrency.rs` proves the happy path end to end, but a
//! database that never contends only exercises the first `Ok` arm. These tests
//! drive the classifier and the retry loop directly so the failure-side logic —
//! which error is transient, how long each retry waits, and that the loop is
//! bounded — is asserted instead of inferred.

use super::*;
use csm_core_lib::error::{MemoryError, Result};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

/// The bounds are part of the ADR contract, not tunables: pin them so a
/// "helpful" adjustment has to update the test that documents its meaning.
#[test]
fn retry_bounds_match_the_documented_values() {
    assert_eq!(LOCAL_BUSY_TIMEOUT_MS, 5_000);
    assert_eq!(WRITE_RETRY_LIMIT, 5);
}

/// 2, 4, 8, 16, 32, 64 ms and then flat — no jitter, so evidence runs stay
/// reproducible.
#[test]
fn backoff_grows_exponentially_and_saturates() {
    assert_eq!(backoff(0), Duration::from_millis(2), "attempt 0 saturates");
    assert_eq!(backoff(1), Duration::from_millis(2));
    assert_eq!(backoff(2), Duration::from_millis(4));
    assert_eq!(backoff(3), Duration::from_millis(8));
    assert_eq!(backoff(4), Duration::from_millis(16));
    assert_eq!(backoff(5), Duration::from_millis(32));
    assert_eq!(backoff(6), Duration::from_millis(64));
    assert_eq!(backoff(7), Duration::from_millis(64), "exponent caps at 5");
    assert_eq!(backoff(u32::MAX), Duration::from_millis(64));
}

/// Both SQLite contention families must be recognised, and either needle alone
/// is enough: a text with `locked` but no `busy`, and one with `busy` but no
/// `locked`, both mark a retry.
#[test]
fn is_transient_matches_locked_and_busy_text() {
    assert!(is_transient(&MemoryError::database("database is locked")));
    assert!(is_transient(&MemoryError::database("sqlite busy")));
    let both = MemoryError::Persistence("SQLITE_BUSY: database is locked".to_string());
    assert!(is_transient(&both));
    let upper = MemoryError::External("DATABASE IS LOCKED".to_string());
    assert!(is_transient(&upper));
}

/// The needles are exact words, not prefixes: `unlock` is not `locked` and
/// `business` is not `busy`. A substring-shortened match would retry writes
/// that cannot recover.
#[test]
fn is_transient_requires_the_exact_needles() {
    let unlock = MemoryError::Persistence("unlock failed".to_string());
    assert!(!is_transient(&unlock));
    let business = MemoryError::Config("business rule failed".to_string());
    assert!(!is_transient(&business));
}

/// Schema, constraint, and configuration failures are permanent: retrying
/// them only delays the error by the full backoff schedule.
#[test]
fn is_transient_rejects_permanent_errors() {
    let malformed = MemoryError::InvalidInput {
        field: "payload".to_string(),
        reason: "malformed json".to_string(),
    };
    assert!(!is_transient(&malformed));
    let missing = MemoryError::NotFound {
        entity: "concept".to_string(),
        id: "missing".to_string(),
    };
    assert!(!is_transient(&missing));
    assert!(!is_transient(&MemoryError::Config(
        "bad configuration".to_string()
    )));
    assert!(!is_transient(&MemoryError::database(
        "syntax error near SELECT"
    )));
}

/// The first success is returned as-is, with no extra call and no sleep.
#[tokio::test]
async fn with_retry_returns_first_success_without_retrying() {
    let calls = Arc::new(AtomicUsize::new(0));
    let result = with_retry(|| {
        let calls = Arc::clone(&calls);
        async move {
            let _ = calls.fetch_add(1, Ordering::SeqCst);
            Ok(41_u32)
        }
    })
    .await;

    assert_eq!(result.expect("first attempt should succeed"), 41);
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}

/// A write that loses the race twice still lands: the successful retry's value
/// is returned and the caller sees three attempts.
#[tokio::test]
async fn with_retry_recovers_after_transient_failures() {
    let calls = Arc::new(AtomicUsize::new(0));
    let result = with_retry(|| {
        let calls = Arc::clone(&calls);
        async move {
            let attempt = calls.fetch_add(1, Ordering::SeqCst) + 1;
            if attempt < 3 {
                Err(MemoryError::database("database is locked"))
            } else {
                Ok(String::from("done"))
            }
        }
    })
    .await;

    assert_eq!(result.expect("third attempt should succeed"), "done");
    assert_eq!(calls.load(Ordering::SeqCst), 3);
}

/// The loop is bounded: one initial call plus exactly [`WRITE_RETRY_LIMIT`]
/// retries, then the last transient error surfaces.
#[tokio::test]
async fn with_retry_stops_after_the_retry_budget() {
    let calls = Arc::new(AtomicUsize::new(0));
    let result: Result<()> = with_retry(|| {
        let calls = Arc::clone(&calls);
        async move {
            let _ = calls.fetch_add(1, Ordering::SeqCst);
            Err::<(), MemoryError>(MemoryError::database("database is locked"))
        }
    })
    .await;

    let error = result.expect_err("a permanently contended write must surface the error");
    assert!(is_transient(&error));
    assert_eq!(
        calls.load(Ordering::SeqCst),
        WRITE_RETRY_LIMIT as usize + 1,
        "one initial call plus WRITE_RETRY_LIMIT retries"
    );
}

/// A permanent error is returned immediately — no retry, no backoff sleep.
#[tokio::test]
async fn with_retry_returns_permanent_error_immediately() {
    let calls = Arc::new(AtomicUsize::new(0));
    let result: Result<()> = with_retry(|| {
        let calls = Arc::clone(&calls);
        async move {
            let _ = calls.fetch_add(1, Ordering::SeqCst);
            Err::<(), MemoryError>(MemoryError::InvalidInput {
                field: "payload".to_string(),
                reason: "malformed".to_string(),
            })
        }
    })
    .await;

    match result {
        Err(MemoryError::InvalidInput { field, .. }) => assert_eq!(field, "payload"),
        other => panic!("expected InvalidInput, got {other:?}"),
    }
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}

/// Classification is re-evaluated per attempt: a transient failure retries,
/// but the first permanent failure after it still stops the loop.
#[tokio::test]
async fn with_retry_stops_on_permanent_error_after_a_transient_retry() {
    let calls = Arc::new(AtomicUsize::new(0));
    let result: Result<()> = with_retry(|| {
        let calls = Arc::clone(&calls);
        async move {
            let attempt = calls.fetch_add(1, Ordering::SeqCst) + 1;
            if attempt == 1 {
                Err::<(), MemoryError>(MemoryError::database("database is locked"))
            } else {
                Err::<(), MemoryError>(MemoryError::Config("invalid configuration".to_string()))
            }
        }
    })
    .await;

    match result {
        Err(MemoryError::Config(message)) => assert_eq!(message, "invalid configuration"),
        other => panic!("expected Config, got {other:?}"),
    }
    assert_eq!(calls.load(Ordering::SeqCst), 2, "one retry, then the error");
}
