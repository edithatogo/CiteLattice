//! Integration tests for LOD conservation, typed uncertainty layers, and temporal alignment.
use std::io::Cursor;

use citelattice_core::contracts::imaging::UncertaintyKind;
use citelattice_ingest::{
    AnnualCount, ExportApproval, PublicationSummary, SourceLimits, summarize_reader,
};
use citelattice_visualize::scenes::{
    UncertaintyBand, build_aligned_temporal_series, build_lod_annual_scene,
};
use citelattice_visualize::{SceneError, SceneLimits};

fn base_summary() -> PublicationSummary {
    let jsonl = include_str!("../../../examples/searchright/native-records.jsonl");
    summarize_reader(Cursor::new(jsonl.as_bytes()), SourceLimits::default()).expect("summary")
}

fn synthetic_summary(years: Vec<(i32, u64)>, digest_char: char) -> PublicationSummary {
    let mut s = base_summary();
    let total: u64 = years.iter().map(|(_, c)| *c).sum();
    s.annual = years
        .into_iter()
        .map(|(year, count)| AnnualCount { year, count })
        .collect();
    s.record_count = total;
    s.undated = 0;
    s.input_sha256 = digest_char.to_string().repeat(64);
    s
}

#[test]
fn lod_bins_conserve_every_year_and_total_count_with_distinct_uncertainty() {
    let years: Vec<(i32, u64)> = (1965..2025)
        .map(|y| (y, u64::try_from(y - 1960).unwrap()))
        .collect();
    let summary = synthetic_summary(years.clone(), 'a');
    let layers = vec![
        UncertaintyBand {
            row_key: "2020".to_owned(),
            kind: UncertaintyKind::Statistical,
            lower: 55.0,
            point: 60.0,
            upper: 65.0,
            basis: "bootstrap 95% CI".to_owned(),
        },
        UncertaintyBand {
            row_key: "2021".to_owned(),
            kind: UncertaintyKind::EntityResolution,
            lower: 58.0,
            point: 61.0,
            upper: 64.0,
            basis: "disambiguation cluster variance".to_owned(),
        },
    ];
    let lod =
        build_lod_annual_scene(&summary, 10, &layers, ExportApproval::Allowed).expect("lod scene");
    assert_eq!(lod.bins.len(), 10);
    assert_eq!(lod.source_total_count, lod.bin_total_count);
    assert!(lod.scene.level_of_detail.is_some());
    assert_eq!(lod.svg.matches("<rect ").count(), 10);

    let covered_years: Vec<i32> = lod
        .bins
        .iter()
        .flat_map(|b| b.member_years.iter().copied())
        .collect();
    assert_eq!(covered_years.len(), 60);
    assert_eq!(covered_years[0], 1965);
    assert_eq!(covered_years[59], 2024);

    for mark in &lod.scene.marks {
        assert!(mark.membership.is_some());
        assert!(mark.uncertainty.contains(&UncertaintyKind::SourceCoverage));
    }
    let last_mark = lod.scene.marks.last().unwrap();
    assert!(
        last_mark
            .uncertainty
            .contains(&UncertaintyKind::Statistical)
    );
    assert!(
        last_mark
            .uncertainty
            .contains(&UncertaintyKind::EntityResolution)
    );
    let vl_layers = lod.vega_lite["layer"].as_array().unwrap();
    assert_eq!(vl_layers.len(), 3);

    // Invalid uncertainty intervals fail closed.
    let bad = vec![UncertaintyBand {
        row_key: "2020".to_owned(),
        kind: UncertaintyKind::Statistical,
        lower: 70.0,
        point: 60.0,
        upper: 65.0,
        basis: "inverted".to_owned(),
    }];
    assert!(matches!(
        build_lod_annual_scene(&summary, 10, &bad, ExportApproval::Allowed),
        Err(SceneError::InconsistentTable)
    ));
    assert!(matches!(
        build_lod_annual_scene(&summary, 10, &[], ExportApproval::Denied),
        Err(SceneError::Denied)
    ));
}

#[test]
fn aligned_temporal_series_shares_x_positions_and_y_ceiling() {
    let f1 = synthetic_summary(vec![(2020, 10), (2022, 20)], 'a');
    let f2 = synthetic_summary(vec![(2020, 15), (2021, 50), (2022, 25)], 'b');
    let f3 = synthetic_summary(vec![(2021, 5), (2022, 30), (2023, 40)], 'c');

    let series = build_aligned_temporal_series(
        &[&f1, &f2, &f3],
        ExportApproval::Allowed,
        SceneLimits::default(),
    )
    .expect("aligned series");
    assert_eq!(series.shared_min_year, 2020);
    assert_eq!(series.shared_max_year, 2023);
    assert_eq!(series.shared_max_count, 50);
    assert_eq!(series.timeline.len(), 3);
    assert_eq!(series.frames.len(), 3);

    let x_for = |frame_idx: usize, year: i32| -> usize {
        series.frames[frame_idx]
            .year_x_positions
            .iter()
            .find(|(y, _)| *y == year)
            .unwrap()
            .1
    };
    assert_eq!(x_for(0, 2020), x_for(1, 2020));
    assert_eq!(x_for(0, 2022), x_for(1, 2022));
    assert_eq!(x_for(1, 2022), x_for(2, 2022));
    for frame in &series.frames {
        assert_eq!(frame.scene.alignment, Some(series.alignment.clone()));
        assert_eq!(frame.scene.timeline, series.timeline);
    }
}
