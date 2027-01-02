//! Integration tests for `pybibx_workflows` and offline deterministic `embeddings`.

use std::collections::BTreeMap;

use citelattice_analysis::conceptual::analyze_conceptual;
use citelattice_analysis::embeddings::{
    author_topic_distribution, clean_text, compute_lsa_embeddings, compute_tfidf_matrix,
    find_documents_by_words, reduce_topics, summarize_abstracts_extractive, word_analogy_query,
    word_similarity,
};
use citelattice_analysis::emergence::SleepingBeautyCandidate;
use citelattice_analysis::pybibx_workflows::{
    analyze_collaboration_brokerage, analyze_collaboration_impact, analyze_knowledge_diffusion,
    analyze_portfolio, build_reference_citation_matrix, build_temporal_slices, compute_term_growth,
    detect_sleeping_beauty_princes,
};
use citelattice_ingest::corpus::CorpusRecord;
use citelattice_ingest::transforms::EntityField;
use citelattice_network::DirectedCitation;

fn sample_corpus() -> Vec<CorpusRecord> {
    vec![
        CorpusRecord {
            id: "w1".to_owned(),
            title: Some("Tropical sepsis care in regional clinics".to_owned()),
            abstract_text: Some(
                "Tropical sepsis causes high ICU demand. Rapid triage improves survival outcomes. Regional protocols support remote clinics."
                    .to_owned(),
            ),
            publication_year: Some(2020),
            authors: vec!["Alice".to_owned(), "Bob".to_owned()],
            keywords: vec!["sepsis".to_owned(), "tropical".to_owned()],
            references: vec!["r1".to_owned(), "r2".to_owned()],
            citation_count: Some(12),
            ..CorpusRecord::default()
        },
        CorpusRecord {
            id: "w2".to_owned(),
            title: Some("Sepsis biomarkers and renal recovery".to_owned()),
            abstract_text: Some(
                "Biomarkers stratify sepsis severity. Early renal support reduces length of stay."
                    .to_owned(),
            ),
            publication_year: Some(2021),
            authors: vec!["Bob".to_owned(), "Carol".to_owned()],
            keywords: vec!["sepsis".to_owned(), "biomarkers".to_owned()],
            references: vec!["r1".to_owned()],
            citation_count: Some(6),
            ..CorpusRecord::default()
        },
        CorpusRecord {
            id: "w3".to_owned(),
            title: Some("Telehealth cardiology across rural Queensland".to_owned()),
            abstract_text: Some(
                "Telehealth expands cardiology access across rural Queensland communities. Remote monitoring lowers hospital readmissions."
                    .to_owned(),
            ),
            publication_year: Some(2023),
            authors: vec!["Carol".to_owned()],
            keywords: vec!["telehealth".to_owned(), "cardiology".to_owned()],
            references: vec!["r2".to_owned(), "r3".to_owned()],
            citation_count: None,
            ..CorpusRecord::default()
        },
    ]
}

#[test]
fn covers_all_pybibx_analytical_workflows() {
    let corpus = sample_corpus();

    let growth = compute_term_growth(&corpus, 5);
    assert_eq!(growth[0].term, "sepsis");
    assert_eq!(growth[0].total, 2);

    let portfolio = analyze_portfolio(&corpus, EntityField::Author, 10);
    assert_eq!(portfolio.entries.len(), 3);
    let carol = portfolio
        .entries
        .iter()
        .find(|e| e.entity == "Carol")
        .expect("carol present");
    assert_eq!(carol.missing_citation_works, 1);
    assert_eq!(carol.mean_citations, Some(6.0));

    let collab = analyze_collaboration_impact(&corpus, EntityField::Author, 1);
    assert!(
        collab
            .iter()
            .any(|r| r.entity == "Carol" && r.solo_works == 1)
    );

    let brokerage = analyze_collaboration_brokerage(&corpus, EntityField::Author, 1);
    assert!(brokerage.iter().any(|r| r.entity == "Bob" && r.degree == 2));

    let diff = analyze_knowledge_diffusion(&corpus, EntityField::Author, 5);
    let sepsis_diff = diff
        .iter()
        .find(|d| d.concept == "sepsis")
        .expect("sepsis diffusion");
    assert_eq!(sepsis_diff.first_year, 2020);
    assert!(
        sepsis_diff
            .adopters
            .iter()
            .any(|(e, _, lag)| e == "Carol" && *lag == 1)
    );

    let ref_mat = build_reference_citation_matrix(&corpus, 5);
    assert_eq!(ref_mat[0].total_citations, 2);

    let slices = build_temporal_slices(&corpus, 2);
    assert_eq!(slices.len(), 2);
    assert_eq!(slices[0].works, 2);

    let edges = vec![
        DirectedCitation {
            citing: "w1".to_owned(),
            cited: "r1".to_owned(),
        },
        DirectedCitation {
            citing: "p1".to_owned(),
            cited: "w1".to_owned(),
        },
        DirectedCitation {
            citing: "p1".to_owned(),
            cited: "r1".to_owned(),
        },
    ];
    let beauties = vec![SleepingBeautyCandidate {
        paper_id: "w1".to_owned(),
        beauty_coefficient: 20.0,
        awakening_offset: 3,
        threshold: 10.0,
        meets_threshold: true,
    }];
    let mut years = BTreeMap::new();
    years.insert("w1".to_owned(), 2020);
    years.insert("p1".to_owned(), 2024);
    let princes = detect_sleeping_beauty_princes(&edges, &beauties, &years);
    assert_eq!(princes.len(), 1);
    assert_eq!(princes[0].prince_id, "p1");
    assert_eq!(princes[0].co_citations, 1);
}

#[test]
fn covers_offline_embeddings_topics_and_extractive_summaries() {
    let corpus = sample_corpus();
    let cleaned = clean_text("Sepsis 2024 care!", true, true, &["care"]);
    assert_eq!(cleaned, vec!["sepsis".to_owned()]);

    let tfidf = compute_tfidf_matrix(&corpus, 20);
    assert_eq!(tfidf.doc_ids.len(), 3);
    assert_ne!(tfidf.vocab, [] as [String; 0]);

    let lsa = compute_lsa_embeddings(&corpus, 2, 20);
    assert_eq!(lsa.doc_projection_2d.len(), 3);
    assert!(word_similarity(&lsa, "sepsis", "sepsis").expect("self sim") > 0.99);
    assert_ne!(
        find_documents_by_words(&lsa, &["telehealth"], 2),
        [] as [(String, f64); 0]
    );
    assert_ne!(
        word_analogy_query(&lsa, &["sepsis"], &["telehealth"], 3),
        [] as [(String, f64); 0]
    );

    let conceptual = analyze_conceptual(&corpus, 3, 20, &[]);
    let reduced = reduce_topics(&conceptual.topics, 2);
    assert_eq!(reduced.len(), 2);
    let author_topics = author_topic_distribution(&corpus, &reduced);
    assert_ne!(author_topics, [] as [(String, Vec<(usize, u64)>); 0]);

    let summaries = summarize_abstracts_extractive(&corpus, 1);
    assert_eq!(summaries.len(), 3);
    assert_eq!(summaries[0].sentences.len(), 1);
    assert_eq!(
        summaries[0].method_disclosure,
        "offline_extractive_tfidf_not_neural_llm"
    );
}
