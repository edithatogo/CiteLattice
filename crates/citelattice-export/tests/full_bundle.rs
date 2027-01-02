//! End-to-end integration test for the full transactional research bundle and Typst compilation.
use std::collections::BTreeMap;
use std::fs;
use std::process::Command;

use citelattice_analysis::conceptual::analyze_conceptual;
use citelattice_analysis::cross_domain::analyze_cross_domain;
use citelattice_analysis::descriptive::analyze_corpus;
use citelattice_analysis::indices::analyze_extended_citations;
use citelattice_export::ExportError;
use citelattice_export::bundle::{FullBundleInput, write_full_research_bundle_transactional};
use citelattice_ingest::ExportApproval;
use citelattice_ingest::corpus::{CorpusLimits, parse_csl_json};
use citelattice_network::centrality::UndirectedEdge;
use citelattice_network::cooccurrence::{SimilarityMetric, build_cooccurrence};
use citelattice_visualize::scenes::{build_network_scene, build_thematic_map_scene};
use tempfile::tempdir;

#[test]
#[allow(clippy::too_many_lines)]
fn full_pipeline_exports_verified_bundle_and_compiles_typst() {
    let raw = br#"[
        {
            "id": "p1",
            "title": "Rural Telehealth Equity <script>alert(1)</script>",
            "type": "article-journal",
            "language": "en",
            "container-title": "Aust J Rural Health",
            "DOI": "https://doi.org/10.1000/a1",
            "author": [{"family": "Smith", "given": "Ada"}, {"family": "Lee", "given": "Bob"}],
            "issued": {"date-parts": [[2021]]},
            "keyword": "telehealth; rural",
            "cited-by-count": 18
        },
        {
            "id": "p2",
            "title": "Open Bibliometrics in Clinical Research",
            "type": "article-journal",
            "language": "en",
            "container-title": "Scientometrics",
            "DOI": "10.1000/a2",
            "author": [{"family": "Smith", "given": "Ada"}],
            "issued": {"date-parts": [[2024]]},
            "keyword": "bibliometrics; telehealth",
            "cited-by-count": 6
        }
    ]"#;
    let corpus = parse_csl_json(raw, CorpusLimits::default()).expect("ingest");
    let profile = analyze_corpus(&corpus.records);
    let citations = analyze_extended_citations(
        &corpus.records,
        2026,
        &BTreeMap::new(),
        &BTreeMap::new(),
        &[2018, 2019, 2020],
    );
    let conceptual = analyze_conceptual(&corpus.records, 2, 20, &[2022]);
    let cross_domain = analyze_cross_domain(&corpus.records);

    let author_lists: Vec<Vec<String>> = corpus.records.iter().map(|r| r.authors.clone()).collect();
    let coauth = build_cooccurrence(
        "coauthorship",
        &author_lists,
        SimilarityMetric::RawCount,
        1,
        10_000,
    )
    .expect("coauth");
    let nodes: Vec<String> = coauth.nodes.into_iter().map(|n| n.id).collect();
    let edges: Vec<UndirectedEdge> = coauth
        .edges
        .into_iter()
        .map(|e| UndirectedEdge {
            a: e.a,
            b: e.b,
            weight: e.weight,
        })
        .collect();
    let scenes = vec![
        (
            "Callon Thematic Map".to_owned(),
            build_thematic_map_scene(&conceptual.thematic_map, ExportApproval::Allowed)
                .expect("thematic"),
        ),
        (
            "Co-authorship Network".to_owned(),
            build_network_scene(&nodes, &edges, ExportApproval::Allowed).expect("network"),
        ),
    ];

    let input = FullBundleInput {
        source_format: corpus.format,
        input_sha256: corpus.input_sha256,
        reference_year: 2026,
        profile,
        citations,
        conceptual,
        cross_domain,
        network_nodes: nodes,
        network_edges: edges,
        scenes,
    };

    let tmp = tempdir().expect("tempdir");
    let dest = tmp.path().join("bundle");
    assert!(matches!(
        write_full_research_bundle_transactional(&input, &dest, ExportApproval::Denied),
        Err(ExportError::Denied)
    ));
    assert!(!dest.exists());

    let receipt = write_full_research_bundle_transactional(&input, &dest, ExportApproval::Allowed)
        .expect("bundle");
    assert_eq!(receipt.assets.len(), 15);
    for asset in &receipt.assets {
        let path = dest.join(&asset.path);
        assert!(path.is_file(), "missing {}", asset.path);
        assert!(fs::metadata(path).expect("meta").len() > 0);
    }

    let html = fs::read_to_string(dest.join("report.html")).expect("html");
    assert!(html.contains("default-src 'none'"));
    assert!(html.contains("<svg"));
    assert!(!html.contains("<script>alert(1)</script>"));

    let rocrate: serde_json::Value =
        serde_json::from_slice(&fs::read(dest.join("ro-crate-metadata.json")).expect("rocrate"))
            .expect("json");
    assert_eq!(rocrate["@context"], "https://w3id.org/ro/crate/1.3/context");

    // Compile report.typ to PDF if typst is installed locally.
    if Command::new("typst").arg("--version").output().is_ok() {
        let pdf = dest.join("report.pdf");
        let status = Command::new("typst")
            .args([
                "compile",
                dest.join("report.typ").to_str().expect("utf8"),
                pdf.to_str().expect("utf8"),
            ])
            .status()
            .expect("typst invoke");
        assert!(status.success(), "typst compile failed");
        assert!(fs::metadata(pdf).expect("pdf meta").len() > 0);
    }
}
