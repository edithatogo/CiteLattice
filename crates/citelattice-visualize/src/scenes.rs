//! Evidence-linked SVG and Vega-Lite v5 scenes for RPYS, heatmaps, thematic maps,
//! networks, thematic evolution Sankey diagrams and citation uncertainty intervals.
#![forbid(unsafe_code)]

use std::fmt::Write as _;

use citelattice_analysis::conceptual::{CallonQuadrant, EvolutionFlow, ThematicCluster};
use citelattice_analysis::indices::RpysRow;
use citelattice_ingest::ExportApproval;
use citelattice_network::centrality::UndirectedEdge;
use serde::Serialize;
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};

use crate::SceneError;

/// Generic evidence-linked static scene output.
#[derive(Debug, Clone, Serialize)]
pub struct GenericScene {
    /// Scene grammar identifier.
    pub grammar: String,
    /// Self-contained, XML-escaped offline SVG.
    pub svg: String,
    /// Declarative Vega-Lite v5 JSON specification.
    pub vega_lite: Value,
    /// Lowercase SHA-256 of the SVG bytes.
    pub svg_sha256: String,
}

fn xml_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c => out.push(c),
        }
    }
    out
}

fn wrap_scene(grammar: &str, svg: String, vega_lite: Value) -> GenericScene {
    let svg_sha256 = hex::encode(Sha256::digest(svg.as_bytes()));
    GenericScene {
        grammar: grammar.to_owned(),
        svg,
        vega_lite,
        svg_sha256,
    }
}

fn check_approval(approval: ExportApproval) -> Result<(), SceneError> {
    if approval != ExportApproval::Allowed {
        return Err(SceneError::Denied);
    }
    Ok(())
}

/// Build an RPYS spectroscopy bar/deviation scene.
///
/// # Errors
/// Returns [`SceneError::Denied`] when export is not authorised.
#[allow(clippy::cast_precision_loss)]
pub fn build_rpys_scene(
    rows: &[RpysRow],
    approval: ExportApproval,
) -> Result<GenericScene, SceneError> {
    check_approval(approval)?;
    let max_count = rows.iter().map(|r| r.count).max().unwrap_or(1).max(1) as f64;
    let width = 640_usize.max(80 + rows.len() * 28);
    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {width} 320\" role=\"img\" aria-label=\"RPYS spectroscopy\"><title>Reference Publication Year Spectroscopy</title>"
    );
    for (i, r) in rows.iter().enumerate() {
        let x = 40 + i * 28;
        let h = (r.count as f64 / max_count) * 200.0;
        let y = 250.0 - h;
        let _ = write!(
            svg,
            "<rect data-row-key=\"{}\" x=\"{x}\" y=\"{y:.1}\" width=\"20\" height=\"{h:.1}\" fill=\"#2d6a8c\"/><text x=\"{x}\" y=\"270\" font-size=\"8\">{}</text>",
            r.year, r.year
        );
    }
    svg.push_str("</svg>");
    let vl = json!({
        "$schema": "https://vega.github.io/schema/vega-lite/v5.json",
        "description": "Reference Publication Year Spectroscopy (RPYS)",
        "data": {"values": rows},
        "mark": "line",
        "encoding": {
            "x": {"field": "year", "type": "ordinal"},
            "y": {"field": "deviation_from_median", "type": "quantitative"}
        }
    });
    Ok(wrap_scene("citelattice.rpys.v1", svg, vl))
}

/// Build an entity-by-period heatmap scene.
///
/// # Errors
/// Returns [`SceneError::Denied`] when export is not authorised.
#[allow(clippy::cast_precision_loss)]
pub fn build_heatmap_scene(
    rows: &[String],
    cols: &[String],
    values: &[Vec<u64>],
    approval: ExportApproval,
) -> Result<GenericScene, SceneError> {
    check_approval(approval)?;
    let max_v = values
        .iter()
        .flat_map(|r| r.iter())
        .copied()
        .max()
        .unwrap_or(1)
        .max(1) as f64;
    let width = 160 + cols.len().max(1) * 56;
    let height = 60 + rows.len().max(1) * 28;
    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {width} {height}\" role=\"img\" aria-label=\"Heatmap\"><title>Entity-by-Year Heatmap</title>"
    );
    let mut vl_rows = Vec::new();
    for (r_idx, r_label) in rows.iter().enumerate() {
        let y = 40 + r_idx * 28;
        let _ = write!(
            svg,
            "<text x=\"8\" y=\"{}\" font-size=\"10\">{}</text>",
            y + 16,
            xml_escape(r_label)
        );
        for (c_idx, c_label) in cols.iter().enumerate() {
            let v = values
                .get(r_idx)
                .and_then(|row| row.get(c_idx))
                .copied()
                .unwrap_or(0);
            let opacity = 0.1 + 0.9 * (v as f64 / max_v);
            let x = 140 + c_idx * 56;
            let _ = write!(
                svg,
                "<rect data-row-key=\"{}:{}\" x=\"{x}\" y=\"{y}\" width=\"50\" height=\"22\" fill=\"#2a6f97\" fill-opacity=\"{opacity:.2}\"/>",
                xml_escape(r_label),
                xml_escape(c_label)
            );
            vl_rows.push(json!({"row": r_label, "col": c_label, "value": v}));
        }
    }
    svg.push_str("</svg>");
    let vl = json!({
        "$schema": "https://vega.github.io/schema/vega-lite/v5.json",
        "mark": "rect",
        "data": {"values": vl_rows},
        "encoding": {
            "x": {"field": "col", "type": "ordinal"},
            "y": {"field": "row", "type": "ordinal"},
            "color": {"field": "value", "type": "quantitative"}
        }
    });
    Ok(wrap_scene("citelattice.heatmap.v1", svg, vl))
}

/// Build a Callon strategic thematic-map four-quadrant SVG + Vega-Lite scene.
///
/// # Errors
/// Returns [`SceneError::Denied`] when export is not authorised.
pub fn build_thematic_map_scene(
    clusters: &[ThematicCluster],
    approval: ExportApproval,
) -> Result<GenericScene, SceneError> {
    check_approval(approval)?;
    let max_c = clusters
        .iter()
        .map(|c| c.centrality)
        .fold(0.0_f64, f64::max)
        .max(1e-6);
    let max_d = clusters
        .iter()
        .map(|c| c.density)
        .fold(0.0_f64, f64::max)
        .max(1e-6);
    let mut svg = String::from(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 600 400\" role=\"img\" aria-label=\"Callon thematic map\"><title>Callon Strategic Thematic Map</title><line x1=\"300\" y1=\"20\" x2=\"300\" y2=\"380\" stroke=\"#999\" stroke-dasharray=\"4\"/><line x1=\"20\" y1=\"200\" x2=\"580\" y2=\"200\" stroke=\"#999\" stroke-dasharray=\"4\"/>",
    );
    for c in clusters {
        let x = 40.0 + (c.centrality / max_c) * 520.0;
        let y = 360.0 - (c.density / max_d) * 320.0;
        let fill = match c.quadrant {
            CallonQuadrant::Motor => "#2a9d8f",
            CallonQuadrant::Niche => "#457b9d",
            CallonQuadrant::Basic => "#e9c46a",
            CallonQuadrant::EmergingOrDeclining => "#e76f51",
        };
        let _ = write!(
            svg,
            "<circle data-row-key=\"{}\" cx=\"{x:.1}\" cy=\"{y:.1}\" r=\"12\" fill=\"{fill}\" fill-opacity=\"0.8\"/><text x=\"{:.1}\" y=\"{:.1}\" font-size=\"10\">{}</text>",
            xml_escape(&c.label),
            x + 14.0,
            y + 4.0,
            xml_escape(&c.label)
        );
    }
    svg.push_str("</svg>");
    let vl = json!({
        "$schema": "https://vega.github.io/schema/vega-lite/v5.json",
        "mark": "circle",
        "data": {"values": clusters},
        "encoding": {
            "x": {"field": "centrality", "type": "quantitative"},
            "y": {"field": "density", "type": "quantitative"},
            "color": {"field": "quadrant", "type": "nominal"}
        }
    });
    Ok(wrap_scene("citelattice.thematic-map.v1", svg, vl))
}

/// Build a deterministic circular-layout SVG network scene with escaped labels.
///
/// # Errors
/// Returns [`SceneError::Denied`] when export is not authorised.
#[allow(clippy::cast_precision_loss)]
pub fn build_network_scene(
    nodes: &[String],
    edges: &[UndirectedEdge],
    approval: ExportApproval,
) -> Result<GenericScene, SceneError> {
    check_approval(approval)?;
    let n = nodes.len().max(1);
    let coords: Vec<(f64, f64)> = (0..nodes.len())
        .map(|i| {
            let angle = std::f64::consts::TAU * (i as f64 / n as f64);
            (300.0 + 180.0 * angle.cos(), 250.0 + 180.0 * angle.sin())
        })
        .collect();
    let idx: std::collections::BTreeMap<&str, usize> = nodes
        .iter()
        .enumerate()
        .map(|(i, s)| (s.as_str(), i))
        .collect();
    let mut svg = String::from(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 600 500\" role=\"img\" aria-label=\"Scientometric network\"><title>Scientometric Network</title>",
    );
    for e in edges {
        if let (Some(&u), Some(&v)) = (idx.get(e.a.as_str()), idx.get(e.b.as_str())) {
            let _ = write!(
                svg,
                "<line x1=\"{:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" stroke=\"#888\" stroke-width=\"{:.1}\"/>",
                coords[u].0,
                coords[u].1,
                coords[v].0,
                coords[v].1,
                e.weight.clamp(0.5, 4.0)
            );
        }
    }
    for (i, label) in nodes.iter().enumerate() {
        let (x, y) = coords[i];
        let _ = write!(
            svg,
            "<circle data-row-key=\"{}\" cx=\"{x:.1}\" cy=\"{y:.1}\" r=\"7\" fill=\"#264653\"/><text x=\"{:.1}\" y=\"{:.1}\" font-size=\"9\">{}</text>",
            xml_escape(label),
            x + 9.0,
            y + 3.0,
            xml_escape(label)
        );
    }
    svg.push_str("</svg>");
    let vl = json!({
        "$schema": "https://vega.github.io/schema/vega-lite/v5.json",
        "description": "Network node-link summary (exact edges exported in GraphML/GEXF/JSON).",
        "data": {"values": edges}
    });
    Ok(wrap_scene("citelattice.network.v1", svg, vl))
}

/// Build a thematic-evolution Sankey flow SVG + Vega-Lite data scene.
///
/// # Errors
/// Returns [`SceneError::Denied`] when export is not authorised.
#[allow(clippy::cast_precision_loss)]
pub fn build_sankey_scene(
    flows: &[EvolutionFlow],
    approval: ExportApproval,
) -> Result<GenericScene, SceneError> {
    check_approval(approval)?;
    let height = 80 + flows.len().max(1) * 44;
    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 600 {height}\" role=\"img\" aria-label=\"Thematic evolution\"><title>Thematic Evolution Flows</title>"
    );
    for (i, f) in flows.iter().enumerate() {
        let y = 40 + i * 44;
        let sw = (f.inclusion_index * 16.0).max(2.0);
        let _ = write!(
            svg,
            "<path data-row-key=\"{}->{}\" d=\"M 150 {y} C 280 {y}, 320 {y}, 450 {y}\" stroke=\"#2a9d8f\" stroke-width=\"{sw:.1}\" fill=\"none\" opacity=\"0.7\"/><text x=\"16\" y=\"{}\" font-size=\"10\">{} ({})</text><text x=\"460\" y=\"{}\" font-size=\"10\">{} ({})</text>",
            xml_escape(&f.from_theme),
            xml_escape(&f.to_theme),
            y + 4,
            xml_escape(&f.from_theme),
            xml_escape(&f.from_period),
            y + 4,
            xml_escape(&f.to_theme),
            xml_escape(&f.to_period)
        );
    }
    svg.push_str("</svg>");
    let vl = json!({
        "$schema": "https://vega.github.io/schema/vega-lite/v5.json",
        "data": {"values": flows},
        "mark": "bar",
        "encoding": {
            "x": {"field": "from_period", "type": "ordinal"},
            "y": {"field": "inclusion_index", "type": "quantitative"}
        }
    });
    Ok(wrap_scene("citelattice.sankey.v1", svg, vl))
}

/// Build an uncertainty-interval scene for `[lower, upper]` partial-observation bounds.
///
/// # Errors
/// Returns [`SceneError::Denied`] when export is not authorised.
#[allow(clippy::cast_precision_loss)]
pub fn build_bounds_scene(
    intervals: &[(String, u64, u64)],
    approval: ExportApproval,
) -> Result<GenericScene, SceneError> {
    check_approval(approval)?;
    let max_val = intervals
        .iter()
        .map(|(_, _, u)| *u)
        .max()
        .unwrap_or(1)
        .max(1) as f64;
    let height = 60 + intervals.len().max(1) * 36;
    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 600 {height}\" role=\"img\" aria-label=\"Uncertainty bounds\"><title>Partial-Observation Metric Bounds</title>"
    );
    let vl_rows: Vec<Value> = intervals
        .iter()
        .map(|(m, lo, hi)| json!({"metric": m, "lower": lo, "upper": hi}))
        .collect();
    for (i, (metric, lo, hi)) in intervals.iter().enumerate() {
        let y = 36 + i * 36;
        let x1 = 140.0 + (*lo as f64 / max_val) * 400.0;
        let x2 = 140.0 + (*hi as f64 / max_val) * 400.0;
        let _ = write!(
            svg,
            "<text x=\"16\" y=\"{}\" font-size=\"11\">{}</text><line data-row-key=\"{}\" x1=\"{x1:.1}\" y1=\"{y}\" x2=\"{x2:.1}\" y2=\"{y}\" stroke=\"#264653\" stroke-width=\"4\"/><circle cx=\"{x1:.1}\" cy=\"{y}\" r=\"4\" fill=\"#e76f51\"/><circle cx=\"{x2:.1}\" cy=\"{y}\" r=\"4\" fill=\"#2a9d8f\"/>",
            y + 4,
            xml_escape(metric),
            xml_escape(metric)
        );
    }
    svg.push_str("</svg>");
    let vl = json!({
        "$schema": "https://vega.github.io/schema/vega-lite/v5.json",
        "data": {"values": vl_rows},
        "mark": "errorbar",
        "encoding": {
            "y": {"field": "metric", "type": "nominal"},
            "x": {"field": "lower", "type": "quantitative"},
            "x2": {"field": "upper"}
        }
    });
    Ok(wrap_scene("citelattice.bounds.v1", svg, vl))
}

use std::collections::BTreeSet;

use citelattice_core::contracts::imaging::{
    EvidenceMark, EvidenceSceneContract, RenderReceiptContract, UncertaintyKind,
};
use citelattice_core::contracts::versioning::Revision;
use citelattice_ingest::{AnnualCount, PublicationSummary, RESULT_SCHEMA};

use crate::{SceneLimits, hash_canonical, revision, sha256, table_revision};

const SAFE_JS_INTEGER: u64 = 9_007_199_254_740_991;

/// Exact membership and conservation digest for one LOD temporal bin.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LodBinMembership {
    /// Stable bin identifier (for example `bin:2000-2005`).
    pub bin_id: String,
    /// First inclusive publication year in this bin.
    pub start_year: i32,
    /// Last inclusive publication year in this bin.
    pub end_year: i32,
    /// Exact sum of all contributing annual counts.
    pub total_count: u64,
    /// Ordered contributing publication years.
    pub member_years: Vec<i32>,
    /// Exact annual counts aligned one-to-one with `member_years`.
    pub member_counts: Vec<u64>,
    /// Canonical SHA-256 over the bin's year/count membership.
    pub membership_sha256: String,
}

/// Typed epistemic uncertainty band anchored to one source row key.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct UncertaintyBand {
    /// Source row key (publication year as decimal string).
    pub row_key: String,
    /// Epistemic source of uncertainty (kept distinct, never merged).
    pub kind: UncertaintyKind,
    /// Lower finite bound (`<= point`).
    pub lower: f64,
    /// Central point value (`lower <= point <= upper`).
    pub point: f64,
    /// Upper finite bound (`>= point`).
    pub upper: f64,
    /// Human-readable basis explaining how the interval was derived.
    pub basis: String,
}

/// Conservation-verified LOD annual scene with distinct uncertainty layers.
#[derive(Debug, Clone, Serialize)]
pub struct LodAnnualScene {
    /// Evidence-linkage contract with `level_of_detail` and bin `membership` revisions.
    pub scene: EvidenceSceneContract,
    /// Contiguous temporal bins conserving every source row and count.
    pub bins: Vec<LodBinMembership>,
    /// Validated epistemic uncertainty bands retained separately by kind.
    pub uncertainty_layers: Vec<UncertaintyBand>,
    /// Declarative Vega-Lite v5 layered specification.
    pub vega_lite: Value,
    /// Self-contained, XML-escaped offline SVG with bin membership metadata.
    pub svg: String,
    /// Self-check render receipt for the LOD scene.
    pub receipt: RenderReceiptContract,
    /// Exact sum of source annual counts.
    pub source_total_count: u64,
    /// Exact sum of bin total counts (guaranteed equal to `source_total_count`).
    pub bin_total_count: u64,
}

/// One frame inside a temporally aligned multi-snapshot series.
#[derive(Debug, Clone, Serialize)]
pub struct AlignedTemporalFrame {
    /// Zero-based snapshot index in input order.
    pub snapshot_index: usize,
    /// Source input SHA-256 from the underlying summary.
    pub input_sha256: String,
    /// Scene contract populated with shared `alignment` and `timeline`.
    pub scene: EvidenceSceneContract,
    /// Deterministic `(year, x_px)` coordinate pairs shared across frames.
    pub year_x_positions: Vec<(i32, usize)>,
    /// Self-contained static SVG scaled to the shared temporal x-axis and y-ceiling.
    pub svg: String,
}

/// Multi-snapshot temporal sequence sharing coordinates and y-scale ceiling.
#[derive(Debug, Clone, Serialize)]
pub struct AlignedTemporalSeries {
    /// Earliest year across all snapshots.
    pub shared_min_year: i32,
    /// Latest year across all snapshots.
    pub shared_max_year: i32,
    /// Maximum annual count across all snapshots (shared y ceiling).
    pub shared_max_count: u64,
    /// Canonical alignment method revision shared by every frame.
    pub alignment: Revision,
    /// Ordered scene revisions across all snapshots.
    pub timeline: Vec<Revision>,
    /// Rendered frames in input order.
    pub frames: Vec<AlignedTemporalFrame>,
}

fn verify_summary_basic(summary: &PublicationSummary) -> Result<u64, SceneError> {
    if summary.schema_version != RESULT_SCHEMA
        || summary.input_sha256.len() != 64
        || !summary
            .input_sha256
            .bytes()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
        || summary.undated > summary.record_count
    {
        return Err(SceneError::InconsistentTable);
    }
    if summary.annual.iter().any(|row| row.count > SAFE_JS_INTEGER) {
        return Err(SceneError::Precision);
    }
    let mut previous = None;
    let mut total = 0_u128;
    for row in &summary.annual {
        if previous.is_some_and(|year| row.year <= year) {
            return Err(SceneError::InconsistentTable);
        }
        previous = Some(row.year);
        total = total
            .checked_add(u128::from(row.count))
            .ok_or(SceneError::InconsistentTable)?;
    }
    if total != u128::from(summary.record_count - summary.undated) {
        return Err(SceneError::InconsistentTable);
    }
    u64::try_from(total).map_err(|_| SceneError::Precision)
}

fn uncertainty_kind_label(kind: &UncertaintyKind) -> &'static str {
    match kind {
        UncertaintyKind::Statistical => "statistical",
        UncertaintyKind::SourceCoverage => "source_coverage",
        UncertaintyKind::EntityResolution => "entity_resolution",
        UncertaintyKind::Model => "model",
        UncertaintyKind::Layout => "layout",
    }
}

fn validate_uncertainty_layers(
    summary: &PublicationSummary,
    layers: &[UncertaintyBand],
) -> Result<(), SceneError> {
    let valid_years: BTreeSet<String> = summary.annual.iter().map(|r| r.year.to_string()).collect();
    for band in layers {
        if !band.lower.is_finite()
            || !band.point.is_finite()
            || !band.upper.is_finite()
            || band.lower > band.point
            || band.point > band.upper
            || band.basis.trim().is_empty()
            || !valid_years.contains(&band.row_key)
        {
            return Err(SceneError::InconsistentTable);
        }
    }
    Ok(())
}

/// Build an LOD-binned annual scene with exact membership conservation and distinct uncertainty layers.
///
/// # Errors
/// Rejects denied exports, invalid `max_bins`, inconsistent tables, browser-unsafe
/// integer counts, malformed uncertainty intervals, and serialization errors.
#[allow(
    clippy::cast_precision_loss,
    clippy::too_many_lines,
    reason = "counts are validated <= 2^53-1; linear pipeline keeps LOD assembly readable"
)]
pub fn build_lod_annual_scene(
    summary: &PublicationSummary,
    max_bins: usize,
    uncertainty_layers: &[UncertaintyBand],
    approval: ExportApproval,
) -> Result<LodAnnualScene, SceneError> {
    check_approval(approval)?;
    if max_bins == 0 || max_bins > 512 {
        return Err(SceneError::TooManyMarks);
    }
    let source_total_count = verify_summary_basic(summary)?;
    validate_uncertainty_layers(summary, uncertainty_layers)?;

    let table = table_revision(summary)?;
    let bin_width = if summary.annual.is_empty() {
        1
    } else {
        summary.annual.len().div_ceil(max_bins)
    };

    let mut bins = Vec::new();
    let mut bin_sum = 0_u128;
    for chunk in summary.annual.chunks(bin_width) {
        let start_year = chunk[0].year;
        let end_year = chunk[chunk.len() - 1].year;
        let mut total_128 = 0_u128;
        let mut member_years = Vec::with_capacity(chunk.len());
        let mut member_counts = Vec::with_capacity(chunk.len());
        for row in chunk {
            total_128 = total_128
                .checked_add(u128::from(row.count))
                .ok_or(SceneError::Precision)?;
            member_years.push(row.year);
            member_counts.push(row.count);
        }
        let total_count = u64::try_from(total_128).map_err(|_| SceneError::Precision)?;
        if total_count > SAFE_JS_INTEGER {
            return Err(SceneError::Precision);
        }
        bin_sum = bin_sum
            .checked_add(total_128)
            .ok_or(SceneError::Precision)?;
        let bin_id = format!("bin:{start_year}-{end_year}");
        let membership_sha256 = hash_canonical(&json!({
            "bin_id": bin_id,
            "member_years": member_years,
            "member_counts": member_counts,
            "total_count": total_count
        }))?;
        bins.push(LodBinMembership {
            bin_id,
            start_year,
            end_year,
            total_count,
            member_years,
            member_counts,
            membership_sha256,
        });
    }
    let bin_total_count = u64::try_from(bin_sum).map_err(|_| SceneError::Precision)?;
    if bin_total_count != source_total_count {
        return Err(SceneError::InconsistentTable);
    }

    let lod_revision = revision(
        "citelattice:annual-lod-bins",
        "1.0.0",
        hash_canonical(&json!({
            "max_bins": max_bins,
            "bin_width": bin_width,
            "source_total_count": source_total_count,
            "bin_total_count": bin_total_count,
            "bins": bins
        }))?,
    );
    let transform = revision(
        "citelattice:annual-lod-layout",
        "1.0.0",
        sha256(b"citelattice annual LOD ceil-balanced binning v1"),
    );

    let mut marks = Vec::with_capacity(bins.len());
    for bin in &bins {
        let row_keys: Vec<String> = bin.member_years.iter().map(ToString::to_string).collect();
        let row_set: BTreeSet<&str> = row_keys.iter().map(String::as_str).collect();
        let mut kinds = vec![UncertaintyKind::SourceCoverage];
        for band in uncertainty_layers {
            if row_set.contains(band.row_key.as_str()) && !kinds.contains(&band.kind) {
                kinds.push(band.kind.clone());
            }
        }
        let membership_rev = revision(&bin.bin_id, "1.0.0", bin.membership_sha256.clone());
        marks.push(EvidenceMark {
            id: bin.bin_id.clone(),
            table: table.clone(),
            row_keys,
            membership: Some(membership_rev),
            transform: transform.clone(),
            value: Some(bin.total_count as f64),
            uncertainty: kinds,
        });
    }

    let policy = revision(
        "citelattice:caller-declared-export-approval",
        "1.0.0",
        sha256(b"caller declares allowed; not independently verified"),
    );
    let scene_revision = revision(
        "citelattice:annual-lod-scene",
        "1.0.0",
        hash_canonical(&json!({
            "table": table,
            "level_of_detail": lod_revision,
            "marks": marks,
            "uncertainty_layers": uncertainty_layers
        }))?,
    );
    let scene = EvidenceSceneContract {
        scene: scene_revision.clone(),
        grammar: "citelattice.annual-lod.v1".to_owned(),
        tables: vec![table.clone()],
        marks,
        timeline: Vec::new(),
        alignment: None,
        level_of_detail: Some(lod_revision),
        accessible_data: table,
        disclosure_policy: policy,
    };

    let largest = bins.iter().map(|b| b.total_count).max().unwrap_or(1).max(1);
    let width = 640_usize.max(80 + bins.len() * 52);
    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {width} 400\" role=\"img\" aria-label=\"LOD annual publication counts\"><title>LOD Annual Publication Counts</title>"
    );
    for (idx, bin) in bins.iter().enumerate() {
        let x = 30 + idx * 52;
        let height = u64::try_from(u128::from(bin.total_count) * 280 / u128::from(largest))
            .map_err(|_| SceneError::Encoding)?;
        let y = 330_u64.saturating_sub(height);
        let member_attr = bin
            .member_years
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(",");
        let _ = write!(
            svg,
            "<rect data-bin-id=\"{}\" data-member-years=\"{}\" x=\"{x}\" y=\"{y}\" width=\"38\" height=\"{height}\" fill=\"#3b5b7d\"/><text x=\"{x}\" y=\"350\" font-size=\"8\">{}-{}</text><text x=\"{x}\" y=\"{}\" font-size=\"9\">{}</text>",
            xml_escape(&bin.bin_id),
            xml_escape(&member_attr),
            bin.start_year,
            bin.end_year,
            y.saturating_sub(5),
            bin.total_count
        );
    }
    svg.push_str("</svg>");

    let mut layers = vec![json!({
        "name": "lod_bars",
        "data": {
            "values": bins.iter().map(|b| json!({
                "bin_id": b.bin_id,
                "start_year": b.start_year,
                "end_year": b.end_year,
                "total_count": b.total_count,
                "membership_sha256": b.membership_sha256
            })).collect::<Vec<_>>()
        },
        "mark": "bar",
        "encoding": {
            "x": {"field": "bin_id", "type": "ordinal"},
            "y": {"field": "total_count", "type": "quantitative"}
        }
    })];

    let mut distinct_kinds: Vec<&str> = Vec::new();
    for band in uncertainty_layers {
        let label = uncertainty_kind_label(&band.kind);
        if !distinct_kinds.contains(&label) {
            distinct_kinds.push(label);
        }
    }
    for label in distinct_kinds {
        let values: Vec<Value> = uncertainty_layers
            .iter()
            .filter(|b| uncertainty_kind_label(&b.kind) == label)
            .map(|b| {
                json!({
                    "row_key": b.row_key,
                    "kind": label,
                    "lower": b.lower,
                    "point": b.point,
                    "upper": b.upper,
                    "basis": b.basis
                })
            })
            .collect();
        layers.push(json!({
            "name": format!("uncertainty_{label}"),
            "data": {"values": values},
            "mark": "rule",
            "encoding": {
                "x": {"field": "row_key", "type": "ordinal"},
                "y": {"field": "lower", "type": "quantitative"},
                "y2": {"field": "upper"}
            }
        }));
    }

    let vega_lite = json!({
        "$schema": "https://vega.github.io/schema/vega-lite/v5.json",
        "description": "LOD-binned annual publication counts with distinct epistemic uncertainty layers.",
        "layer": layers,
        "usermeta": {
            "source_total_count": source_total_count,
            "bin_total_count": bin_total_count,
            "scene_sha256": scene_revision.sha256
        }
    });

    let receipt = RenderReceiptContract {
        scene: scene_revision,
        renderer: revision(
            "citelattice:static-svg-lod-bars",
            "1.0.0",
            sha256(b"citelattice no-network static LOD SVG rendering v1"),
        ),
        output: revision("annual-lod.svg", "1.0.0", sha256(svg.as_bytes())),
        reproducibility: "deterministic-integer-lod-v1; self-check only".to_owned(),
        geometry_check: revision(
            "citelattice:annual-lod-conservation-selfcheck",
            "1.0.0",
            hash_canonical(&bins)?,
        ),
        disclosure_check: revision(
            "citelattice:annual-lod-numeric-only-selfcheck",
            "1.0.0",
            sha256(b"numeric labels and membership digests only; caller export approval"),
        ),
    };

    Ok(LodAnnualScene {
        scene,
        bins,
        uncertainty_layers: uncertainty_layers.to_vec(),
        vega_lite,
        svg,
        receipt,
        source_total_count,
        bin_total_count,
    })
}

/// Build temporally aligned annual frames sharing x-axis slots and y-axis ceiling.
///
/// # Errors
/// Rejects denied exports, empty snapshot lists, inconsistent or browser-unsafe
/// tables, or spans exceeding `limits.max_bars.min(512)` distinct x slots.
#[allow(
    clippy::cast_precision_loss,
    clippy::too_many_lines,
    reason = "counts are validated <= 2^53-1; linear pipeline keeps alignment assembly readable"
)]
pub fn build_aligned_temporal_series(
    snapshots: &[&PublicationSummary],
    approval: ExportApproval,
    limits: SceneLimits,
) -> Result<AlignedTemporalSeries, SceneError> {
    check_approval(approval)?;
    if snapshots.is_empty() {
        return Err(SceneError::InconsistentTable);
    }
    let mut min_year: Option<i32> = None;
    let mut max_year: Option<i32> = None;
    let mut shared_max_count = 0_u64;
    for snap in snapshots {
        verify_summary_basic(snap)?;
        for row in &snap.annual {
            min_year = Some(min_year.map_or(row.year, |m| m.min(row.year)));
            max_year = Some(max_year.map_or(row.year, |m| m.max(row.year)));
            shared_max_count = shared_max_count.max(row.count);
        }
    }
    let (Some(shared_min_year), Some(shared_max_year)) = (min_year, max_year) else {
        return Err(SceneError::InconsistentTable);
    };
    let span = i64::from(shared_max_year) - i64::from(shared_min_year) + 1;
    let max_slots = i64::try_from(limits.max_bars.min(512)).unwrap_or(512);
    if span <= 0 || span > max_slots {
        return Err(SceneError::TooManyMarks);
    }
    let span_usize = usize::try_from(span).map_err(|_| SceneError::TooManyMarks)?;
    let width = 640_usize.max(80 + span_usize * 37);
    let y_ceiling = shared_max_count.max(1);

    let alignment = revision(
        "citelattice:shared-temporal-axis",
        "1.0.0",
        hash_canonical(&json!({
            "shared_min_year": shared_min_year,
            "shared_max_year": shared_max_year,
            "shared_max_count": shared_max_count,
            "x_step_px": 37,
            "snapshot_count": snapshots.len()
        }))?,
    );
    let transform = revision(
        "citelattice:aligned-annual-bar-layout",
        "1.0.0",
        sha256(b"citelattice aligned annual bar layout v1: shared x/y axes"),
    );
    let policy = revision(
        "citelattice:caller-declared-export-approval",
        "1.0.0",
        sha256(b"caller declares allowed; not independently verified"),
    );

    let mut timeline = Vec::with_capacity(snapshots.len());
    let mut partial = Vec::with_capacity(snapshots.len());
    for (idx, snap) in snapshots.iter().enumerate() {
        let table = table_revision(snap)?;
        let marks: Vec<EvidenceMark> = snap
            .annual
            .iter()
            .map(|row| EvidenceMark {
                id: format!("frame:{idx}:year:{}", row.year),
                table: table.clone(),
                row_keys: vec![row.year.to_string()],
                membership: None,
                transform: transform.clone(),
                value: Some(row.count as f64),
                uncertainty: vec![UncertaintyKind::SourceCoverage],
            })
            .collect();
        let scene_rev = revision(
            &format!("citelattice:aligned-frame:{idx}"),
            "1.0.0",
            hash_canonical(&json!({
                "frame": idx,
                "table": table,
                "alignment": alignment,
                "marks": marks
            }))?,
        );
        timeline.push(scene_rev.clone());
        partial.push((
            idx,
            snap.input_sha256.clone(),
            table,
            marks,
            scene_rev,
            &snap.annual,
        ));
    }

    let mut frames = Vec::with_capacity(partial.len());
    for (idx, input_sha256, table, marks, scene_rev, annual) in partial {
        let (year_x_positions, svg) =
            render_aligned_svg(annual, shared_min_year, width, y_ceiling)?;
        let scene = EvidenceSceneContract {
            scene: scene_rev,
            grammar: "citelattice.aligned-annual.v1".to_owned(),
            tables: vec![table.clone()],
            marks,
            timeline: timeline.clone(),
            alignment: Some(alignment.clone()),
            level_of_detail: None,
            accessible_data: table,
            disclosure_policy: policy.clone(),
        };
        frames.push(AlignedTemporalFrame {
            snapshot_index: idx,
            input_sha256,
            scene,
            year_x_positions,
            svg,
        });
    }

    Ok(AlignedTemporalSeries {
        shared_min_year,
        shared_max_year,
        shared_max_count,
        alignment,
        timeline,
        frames,
    })
}

fn render_aligned_svg(
    annual: &[AnnualCount],
    shared_min_year: i32,
    width: usize,
    y_ceiling: u64,
) -> Result<(Vec<(i32, usize)>, String), SceneError> {
    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {width} 400\" role=\"img\" aria-label=\"Aligned annual publication counts\"><title>Aligned Annual Publication Counts</title>"
    );
    let mut positions = Vec::with_capacity(annual.len());
    for row in annual {
        let offset = usize::try_from(i64::from(row.year) - i64::from(shared_min_year))
            .map_err(|_| SceneError::Encoding)?;
        let x = 30 + offset * 37;
        let height = u64::try_from(u128::from(row.count) * 280 / u128::from(y_ceiling))
            .map_err(|_| SceneError::Encoding)?;
        let y = 330_u64.saturating_sub(height);
        let _ = write!(
            svg,
            "<rect data-row-key=\"{}\" x=\"{x}\" y=\"{y}\" width=\"26\" height=\"{height}\" fill=\"#465f82\"/>",
            row.year
        );
        positions.push((row.year, x));
    }
    svg.push_str("</svg>");
    Ok((positions, svg))
}

/// Build an offline ranked horizontal bar chart scene (covers ranked bars, top refs, word counts, treemap summaries).
///
/// # Errors
/// Returns [`SceneError::Denied`] when export is not authorised.
#[allow(clippy::cast_precision_loss)]
pub fn build_ranked_bars_scene(
    title: &str,
    items: &[(String, u64)],
    approval: ExportApproval,
) -> Result<GenericScene, SceneError> {
    check_approval(approval)?;
    let max_val = items.iter().map(|(_, v)| *v).max().unwrap_or(1).max(1) as f64;
    let height = 80_usize.max(60 + items.len() * 28);
    let safe_title = xml_escape(title);
    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 640 {height}\" role=\"img\" aria-label=\"{safe_title}\"><title>{safe_title}</title>"
    );
    let mut data = Vec::with_capacity(items.len());
    for (i, (label, count)) in items.iter().enumerate() {
        let y = 40 + i * 28;
        let w = (*count as f64 / max_val) * 380.0;
        let safe_label = xml_escape(label);
        let _ = write!(
            svg,
            "<g data-row-key=\"{safe_label}\"><text x=\"12\" y=\"{}\" font-size=\"11\">{safe_label}</text><rect x=\"180\" y=\"{y}\" width=\"{w:.2}\" height=\"18\" fill=\"#2a6f97\"/><text x=\"{:.2}\" y=\"{}\" font-size=\"10\">{count}</text></g>",
            y + 13,
            186.0 + w,
            y + 13
        );
        data.push(json!({"label": label, "count": count}));
    }
    svg.push_str("</svg>");
    let vega_lite = json!({
        "$schema": "https://vega.github.io/schema/vega-lite/v5.json",
        "title": title,
        "data": {"values": data},
        "mark": "bar",
        "encoding": {
            "y": {"field": "label", "type": "nominal", "sort": "-x"},
            "x": {"field": "count", "type": "quantitative"}
        }
    });
    Ok(wrap_scene("ranked_bars", svg, vega_lite))
}

/// Build an offline 2D scatter projection scene (covers document projections, embeddings, portfolio quadrants).
///
/// # Errors
/// Returns [`SceneError::Denied`] when export is not authorised.
pub fn build_scatter_projection_scene(
    title: &str,
    points: &[(String, f64, f64, String)],
    approval: ExportApproval,
) -> Result<GenericScene, SceneError> {
    check_approval(approval)?;
    let (mut min_x, mut max_x) = (f64::INFINITY, f64::NEG_INFINITY);
    let (mut min_y, mut max_y) = (f64::INFINITY, f64::NEG_INFINITY);
    for (_, x, y, _) in points {
        if x.is_finite() && y.is_finite() {
            min_x = min_x.min(*x);
            max_x = max_x.max(*x);
            min_y = min_y.min(*y);
            max_y = max_y.max(*y);
        }
    }
    if !min_x.is_finite() {
        min_x = 0.0;
        max_x = 1.0;
        min_y = 0.0;
        max_y = 1.0;
    }
    let span_x = (max_x - min_x).max(1e-9);
    let span_y = (max_y - min_y).max(1e-9);
    let safe_title = xml_escape(title);
    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 640 400\" role=\"img\" aria-label=\"{safe_title}\"><title>{safe_title}</title>"
    );
    let mut data = Vec::with_capacity(points.len());
    for (label, x, y, group) in points {
        if !x.is_finite() || !y.is_finite() {
            continue;
        }
        let sx = 50.0 + ((*x - min_x) / span_x) * 540.0;
        let sy = 350.0 - ((*y - min_y) / span_y) * 300.0;
        let safe_label = xml_escape(label);
        let safe_group = xml_escape(group);
        let _ = write!(
            svg,
            "<circle data-row-key=\"{safe_label}\" data-group=\"{safe_group}\" cx=\"{sx:.2}\" cy=\"{sy:.2}\" r=\"5\" fill=\"#2a9d8f\"><title>{safe_label} ({safe_group})</title></circle>"
        );
        data.push(json!({"label": label, "x": x, "y": y, "group": group}));
    }
    svg.push_str("</svg>");
    let vega_lite = json!({
        "$schema": "https://vega.github.io/schema/vega-lite/v5.json",
        "title": title,
        "data": {"values": data},
        "mark": "point",
        "encoding": {
            "x": {"field": "x", "type": "quantitative"},
            "y": {"field": "y", "type": "quantitative"},
            "color": {"field": "group", "type": "nominal"}
        }
    });
    Ok(wrap_scene("scatter_projection", svg, vega_lite))
}

/// One row of a three-column Sankey (`left -> middle -> right`, `bibliometrix::threeFieldsPlot`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ThreeFieldFlow {
    /// Left column label (e.g. institution).
    pub left: String,
    /// Middle column label (e.g. keyword/theme).
    pub middle: String,
    /// Right column label (e.g. source/journal).
    pub right: String,
    /// Positive flow weight.
    pub weight: u64,
}

/// Build an XML-escaped three-fields Sankey scene (`left -> middle -> right`).
///
/// # Errors
/// Returns [`SceneError::Denied`] when export is not authorised.
pub fn build_three_fields_sankey_scene(
    title: &str,
    flows: &[ThreeFieldFlow],
    approval: ExportApproval,
) -> Result<GenericScene, SceneError> {
    check_approval(approval)?;
    let height = 100_usize.max(60 + flows.len() * 26);
    let safe_title = xml_escape(title);
    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 720 {height}\" role=\"img\" aria-label=\"{safe_title}\"><title>{safe_title}</title>"
    );
    let mut data = Vec::with_capacity(flows.len());
    for (i, f) in flows.iter().enumerate() {
        let y = 44 + i * 26;
        let sl = xml_escape(&f.left);
        let sm = xml_escape(&f.middle);
        let sr = xml_escape(&f.right);
        let sw = (f.weight.clamp(1, 10)) as usize;
        let _ = write!(
            svg,
            "<g data-row-key=\"{sl}-&gt;{sm}-&gt;{sr}\"><line x1=\"180\" y1=\"{y}\" x2=\"340\" y2=\"{y}\" stroke=\"#2a6f97\" stroke-width=\"{sw}\" opacity=\"0.65\"/><line x1=\"380\" y1=\"{y}\" x2=\"540\" y2=\"{y}\" stroke=\"#2a9d8f\" stroke-width=\"{sw}\" opacity=\"0.65\"/><text x=\"12\" y=\"{}\" font-size=\"10\">{sl}</text><text x=\"360\" y=\"{}\" font-size=\"10\" text-anchor=\"middle\">{sm}</text><text x=\"550\" y=\"{}\" font-size=\"10\">{sr}</text></g>",
            y + 3,
            y + 3,
            y + 3
        );
        data.push(
            json!({"left": f.left, "middle": f.middle, "right": f.right, "weight": f.weight}),
        );
    }
    svg.push_str("</svg>");
    let vega_lite = json!({
        "$schema": "https://vega.github.io/schema/vega-lite/v5.json",
        "title": title,
        "data": {"values": data},
        "mark": "rule",
        "encoding": {
            "y": {"field": "middle", "type": "nominal"},
            "size": {"field": "weight", "type": "quantitative"}
        }
    });
    Ok(wrap_scene("three_fields_sankey", svg, vega_lite))
}
