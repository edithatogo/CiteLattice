//! Deterministic `GraphML`, GEXF 1.3 and JSON graph snapshot serializers.
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use serde_json::json;

use crate::NetworkError;
use crate::centrality::UndirectedEdge;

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

fn dense_nodes(
    nodes: &[String],
    edges: &[UndirectedEdge],
) -> (Vec<String>, BTreeMap<String, usize>) {
    let mut set: BTreeSet<String> = nodes.iter().cloned().collect();
    for e in edges {
        set.insert(e.a.clone());
        set.insert(e.b.clone());
    }
    let ordered: Vec<String> = set.into_iter().collect();
    let idx = ordered
        .iter()
        .enumerate()
        .map(|(i, s)| (s.clone(), i))
        .collect();
    (ordered, idx)
}

/// Export a weighted graph as XML-escaped `GraphML`.
#[must_use]
pub fn to_graphml(graph_id: &str, nodes: &[String], edges: &[UndirectedEdge]) -> String {
    let (ordered, idx) = dense_nodes(nodes, edges);
    let mut out = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<graphml xmlns=\"http://graphml.graphdrawing.org/xmlns\">\n  <key id=\"label\" for=\"node\" attr.name=\"label\" attr.type=\"string\"/>\n  <key id=\"weight\" for=\"edge\" attr.name=\"weight\" attr.type=\"double\"/>\n  <graph id=\"{}\" edgedefault=\"undirected\">\n",
        xml_escape(graph_id)
    );
    for (i, label) in ordered.iter().enumerate() {
        let _ = writeln!(
            out,
            "    <node id=\"n{i}\"><data key=\"label\">{}</data></node>",
            xml_escape(label)
        );
    }
    for (i, e) in edges.iter().enumerate() {
        let _ = writeln!(
            out,
            "    <edge id=\"e{i}\" source=\"n{}\" target=\"n{}\"><data key=\"weight\">{:.6}</data></edge>",
            idx[&e.a], idx[&e.b], e.weight
        );
    }
    out.push_str("  </graph>\n</graphml>\n");
    out
}

/// Export a weighted graph as XML-escaped GEXF 1.3.
#[must_use]
pub fn to_gexf(graph_id: &str, nodes: &[String], edges: &[UndirectedEdge]) -> String {
    let (ordered, idx) = dense_nodes(nodes, edges);
    let mut out = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<gexf xmlns=\"http://gexf.net/1.3\" version=\"1.3\">\n  <meta><creator>CiteLattice</creator><description>{}</description></meta>\n  <graph mode=\"static\" defaultedgetype=\"undirected\">\n    <nodes>\n",
        xml_escape(graph_id)
    );
    for (i, label) in ordered.iter().enumerate() {
        let _ = writeln!(
            out,
            "      <node id=\"{i}\" label=\"{}\"/>",
            xml_escape(label)
        );
    }
    out.push_str("    </nodes>\n    <edges>\n");
    for (i, e) in edges.iter().enumerate() {
        let _ = writeln!(
            out,
            "      <edge id=\"{i}\" source=\"{}\" target=\"{}\" weight=\"{:.6}\"/>",
            idx[&e.a], idx[&e.b], e.weight
        );
    }
    out.push_str("    </edges>\n  </graph>\n</gexf>\n");
    out
}

/// Export a deterministic JSON graph snapshot with a dense node dictionary.
#[must_use]
pub fn to_graph_json(graph_id: &str, nodes: &[String], edges: &[UndirectedEdge]) -> String {
    let (ordered, idx) = dense_nodes(nodes, edges);
    let val = json!({
        "schema_version": "org.citelattice.graph-snapshot.v1",
        "graph_id": graph_id,
        "nodes": ordered.iter().enumerate().map(|(i, label)| json!({"id": i, "label": label})).collect::<Vec<_>>(),
        "edges": edges.iter().map(|e| json!({"source": idx[&e.a], "target": idx[&e.b], "weight": e.weight})).collect::<Vec<_>>()
    });
    serde_json::to_string_pretty(&val).unwrap_or_else(|_| "{}".to_owned())
}

/// Export a weighted graph as canonical `VOSviewer` JSON (`network.items` + `network.links`).
///
/// # Errors
/// Returns [`NetworkError::InvalidIdentifier`] if any edge weight is non-finite or non-positive.
pub fn to_vosviewer_json(
    nodes: &[String],
    edges: &[UndirectedEdge],
    clusters: Option<&BTreeMap<String, usize>>,
) -> Result<String, NetworkError> {
    for e in edges {
        if !e.weight.is_finite() || e.weight <= 0.0 {
            return Err(NetworkError::InvalidIdentifier);
        }
    }
    let (ordered, idx) = dense_nodes(nodes, edges);
    let items: Vec<_> = ordered
        .iter()
        .enumerate()
        .map(|(i, label)| {
            let cluster = clusters.and_then(|m| m.get(label).copied()).unwrap_or(0) + 1;
            json!({
                "id": i + 1,
                "label": label,
                "cluster": cluster,
            })
        })
        .collect();
    let links: Vec<_> = edges
        .iter()
        .map(|e| {
            json!({
                "source_id": idx[&e.a] + 1,
                "target_id": idx[&e.b] + 1,
                "strength": e.weight,
            })
        })
        .collect();
    let payload = json!({
        "network": {
            "items": items,
            "links": links,
        }
    });
    serde_json::to_string_pretty(&payload).map_err(|_| NetworkError::InvalidIdentifier)
}
