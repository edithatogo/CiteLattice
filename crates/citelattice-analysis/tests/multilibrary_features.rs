//! Integration tests for Track 16 multi-library features (`bibliometrix`, `CRExplorer`, `CiteSpace`).

use std::collections::BTreeMap;

use citelattice_analysis::descriptive::{
    compute_author_production_over_time, compute_country_collaboration,
};
use citelattice_analysis::embeddings::compute_mca_conceptual_map;
use citelattice_analysis::emergence::{BurstSignal, compute_citespace_sigma};
use citelattice_analysis::indices::compute_multi_rpys;
use citelattice_ingest::corpus::CorpusRecord;

fn sample_records() -> Vec<CorpusRecord> {
    vec![
        CorpusRecord {
            id: "w1".to_owned(),
            title: Some("Tropical sepsis triage in regional clinics".to_owned()),
            publication_year: Some(2020),
            authors: vec!["Alice".to_owned()],
            countries: vec!["Australia".to_owned()],
            keywords: vec!["sepsis".to_owned(), "triage".to_owned()],
            references: vec!["Smith 2010".to_owned(), "Jones 2015".to_owned()],
            citation_count: Some(14),
            ..CorpusRecord::default()
        },
        CorpusRecord {
            id: "w2".to_owned(),
            title: Some("Global sepsis biomarkers study".to_owned()),
            publication_year: Some(2022),
            authors: vec!["Alice".to_owned(), "Bob".to_owned()],
            countries: vec!["Australia".to_owned(), "United Kingdom".to_owned()],
            keywords: vec!["sepsis".to_owned(), "biomarkers".to_owned()],
            references: vec!["Smith 2010".to_owned(), "Lee 2018".to_owned()],
            citation_count: None,
            ..CorpusRecord::default()
        },
        CorpusRecord {
            id: "w3".to_owned(),
            title: Some("Rural telehealth cardiology".to_owned()),
            publication_year: Some(2022),
            authors: vec!["Bob".to_owned()],
            countries: vec!["Australia".to_owned()],
            keywords: vec!["telehealth".to_owned(), "cardiology".to_owned()],
            references: vec!["Lee 2018".to_owned()],
            citation_count: Some(10),
            ..CorpusRecord::default()
        },
    ]
}

#[test]
fn computes_scp_mcp_and_author_production_over_time() {
    let mut recs = sample_records();
    recs[2].countries = vec![" australia ".to_owned()];
    let cc = compute_country_collaboration(&recs);
    assert_eq!(cc.len(), 1);
    assert_eq!(cc[0].country, "Australia");
    assert_eq!(cc[0].articles, 3);
    assert_eq!(cc[0].scp, 2);
    assert_eq!(cc[0].mcp, 1);

    let prod = compute_author_production_over_time(&recs, 5, 2026);
    let alice_2022 = prod
        .iter()
        .find(|r| r.author == "Alice" && r.year == 2022)
        .expect("alice 2022");
    assert_eq!(alice_2022.missing_citation_works, 1);
    assert_eq!(alice_2022.citations_per_year, None);
    let alice_2020 = prod
        .iter()
        .find(|r| r.author == "Alice" && r.year == 2020)
        .expect("alice 2020");
    assert!((alice_2020.citations_per_year.expect("observed") - 2.0).abs() < 1e-9);
}

#[test]
fn computes_multi_rpys_citespace_sigma_and_mca_map() {
    let recs = sample_records();

    let mrpys = compute_multi_rpys(&recs);
    assert!(
        mrpys
            .iter()
            .any(|r| r.citing_year == 2020 && r.cited_year == 2010)
    );
    assert!(
        mrpys
            .iter()
            .any(|r| r.citing_year == 2022 && r.cited_year == 2018)
    );

    let mut bet = BTreeMap::new();
    bet.insert("sepsis".to_owned(), 2.0);
    let bursts = vec![
        BurstSignal {
            label: "sepsis".to_owned(),
            peak_year: 2022,
            burst_weight: 3.0,
        },
        BurstSignal {
            label: "extreme".to_owned(),
            peak_year: 2023,
            burst_weight: 1000.0,
        },
    ];
    let sigmas = compute_citespace_sigma(&bet, &bursts);
    assert_eq!(sigmas[0].label, "sepsis");
    assert!((sigmas[0].sigma - 27.0).abs() < 1e-9); // (2 + 1)^3 = 27
    assert!(sigmas[1].sigma.is_finite());

    let mca = compute_mca_conceptual_map(&recs, 20);
    assert_ne!(
        mca.points,
        [] as [citelattice_analysis::embeddings::McaPoint; 0]
    );
    assert_eq!(
        mca.method_disclosure,
        "offline_deterministic_correspondence_svd"
    );
}
