//! Integration tests for atomic durable event spool checkpoints.
use std::fs;
use std::io::Cursor;
use std::path::PathBuf;

use citelattice_ingest::checkpoint::{DurableEventSpool, load_checkpoint, save_checkpoint};
use citelattice_ingest::events::{EventError, EventLimits, ReplayReceipt, verify_event_replay};

fn fixture_line() -> Vec<u8> {
    let raw = include_bytes!("../../../contracts/interop/examples/scholarly-stream-upsert.json");
    let mut line = raw
        .iter()
        .copied()
        .filter(|b| !matches!(b, b'\n' | b'\r'))
        .collect::<Vec<_>>();
    // Canonical compact single-line NDJSON frame.
    let parsed: serde_json::Value =
        serde_json::from_slice(&line).expect("valid scholarly-stream fixture");
    line = serde_json::to_vec(&parsed).expect("serialize compact");
    line.push(b'\n');
    line
}

fn temp_checkpoint_path(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "citelattice-checkpoint-{}-{name}.json",
        std::process::id()
    ))
}

#[test]
fn durable_spool_commits_and_replays_identically_across_restarts() {
    let path = temp_checkpoint_path("restart");
    let _ = fs::remove_file(&path);
    let stream = fixture_line();

    let mut spool = DurableEventSpool::open(path.clone(), EventLimits::default()).expect("open");
    assert!(spool.receipt().is_none());
    let first = spool
        .replay_and_commit(Cursor::new(&stream))
        .expect("initial commit");
    let first_receipt = spool.receipt().expect("receipt committed").clone();
    assert_eq!(first_receipt.frames, 1);

    // Reopen from disk and replay the exact same stream.
    let mut reopened =
        DurableEventSpool::open(path.clone(), EventLimits::default()).expect("reopen");
    assert_eq!(reopened.receipt(), Some(&first_receipt));
    let second = reopened
        .replay_and_commit(Cursor::new(&stream))
        .expect("replay commit");
    assert_eq!(first.snapshot(), second.snapshot());

    // Tampered prefix must fail closed without overwriting checkpoint.
    let mut bad = stream.clone();
    bad[0] = b' ';
    let Err(err) = reopened.replay_and_commit(Cursor::new(&bad)) else {
        panic!("tampered prefix must fail");
    };
    assert!(matches!(
        err,
        EventError::ReplayMismatch | EventError::InvalidWire
    ));
    assert_eq!(load_checkpoint(&path).expect("still intact"), first_receipt);

    let _ = fs::remove_file(&path);
}

#[test]
fn atomic_save_and_load_round_trip() {
    let path = temp_checkpoint_path("roundtrip");
    let _ = fs::remove_file(&path);
    let (_, receipt) =
        verify_event_replay(Cursor::new(fixture_line()), EventLimits::default(), None)
            .expect("verify");
    save_checkpoint(&path, &receipt).expect("save");
    let loaded: ReplayReceipt = load_checkpoint(&path).expect("load");
    assert_eq!(loaded, receipt);
    let _ = fs::remove_file(&path);
}
