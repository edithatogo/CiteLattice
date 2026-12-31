//! Atomic checkpoint persistence and restart-safe replay for scholarly events.
//!
//! Stores only the [`ReplayReceipt`] prefix commitment (frames + SHA-256), never
//! raw CSL payloads or titles, and verifies exact prefix equality across restarts.
#![forbid(unsafe_code)]

use std::fs::{self, File};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

use crate::events::{EventError, EventLedger, EventLimits, ReplayReceipt, verify_event_replay};

/// Persisted checkpoint wrapper over [`EventLedger`] and [`ReplayReceipt`].
#[derive(Debug, Clone)]
pub struct DurableEventSpool {
    checkpoint_path: PathBuf,
    limits: EventLimits,
    receipt: Option<ReplayReceipt>,
}

impl DurableEventSpool {
    /// Open or initialise a durable spool checkpoint at `checkpoint_path`.
    ///
    /// # Errors
    /// Returns [`EventError::InvalidWire`] or [`EventError::Io`] if an existing
    /// checkpoint file cannot be read or decoded.
    pub fn open(checkpoint_path: PathBuf, limits: EventLimits) -> Result<Self, EventError> {
        let receipt = if checkpoint_path.exists() {
            Some(load_checkpoint(&checkpoint_path)?)
        } else {
            None
        };
        Ok(Self {
            checkpoint_path,
            limits,
            receipt,
        })
    }

    /// Return the last durably committed replay receipt, if any.
    #[must_use]
    pub fn receipt(&self) -> Option<&ReplayReceipt> {
        self.receipt.as_ref()
    }

    /// Replay a retained NDJSON stream, checking any prior checkpoint prefix,
    /// and atomically update the checkpoint on complete success.
    ///
    /// # Errors
    /// Fails closed without altering the prior checkpoint if the stream fails
    /// validation, diverges from the committed prefix, or exceeds limits.
    pub fn replay_and_commit<R: BufRead>(&mut self, input: R) -> Result<EventLedger, EventError> {
        let (ledger, next_receipt) =
            verify_event_replay(input, self.limits, self.receipt.as_ref())?;
        save_checkpoint(&self.checkpoint_path, &next_receipt)?;
        self.receipt = Some(next_receipt);
        Ok(ledger)
    }
}

/// Atomically persist a [`ReplayReceipt`] via sibling temp file and rename.
///
/// # Errors
/// Returns [`EventError::Io`] if creating, syncing, or renaming the checkpoint fails.
pub fn save_checkpoint(path: &Path, receipt: &ReplayReceipt) -> Result<(), EventError> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent).map_err(|_| EventError::Io)?;
    let encoded = serde_json::to_vec_pretty(receipt).map_err(|_| EventError::InvalidWire)?;
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("checkpoint.json");
    let tmp_path = parent.join(format!(".{file_name}.tmp"));
    let mut file = File::create(&tmp_path).map_err(|_| EventError::Io)?;
    file.write_all(&encoded).map_err(|_| EventError::Io)?;
    file.sync_all().map_err(|_| EventError::Io)?;
    drop(file);
    fs::rename(&tmp_path, path).map_err(|_| {
        let _ = fs::remove_file(&tmp_path);
        EventError::Io
    })?;
    Ok(())
}

/// Load a persisted [`ReplayReceipt`] checkpoint from disk.
///
/// # Errors
/// Returns [`EventError::Io`] or [`EventError::InvalidWire`] if unreadable or malformed.
pub fn load_checkpoint(path: &Path) -> Result<ReplayReceipt, EventError> {
    let bytes = fs::read(path).map_err(|_| EventError::Io)?;
    serde_json::from_slice(&bytes).map_err(|_| EventError::InvalidWire)
}
