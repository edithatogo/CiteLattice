//! Versioned Arrow/Parquet handoff writers for `Innovate` and `Voiage` (zero circular deps).
//!
//! Emits typed Parquet tables paired with immutable JSON handoff manifests carrying
//! exact SHA-256 digests, explicit observation cutoffs, and utility disclaimers.
#![forbid(unsafe_code)]

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use arrow_array::{ArrayRef, Float64Array, Int32Array, RecordBatch, StringArray, UInt64Array};
use arrow_schema::{DataType, Field, Schema};
use citelattice_ingest::ExportApproval;
use parquet::arrow::ArrowWriter;
use serde::{Deserialize, Serialize};

use crate::{ExportError, digest};

/// Contract identifier for `Innovate` longitudinal adoption/forcing signals.
pub const INNOVATE_SIGNALS_CONTRACT: &str = "org.citelattice.innovate-signals.v1";
/// Contract identifier for `Voiage` decision-focused net-benefit inputs.
pub const VOIAGE_DECISION_CONTRACT: &str = "org.citelattice.voiage-decision.v1";

/// One period-topic signal row exchanged with `Innovate` via Parquet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InnovateSignalRow {
    /// Observation period (calendar year).
    pub period: i32,
    /// Stable topic or technology identifier.
    pub topic_id: String,
    /// Works observed in this period.
    pub annual_works: u64,
    /// Cumulative works observed up to and including this period.
    pub cumulative_works: u64,
    /// Observed citation velocity (citations per work-year or period rate).
    pub citation_velocity: f64,
    /// Optional burst log-likelihood weight.
    pub burst_weight: f64,
    /// Mean `CD` disruption index across period works (`0.0` when unobserved).
    pub disruption_mean: f64,
}

/// JSON handoff manifest accompanying `innovate_signals.parquet`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InnovateHandoffManifest {
    /// Versioned contract identifier.
    pub contract_id: String,
    /// Relative Parquet artifact path.
    pub parquet_path: String,
    /// Lowercase SHA-256 of the Parquet file bytes.
    pub parquet_sha256: String,
    /// Lowercase SHA-256 of the upstream scholarly corpus input.
    pub source_sha256: String,
    /// RFC 3339 knowledge cutoff timestamp preventing look-ahead leakage.
    pub cutoff_rfc3339: String,
    /// Total signal rows written.
    pub row_count: u64,
    /// Path to the written manifest file.
    pub manifest_path: PathBuf,
}

/// One `(sample, strategy)` net-benefit row exchanged with `Voiage` via Parquet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VoiageDecisionRow {
    /// Monte Carlo or scenario sample index.
    pub sample_id: u64,
    /// Candidate decision strategy identifier.
    pub strategy_id: String,
    /// Explicit utility / net-benefit outcome in the declared unit/currency.
    pub net_benefit: f64,
}

/// JSON handoff manifest accompanying `voiage_decision_inputs.parquet`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VoiageHandoffManifest {
    /// Versioned contract identifier.
    pub contract_id: String,
    /// Relative Parquet artifact path.
    pub parquet_path: String,
    /// Lowercase SHA-256 of the Parquet file bytes.
    pub parquet_sha256: String,
    /// Lowercase SHA-256 of the upstream scholarly corpus input.
    pub source_sha256: String,
    /// RFC 3339 knowledge cutoff timestamp.
    pub cutoff_rfc3339: String,
    /// Declared currency or utility unit (e.g. `AUD`, `USD`, `QALY`).
    pub currency: String,
    /// Decision time horizon in years.
    pub time_horizon_years: f64,
    /// Optional reference EVPI computed by `CiteLattice` for cross-checking.
    pub evpi_reference: Option<f64>,
    /// Mandatory disclaimer: citation counts alone are never utilities.
    pub utility_disclaimer: String,
    /// Total rows written.
    pub row_count: u64,
    /// Path to the written manifest file.
    pub manifest_path: PathBuf,
}

fn write_batch(batch: &RecordBatch, path: &Path) -> Result<(), ExportError> {
    let file = File::create(path).map_err(|_| ExportError::Io)?;
    let mut writer =
        ArrowWriter::try_new(file, batch.schema(), None).map_err(|_| ExportError::Parquet)?;
    writer.write(batch).map_err(|_| ExportError::Parquet)?;
    writer.close().map_err(|_| ExportError::Parquet)?;
    Ok(())
}

/// Write typed `innovate_signals.parquet` and `innovate-handoff.v1.json`.
///
/// # Errors
/// Returns [`ExportError::Denied`] when export is not authorised, or I/O/Parquet errors.
pub fn write_innovate_signals_parquet(
    rows: &[InnovateSignalRow],
    cutoff_rfc3339: &str,
    source_sha256: &str,
    dir: &Path,
    approval: ExportApproval,
) -> Result<InnovateHandoffManifest, ExportError> {
    if approval != ExportApproval::Allowed {
        return Err(ExportError::Denied);
    }
    fs::create_dir_all(dir).map_err(|_| ExportError::Io)?;
    let schema = Arc::new(Schema::new(vec![
        Field::new("period", DataType::Int32, false),
        Field::new("topic_id", DataType::Utf8, false),
        Field::new("annual_works", DataType::UInt64, false),
        Field::new("cumulative_works", DataType::UInt64, false),
        Field::new("citation_velocity", DataType::Float64, false),
        Field::new("burst_weight", DataType::Float64, false),
        Field::new("disruption_mean", DataType::Float64, false),
    ]));
    let batch = RecordBatch::try_new(
        schema,
        vec![
            Arc::new(Int32Array::from(
                rows.iter().map(|r| r.period).collect::<Vec<_>>(),
            )) as ArrayRef,
            Arc::new(StringArray::from(
                rows.iter().map(|r| r.topic_id.as_str()).collect::<Vec<_>>(),
            )) as ArrayRef,
            Arc::new(UInt64Array::from(
                rows.iter().map(|r| r.annual_works).collect::<Vec<_>>(),
            )) as ArrayRef,
            Arc::new(UInt64Array::from(
                rows.iter().map(|r| r.cumulative_works).collect::<Vec<_>>(),
            )) as ArrayRef,
            Arc::new(Float64Array::from(
                rows.iter().map(|r| r.citation_velocity).collect::<Vec<_>>(),
            )) as ArrayRef,
            Arc::new(Float64Array::from(
                rows.iter().map(|r| r.burst_weight).collect::<Vec<_>>(),
            )) as ArrayRef,
            Arc::new(Float64Array::from(
                rows.iter().map(|r| r.disruption_mean).collect::<Vec<_>>(),
            )) as ArrayRef,
        ],
    )
    .map_err(|_| ExportError::Parquet)?;
    let parquet_path = dir.join("innovate_signals.parquet");
    write_batch(&batch, &parquet_path)?;
    let bytes = fs::read(&parquet_path).map_err(|_| ExportError::Io)?;
    let manifest_path = dir.join("innovate-handoff.v1.json");
    let manifest = InnovateHandoffManifest {
        contract_id: INNOVATE_SIGNALS_CONTRACT.to_owned(),
        parquet_path: "innovate_signals.parquet".to_owned(),
        parquet_sha256: digest(&bytes),
        source_sha256: source_sha256.to_owned(),
        cutoff_rfc3339: cutoff_rfc3339.to_owned(),
        row_count: rows.len() as u64,
        manifest_path: manifest_path.clone(),
    };
    fs::write(
        &manifest_path,
        serde_json::to_vec_pretty(&manifest).map_err(|_| ExportError::Encoding)?,
    )
    .map_err(|_| ExportError::Io)?;
    Ok(manifest)
}

/// Write typed `voiage_decision_inputs.parquet` and `voiage-handoff.v1.json`.
///
/// # Errors
/// Returns [`ExportError::Denied`] when export is not authorised, or I/O/Parquet errors.
#[allow(clippy::too_many_arguments)]
pub fn write_voiage_decision_parquet(
    rows: &[VoiageDecisionRow],
    currency: &str,
    time_horizon_years: f64,
    evpi_reference: Option<f64>,
    cutoff_rfc3339: &str,
    source_sha256: &str,
    dir: &Path,
    approval: ExportApproval,
) -> Result<VoiageHandoffManifest, ExportError> {
    if approval != ExportApproval::Allowed {
        return Err(ExportError::Denied);
    }
    fs::create_dir_all(dir).map_err(|_| ExportError::Io)?;
    let schema = Arc::new(Schema::new(vec![
        Field::new("sample_id", DataType::UInt64, false),
        Field::new("strategy_id", DataType::Utf8, false),
        Field::new("net_benefit", DataType::Float64, false),
    ]));
    let batch = RecordBatch::try_new(
        schema,
        vec![
            Arc::new(UInt64Array::from(
                rows.iter().map(|r| r.sample_id).collect::<Vec<_>>(),
            )) as ArrayRef,
            Arc::new(StringArray::from(
                rows.iter()
                    .map(|r| r.strategy_id.as_str())
                    .collect::<Vec<_>>(),
            )) as ArrayRef,
            Arc::new(Float64Array::from(
                rows.iter().map(|r| r.net_benefit).collect::<Vec<_>>(),
            )) as ArrayRef,
        ],
    )
    .map_err(|_| ExportError::Parquet)?;
    let parquet_path = dir.join("voiage_decision_inputs.parquet");
    write_batch(&batch, &parquet_path)?;
    let bytes = fs::read(&parquet_path).map_err(|_| ExportError::Io)?;
    let manifest_path = dir.join("voiage-handoff.v1.json");
    let manifest = VoiageHandoffManifest {
        contract_id: VOIAGE_DECISION_CONTRACT.to_owned(),
        parquet_path: "voiage_decision_inputs.parquet".to_owned(),
        parquet_sha256: digest(&bytes),
        source_sha256: source_sha256.to_owned(),
        cutoff_rfc3339: cutoff_rfc3339.to_owned(),
        currency: currency.to_owned(),
        time_horizon_years,
        evpi_reference,
        utility_disclaimer:
            "Citation counts alone are never utilities or net benefits; explicit decision-maker payoffs are required."
                .to_owned(),
        row_count: rows.len() as u64,
        manifest_path: manifest_path.clone(),
    };
    fs::write(
        &manifest_path,
        serde_json::to_vec_pretty(&manifest).map_err(|_| ExportError::Encoding)?,
    )
    .map_err(|_| ExportError::Io)?;
    Ok(manifest)
}
