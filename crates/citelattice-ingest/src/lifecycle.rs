//! Epoch rollover, historical revision queries, and output-dependency invalidation.
//!
//! Wraps [`EventLedger`] without modifying its wire contract or retaining raw CSL
//! payloads or titles. All history and migration state is strictly bounded and
//! preserves disclosure-minimised keys and cross-epoch deletion tombstones.
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest as _, Sha256};

use crate::events::{
    ApplyStatus, EventError, EventLedger, EventLimits, EventSnapshot, ObjectState, ObservedObject,
};

/// Receipt recorded when a stream rolls over cleanly to a newer epoch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EpochMigrationReceipt {
    /// Stream identity preserved across the epoch boundary.
    pub stream_id: String,
    /// Previous completed epoch number.
    pub from_epoch: u64,
    /// Strictly newer epoch required for subsequent events.
    pub to_epoch: u64,
    /// Last contiguous sequence committed in `from_epoch`.
    pub from_last_sequence: u64,
    /// Last source revision digest committed in `from_epoch`, if any.
    pub from_source_digest: Option<String>,
    /// Lowercase SHA-256 of the canonical JSON of the terminal snapshot of `from_epoch`.
    pub from_snapshot_sha256: String,
    /// Caller-declared rationale for the epoch rollover.
    pub reason: String,
}

/// Immutable snapshot recorded after an applied event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RevisionPoint {
    /// Epoch number of the committed event.
    pub epoch: u64,
    /// Contiguous sequence number within `epoch`.
    pub sequence: u64,
    /// Source revision digest of the committed event, if present.
    pub source_digest: Option<String>,
    /// Disclosure-minimised snapshot after applying this event.
    pub snapshot: EventSnapshot,
}

/// Declared dependency of a downstream scientific output on a ledger revision.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutputDependency {
    /// Stable identifier for the downstream output or artifact.
    pub output_id: String,
    /// Expected stream identifier.
    pub stream_id: String,
    /// Expected epoch number.
    pub epoch: u64,
    /// Expected last contiguous sequence number.
    pub last_sequence: u64,
    /// Expected source revision digest, if known.
    pub source_digest: Option<String>,
    /// Source object keys watched by this output.
    pub watched_keys: Vec<String>,
}

/// Machine-readable reason why a downstream output may be invalidated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InvalidationReason {
    /// Active stream identity differs from the dependency.
    StreamMismatch,
    /// Active epoch differs from the dependency epoch.
    EpochRolledOver,
    /// Active sequence has advanced past the dependency sequence.
    SequenceAdvanced,
    /// Active source digest differs from the dependency digest.
    SourceDigestChanged,
    /// One or more watched keys changed state or digest.
    WatchedKeyMutated,
    /// One or more watched keys were deleted and replaced by tombstones.
    WatchedKeyDeleted,
    /// Dependency refers to a sequence not yet reached by the ledger.
    DependencyAheadOfLedger,
}

/// Deterministic invalidation evaluation result for an [`OutputDependency`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InvalidationDecision {
    /// Downstream output identifier copied from the dependency.
    pub output_id: String,
    /// True when any invalidation condition was detected.
    pub invalidated: bool,
    /// Distinct reasons explaining the decision.
    pub reasons: Vec<InvalidationReason>,
    /// Changed watched keys (hashed as `sha256:<hex>` when restricted or deleted).
    pub changed_keys: Vec<String>,
    /// Deleted watched keys reported as `sha256:<hex>` tombstones.
    pub deleted_keys: Vec<String>,
    /// Current active epoch, if any.
    pub current_epoch: Option<u64>,
    /// Current active sequence number.
    pub current_sequence: u64,
    /// Current active source digest, if any.
    pub current_source_digest: Option<String>,
}

/// Bounded event store adding epoch rollover, revision history, and invalidation.
pub struct RevisionedEventStore {
    limits: EventLimits,
    max_history_snapshots: usize,
    ledger: EventLedger,
    expected_stream_id: Option<String>,
    expected_next_epoch: Option<u64>,
    archived_tombstones: BTreeMap<String, ObservedObject>,
    history: Vec<RevisionPoint>,
    migrations: Vec<EpochMigrationReceipt>,
}

fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

fn hashed_key(raw: &str) -> String {
    format!("sha256:{}", sha256_hex(raw.as_bytes()))
}

fn valid_reason(reason: &str) -> bool {
    !reason.is_empty()
        && reason.len() <= 1024
        && reason.trim() == reason
        && !reason.chars().any(char::is_control)
}

fn merge_tombstones(
    mut snapshot: EventSnapshot,
    archived: &BTreeMap<String, ObservedObject>,
) -> EventSnapshot {
    if !archived.is_empty() {
        let existing: BTreeSet<String> = snapshot.objects.iter().map(|o| o.key.clone()).collect();
        for (key, obj) in archived {
            if !existing.contains(key) {
                snapshot.objects.push(obj.clone());
            }
        }
        snapshot.objects.sort_by(|a, b| a.key.cmp(&b.key));
    }
    snapshot
}

fn lookup_object<'a>(snapshot: &'a EventSnapshot, key: &str) -> Option<&'a ObservedObject> {
    let hashed = hashed_key(key);
    snapshot
        .objects
        .iter()
        .find(|o| o.key == key || o.key == hashed)
}

impl RevisionedEventStore {
    /// Create a bounded revisioned event store wrapping a fresh [`EventLedger`].
    #[must_use]
    pub fn new(limits: EventLimits, max_history_snapshots: usize) -> Self {
        Self {
            limits,
            max_history_snapshots,
            ledger: EventLedger::new(limits),
            expected_stream_id: None,
            expected_next_epoch: None,
            archived_tombstones: BTreeMap::new(),
            history: Vec::new(),
            migrations: Vec::new(),
        }
    }

    /// Verify and apply one scholarly event JSON frame, recording a snapshot on apply.
    ///
    /// # Errors
    /// Fails closed on exhausted history budget, post-rollover stream/epoch mismatch,
    /// cross-epoch resurrection of a previously deleted key, or any [`EventLedger`] error.
    pub fn apply_json(&mut self, bytes: &[u8]) -> Result<ApplyStatus, EventError> {
        if self.max_history_snapshots == 0 || self.history.len() >= self.max_history_snapshots {
            return Err(EventError::ResourceLimit);
        }
        if bytes.len() > self.limits.max_line_bytes {
            return Err(EventError::FrameLimit);
        }
        let parsed: Value = serde_json::from_slice(bytes).map_err(|_| EventError::InvalidWire)?;

        // Enforce strict stream/epoch continuity across a rollover boundary.
        if let (Some(exp_stream), Some(exp_epoch)) =
            (self.expected_stream_id.as_deref(), self.expected_next_epoch)
        {
            let stream_id = parsed.get("stream_id").and_then(Value::as_str);
            let epoch = parsed.get("epoch").and_then(Value::as_str);
            if stream_id != Some(exp_stream) || epoch != Some(exp_epoch.to_string().as_str()) {
                return Err(EventError::Sequence);
            }
        }

        // Prevent resurrecting any key tombstoned in an earlier epoch.
        if !self.archived_tombstones.is_empty()
            && parsed
                .get("change")
                .and_then(|c| c.get("op"))
                .and_then(Value::as_str)
                == Some("upsert")
            && let Some(key) = parsed
                .get("change")
                .and_then(|c| c.get("object"))
                .and_then(|o| o.get("key"))
                .and_then(Value::as_str)
            && self.archived_tombstones.contains_key(&hashed_key(key))
        {
            return Err(EventError::Transition);
        }

        let status = self.ledger.apply_json(bytes)?;
        if status == ApplyStatus::Applied {
            self.expected_next_epoch = None;
            self.expected_stream_id = None;
            let snapshot = self.current_snapshot();
            if let Some(epoch) = snapshot.epoch {
                self.history.push(RevisionPoint {
                    epoch,
                    sequence: snapshot.last_sequence,
                    source_digest: snapshot.source_digest.clone(),
                    snapshot,
                });
            }
        }
        Ok(status)
    }

    /// Roll the active stream cleanly to a strictly newer epoch.
    ///
    /// Archives all deletion tombstones from the closing epoch so deleted keys
    /// cannot be resurrected after rollover, resets the active ledger for the new
    /// epoch (`sequence == 1`, `prior_revision == None`), and returns an
    /// [`EpochMigrationReceipt`] committing to the terminal snapshot digest.
    ///
    /// # Errors
    /// Rejects rollovers without an active stream/epoch, non-monotonic epochs,
    /// invalid rationale strings, or canonical serialization failure.
    pub fn rollover_epoch(
        &mut self,
        next_epoch: u64,
        reason: &str,
    ) -> Result<EpochMigrationReceipt, EventError> {
        let terminal = self.current_snapshot();
        let (Some(stream_id), Some(from_epoch)) = (terminal.stream_id.clone(), terminal.epoch)
        else {
            return Err(EventError::Sequence);
        };
        if next_epoch <= from_epoch {
            return Err(EventError::Sequence);
        }
        if !valid_reason(reason) {
            return Err(EventError::Metadata);
        }
        let canonical =
            serde_json_canonicalizer::to_vec(&terminal).map_err(|_| EventError::InvalidWire)?;
        let from_snapshot_sha256 = sha256_hex(&canonical);

        for obj in &terminal.objects {
            if obj.state == ObjectState::Deleted {
                self.archived_tombstones
                    .insert(obj.key.clone(), obj.clone());
            }
        }

        let receipt = EpochMigrationReceipt {
            stream_id: stream_id.clone(),
            from_epoch,
            to_epoch: next_epoch,
            from_last_sequence: terminal.last_sequence,
            from_source_digest: terminal.source_digest,
            from_snapshot_sha256,
            reason: reason.to_owned(),
        };
        self.ledger = EventLedger::new(self.limits);
        self.expected_stream_id = Some(stream_id);
        self.expected_next_epoch = Some(next_epoch);
        self.migrations.push(receipt.clone());
        Ok(receipt)
    }

    /// Return the recorded snapshot at `(epoch, sequence)`, if retained in history.
    #[must_use]
    pub fn snapshot_at(&self, epoch: u64, sequence: u64) -> Option<&EventSnapshot> {
        self.history
            .iter()
            .find(|p| p.epoch == epoch && p.sequence == sequence)
            .map(|p| &p.snapshot)
    }

    /// Return all retained revision points in commit order.
    #[must_use]
    pub fn history(&self) -> &[RevisionPoint] {
        &self.history
    }

    /// Return all epoch migration receipts in rollover order.
    #[must_use]
    pub fn migrations(&self) -> &[EpochMigrationReceipt] {
        &self.migrations
    }

    /// Return the current disclosure-minimised snapshot, preserving archived tombstones.
    #[must_use]
    pub fn current_snapshot(&self) -> EventSnapshot {
        merge_tombstones(self.ledger.snapshot(), &self.archived_tombstones)
    }

    /// Evaluate whether a downstream output dependency is invalidated by current state.
    ///
    /// Never leaks restricted or deleted raw keys in `changed_keys` or `deleted_keys`:
    /// reports `sha256:<hex>` whenever the matched object is deleted or not
    /// `redistributable`.
    #[must_use]
    pub fn evaluate_invalidation(&self, dep: &OutputDependency) -> InvalidationDecision {
        let current = self.current_snapshot();
        let mut reasons = Vec::new();
        let mut changed_keys = Vec::new();
        let mut deleted_keys = Vec::new();

        if current.stream_id.as_deref() != Some(dep.stream_id.as_str()) {
            reasons.push(InvalidationReason::StreamMismatch);
        }
        if current.epoch != Some(dep.epoch) {
            if current.epoch.is_some() {
                reasons.push(InvalidationReason::EpochRolledOver);
            }
        } else if dep.last_sequence > current.last_sequence {
            reasons.push(InvalidationReason::DependencyAheadOfLedger);
        } else if current.last_sequence > dep.last_sequence {
            reasons.push(InvalidationReason::SequenceAdvanced);
        }

        if dep.source_digest.is_some() && dep.source_digest != current.source_digest {
            reasons.push(InvalidationReason::SourceDigestChanged);
        }

        let baseline = self.snapshot_at(dep.epoch, dep.last_sequence);
        let mut saw_mutated = false;
        let mut saw_deleted = false;
        for key in &dep.watched_keys {
            let now = lookup_object(&current, key);
            let before = baseline.and_then(|snap| lookup_object(snap, key));
            let reported = now.map_or_else(
                || hashed_key(key),
                |obj| {
                    if obj.state == ObjectState::Deleted || obj.metadata_rights != "redistributable"
                    {
                        hashed_key(key)
                    } else {
                        key.clone()
                    }
                },
            );

            match (before, now) {
                (_, Some(obj)) if obj.state == ObjectState::Deleted => {
                    saw_deleted = true;
                    deleted_keys.push(hashed_key(key));
                    changed_keys.push(hashed_key(key));
                }
                (Some(prev), Some(curr)) if prev != curr => {
                    saw_mutated = true;
                    changed_keys.push(reported);
                }
                (None, Some(_)) if baseline.is_some() => {
                    saw_mutated = true;
                    changed_keys.push(reported);
                }
                (Some(_), None) => {
                    saw_deleted = true;
                    deleted_keys.push(hashed_key(key));
                    changed_keys.push(hashed_key(key));
                }
                _ => {}
            }
        }

        if saw_mutated {
            reasons.push(InvalidationReason::WatchedKeyMutated);
        }
        if saw_deleted {
            reasons.push(InvalidationReason::WatchedKeyDeleted);
        }

        InvalidationDecision {
            output_id: dep.output_id.clone(),
            invalidated: !reasons.is_empty(),
            reasons,
            changed_keys,
            deleted_keys,
            current_epoch: current.epoch,
            current_sequence: current.last_sequence,
            current_source_digest: current.source_digest,
        }
    }
}
