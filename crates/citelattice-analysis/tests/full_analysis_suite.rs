//! Integration tests for Tracks 02, 04, 05 and 11 analysis suite.
use std::collections::BTreeMap;

use citelattice_analysis::conceptual::{analyze_conceptual, tokenize};
use citelattice_analysis::cross_domain::{analyze_cross_domain, analyze_demographics_opt_in};
use citelattice_analysis::descriptive::analyze_corpus;
use citelattice_analysis::emergence::{
    compute_disruption, compute_diversity, compute_rca, detect_bursts, detect_sleeping_beauties,
};
use citelattice_analysis::forecast_decision::{
    compute_enbs, compute_evpi, compute_evppi_from_groups, fit_bass_diffusion,
};
use citelattice_analysis::indices::analyze_extended_citations;
use citelattice_ingest::corpus::{CorpusRecord, FundingEntry};
use citelattice_network::DirectedCitation;

fn sample_corpus() -> Vec<CorpusRecord> {
    vec![
        CorpusRecord {
            id: "p1".into(),
            title: Some("Rural telehealth outcomes in regional Australia".into()),
            publication_year: Some(2020),
            document_type: Some("article".into()),
            language: Some("en".into()),
            journal: Some("BMJ Open".into()),
            doi: Some("10.1000/p1".into()),
            authors: vec!["Smith, Ada".into(), "Lee, Bob".into()],
            affiliations: vec!["Regional General Hospital".into()],
            countries: vec!["Australia".into(), "NZ".into()],
            keywords: vec!["telehealth".into(), "rural".into()],
            references: vec!["r0".into()],
            citation_count: Some(25),
            self_citations: Some(2),
            open_access: Some("gold".into()),
            field: Some("health".into()),
            funding: vec![FundingEntry {
                funder: "  nhmrc  ".into(),
                grant_id: Some("G1".into()),
                amount: Some(100_000.0),
                currency: Some("AUD".into()),
            }],
            trial_ids: vec!["ACTRN1".into()],
            imported_fcr: Some(1.5),
            imported_rcr: Some(1.2),
            ..CorpusRecord::default()
        },
        CorpusRecord {
            id: "p2".into(),
            title: Some("Open bibliometrics and rural telehealth equity".into()),
            publication_year: Some(2022),
            document_type: Some("review".into()),
            language: Some("en".into()),
            journal: Some("Scientometrics".into()),
            authors: vec!["Smith, Ada".into()],
            countries: vec!["Australia".into()],
            keywords: vec!["bibliometrics".into(), "equity".into(), "telehealth".into()],
            citation_count: Some(10),
            open_access: Some("green".into()),
            field: Some("health".into()),
            funding: vec![FundingEntry {
                funder: "NIH".into(),
                grant_id: Some("R01".into()),
                amount: Some(50_000.0),
                currency: Some("USD".into()),
            }],
            patent_ids: vec!["US123".into()],
            retracted: true,
            ..CorpusRecord::default()
        },
    ]
}

#[test]
fn descriptive_and_extended_citation_indices() {
    let corpus = sample_corpus();
    let prof = analyze_corpus(&corpus);
    assert_eq!(prof.record_count, 2);
    assert_eq!(prof.year_span, Some((2020, 2022)));
    assert!((prof.single_authored_share - 0.5).abs() < 1e-9);
    assert!((prof.international_collaboration_rate - 0.5).abs() < 1e-9);
    assert_eq!(prof.authors[0].entity, "Smith, Ada");
    assert_eq!(prof.authors[0].full_count, 2);
    assert!((prof.authors[0].fractional_count - 1.5).abs() < 1e-9);
    assert_eq!(prof.missingness.fields["doi"].0, 1);

    let baselines = BTreeMap::from([
        (("health".into(), 2020), 10.0),
        (("health".into(), 2022), 5.0),
    ]);
    let top10 = BTreeMap::from([(("health".into(), 2020), 20_u64)]);
    let suite = analyze_extended_citations(
        &corpus,
        2025,
        &baselines,
        &top10,
        &[2015, 2015, 2018, 2019, 2020],
    );
    assert_eq!(suite.h_index, 2);
    assert_eq!(suite.g_index, 2);
    assert_eq!(suite.i10_index, 2);
    assert_eq!(suite.total_citations, 35);
    assert_eq!(suite.net_citations_excluding_self, 33);
    assert_eq!(suite.normalised_covered_works, 2);
    assert!((suite.mncs.expect("mncs") - 2.25).abs() < 1e-9);
    assert!((suite.top_10pct_share.expect("top10") - 1.0).abs() < 1e-9);
    assert_ne!(suite.rpys.len(), 0);
}

#[test]
fn conceptual_topics_thematic_map_and_evolution() {
    assert!(tokenize("The study of telehealth 2024").contains(&"telehealth".to_owned()));
    let c = analyze_conceptual(&sample_corpus(), 2, 20, &[2021]);
    assert_ne!(c.term_frequencies.len(), 0);
    assert_eq!(c.topics.len(), 2);
    assert_eq!(c.thematic_map.len(), 2);
    assert_ne!(c.evolution.len(), 0);
}

#[test]
fn emergence_disruption_sleeping_beauties_bursts_and_diversity() {
    let edges = vec![
        DirectedCitation {
            citing: "p2".into(),
            cited: "p1".into(),
        },
        DirectedCitation {
            citing: "p3".into(),
            cited: "p2".into(),
        },
    ];
    let cd = compute_disruption(&edges);
    let p2 = cd.iter().find(|d| d.paper_id == "p2").expect("p2");
    assert_eq!(p2.cd_index, Some(1.0));

    let sb_input = BTreeMap::from([("paper_a".into(), vec![0, 0, 0, 0, 2, 10, 50])]);
    let sb = detect_sleeping_beauties(&sb_input, 5.0);
    assert_eq!(sb.len(), 1);
    assert!(sb[0].beauty_coefficient > 0.0);

    let burst_in = BTreeMap::from([
        ("ai".into(), BTreeMap::from([(2020, 1), (2024, 20)])),
        ("base".into(), BTreeMap::from([(2020, 100), (2024, 100)])),
    ]);
    let bursts = detect_bursts(&burst_in, 0.5);
    assert_eq!(bursts[0].label, "ai");
    assert_eq!(bursts[0].peak_year, 2024);

    let div = compute_diversity(&BTreeMap::from([("a".into(), 5), ("b".into(), 5)]), None);
    assert!((div.simpson - 0.5).abs() < 1e-9);
    assert!((compute_rca(10, 20, 50, 100).expect("rca") - 1.0).abs() < 1e-9);
}

#[test]
fn cross_domain_demographics_and_voi_kernels() {
    let cd = analyze_cross_domain(&sample_corpus());
    assert_eq!(cd.funded_outputs, 2);
    assert_eq!(cd.currency_totals.len(), 2); // AUD and USD never merged
    assert_eq!(cd.linked_trials, 1);
    assert_eq!(cd.linked_patents, 1);
    assert_eq!(cd.retracted_count, 1);
    assert_eq!(cd.mean_imported_fcr, Some(1.5));

    let map = BTreeMap::from([("smith, ada".into(), "female".into())]);
    let demo = analyze_demographics_opt_in(&sample_corpus(), &map);
    assert_eq!(demo.total_author_slots, 3);
    assert_eq!(demo.label_counts["female"], 2);
    assert_eq!(demo.label_counts["unknown"], 1);
    assert!(demo.ethics_disclosure.contains("not self-reported"));

    let bass = fit_bass_diffusion(&[10.0, 25.0, 55.0, 90.0, 120.0]).expect("bass");
    assert_eq!(bass.fitted.len(), 5);
    assert!(bass.rmse.is_finite());

    let nb = vec![vec![10.0, 0.0], vec![0.0, 12.0]];
    let voi = compute_evpi(&nb).expect("evpi");
    assert_eq!(voi.optimal_strategy, 1);
    assert!((voi.expected_best_current - 6.0).abs() < 1e-9);
    assert!((voi.evpi - 5.0).abs() < 1e-9);
    let evppi = compute_evppi_from_groups(&nb, 6.0).expect("evppi");
    assert!((evppi - 5.0).abs() < 1e-9);
    assert!((compute_enbs(100.0, 40.0).enbs - 60.0).abs() < 1e-9);
}
