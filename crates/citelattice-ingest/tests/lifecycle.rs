//! Integration tests for epoch rollover, revision history, and output invalidation.
use citelattice_ingest::events::{ApplyStatus, EventError, EventLimits, ObjectState};
use citelattice_ingest::lifecycle::{InvalidationReason, OutputDependency, RevisionedEventStore};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

fn base_fixture() -> Value {
    serde_json::from_str(include_str!(
        "../../../contracts/interop/examples/scholarly-stream-upsert.json"
    ))
    .expect("valid fixture")
}

fn sign_event(mut event: Value) -> Vec<u8> {
    let bytes = serde_json_canonicalizer::to_vec(&event["change"]).expect("canonical change");
    event["payload_digest"]["hex"] = json!(hex::encode(Sha256::digest(&bytes)));
    serde_json::to_vec(&event).expect("serialize event")
}

fn upsert_event(
    stream_id: &str,
    epoch: u64,
    sequence: u64,
    event_id: &str,
    paper_key: &str,
    prior: Option<Value>,
    digest_byte: char,
) -> Value {
    let mut ev = base_fixture();
    ev["stream_id"] = json!(stream_id);
    ev["epoch"] = json!(epoch.to_string());
    ev["sequence"] = json!(sequence.to_string());
    ev["event_id"] = json!(event_id);
    ev["prior_revision"] = prior.unwrap_or(Value::Null);
    ev["source_revision"]["digest"]["hex"] = json!(digest_byte.to_string().repeat(64));
    ev["change"]["object"]["key"] = json!(paper_key);
    ev["change"]["object"]["csl"]["id"] = json!(paper_key);
    ev
}

fn delete_event(previous: &Value, event_id: &str, target: &str) -> Value {
    let mut ev = previous.clone();
    let seq: u64 = previous["sequence"].as_str().unwrap().parse().unwrap();
    ev["sequence"] = json!((seq + 1).to_string());
    ev["event_id"] = json!(event_id);
    ev["prior_revision"] = previous["source_revision"].clone();
    ev["source_revision"]["digest"]["hex"] = json!("e".repeat(64));
    ev["change"] = json!({
        "op": "delete",
        "target": target,
        "reason": "rights removal",
        "replacement": null
    });
    ev
}

#[test]
fn epoch_rollover_preserves_history_receipt_and_prevents_resurrection() {
    let mut store = RevisionedEventStore::new(EventLimits::default(), 16);

    let e1s1 = upsert_event(
        "synthetic-stream",
        1,
        1,
        "ev-1",
        "fixture:paper-1",
        None,
        'a',
    );
    assert_eq!(
        store.apply_json(&sign_event(e1s1.clone())).unwrap(),
        ApplyStatus::Applied
    );
    let e1s2 = delete_event(&e1s1, "ev-2", "fixture:paper-1");
    assert_eq!(
        store.apply_json(&sign_event(e1s2)).unwrap(),
        ApplyStatus::Applied
    );

    assert!(store.snapshot_at(1, 1).is_some());
    assert_eq!(
        store.snapshot_at(1, 1).unwrap().objects[0].state,
        ObjectState::Active
    );
    assert_eq!(
        store.snapshot_at(1, 2).unwrap().objects[0].state,
        ObjectState::Deleted
    );
    assert!(store.snapshot_at(2, 1).is_none());

    // Invalid rollovers fail closed.
    assert!(matches!(
        store.rollover_epoch(1, "same epoch"),
        Err(EventError::Sequence)
    ));
    assert!(matches!(
        store.rollover_epoch(2, "   "),
        Err(EventError::Metadata)
    ));

    let receipt = store.rollover_epoch(2, "annual compaction").unwrap();
    assert_eq!(receipt.from_epoch, 1);
    assert_eq!(receipt.to_epoch, 2);
    assert_eq!(receipt.from_last_sequence, 2);
    assert_eq!(receipt.from_snapshot_sha256.len(), 64);
    assert_eq!(store.migrations().len(), 1);

    // Wrong epoch or stream after rollover is rejected.
    let bad_epoch = upsert_event(
        "synthetic-stream",
        1,
        1,
        "ev-bad-epoch",
        "fixture:paper-2",
        None,
        'b',
    );
    assert!(matches!(
        store.apply_json(&sign_event(bad_epoch)),
        Err(EventError::Sequence)
    ));

    // Resurrecting a key deleted in epoch 1 is rejected in epoch 2.
    let resurrect = upsert_event(
        "synthetic-stream",
        2,
        1,
        "ev-resurrect",
        "fixture:paper-1",
        None,
        'c',
    );
    assert!(matches!(
        store.apply_json(&sign_event(resurrect)),
        Err(EventError::Transition)
    ));

    // Applying a new object in epoch 2 succeeds and retains archived tombstone.
    let e2s1 = upsert_event(
        "synthetic-stream",
        2,
        1,
        "ev-e2-1",
        "fixture:paper-2",
        None,
        'd',
    );
    assert_eq!(
        store.apply_json(&sign_event(e2s1)).unwrap(),
        ApplyStatus::Applied
    );
    assert_eq!(store.history().len(), 3);
    assert!(store.snapshot_at(2, 1).is_some());
    let snap = store.current_snapshot();
    assert_eq!(snap.epoch, Some(2));
    assert!(snap.objects.iter().any(|o| o.state == ObjectState::Deleted));
    assert!(snap.objects.iter().any(|o| o.key == "fixture:paper-2"));
}

#[test]
fn invalidation_detects_unchanged_mutation_deletion_rollover_and_mismatch() {
    let mut store = RevisionedEventStore::new(EventLimits::default(), 16);
    let e1s1 = upsert_event(
        "synthetic-stream",
        1,
        1,
        "ev-1",
        "fixture:paper-1",
        None,
        'a',
    );
    store.apply_json(&sign_event(e1s1.clone())).unwrap();
    let base_digest = store.current_snapshot().source_digest;

    let dep_clean = OutputDependency {
        output_id: "summary-1".to_owned(),
        stream_id: "synthetic-stream".to_owned(),
        epoch: 1,
        last_sequence: 1,
        source_digest: base_digest.clone(),
        watched_keys: vec!["fixture:paper-1".to_owned()],
    };
    let ok = store.evaluate_invalidation(&dep_clean);
    assert!(!ok.invalidated);
    assert_eq!(ok.reasons, [] as [InvalidationReason; 0]);

    // Stream mismatch and dependency ahead of ledger.
    let dep_bad = OutputDependency {
        output_id: "bad".to_owned(),
        stream_id: "other-stream".to_owned(),
        epoch: 1,
        last_sequence: 9,
        source_digest: None,
        watched_keys: Vec::new(),
    };
    let bad = store.evaluate_invalidation(&dep_bad);
    assert!(bad.invalidated);
    assert!(bad.reasons.contains(&InvalidationReason::StreamMismatch));
    assert!(
        bad.reasons
            .contains(&InvalidationReason::DependencyAheadOfLedger)
    );

    // Unrelated upsert advances sequence & digest without mutating watched key.
    let e1s2 = upsert_event(
        "synthetic-stream",
        1,
        2,
        "ev-2",
        "fixture:paper-2",
        Some(e1s1["source_revision"].clone()),
        'b',
    );
    store.apply_json(&sign_event(e1s2.clone())).unwrap();
    let unrelated = store.evaluate_invalidation(&dep_clean);
    assert!(unrelated.invalidated);
    assert!(
        unrelated
            .reasons
            .contains(&InvalidationReason::SequenceAdvanced)
    );
    assert!(
        unrelated
            .reasons
            .contains(&InvalidationReason::SourceDigestChanged)
    );
    assert_eq!(unrelated.changed_keys, [] as [String; 0]);

    // Deleting watched key sets WatchedKeyDeleted and hashes the reported key.
    let e1s3 = delete_event(&e1s2, "ev-3", "fixture:paper-1");
    store.apply_json(&sign_event(e1s3)).unwrap();
    let deleted = store.evaluate_invalidation(&dep_clean);
    assert!(
        deleted
            .reasons
            .contains(&InvalidationReason::WatchedKeyDeleted)
    );
    assert_eq!(deleted.deleted_keys.len(), 1);
    assert!(deleted.deleted_keys[0].starts_with("sha256:"));

    // Epoch rollover triggers EpochRolledOver.
    store.rollover_epoch(2, "next epoch").unwrap();
    let e2s1 = upsert_event(
        "synthetic-stream",
        2,
        1,
        "ev-4",
        "fixture:paper-3",
        None,
        'c',
    );
    store.apply_json(&sign_event(e2s1)).unwrap();
    let rolled = store.evaluate_invalidation(&dep_clean);
    assert!(
        rolled
            .reasons
            .contains(&InvalidationReason::EpochRolledOver)
    );
}
