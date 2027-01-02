//! Unit/integration tests for Pieper et al. (2014) umbrella-review CCA overlap.

use citelattice_analysis::umbrella::{
    OverlapBand, ReviewStudySet, UMBRELLA_OVERLAP_SCHEMA_VERSION, analyze_umbrella_overlap,
    review_study_sets_from_corpus,
};
use citelattice_ingest::corpus::CorpusRecord;

#[test]
fn computes_exact_pieper_cca_pairwise_overlap_and_repeated_studies() {
    // 3 reviews, 5 unique primary studies (s1..s5), 9 occurrences:
    // r1: s1, s2, s3 (dup s1 ignored)
    // r2: s1, s2, s4
    // r3: s1, s3, s5
    // CCA = (9 - 5) / (5 * 3 - 5) = 4 / 10 = 0.40 -> VeryHigh
    let reviews = vec![
        ReviewStudySet {
            review_id: "r1".to_owned(),
            primary_study_ids: vec![
                "s1".to_owned(),
                "S1".to_owned(),
                "s2".to_owned(),
                "s3".to_owned(),
            ],
        },
        ReviewStudySet {
            review_id: "r2".to_owned(),
            primary_study_ids: vec!["s1".to_owned(), "s2".to_owned(), "s4".to_owned()],
        },
        ReviewStudySet {
            review_id: "r3".to_owned(),
            primary_study_ids: vec!["s1".to_owned(), "s3".to_owned(), "s5".to_owned()],
        },
    ];
    let report = analyze_umbrella_overlap(&reviews);
    assert_eq!(report.schema_version, UMBRELLA_OVERLAP_SCHEMA_VERSION);
    assert_eq!(report.review_count, 3);
    assert_eq!(report.unique_primary_studies, 5);
    assert_eq!(report.total_study_occurrences, 9);
    assert!((report.cca.expect("cca") - 0.40).abs() < 1e-12);
    assert_eq!(report.overlap_band, Some(OverlapBand::VeryHigh));
    assert_eq!(report.pairwise_overlaps.len(), 3);
    // r1 vs r2: shared {s1, s2} = 2, union {s1, s2, s3, s4} = 4 -> 0.5
    let r12 = &report.pairwise_overlaps[0];
    assert_eq!(r12.review_a, "r1");
    assert_eq!(r12.review_b, "r2");
    assert_eq!(r12.shared_studies, 2);
    assert!((r12.jaccard - 0.5).abs() < 1e-12);
    assert!((r12.pairwise_cca - 0.5).abs() < 1e-12);
    // Repeated studies: s1 (3), s2 (2), s3 (2)
    assert_eq!(report.repeated_studies.len(), 3);
    assert_eq!(report.repeated_studies[0].study_id, "s1");
    assert_eq!(report.repeated_studies[0].review_count, 3);
}

#[test]
fn handles_single_review_disjoint_reviews_and_corpus_projection() {
    let single = analyze_umbrella_overlap(&[ReviewStudySet {
        review_id: "r1".to_owned(),
        primary_study_ids: vec!["s1".to_owned()],
    }]);
    assert_eq!(single.cca, None);
    assert_eq!(single.overlap_band, None);

    let rec_a = CorpusRecord {
        id: "rev-a".to_owned(),
        references: vec!["10.1/a".to_owned(), "10.1/b".to_owned()],
        ..CorpusRecord::default()
    };
    let rec_b = CorpusRecord {
        id: "rev-b".to_owned(),
        references: vec!["10.1/c".to_owned(), "10.1/d".to_owned()],
        ..CorpusRecord::default()
    };
    let sets = review_study_sets_from_corpus(&[rec_a, rec_b]);
    let disjoint = analyze_umbrella_overlap(&sets);
    assert_eq!(disjoint.cca, Some(0.0));
    assert_eq!(disjoint.overlap_band, Some(OverlapBand::Slight));
    assert_eq!(disjoint.repeated_studies, []);
}
