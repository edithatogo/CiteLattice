//! Live E06 producer-consumer conformance test for `Searchright -> CiteLattice`.
//!
//! Consumes exact `org.scholarly.stream` NDJSON bytes emitted by the compiled
//! `searchright export-scholarly-stream` CLI (captured in
//! `integration/searchright-citation-slice.json`).

use std::fmt::Write as _;
use std::fs;
use std::io::Cursor;
use std::path::PathBuf;

use citelattice_analysis::{
    CitationContext, CitationCount, CitationObservation, CitationRequest, ExportPermission,
    MissingPolicy, analyze,
};
use citelattice_core::contracts::versioning::Revision;
use citelattice_ingest::checkpoint::DurableEventSpool;
use citelattice_ingest::events::{ApplyStatus, EventError, EventLedger, EventLimits, ObjectState};
use serde_json::Value;
use sha2::{Digest, Sha256};

fn load_slice() -> Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../integration/searchright-citation-slice.json");
    let raw = fs::read_to_string(&path).expect("slice fixture must exist");
    serde_json::from_str(&raw).expect("slice fixture must be valid JSON")
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(64);
    for b in Sha256::digest(bytes) {
        let _ = write!(out, "{b:02x}");
    }
    out
}

fn build_ndjson(slice: &Value, count: usize) -> Vec<u8> {
    let lines = slice["ndjson_lines"]
        .as_array()
        .expect("ndjson_lines must be array");
    let mut buf = String::new();
    for line in lines.iter().take(count) {
        buf.push_str(line.as_str().expect("line must be string"));
        buf.push('\n');
    }
    buf.into_bytes()
}

fn assert_negative_guards(ledger: &mut EventLedger, slice: &Value) {
    let first_line = slice["ndjson_lines"][0].as_str().unwrap();
    assert_eq!(
        ledger.apply_json(first_line.as_bytes()).unwrap(),
        ApplyStatus::Duplicate
    );
    let mut tampered: Value = serde_json::from_str(first_line).unwrap();
    tampered["change"]["object"]["csl"]["title"] = Value::String("Tampered".to_owned());
    assert!(matches!(
        ledger.apply_json(&serde_json::to_vec(&tampered).unwrap()),
        Err(EventError::Digest | EventError::ConflictingReplay)
    ));
    let mut bad_ver: Value = serde_json::from_str(first_line).unwrap();
    bad_ver["version"] = Value::String("9.9.9".to_owned());
    assert!(matches!(
        ledger.apply_json(&serde_json::to_vec(&bad_ver).unwrap()),
        Err(EventError::Version)
    ));
    let mut fresh = EventLedger::new(EventLimits::default());
    fresh.apply_json(first_line.as_bytes()).unwrap();
    let seq3 = slice["ndjson_lines"][2].as_str().unwrap();
    assert!(matches!(
        fresh.apply_json(seq3.as_bytes()),
        Err(EventError::Sequence)
    ));
}

fn assert_spool_recovery(
    slice: &Value,
    full_bytes: &[u8],
    full_snap: &citelattice_ingest::events::EventSnapshot,
) {
    let tmp_ckpt = std::env::temp_dir().join(format!(
        "citelattice-e06-spool-test-{}.json",
        std::process::id()
    ));
    let _ = fs::remove_file(&tmp_ckpt);
    {
        let mut spool =
            DurableEventSpool::open(tmp_ckpt.clone(), EventLimits::default()).expect("open spool");
        let prefix = build_ndjson(slice, 3);
        let mid_ledger = spool
            .replay_and_commit(Cursor::new(&prefix))
            .expect("commit prefix");
        assert_eq!(mid_ledger.snapshot().last_sequence, 3);
    }
    {
        let mut reopened = DurableEventSpool::open(tmp_ckpt.clone(), EventLimits::default())
            .expect("reopen spool");
        let recovered = reopened
            .replay_and_commit(Cursor::new(full_bytes))
            .expect("recover full replay");
        assert_eq!(&recovered.snapshot(), full_snap);
    }
    let _ = fs::remove_file(&tmp_ckpt);
}

#[test]
fn live_searchright_stream_replays_and_hands_off_to_citation_analysis() {
    let slice = load_slice();
    let full_bytes = build_ndjson(&slice, 6);
    assert_eq!(
        sha256_hex(&full_bytes),
        slice["ndjson_sha256"].as_str().unwrap(),
        "NDJSON stream bytes must match captured Searchright digest"
    );

    // 1. Full replay from scratch
    let mut ledger = EventLedger::new(EventLimits::default());
    for line in slice["ndjson_lines"].as_array().unwrap() {
        let status = ledger
            .apply_json(line.as_str().unwrap().as_bytes())
            .expect("Searchright producer envelope must be accepted by CiteLattice");
        assert_eq!(status, ApplyStatus::Applied);
    }
    let full_snap = ledger.snapshot();
    assert_eq!(full_snap.applied, 6);
    assert_eq!(full_snap.last_sequence, 6);

    // Verify expected lifecycle states and rights-revocation redaction
    let alpha = full_snap
        .objects
        .iter()
        .find(|o| o.key == "doi:10.1000/e06-alpha")
        .expect("alpha must remain keyed");
    assert_eq!(alpha.state, ObjectState::CorrectionPending);

    let beta = full_snap
        .objects
        .iter()
        .find(|o| o.key == "doi:10.1000/e06-beta")
        .expect("beta must remain keyed");
    assert_eq!(beta.state, ObjectState::Retracted);

    assert!(
        full_snap
            .objects
            .iter()
            .all(|o| o.key != "doi:10.1000/e06-gamma"),
        "deleted gamma must not retain its direct key"
    );
    let deleted = full_snap
        .objects
        .iter()
        .find(|o| o.state == ObjectState::Deleted)
        .expect("deleted tombstone must be preserved");
    assert!(deleted.body_digest.is_none());

    assert_negative_guards(&mut ledger, &slice);

    assert_spool_recovery(&slice, &full_bytes, &full_snap);

    // 5. Hand off surviving objects into citelattice-analysis CitationRequest
    let handoff = &slice["expected_citation_handoff"];
    let counts = handoff["synthetic_sidecar_counts"].as_object().unwrap();
    let mut observations: Vec<CitationObservation> = full_snap
        .objects
        .iter()
        .filter(|o| o.state != ObjectState::Deleted)
        .map(|o| CitationObservation {
            id: o.key.clone(),
            citations: Some(CitationCount(
                counts[&o.key].as_str().unwrap().parse::<u64>().unwrap(),
            )),
        })
        .collect();
    observations.sort_by(|a, b| a.id.cmp(&b.id));

    let req = CitationRequest {
        contract: "org.citelattice.citation_request".to_owned(),
        version: "1.0.0".to_owned(),
        source: Revision {
            id: slice["stream_id"].as_str().unwrap().to_owned(),
            version: "1.0.0".to_owned(),
            sha256: slice["ndjson_sha256"].as_str().unwrap().to_owned(),
        },
        context: CitationContext {
            population_id: "e06:surviving-records".to_owned(),
            citation_universe: "synthetic:e06-sidecar-v1".to_owned(),
            as_of: "2026-12-31T01:00:00Z".to_owned(),
        },
        missing: MissingPolicy::Bounds,
        export: ExportPermission::Allowed,
        observations,
    };

    let result = analyze(&req).expect("handoff analysis must succeed");
    assert_eq!(result.body.summary.works, 2);
    assert_eq!(result.body.summary.h.lower, 2);
    assert_eq!(result.body.summary.g.lower, 2);
    assert_eq!(result.body.summary.i10.lower, 1);
    assert_eq!(result.body.summary.known_total, "15");
}

#[test]
fn r02_incremental_spool_recovery_matches_full_replay_on_100_events() {
    let fixture_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../research/incremental/event-fixtures.jsonl");
    let full_bytes = fs::read(&fixture_path).expect("R02 fixture must exist");
    let full_text = std::str::from_utf8(&full_bytes).expect("utf8");
    let lines: Vec<&str> = full_text.lines().filter(|l| !l.trim().is_empty()).collect();
    assert_eq!(lines.len(), 100);

    // Full replay from scratch
    let mut full = EventLedger::new(EventLimits::default());
    for line in &lines {
        full.apply_json(line.as_bytes())
            .expect("R02 event must apply");
    }
    let full_snap = full.snapshot();
    assert_eq!(full_snap.applied, 100);

    // Prefix checkpoint at 90 events + simulated restart + full recovery
    let prefix: String = lines.iter().take(90).fold(String::new(), |mut acc, l| {
        acc.push_str(l);
        acc.push('\n');
        acc
    });
    let ckpt = std::env::temp_dir().join(format!(
        "citelattice-r02-spool-test-{}.json",
        std::process::id()
    ));
    let _ = fs::remove_file(&ckpt);
    {
        let mut spool = DurableEventSpool::open(ckpt.clone(), EventLimits::default()).unwrap();
        let mid = spool
            .replay_and_commit(Cursor::new(prefix.as_bytes()))
            .unwrap();
        assert_eq!(mid.snapshot().last_sequence, 90);
    }
    {
        let mut reopened = DurableEventSpool::open(ckpt.clone(), EventLimits::default()).unwrap();
        let recovered = reopened
            .replay_and_commit(Cursor::new(&full_bytes))
            .unwrap();
        assert_eq!(recovered.snapshot(), full_snap);
    }
    let _ = fs::remove_file(&ckpt);
}
