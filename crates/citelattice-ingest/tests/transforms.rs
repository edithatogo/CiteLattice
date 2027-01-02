//! Integration tests for corpus filtering, DOI cleaning, fuzzy matching and entity normalization.

use std::collections::BTreeMap;

use citelattice_ingest::corpus::CorpusRecord;
use citelattice_ingest::transforms::{
    CorpusFilter, EntityField, apply_entity_map, clean_doi, filter_corpus, string_similarity,
    suggest_entity_merges,
};

fn rec(id: &str, year: i32, author: &str, journal: &str, doi: Option<&str>) -> CorpusRecord {
    CorpusRecord {
        id: id.to_owned(),
        title: Some(format!("Work {id}")),
        publication_year: Some(year),
        document_type: Some("article".to_owned()),
        language: Some("en".to_owned()),
        journal: Some(journal.to_owned()),
        doi: doi.map(str::to_owned),
        authors: vec![author.to_owned()],
        affiliations: vec!["Regional General Hospital".to_owned()],
        countries: vec!["AU".to_owned()],
        keywords: vec!["sepsis".to_owned()],
        keyword_plus: vec!["critical care".to_owned()],
        references: vec!["ref:1".to_owned()],
        ..CorpusRecord::default()
    }
}

#[test]
fn cleans_and_validates_dois() {
    assert_eq!(
        clean_doi(" https://DOI.org/10.1234/ABC.def "),
        Some("10.1234/abc.def".to_owned())
    );
    assert_eq!(
        clean_doi("doi:10.5555/test-1"),
        Some("10.5555/test-1".to_owned())
    );
    assert_eq!(
        clean_doi("http://dx.doi.org/10.1000/x"),
        Some("10.1000/x".to_owned())
    );
    assert_eq!(clean_doi("not-a-doi"), None);
    assert_eq!(clean_doi("10.12/short"), None);
    assert_eq!(clean_doi("10.1234/has space"), None);
}

#[test]
fn computes_similarity_and_suggests_merges() {
    assert!((string_similarity("", "") - 1.0).abs() < f64::EPSILON);
    assert!(string_similarity("Smith, J.", "Smith, J") > 0.85);
    assert!(string_similarity("alpha", "zzzzz") < 0.1);

    let corpus = vec![
        rec("1", 2022, "Smith, J.", "BMJ", Some("10.1000/1")),
        rec("2", 2023, "Smith, J.", "BMJ", Some("10.1000/2")),
        rec("3", 2024, "Smith, J", "BMJ Open", None),
    ];
    let suggestions = suggest_entity_merges(&corpus, EntityField::Author, 0.85, 1);
    assert_eq!(suggestions.len(), 1);
    assert_eq!(suggestions[0].canonical, "Smith, J.");
    assert_eq!(suggestions[0].variant, "Smith, J");
    assert_eq!(suggestions[0].canonical_count, 2);
}

#[test]
fn filters_corpus_and_applies_entity_maps() {
    let mut r3 = rec("3", 2024, "Smith, J", "Lancet", None);
    r3.retracted = true;
    let corpus = vec![
        rec("1", 2021, "Alice A", "BMJ", Some("10.1000/1")),
        rec("2", 2023, "Smith, J.", "BMJ", Some("10.1000/2")),
        r3,
    ];
    let filtered = filter_corpus(
        &corpus,
        &CorpusFilter {
            year_start: Some(2022),
            year_end: Some(2025),
            require_doi: true,
            exclude_retracted: true,
            sources: vec!["bmj".to_owned()],
            ..CorpusFilter::default()
        },
    );
    assert_eq!(filtered.len(), 1);
    assert_eq!(filtered[0].id, "2");

    let mut map = BTreeMap::new();
    map.insert("smith, j".to_owned(), "Smith, J.".to_owned());
    let (norm, receipt) = apply_entity_map(&corpus, EntityField::Author, &map);
    assert_eq!(norm[2].authors, vec!["Smith, J.".to_owned()]);
    assert_eq!(receipt.records_modified, 1);
    assert_eq!(receipt.values_replaced, 1);

    let mut lang_map = BTreeMap::new();
    lang_map.insert("en".to_owned(), "English".to_owned());
    let (norm_lang, lang_receipt) = apply_entity_map(&corpus, EntityField::Language, &lang_map);
    assert_eq!(norm_lang[0].language.as_deref(), Some("English"));
    assert_eq!(lang_receipt.records_modified, 3);
}
