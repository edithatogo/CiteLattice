//! Integration tests for unified corpus and bibliographic format parsers.
use std::io::Cursor;

use citelattice_ingest::corpus::{
    CorpusError, CorpusLimits, ScreeningSourceFormat, export_csl_json, parse_csl_json,
    parse_searchright_jsonl, parse_searchright_pybibx_json, partition_by_asreview_labels_csv,
    partition_by_covidence_csv, partition_by_rayyan_csv,
};
use citelattice_ingest::formats::{parse_bibtex, parse_ris, parse_wos_tagged};

#[test]
fn parses_csl_json_with_loss_receipts_and_doi_normalization() {
    let raw = br#"[
        {
            "id": "w1",
            "title": "Rural Health Systems",
            "type": "article-journal",
            "language": "en",
            "container-title": "Aust J Rural Health",
            "DOI": "https://doi.org/10.1234/ABC.1",
            "author": [{"family": "Smith", "given": "Ada"}, {"literal": "Regional Research Group"}],
            "issued": {"date-parts": [[2024, 5]]},
            "keyword": "health; equity",
            "references": ["10.5555/ref1"],
            "cited-by-count": 14,
            "volume": "32"
        }
    ]"#;
    let corpus = parse_csl_json(raw, CorpusLimits::default()).expect("valid csl-json");
    assert_eq!(corpus.records.len(), 1);
    let r = &corpus.records[0];
    assert_eq!(r.id, "w1");
    assert_eq!(r.publication_year, Some(2024));
    assert_eq!(r.doi.as_deref(), Some("10.1234/abc.1"));
    assert_eq!(r.authors, vec!["Smith, Ada", "Regional Research Group"]);
    assert_eq!(r.keywords, vec!["health", "equity"]);
    assert_eq!(r.citation_count, Some(14));
    assert_eq!(corpus.loss_receipts.len(), 1);
    assert_eq!(corpus.loss_receipts[0].affected_records, 1);
}

#[test]
fn rejects_duplicate_ids_and_oversized_inputs() {
    let dup = br#"[{"id": "a"}, {"id": "a"}]"#;
    assert_eq!(
        parse_csl_json(dup, CorpusLimits::default()),
        Err(CorpusError::DuplicateId(2))
    );
    let tiny = CorpusLimits {
        max_bytes: 4,
        max_records: 10,
    };
    assert_eq!(parse_csl_json(dup, tiny), Err(CorpusError::TooLarge));
}

#[test]
fn parses_searchright_pybibx_neutral_and_jsonl() {
    let neutral = br#"{
        "profile_version": "pybibx-neutral-json-v1",
        "records": [
            {
                "id": "sr-1",
                "title": "Bibliometrics at Scale",
                "year": 2025,
                "source": "Scientometrics",
                "doi": "doi:10.9999/sr1",
                "authors": ["Lin, A."],
                "affiliations": ["Regional General Hospital"],
                "countries": ["Australia"],
                "keywords": ["bibliometrics"],
                "references": ["10.1111/r1"],
                "citations": 7
            }
        ]
    }"#;
    let c = parse_searchright_pybibx_json(neutral, CorpusLimits::default()).expect("neutral");
    assert_eq!(c.records.len(), 1);
    assert_eq!(c.records[0].doi.as_deref(), Some("10.9999/sr1"));
    assert_eq!(c.records[0].citation_count, Some(7));

    let bad_ver = br#"{"profile_version": "pybibx-neutral-json-v99", "records": []}"#;
    assert_eq!(
        parse_searchright_pybibx_json(bad_ver, CorpusLimits::default()),
        Err(CorpusError::UnsupportedSchema)
    );

    let jsonl = br#"{"schema_version":"org.searchright.bibliographic-record.v1","record_id":"r1","source_receipt_id":"rc1","native_id":"n1","title":"Paper","kind":"article","publication_year":2023,"authors":["Ada"]}
"#;
    let jc = parse_searchright_jsonl(Cursor::new(jsonl), CorpusLimits::default()).expect("jsonl");
    assert_eq!(jc.records.len(), 1);
    assert_eq!(jc.records[0].publication_year, Some(2023));
}

#[test]
fn parses_bibtex_ris_and_wos_tagged_with_loss_receipts() {
    let bib = br"
@article{k1,
  title = {{Open Science} in Health},
  author = {Doe, Jane and Roe, John},
  year = {2022},
  journal = {J Med},
  doi = {https://doi.org/10.1000/Bib1},
  keywords = {open access, reproducibility},
  custom_note = {kept only in source}
}
";
    let bc = parse_bibtex(bib, CorpusLimits::default()).expect("bibtex");
    assert_eq!(bc.records.len(), 1);
    assert_eq!(bc.records[0].id, "k1");
    assert_eq!(bc.records[0].authors, vec!["Doe, Jane", "Roe, John"]);
    assert_eq!(bc.records[0].doi.as_deref(), Some("10.1000/bib1"));
    assert!(bc.loss_receipts.iter().any(|l| l.field == "custom_note"));

    let ris = b"TY  - JOUR\nID  - ris1\nTI  - Regional Care\nAU  - Chen, Li\nPY  - 2021\nDO  - 10.2000/ris1\nKW  - equity\nXX  - unmapped\nER  - \n";
    let rc = parse_ris(ris, CorpusLimits::default()).expect("ris");
    assert_eq!(rc.records.len(), 1);
    assert_eq!(rc.records[0].id, "ris1");
    assert_eq!(rc.records[0].publication_year, Some(2021));
    assert!(rc.loss_receipts.iter().any(|l| l.field == "XX"));

    let wos = b"FN Clarivate\nVR 1.0\nPT J\nAU Smith, A\nTI Clinical Outcomes\nSO BMJ Open\nPY 2020\nDI 10.3000/wos1\nDE care; quality\nID health\nCR Doe J, 2018, DOI 10.4000/ref1\nTC 19\nFU NHMRC [APP123456]\nC1 Regional General Hospital, Australia.\nLA English\nDT Article\nUT WOS:0001\nZ9 21\nER\nEF\n";
    let wc = parse_wos_tagged(wos, CorpusLimits::default()).expect("wos");
    assert_eq!(wc.records.len(), 1);
    let wr = &wc.records[0];
    assert_eq!(wr.id, "WOS:0001");
    assert_eq!(wr.citation_count, Some(19));
    assert_eq!(wr.references, vec!["10.4000/ref1"]);
    assert_eq!(wr.funding[0].funder, "NHMRC");
    assert_eq!(wr.funding[0].grant_id.as_deref(), Some("APP123456"));
    assert_eq!(wr.countries, vec!["Australia"]);
    assert!(wc.loss_receipts.iter().any(|l| l.field == "Z9"));
}

#[test]
fn exports_standard_csl_json_roundtrip() {
    let raw = br#"[
        {
            "id": "w1",
            "title": "Rural Health Systems",
            "type": "article-journal",
            "language": "en",
            "container-title": "Aust J Rural Health",
            "DOI": "https://doi.org/10.1234/ABC.1",
            "author": [{"family": "Smith", "given": "Ada"}, {"literal": "Regional Research Group"}],
            "issued": {"date-parts": [[2024]]},
            "keyword": "health; equity",
            "cited-by-count": 14
        }
    ]"#;
    let ingested = parse_csl_json(raw, CorpusLimits::default()).expect("ingest csl");
    let exported = export_csl_json(&ingested.records).expect("export csl");
    let val: serde_json::Value = serde_json::from_slice(&exported).expect("valid json");
    let arr = val.as_array().expect("csl array");
    assert_eq!(arr.len(), 1);
    assert_eq!(arr[0]["id"].as_str(), Some("w1"));
    assert_eq!(arr[0]["type"].as_str(), Some("article-journal"));
    assert_eq!(arr[0]["DOI"].as_str(), Some("10.1234/abc.1"));

    let reingested = parse_csl_json(&exported, CorpusLimits::default()).expect("reingest csl");
    assert_eq!(reingested.records.len(), 1);
    assert_eq!(reingested.records[0].id, "w1");
    assert_eq!(
        reingested.records[0].title.as_deref(),
        Some("Rural Health Systems")
    );
    assert_eq!(reingested.records[0].publication_year, Some(2024));
    assert_eq!(
        reingested.records[0].authors,
        vec!["Smith, Ada", "Regional Research Group"]
    );
    assert_eq!(reingested.records[0].keywords, vec!["health", "equity"]);
    assert_eq!(reingested.records[0].citation_count, Some(14));

    // Cover optional abstract, default type ("article"), and blank-ID rejection
    let mut extra = reingested.records[0].clone();
    extra.id = "w2".to_owned();
    extra.document_type = None;
    extra.abstract_text = Some("Summary text.".to_owned());
    let extra_out = export_csl_json(&[extra]).expect("export extra");
    let extra_val: serde_json::Value = serde_json::from_slice(&extra_out).expect("json");
    assert_eq!(extra_val[0]["type"].as_str(), Some("article"));
    assert_eq!(extra_val[0]["abstract"].as_str(), Some("Summary text."));

    let mut blank = reingested.records[0].clone();
    blank.id = "   ".to_owned();
    assert_eq!(
        export_csl_json(&[blank]),
        Err(CorpusError::InvalidIdentifier(1))
    );
}

#[test]
fn partitions_corpus_by_asreview_labels_csv() {
    let raw = br#"[
        {"id": "r1", "type": "article", "DOI": "10.1000/one", "title": "Keep"},
        {"id": "r2", "type": "article", "DOI": "10.1000/two", "title": "Drop"},
        {"id": "r3", "type": "article", "title": "Pending"}
    ]"#;
    let corpus = parse_csl_json(raw, CorpusLimits::default()).expect("corpus");
    let csv = b"record_id,included\nr1,1\nhttps://doi.org/10.1000/two,0\nmissing-99,1\n";
    let part = partition_by_asreview_labels_csv(&corpus, csv).expect("partition");
    assert_eq!(part.included.len(), 1);
    assert_eq!(part.included[0].id, "r1");
    assert_eq!(part.excluded.len(), 1);
    assert_eq!(part.excluded[0].id, "r2");
    assert_eq!(part.unlabeled.len(), 1);
    assert_eq!(part.unlabeled[0].id, "r3");
    assert_eq!(part.unmatched_label_ids, vec!["missing-99"]);

    assert_eq!(
        partition_by_asreview_labels_csv(&corpus, b"wrong,cols\n1,2\n"),
        Err(CorpusError::Malformed(0))
    );
}

#[test]
fn partitions_corpus_by_covidence_and_rayyan_csv() {
    let raw = br#"[
        {"id": "r1", "type": "article", "DOI": "10.1000/one", "title": "Telehealth One"},
        {"id": "r2", "type": "article", "DOI": "10.1000/two", "title": "Telehealth Two"},
        {"id": "r3", "type": "article", "title": "Telehealth Three"}
    ]"#;
    let corpus = parse_csl_json(raw, CorpusLimits::default()).expect("corpus");

    let cov = b"Covidence #,DOI,Title,Status,Exclusion Reason\n#1,10.1000/one,Telehealth One,Include,\n#2,,Telehealth Two,Exclude,Wrong outcome\n#3,,Telehealth Three,Maybe,\n#99,,Missing Study,Exclude,Wrong population\n";
    let cp = partition_by_covidence_csv(&corpus, cov).expect("covidence");
    assert_eq!(cp.source_format, ScreeningSourceFormat::Covidence);
    assert_eq!(cp.included.len(), 1);
    assert_eq!(cp.included[0].id, "r1");
    assert_eq!(cp.excluded.len(), 1);
    assert_eq!(cp.excluded[0].id, "r2");
    assert_eq!(cp.unlabeled.len(), 1);
    assert_eq!(cp.unlabeled[0].id, "r3");
    assert_eq!(cp.exclusion_reasons.get("Wrong outcome"), Some(&1));
    assert_eq!(cp.unmatched_label_ids, vec!["#99"]);
    assert_eq!(
        partition_by_covidence_csv(&corpus, b"bad,header\n1,2\n"),
        Err(CorpusError::Malformed(0))
    );

    let rayyan = b"key,doi,title,notes\nr1,10.1000/one,Telehealth One,\"RAYYAN-INCLUSION: {\"\"rev\"\"=>\"\"Included\"\"}\"\nr2,10.1000/two,Telehealth Two,\"RAYYAN-INCLUSION: {\"\"rev\"\"=>\"\"Excluded\"\"} | RAYYAN-EXCLUSION-REASONS: Wrong design; Wrong outcome\"\nr3,,Telehealth Three,\"RAYYAN-INCLUSION: {\"\"rev\"\"=>\"\"Maybe\"\"}\"\n";
    let rp = partition_by_rayyan_csv(&corpus, rayyan).expect("rayyan");
    assert_eq!(rp.source_format, ScreeningSourceFormat::Rayyan);
    assert_eq!(rp.included.len(), 1);
    assert_eq!(rp.excluded.len(), 1);
    assert_eq!(rp.unlabeled.len(), 1);
    assert_eq!(rp.exclusion_reasons.get("Wrong design"), Some(&1));
    assert_eq!(rp.exclusion_reasons.get("Wrong outcome"), Some(&1));
}
