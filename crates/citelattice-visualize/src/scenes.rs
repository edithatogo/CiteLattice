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
