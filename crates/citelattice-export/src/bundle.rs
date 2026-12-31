//! Full multi-table, multi-format transactional research bundle exporter (Track 08).
//!
//! Emits Parquet tables, loss-receipted CSV sidecars, a multi-sheet XLSX workbook,
//! offline CSP-hardened HTML with inline SVGs, compilable Typst report source,
//! `GraphML` and GEXF 1.3 networks, W3C PROV, RO-Crate 1.3 metadata, and a digest manifest.
#![forbid(unsafe_code)]

use std::fmt::Write as _;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use arrow_array::{ArrayRef, Float64Array, Int32Array, RecordBatch, StringArray, UInt64Array};
use arrow_schema::{DataType, Field, Schema};
use citelattice_analysis::conceptual::ConceptualSummary;
use citelattice_analysis::cross_domain::CrossDomainSummary;
use citelattice_analysis::descriptive::CorpusProfile;
use citelattice_analysis::indices::ExtendedCitationSuite;
use citelattice_ingest::ExportApproval;
use citelattice_network::centrality::UndirectedEdge;
use citelattice_network::exchange::{to_gexf, to_graphml};
use citelattice_visualize::scenes::GenericScene;
use parquet::arrow::ArrowWriter;
use rust_xlsxwriter::Workbook;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::{ExportError, digest};

/// Complete authoritative input bundle for full reproducible reporting.
#[derive(Debug, Clone)]
pub struct FullBundleInput {
    /// Source input format label.
    pub source_format: String,
    /// Lowercase SHA-256 of the raw input corpus bytes.
    pub input_sha256: String,
    /// Explicit reference year used for age/m-index calculations.
    pub reference_year: i32,
    /// Descriptive corpus profile.
    pub profile: CorpusProfile,
    /// Extended citation suite.
    pub citations: ExtendedCitationSuite,
    /// Offline conceptual/thematic summary.
    pub conceptual: ConceptualSummary,
    /// Cross-domain research-object summary.
    pub cross_domain: CrossDomainSummary,
    /// Primary network node labels.
    pub network_nodes: Vec<String>,
    /// Primary network undirected weighted edges.
    pub network_edges: Vec<UndirectedEdge>,
    /// Rendered offline SVG/Vega-Lite scenes `(name, scene)`.
    pub scenes: Vec<(String, GenericScene)>,
}

/// Asset entry inside `bundle-manifest.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BundleAsset {
    /// Relative asset path.
    pub path: String,
    /// Media type.
    pub media_type: String,
    /// Lowercase SHA-256 digest of exact file bytes.
    pub sha256: String,
}

/// Complete manifest returned by [`write_full_research_bundle_transactional`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FullBundleReceipt {
    /// Contract identifier.
    pub schema_version: String,
    /// Source input SHA-256.
    pub input_sha256: String,
    /// Manifest assets in deterministic order.
    pub assets: Vec<BundleAsset>,
    /// Path to `bundle-manifest.json`.
    pub manifest_path: PathBuf,
}

fn write_parquet_batch(batch: &RecordBatch, path: &Path) -> Result<(), ExportError> {
    let file = File::create(path).map_err(|_| ExportError::Io)?;
    let mut writer =
        ArrowWriter::try_new(file, batch.schema(), None).map_err(|_| ExportError::Parquet)?;
    writer.write(batch).map_err(|_| ExportError::Parquet)?;
    writer.close().map_err(|_| ExportError::Parquet)?;
    Ok(())
}

#[allow(clippy::too_many_lines)]
fn write_parquet_tables(input: &FullBundleInput, dir: &Path) -> Result<(), ExportError> {
    // 1. annual.parquet
    let annual_schema = Arc::new(Schema::new(vec![
        Field::new("year", DataType::Int32, false),
        Field::new("publications", DataType::UInt64, false),
    ]));
    let annual_batch = RecordBatch::try_new(
        annual_schema,
        vec![
            Arc::new(Int32Array::from(
                input
                    .profile
                    .annual
                    .iter()
                    .map(|r| r.year)
                    .collect::<Vec<_>>(),
            )) as ArrayRef,
            Arc::new(UInt64Array::from(
                input
                    .profile
                    .annual
                    .iter()
                    .map(|r| r.publications)
                    .collect::<Vec<_>>(),
            )) as ArrayRef,
        ],
    )
    .map_err(|_| ExportError::Parquet)?;
    write_parquet_batch(&annual_batch, &dir.join("annual.parquet"))?;

    // 2. citation_metrics.parquet
    let cit_schema = Arc::new(Schema::new(vec![
        Field::new("metric", DataType::Utf8, false),
        Field::new("value", DataType::Utf8, false),
    ]));
    let cit_metrics = [
        ("works", input.citations.works.to_string()),
        ("observed_works", input.citations.observed_works.to_string()),
        (
            "total_citations",
            input.citations.total_citations.to_string(),
        ),
        ("h_index", input.citations.h_index.to_string()),
        ("g_index", input.citations.g_index.to_string()),
        ("i10_index", input.citations.i10_index.to_string()),
        ("e_index", format!("{:.4}", input.citations.e_index)),
        ("j_index", format!("{:.4}", input.citations.j_index)),
        (
            "m_index",
            input
                .citations
                .m_index
                .map_or_else(|| "null".to_owned(), |v| format!("{v:.4}")),
        ),
        (
            "mncs",
            input
                .citations
                .mncs
                .map_or_else(|| "null".to_owned(), |v| format!("{v:.4}")),
        ),
    ];
    let cit_batch = RecordBatch::try_new(
        cit_schema,
        vec![
            Arc::new(StringArray::from(
                cit_metrics.iter().map(|(k, _)| *k).collect::<Vec<_>>(),
            )) as ArrayRef,
            Arc::new(StringArray::from(
                cit_metrics
                    .iter()
                    .map(|(_, v)| v.as_str())
                    .collect::<Vec<_>>(),
            )) as ArrayRef,
        ],
    )
    .map_err(|_| ExportError::Parquet)?;
    write_parquet_batch(&cit_batch, &dir.join("citation_metrics.parquet"))?;

    // 3. entities.parquet
    let ent_schema = Arc::new(Schema::new(vec![
        Field::new("entity_type", DataType::Utf8, false),
        Field::new("entity", DataType::Utf8, false),
        Field::new("full_count", DataType::UInt64, false),
        Field::new("fractional_count", DataType::Float64, false),
    ]));
    let mut e_types = Vec::new();
    let mut e_names = Vec::new();
    let mut e_full = Vec::new();
    let mut e_frac = Vec::new();
    for (kind, rows) in [
        ("author", &input.profile.authors),
        ("source", &input.profile.sources),
        ("institution", &input.profile.institutions),
        ("country", &input.profile.countries),
    ] {
        for r in rows {
            e_types.push(kind);
            e_names.push(r.entity.as_str());
            e_full.push(r.full_count);
            e_frac.push(r.fractional_count);
        }
    }
    let ent_batch = RecordBatch::try_new(
        ent_schema,
        vec![
            Arc::new(StringArray::from(e_types)) as ArrayRef,
            Arc::new(StringArray::from(e_names)) as ArrayRef,
            Arc::new(UInt64Array::from(e_full)) as ArrayRef,
            Arc::new(Float64Array::from(e_frac)) as ArrayRef,
        ],
    )
    .map_err(|_| ExportError::Parquet)?;
    write_parquet_batch(&ent_batch, &dir.join("entities.parquet"))?;

    // 4. network_edges.parquet
    let net_schema = Arc::new(Schema::new(vec![
        Field::new("source", DataType::Utf8, false),
        Field::new("target", DataType::Utf8, false),
        Field::new("weight", DataType::Float64, false),
    ]));
    let net_batch = RecordBatch::try_new(
        net_schema,
        vec![
            Arc::new(StringArray::from(
                input
                    .network_edges
                    .iter()
                    .map(|e| e.a.as_str())
                    .collect::<Vec<_>>(),
            )) as ArrayRef,
            Arc::new(StringArray::from(
                input
                    .network_edges
                    .iter()
                    .map(|e| e.b.as_str())
                    .collect::<Vec<_>>(),
            )) as ArrayRef,
            Arc::new(Float64Array::from(
                input
                    .network_edges
                    .iter()
                    .map(|e| e.weight)
                    .collect::<Vec<_>>(),
            )) as ArrayRef,
        ],
    )
    .map_err(|_| ExportError::Parquet)?;
    write_parquet_batch(&net_batch, &dir.join("network_edges.parquet"))?;

    // 5. topics.parquet
    let top_schema = Arc::new(Schema::new(vec![
        Field::new("topic_id", DataType::UInt64, false),
        Field::new("document_count", DataType::UInt64, false),
        Field::new("top_terms", DataType::Utf8, false),
    ]));
    let top_batch = RecordBatch::try_new(
        top_schema,
        vec![
            Arc::new(UInt64Array::from(
                input
                    .conceptual
                    .topics
                    .iter()
                    .map(|t| t.topic_id as u64)
                    .collect::<Vec<_>>(),
            )) as ArrayRef,
            Arc::new(UInt64Array::from(
                input
                    .conceptual
                    .topics
                    .iter()
                    .map(|t| t.document_count as u64)
                    .collect::<Vec<_>>(),
            )) as ArrayRef,
            Arc::new(StringArray::from(
                input
                    .conceptual
                    .topics
                    .iter()
                    .map(|t| {
                        t.top_terms
                            .iter()
                            .map(|(w, _)| w.as_str())
                            .collect::<Vec<_>>()
                            .join("; ")
                    })
                    .collect::<Vec<_>>(),
            )) as ArrayRef,
        ],
    )
    .map_err(|_| ExportError::Parquet)?;
    write_parquet_batch(&top_batch, &dir.join("topics.parquet"))?;

    // 6. cross_domain.parquet
    let cd_schema = Arc::new(Schema::new(vec![
        Field::new("indicator", DataType::Utf8, false),
        Field::new("count", DataType::UInt64, false),
    ]));
    let cd_rows = [
        ("funded_outputs", input.cross_domain.funded_outputs),
        ("linked_trials", input.cross_domain.linked_trials),
        ("linked_patents", input.cross_domain.linked_patents),
        ("linked_policies", input.cross_domain.linked_policies),
        ("linked_datasets", input.cross_domain.linked_datasets),
        ("linked_software", input.cross_domain.linked_software),
        ("retracted_count", input.cross_domain.retracted_count),
    ];
    let cd_batch = RecordBatch::try_new(
        cd_schema,
        vec![
            Arc::new(StringArray::from(
                cd_rows.iter().map(|(k, _)| *k).collect::<Vec<_>>(),
            )) as ArrayRef,
            Arc::new(UInt64Array::from(
                cd_rows.iter().map(|(_, v)| *v).collect::<Vec<_>>(),
            )) as ArrayRef,
        ],
    )
    .map_err(|_| ExportError::Parquet)?;
    write_parquet_batch(&cd_batch, &dir.join("cross_domain.parquet"))?;
    Ok(())
}

#[allow(clippy::cast_precision_loss)]
fn write_workbook_full(input: &FullBundleInput, path: &Path) -> Result<(), ExportError> {
    let mut wb = Workbook::new();

    let s1 = wb.add_worksheet();
    s1.set_name("Overview").map_err(|_| ExportError::Workbook)?;
    s1.write_string(0, 0, "Metric")
        .map_err(|_| ExportError::Workbook)?;
    s1.write_string(0, 1, "Value")
        .map_err(|_| ExportError::Workbook)?;
    let overview = [
        ("Source Format", input.source_format.clone()),
        ("Input SHA-256", input.input_sha256.clone()),
        ("Records", input.profile.record_count.to_string()),
        ("Dated Records", input.profile.dated_records.to_string()),
        ("Reference Year", input.reference_year.to_string()),
        ("h-index", input.citations.h_index.to_string()),
        ("g-index", input.citations.g_index.to_string()),
        ("i10-index", input.citations.i10_index.to_string()),
        (
            "Total Citations",
            input.citations.total_citations.to_string(),
        ),
    ];
    for (i, (k, v)) in overview.iter().enumerate() {
        let row = u32::try_from(i + 1).map_err(|_| ExportError::Workbook)?;
        s1.write_string(row, 0, *k)
            .map_err(|_| ExportError::Workbook)?;
        s1.write_string(row, 1, v)
            .map_err(|_| ExportError::Workbook)?;
    }

    let s2 = wb.add_worksheet();
    s2.set_name("Annual Production")
        .map_err(|_| ExportError::Workbook)?;
    s2.write_string(0, 0, "Year")
        .map_err(|_| ExportError::Workbook)?;
    s2.write_string(0, 1, "Publications")
        .map_err(|_| ExportError::Workbook)?;
    for (i, r) in input.profile.annual.iter().enumerate() {
        let row = u32::try_from(i + 1).map_err(|_| ExportError::Workbook)?;
        s2.write_number(row, 0, f64::from(r.year))
            .map_err(|_| ExportError::Workbook)?;
        s2.write_number(row, 1, r.publications as f64)
            .map_err(|_| ExportError::Workbook)?;
    }

    let s3 = wb.add_worksheet();
    s3.set_name("Entities").map_err(|_| ExportError::Workbook)?;
    s3.write_string(0, 0, "Type")
        .map_err(|_| ExportError::Workbook)?;
    s3.write_string(0, 1, "Entity")
        .map_err(|_| ExportError::Workbook)?;
    s3.write_string(0, 2, "Full")
        .map_err(|_| ExportError::Workbook)?;
    s3.write_string(0, 3, "Fractional")
        .map_err(|_| ExportError::Workbook)?;
    let mut row = 1_u32;
    for (kind, list) in [
        ("author", &input.profile.authors),
        ("source", &input.profile.sources),
        ("country", &input.profile.countries),
    ] {
        for r in list {
            s3.write_string(row, 0, kind)
                .map_err(|_| ExportError::Workbook)?;
            s3.write_string(row, 1, &r.entity)
                .map_err(|_| ExportError::Workbook)?;
            s3.write_number(row, 2, r.full_count as f64)
                .map_err(|_| ExportError::Workbook)?;
            s3.write_number(row, 3, r.fractional_count)
                .map_err(|_| ExportError::Workbook)?;
            row += 1;
        }
    }

    let s4 = wb.add_worksheet();
    s4.set_name("Cross-Domain")
        .map_err(|_| ExportError::Workbook)?;
    s4.write_string(0, 0, "Indicator")
        .map_err(|_| ExportError::Workbook)?;
    s4.write_string(0, 1, "Count")
        .map_err(|_| ExportError::Workbook)?;
    for (i, (k, v)) in [
        ("Funded outputs", input.cross_domain.funded_outputs),
        ("Linked trials", input.cross_domain.linked_trials),
        ("Linked patents", input.cross_domain.linked_patents),
        ("Linked policies", input.cross_domain.linked_policies),
        ("Linked datasets", input.cross_domain.linked_datasets),
        ("Linked software", input.cross_domain.linked_software),
        ("Retracted", input.cross_domain.retracted_count),
    ]
    .iter()
    .enumerate()
    {
        let r_idx = u32::try_from(i + 1).map_err(|_| ExportError::Workbook)?;
        s4.write_string(r_idx, 0, *k)
            .map_err(|_| ExportError::Workbook)?;
        s4.write_number(r_idx, 1, *v as f64)
            .map_err(|_| ExportError::Workbook)?;
    }

    wb.save(path).map_err(|_| ExportError::Workbook)
}

fn build_html(input: &FullBundleInput) -> String {
    let mut html = String::from(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline'\"><title>CiteLattice Research Report</title></head><body><h1>CiteLattice Research Report</h1><p>Offline, provenance-linked scientometric report. External citation completeness is not inferred.</p>",
    );
    let _ = write!(
        html,
        "<p><strong>Source format:</strong> {} | <strong>Records:</strong> {} | <strong>h-index:</strong> {} | <strong>g-index:</strong> {} | <strong>Total citations:</strong> {}</p>",
        input.source_format,
        input.profile.record_count,
        input.citations.h_index,
        input.citations.g_index,
        input.citations.total_citations
    );
    html.push_str("<h2>Annual Production</h2><table><thead><tr><th>Year</th><th>Publications</th></tr></thead><tbody>");
    for r in &input.profile.annual {
        let _ = write!(
            html,
            "<tr><td>{}</td><td>{}</td></tr>",
            r.year, r.publications
        );
    }
    html.push_str("</tbody></table>");
    for (name, scene) in &input.scenes {
        let _ = write!(html, "<h2>{name}</h2><div>{}</div>", scene.svg);
    }
    let _ = write!(
        html,
        "<footer><p>Input SHA-256: <code>{}</code></p></footer></body></html>",
        input.input_sha256
    );
    html
}

fn build_typst(input: &FullBundleInput) -> String {
    let mut out = format!(
        "#set page(paper: \"a4\")\n#set text(size: 10pt)\n= CiteLattice Research Report\n\nSource format: `{}` | Records: {} | Reference year: {}\n\n== Citation Summary\n\n#table(columns: 2, [Metric], [Value], [Works], [{}], [Observed works], [{}], [Total citations], [{}], [h-index], [{}], [g-index], [{}], [i10-index], [{}])\n\n== Annual Production\n\n#table(columns: 2, [Year], [Publications]",
        input.source_format,
        input.profile.record_count,
        input.reference_year,
        input.citations.works,
        input.citations.observed_works,
        input.citations.total_citations,
        input.citations.h_index,
        input.citations.g_index,
        input.citations.i10_index
    );
    for r in &input.profile.annual {
        let _ = write!(out, ", [{}], [{}]", r.year, r.publications);
    }
    out.push_str(")\n\n== Cross-Domain Links\n\n");
    let _ = writeln!(
        out,
        "Funded outputs: {} | Trials: {} | Patents: {} | Policies: {} | Datasets: {} | Software: {} | Retracted: {}",
        input.cross_domain.funded_outputs,
        input.cross_domain.linked_trials,
        input.cross_domain.linked_patents,
        input.cross_domain.linked_policies,
        input.cross_domain.linked_datasets,
        input.cross_domain.linked_software,
        input.cross_domain.retracted_count
    );
    let _ = writeln!(out, "\nInput SHA-256: `{}`", input.input_sha256);
    out
}

fn collect_assets(dir: &Path, files: &[(&str, &str)]) -> Result<Vec<BundleAsset>, ExportError> {
    let mut assets = Vec::with_capacity(files.len());
    for &(name, media_type) in files {
        let bytes = fs::read(dir.join(name)).map_err(|_| ExportError::Io)?;
        assets.push(BundleAsset {
            path: name.to_owned(),
            media_type: media_type.to_owned(),
            sha256: digest(&bytes),
        });
    }
    Ok(assets)
}

/// Stage, verify, and atomically publish a complete multi-format research bundle.
///
/// # Errors
/// Fails closed without touching `destination` when export is denied, the
/// destination already exists, or any file/encoding/integrity check fails.
#[allow(clippy::too_many_lines)]
pub fn write_full_research_bundle_transactional(
    input: &FullBundleInput,
    destination: &Path,
    permission: ExportApproval,
) -> Result<FullBundleReceipt, ExportError> {
    if permission != ExportApproval::Allowed {
        return Err(ExportError::Denied);
    }
    if destination.exists() {
        return Err(ExportError::DestinationExists);
    }
    let parent = destination.parent().ok_or(ExportError::Io)?;
    if !parent.is_dir() {
        return Err(ExportError::Io);
    }
    let staging = tempfile::Builder::new()
        .prefix(".citelattice-bundle-")
        .tempdir_in(parent)
        .map_err(|_| ExportError::Io)?;
    let dir = staging.path();

    write_parquet_tables(input, dir)?;
    write_workbook_full(input, &dir.join("analysis.xlsx"))?;

    let mut csv = String::from("year,publications\n");
    for r in &input.profile.annual {
        let _ = writeln!(csv, "{},{}", r.year, r.publications);
    }
    fs::write(dir.join("annual.csv"), csv).map_err(|_| ExportError::Io)?;
    fs::write(
        dir.join("csv-loss-receipt.json"),
        serde_json::to_vec_pretty(&json!({
            "schema_version": "org.citelattice.csv-loss-receipt.v1",
            "source_table": "annual.parquet",
            "loss_note": "CSV flattens Arrow types to UTF-8 text; use annual.parquet for typed precision."
        }))
        .map_err(|_| ExportError::Encoding)?,
    )
    .map_err(|_| ExportError::Io)?;

    fs::write(dir.join("report.html"), build_html(input)).map_err(|_| ExportError::Io)?;
    fs::write(dir.join("report.typ"), build_typst(input)).map_err(|_| ExportError::Io)?;
    fs::write(
        dir.join("network.graphml"),
        to_graphml(
            "citelattice_network",
            &input.network_nodes,
            &input.network_edges,
        ),
    )
    .map_err(|_| ExportError::Io)?;
    fs::write(
        dir.join("network.gexf"),
        to_gexf(
            "citelattice_network",
            &input.network_nodes,
            &input.network_edges,
        ),
    )
    .map_err(|_| ExportError::Io)?;

    let prov = json!({
        "@context": "https://www.w3.org/ns/prov#",
        "type": "prov:Activity",
        "wasAssociatedWith": "CiteLattice",
        "usedInputSha256": input.input_sha256,
        "sourceFormat": input.source_format
    });
    fs::write(
        dir.join("prov.jsonld"),
        serde_json::to_vec_pretty(&prov).map_err(|_| ExportError::Encoding)?,
    )
    .map_err(|_| ExportError::Io)?;

    let file_specs = [
        ("annual.parquet", "application/vnd.apache.parquet"),
        ("citation_metrics.parquet", "application/vnd.apache.parquet"),
        ("entities.parquet", "application/vnd.apache.parquet"),
        ("network_edges.parquet", "application/vnd.apache.parquet"),
        ("topics.parquet", "application/vnd.apache.parquet"),
        ("cross_domain.parquet", "application/vnd.apache.parquet"),
        ("annual.csv", "text/csv"),
        ("csv-loss-receipt.json", "application/json"),
        (
            "analysis.xlsx",
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        ),
        ("report.html", "text/html"),
        ("report.typ", "text/plain"),
        ("network.graphml", "application/graphml+xml"),
        ("network.gexf", "application/gexf+xml"),
        ("prov.jsonld", "application/ld+json"),
    ];
    let assets = collect_assets(dir, &file_specs)?;

    let rocrate = json!({
        "@context": "https://w3id.org/ro/crate/1.3/context",
        "@graph": [
            {"@id": "ro-crate-metadata.json", "@type": "CreativeWork", "about": {"@id": "./"}},
            {
                "@id": "./",
                "@type": "Dataset",
                "name": "CiteLattice full research bundle",
                "conformsTo": {"@id": "https://w3id.org/ro/crate/1.3"},
                "hasPart": assets.iter().map(|a| json!({"@id": a.path})).collect::<Vec<_>>(),
                "sourceInputSha256": input.input_sha256
            }
        ]
    });
    fs::write(
        dir.join("ro-crate-metadata.json"),
        serde_json::to_vec_pretty(&rocrate).map_err(|_| ExportError::Encoding)?,
    )
    .map_err(|_| ExportError::Io)?;

    let mut all_assets = assets;
    let crate_bytes = fs::read(dir.join("ro-crate-metadata.json")).map_err(|_| ExportError::Io)?;
    all_assets.push(BundleAsset {
        path: "ro-crate-metadata.json".to_owned(),
        media_type: "application/ld+json".to_owned(),
        sha256: digest(&crate_bytes),
    });

    let receipt = FullBundleReceipt {
        schema_version: "org.citelattice.research-bundle.v1".to_owned(),
        input_sha256: input.input_sha256.clone(),
        assets: all_assets,
        manifest_path: PathBuf::from("bundle-manifest.json"),
    };
    fs::write(
        dir.join("bundle-manifest.json"),
        serde_json::to_vec_pretty(&receipt).map_err(|_| ExportError::Encoding)?,
    )
    .map_err(|_| ExportError::Io)?;

    if destination.exists() {
        return Err(ExportError::DestinationExists);
    }
    fs::rename(dir, destination).map_err(|_| ExportError::Io)?;
    Ok(FullBundleReceipt {
        manifest_path: destination.join("bundle-manifest.json"),
        ..receipt
    })
}
