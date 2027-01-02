//! End-to-end `Searchright -> CiteLattice -> Innovate & Voiage` Arrow/Parquet handoff tests.
use std::fs::File;

use arrow_array::RecordBatchReader;
use citelattice_analysis::descriptive::analyze_corpus;
use citelattice_analysis::forecast_decision::compute_evpi;
use citelattice_export::ExportError;
use citelattice_export::interop::{
    INNOVATE_SIGNALS_CONTRACT, InnovateSignalRow, META_ANALYSIS_EVIDENCE_CONTRACT,
    MetaAnalysisStudyRow, VOIAGE_DECISION_CONTRACT, VoiageDecisionRow,
    write_innovate_signals_parquet, write_meta_analysis_evidence_parquet,
    write_voiage_decision_parquet, write_voiage_wide_nb_parquet,
};
use citelattice_ingest::ExportApproval;
use citelattice_ingest::corpus::{CorpusLimits, parse_searchright_pybibx_json};
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
use sha2::{Digest as _, Sha256};
use tempfile::tempdir;

#[test]
#[allow(clippy::too_many_lines)]
fn searchright_to_innovate_and_voiage_parquet_round_trip() {
    let neutral = br#"{
        "profile_version": "pybibx-neutral-json-v1",
        "records": [
            {"id": "sr-1", "title": "Telehealth Adoption", "year": 2022, "citations": 10},
            {"id": "sr-2", "title": "Telehealth Scale-Up", "year": 2023, "citations": 18},
            {"id": "sr-3", "title": "Rural Virtual Care", "year": 2024, "citations": 25}
        ]
    }"#;
    let corpus = parse_searchright_pybibx_json(neutral, CorpusLimits::default()).expect("ingest");
    let profile = analyze_corpus(&corpus.records);

    let mut cum = 0_u64;
    let signals: Vec<InnovateSignalRow> = profile
        .annual
        .iter()
        .map(|row| {
            cum += row.publications;
            InnovateSignalRow {
                period: row.year,
                topic_id: "telehealth".to_owned(),
                annual_works: row.publications,
                cumulative_works: cum,
                citation_velocity: 2.5,
                burst_weight: 0.8,
                disruption_mean: 0.15,
            }
        })
        .collect();

    let tmp = tempdir().expect("tempdir");
    assert!(matches!(
        write_innovate_signals_parquet(
            &signals,
            "2025-01-01T00:00:00Z",
            &corpus.input_sha256,
            tmp.path(),
            ExportApproval::Denied,
        ),
        Err(ExportError::Denied)
    ));

    let inv = write_innovate_signals_parquet(
        &signals,
        "2025-01-01T00:00:00Z",
        &corpus.input_sha256,
        tmp.path(),
        ExportApproval::Allowed,
    )
    .expect("innovate parquet");
    assert_eq!(inv.contract_id, INNOVATE_SIGNALS_CONTRACT);
    assert_eq!(inv.row_count, 3);
    let inv_bytes = std::fs::read(tmp.path().join(&inv.parquet_path)).expect("read");
    assert_eq!(hex::encode(Sha256::digest(&inv_bytes)), inv.parquet_sha256);
    let reader = ParquetRecordBatchReaderBuilder::try_new(
        File::open(tmp.path().join(&inv.parquet_path)).expect("open"),
    )
    .expect("builder")
    .build()
    .expect("reader");
    let total_rows: usize = reader.map(|b| b.expect("batch").num_rows()).sum();
    assert_eq!(total_rows, 3);

    let nb = vec![vec![12.0, 4.0], vec![2.0, 14.0]];
    let voi = compute_evpi(&nb).expect("evpi");
    let vrows = vec![
        VoiageDecisionRow {
            sample_id: 0,
            strategy_id: "status_quo".to_owned(),
            net_benefit: 12.0,
        },
        VoiageDecisionRow {
            sample_id: 0,
            strategy_id: "fund_trial".to_owned(),
            net_benefit: 4.0,
        },
        VoiageDecisionRow {
            sample_id: 1,
            strategy_id: "status_quo".to_owned(),
            net_benefit: 2.0,
        },
        VoiageDecisionRow {
            sample_id: 1,
            strategy_id: "fund_trial".to_owned(),
            net_benefit: 14.0,
        },
    ];
    let vm = write_voiage_decision_parquet(
        &vrows,
        "AUD",
        5.0,
        Some(voi.evpi),
        "2025-01-01T00:00:00Z",
        &corpus.input_sha256,
        tmp.path(),
        ExportApproval::Allowed,
    )
    .expect("voiage parquet");
    assert_eq!(vm.contract_id, VOIAGE_DECISION_CONTRACT);
    assert_eq!(vm.row_count, 4);
    assert!(vm.utility_disclaimer.contains("never utilities"));
    let vbytes = std::fs::read(tmp.path().join(&vm.parquet_path)).expect("read");
    assert_eq!(hex::encode(Sha256::digest(&vbytes)), vm.parquet_sha256);
    let vreader = ParquetRecordBatchReaderBuilder::try_new(
        File::open(tmp.path().join(&vm.parquet_path)).expect("open"),
    )
    .expect("builder")
    .build()
    .expect("reader");
    let vtotal: usize = vreader.map(|b| b.expect("batch").num_rows()).sum();
    assert_eq!(vtotal, 4);

    // Wide voiage net-benefit Parquet matching voiage's native Polars `nb` layout
    let wide = write_voiage_wide_nb_parquet(
        &vrows,
        "AUD",
        5.0,
        Some(voi.evpi),
        "2025-01-01T00:00:00Z",
        &corpus.input_sha256,
        tmp.path(),
        ExportApproval::Allowed,
    )
    .expect("voiage wide parquet");
    assert_eq!(wide.row_count, 2);
    let wreader = ParquetRecordBatchReaderBuilder::try_new(
        File::open(tmp.path().join(&wide.parquet_path)).expect("open wide"),
    )
    .expect("wide builder")
    .build()
    .expect("wide reader");
    let wschema = wreader.schema();
    assert_eq!(wschema.fields().len(), 3); // sample_id, fund_trial, status_quo
    let wtotal: usize = wreader.map(|b| b.expect("batch").num_rows()).sum();
    assert_eq!(wtotal, 2);

    // Meta-analysis evidence Parquet
    let mrows = vec![MetaAnalysisStudyRow {
        study_id: "sr-1".to_owned(),
        doi: Some("10.1000/sr1".to_owned()),
        publication_year: Some(2022),
        outcome_id: "prevalence".to_owned(),
        point_estimate: Some(14.2),
        ci_lower: Some(12.1),
        ci_upper: Some(16.5),
        standard_error: Some(1.1),
        sample_size: Some(420),
        caution_flag: false,
        source_sha256: corpus.input_sha256.clone(),
        sourceright_status: "verified_exact".to_owned(),
    }];
    assert!(matches!(
        write_meta_analysis_evidence_parquet(
            &mrows,
            "2025-01-01T00:00:00Z",
            &corpus.input_sha256,
            tmp.path(),
            ExportApproval::Denied,
        ),
        Err(ExportError::Denied)
    ));
    let mm = write_meta_analysis_evidence_parquet(
        &mrows,
        "2025-01-01T00:00:00Z",
        &corpus.input_sha256,
        tmp.path(),
        ExportApproval::Allowed,
    )
    .expect("meta parquet");
    assert_eq!(mm.contract_id, META_ANALYSIS_EVIDENCE_CONTRACT);
    assert_eq!(mm.row_count, 1);
    let mbytes = std::fs::read(tmp.path().join(&mm.parquet_path)).expect("read meta");
    assert_eq!(hex::encode(Sha256::digest(&mbytes)), mm.parquet_sha256);
}
