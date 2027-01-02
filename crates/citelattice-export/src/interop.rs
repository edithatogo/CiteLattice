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

/// Contract identifier for meta-analysis study-level evidence tables.
pub const META_ANALYSIS_EVIDENCE_CONTRACT: &str = "org.citelattice.meta-analysis-evidence.v1";

/// One verified study-outcome row prepared for downstream meta-analysis tools.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MetaAnalysisStudyRow {
    /// Canonical study identifier.
    pub study_id: String,
    /// Optional normalised DOI.
    pub doi: Option<String>,
    /// Optional publication year.
    pub publication_year: Option<i32>,
    /// Outcome or endpoint label.
    pub outcome_id: String,
    /// Extracted point estimate (never imputed by `CiteLattice`).
    pub point_estimate: Option<f64>,
    /// Optional lower confidence interval bound.
    pub ci_lower: Option<f64>,
    /// Optional upper confidence interval bound.
    pub ci_upper: Option<f64>,
    /// Optional standard error.
    pub standard_error: Option<f64>,
    /// Optional sample size.
    pub sample_size: Option<u64>,
    /// Whether upstream `sourceright`/`citeweft` flagged caution, high RSE, or suppression.
    pub caution_flag: bool,
    /// SHA-256 digest of the source artifact bytes verified by `sourceright`.
    pub source_sha256: String,
    /// Verification status string emitted by `sourceright::quantitative`.
    pub sourceright_status: String,
}

/// JSON handoff manifest accompanying `meta_analysis_evidence.parquet`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MetaAnalysisHandoffManifest {
    /// Versioned contract identifier.
    pub contract_id: String,
    /// Relative Parquet artifact path.
    pub parquet_path: String,
    /// Lowercase SHA-256 of the Parquet file bytes.
    pub parquet_sha256: String,
    /// Lowercase SHA-256 of the upstream corpus input.
    pub source_sha256: String,
    /// RFC 3339 knowledge cutoff timestamp.
    pub cutoff_rfc3339: String,
    /// Mandatory disclaimer: `CiteLattice` never computes pooled effects or `RoB` scores.
    pub statistical_pooling_disclaimer: String,
    /// Total rows written.
    pub row_count: u64,
    /// Path to the written manifest file.
    pub manifest_path: PathBuf,
}

/// Write typed `meta_analysis_evidence.parquet` and `meta-analysis-handoff.v1.json`.
///
/// # Errors
/// Returns [`ExportError::Denied`] when export is not authorised, or I/O/Parquet errors.
pub fn write_meta_analysis_evidence_parquet(
    rows: &[MetaAnalysisStudyRow],
    cutoff_rfc3339: &str,
    source_sha256: &str,
    dir: &Path,
    approval: ExportApproval,
) -> Result<MetaAnalysisHandoffManifest, ExportError> {
    if approval != ExportApproval::Allowed {
        return Err(ExportError::Denied);
    }
    fs::create_dir_all(dir).map_err(|_| ExportError::Io)?;
    let schema = Arc::new(Schema::new(vec![
        Field::new("study_id", DataType::Utf8, false),
        Field::new("doi", DataType::Utf8, true),
        Field::new("publication_year", DataType::Int32, true),
        Field::new("outcome_id", DataType::Utf8, false),
        Field::new("point_estimate", DataType::Float64, true),
        Field::new("ci_lower", DataType::Float64, true),
        Field::new("ci_upper", DataType::Float64, true),
        Field::new("standard_error", DataType::Float64, true),
        Field::new("sample_size", DataType::UInt64, true),
        Field::new("caution_flag", DataType::Boolean, false),
        Field::new("source_sha256", DataType::Utf8, false),
        Field::new("sourceright_status", DataType::Utf8, false),
    ]));
    let batch = RecordBatch::try_new(
        schema,
        vec![
            Arc::new(StringArray::from(
                rows.iter().map(|r| r.study_id.as_str()).collect::<Vec<_>>(),
            )) as ArrayRef,
            Arc::new(StringArray::from(
                rows.iter().map(|r| r.doi.as_deref()).collect::<Vec<_>>(),
            )) as ArrayRef,
            Arc::new(Int32Array::from(
                rows.iter().map(|r| r.publication_year).collect::<Vec<_>>(),
            )) as ArrayRef,
            Arc::new(StringArray::from(
                rows.iter()
                    .map(|r| r.outcome_id.as_str())
                    .collect::<Vec<_>>(),
            )) as ArrayRef,
            Arc::new(Float64Array::from(
                rows.iter().map(|r| r.point_estimate).collect::<Vec<_>>(),
            )) as ArrayRef,
            Arc::new(Float64Array::from(
                rows.iter().map(|r| r.ci_lower).collect::<Vec<_>>(),
            )) as ArrayRef,
            Arc::new(Float64Array::from(
                rows.iter().map(|r| r.ci_upper).collect::<Vec<_>>(),
            )) as ArrayRef,
            Arc::new(Float64Array::from(
                rows.iter().map(|r| r.standard_error).collect::<Vec<_>>(),
            )) as ArrayRef,
            Arc::new(UInt64Array::from(
                rows.iter().map(|r| r.sample_size).collect::<Vec<_>>(),
            )) as ArrayRef,
            Arc::new(arrow_array::BooleanArray::from(
                rows.iter().map(|r| r.caution_flag).collect::<Vec<_>>(),
            )) as ArrayRef,
            Arc::new(StringArray::from(
                rows.iter()
                    .map(|r| r.source_sha256.as_str())
                    .collect::<Vec<_>>(),
            )) as ArrayRef,
            Arc::new(StringArray::from(
                rows.iter()
                    .map(|r| r.sourceright_status.as_str())
                    .collect::<Vec<_>>(),
            )) as ArrayRef,
        ],
    )
    .map_err(|_| ExportError::Parquet)?;
    let parquet_path = dir.join("meta_analysis_evidence.parquet");
    write_batch(&batch, &parquet_path)?;
    let bytes = fs::read(&parquet_path).map_err(|_| ExportError::Io)?;
    let manifest_path = dir.join("meta-analysis-handoff.v1.json");
    let manifest = MetaAnalysisHandoffManifest {
        contract_id: META_ANALYSIS_EVIDENCE_CONTRACT.to_owned(),
        parquet_path: "meta_analysis_evidence.parquet".to_owned(),
        parquet_sha256: digest(&bytes),
        source_sha256: source_sha256.to_owned(),
        cutoff_rfc3339: cutoff_rfc3339.to_owned(),
        statistical_pooling_disclaimer:
            "CiteLattice transports verified study-level rows only; statistical pooling and risk-of-bias scoring belong to downstream meta-analysis tools."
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

/// Write wide `voiage_nb_wide.parquet` (`sample_id` + one column per strategy) matching
/// `voiage`'s native wide Polars `pl.DataFrame` `nb` layout directly.
///
/// # Errors
/// Returns [`ExportError::Denied`] when export is not authorised, or I/O/Parquet errors.
#[allow(clippy::too_many_arguments)]
pub fn write_voiage_wide_nb_parquet(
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
    let mut strategies: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
    let mut by_sample: std::collections::BTreeMap<u64, std::collections::BTreeMap<&str, f64>> =
        std::collections::BTreeMap::new();
    for r in rows {
        strategies.insert(r.strategy_id.as_str());
        by_sample
            .entry(r.sample_id)
            .or_default()
            .insert(r.strategy_id.as_str(), r.net_benefit);
    }
    let strategy_list: Vec<&str> = strategies.into_iter().collect();
    let mut fields = Vec::with_capacity(1 + strategy_list.len());
    fields.push(Field::new("sample_id", DataType::UInt64, false));
    for s in &strategy_list {
        fields.push(Field::new(*s, DataType::Float64, true));
    }
    let schema = Arc::new(Schema::new(fields));
    let sample_ids: Vec<u64> = by_sample.keys().copied().collect();
    let mut columns: Vec<ArrayRef> = Vec::with_capacity(1 + strategy_list.len());
    columns.push(Arc::new(UInt64Array::from(sample_ids.clone())) as ArrayRef);
    for s in &strategy_list {
        let vals: Vec<Option<f64>> = sample_ids
            .iter()
            .map(|sid| by_sample.get(sid).and_then(|m| m.get(s)).copied())
            .collect();
        columns.push(Arc::new(Float64Array::from(vals)) as ArrayRef);
    }
    let batch = RecordBatch::try_new(schema, columns).map_err(|_| ExportError::Parquet)?;
    let parquet_path = dir.join("voiage_nb_wide.parquet");
    write_batch(&batch, &parquet_path)?;
    let bytes = fs::read(&parquet_path).map_err(|_| ExportError::Io)?;
    let manifest_path = dir.join("voiage-wide-handoff.v1.json");
    let manifest = VoiageHandoffManifest {
        contract_id: VOIAGE_DECISION_CONTRACT.to_owned(),
        parquet_path: "voiage_nb_wide.parquet".to_owned(),
        parquet_sha256: digest(&bytes),
        source_sha256: source_sha256.to_owned(),
        cutoff_rfc3339: cutoff_rfc3339.to_owned(),
        currency: currency.to_owned(),
        time_horizon_years,
        evpi_reference,
        utility_disclaimer:
            "Citation counts alone are never utilities or net benefits; explicit decision-maker payoffs are required."
                .to_owned(),
        row_count: sample_ids.len() as u64,
        manifest_path: manifest_path.clone(),
    };
    fs::write(
        &manifest_path,
        serde_json::to_vec_pretty(&manifest).map_err(|_| ExportError::Encoding)?,
    )
    .map_err(|_| ExportError::Io)?;
    Ok(manifest)
}
