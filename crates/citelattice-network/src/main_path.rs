//! Exact SPC, SPLC and SPNP main-path traversal weights and historiograph builder.
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use serde::{Deserialize, Serialize};

use crate::DirectedCitation;

/// Traversal weight scheme for main-path analysis on directed citation DAGs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TraversalMetric {
    /// Search Path Count: paths from any source to any sink through edge `(u, v)`.
    Spc,
    /// Search Path Link Count: paths from any node to any sink starting with `(u, v)`.
    Splc,
    /// Search Path Node Pair: paths through `(u, v)` between all reachable `(s, t)` pairs.
    Spnp,
}

/// Directed citation edge annotated with its traversal weight.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WeightedCitationEdge {
    /// Citing (or newer) paper ID.
    pub from: String,
    /// Cited (or older) paper ID.
    pub to: String,
    /// Exact integer traversal weight.
    pub weight: u128,
}

/// Extracted global main path from a directed citation DAG.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MainPathResult {
    /// Traversal scheme used.
    pub metric: TraversalMetric,
    /// Ordered sequence of nodes along the global main path.
    pub path_nodes: Vec<String>,
    /// Ordered edges along the global main path.
    pub path_edges: Vec<WeightedCitationEdge>,
    /// All edges with computed traversal weights.
    pub all_edges: Vec<WeightedCitationEdge>,
}

/// Chronological citation backbone node.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoriographNode {
    /// Paper identifier.
    pub paper_id: String,
    /// Reported publication year.
    pub year: i32,
    /// Local in-degree within the supplied citation graph.
    pub local_citations: u64,
}

/// Chronological historiograph linking dated local publications.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Historiograph {
    /// Nodes ordered by `(year, paper_id)`.
    pub nodes: Vec<HistoriographNode>,
    /// Directed citation edges among nodes in the historiograph.
    pub edges: Vec<DirectedCitation>,
}

/// Errors returned by DAG traversal algorithms.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MainPathError {
    /// The supplied citation graph contains a cycle and cannot be topologically ordered.
    #[error("citation graph contains a cycle")]
    CycleDetected,
}

fn topo_order(
    nodes: &[String],
    out_edges: &[Vec<usize>],
    in_deg: &[usize],
) -> Result<Vec<usize>, MainPathError> {
    let mut deg = in_deg.to_vec();
    let mut q: VecDeque<usize> = (0..nodes.len()).filter(|&i| deg[i] == 0).collect();
    let mut order = Vec::with_capacity(nodes.len());
    while let Some(u) = q.pop_front() {
        order.push(u);
        for &v in &out_edges[u] {
            deg[v] -= 1;
            if deg[v] == 0 {
                q.push_back(v);
            }
        }
    }
    if order.len() != nodes.len() {
        return Err(MainPathError::CycleDetected);
    }
    Ok(order)
}

fn compute_traversal_weights(
    ordered: &[String],
    out_edges: &[Vec<usize>],
    in_edges: &[Vec<usize>],
    seen_edges: &BTreeSet<(usize, usize)>,
    topo: &[usize],
    metric: TraversalMetric,
) -> (BTreeMap<(usize, usize), u128>, Vec<WeightedCitationEdge>) {
    let n = ordered.len();
    let mut n_minus = vec![0_u128; n];
    for &u in topo {
        let is_source = in_edges[u].is_empty();
        n_minus[u] = match metric {
            TraversalMetric::Spc => {
                if is_source {
                    1
                } else {
                    in_edges[u].iter().map(|&p| n_minus[p]).sum()
                }
            }
            TraversalMetric::Splc | TraversalMetric::Spnp => {
                1_u128 + in_edges[u].iter().map(|&p| n_minus[p]).sum::<u128>()
            }
        };
    }

    let mut n_plus = vec![0_u128; n];
    for &v in topo.iter().rev() {
        let is_sink = out_edges[v].is_empty();
        n_plus[v] = match metric {
            TraversalMetric::Spc | TraversalMetric::Splc => {
                if is_sink {
                    1
                } else {
                    out_edges[v].iter().map(|&c| n_plus[c]).sum()
                }
            }
            TraversalMetric::Spnp => 1_u128 + out_edges[v].iter().map(|&c| n_plus[c]).sum::<u128>(),
        };
    }

    let mut weighted_map = BTreeMap::<(usize, usize), u128>::new();
    let mut all_edges = Vec::with_capacity(seen_edges.len());
    for &(u, v) in seen_edges {
        let w = n_minus[u].saturating_mul(n_plus[v]);
        weighted_map.insert((u, v), w);
        all_edges.push(WeightedCitationEdge {
            from: ordered[u].clone(),
            to: ordered[v].clone(),
            weight: w,
        });
    }
    (weighted_map, all_edges)
}

/// Compute exact SPC, SPLC or SPNP weights and extract the global forward main path.
///
/// # Errors
/// Returns [`MainPathError::CycleDetected`] if the directed graph contains a cycle.
pub fn extract_main_path(
    edges: &[DirectedCitation],
    metric: TraversalMetric,
) -> Result<MainPathResult, MainPathError> {
    let mut labels = BTreeSet::<String>::new();
    for e in edges {
        labels.insert(e.citing.clone());
        labels.insert(e.cited.clone());
    }
    let ordered: Vec<String> = labels.into_iter().collect();
    let n = ordered.len();
    let idx: BTreeMap<&str, usize> = ordered
        .iter()
        .enumerate()
        .map(|(i, s)| (s.as_str(), i))
        .collect();
    let mut out_edges = vec![Vec::<usize>::new(); n];
    let mut in_edges = vec![Vec::<usize>::new(); n];
    let mut in_deg = vec![0_usize; n];
    let mut seen_edges = BTreeSet::<(usize, usize)>::new();
    for e in edges {
        let u = idx[e.citing.as_str()];
        let v = idx[e.cited.as_str()];
        if seen_edges.insert((u, v)) {
            out_edges[u].push(v);
            in_edges[v].push(u);
            in_deg[v] += 1;
        }
    }
    let topo = topo_order(&ordered, &out_edges, &in_deg)?;
    let (weighted_map, all_edges) =
        compute_traversal_weights(&ordered, &out_edges, &in_edges, &seen_edges, &topo, metric);

    let mut path_nodes = Vec::new();
    let mut path_edges = Vec::new();
    if let Some((&(start_u, start_v), &start_w)) = weighted_map
        .iter()
        .filter(|&(&(u, _), _)| in_edges[u].is_empty())
        .max_by(|a, b| a.1.cmp(b.1).then_with(|| b.0.cmp(a.0)))
        .or_else(|| {
            weighted_map
                .iter()
                .max_by(|a, b| a.1.cmp(b.1).then_with(|| b.0.cmp(a.0)))
        })
    {
        path_nodes.push(ordered[start_u].clone());
        path_nodes.push(ordered[start_v].clone());
        path_edges.push(WeightedCitationEdge {
            from: ordered[start_u].clone(),
            to: ordered[start_v].clone(),
            weight: start_w,
        });
        let mut cur = start_v;
        while let Some((next, w)) = out_edges[cur]
            .iter()
            .filter_map(|&cand| weighted_map.get(&(cur, cand)).map(|&w| (cand, w)))
            .max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(&a.0)))
        {
            path_nodes.push(ordered[next].clone());
            path_edges.push(WeightedCitationEdge {
                from: ordered[cur].clone(),
                to: ordered[next].clone(),
                weight: w,
            });
            cur = next;
        }
    }

    Ok(MainPathResult {
        metric,
        path_nodes,
        path_edges,
        all_edges,
    })
}

/// Build a chronological historiograph keeping the top `max_nodes` locally cited dated works.
#[must_use]
pub fn build_historiograph(
    paper_years: &BTreeMap<String, i32>,
    edges: &[DirectedCitation],
    max_nodes: usize,
) -> Historiograph {
    let mut in_deg = BTreeMap::<String, u64>::new();
    for id in paper_years.keys() {
        in_deg.insert(id.clone(), 0);
    }
    for e in edges {
        if paper_years.contains_key(&e.citing)
            && let Some(c) = in_deg.get_mut(&e.cited)
        {
            *c += 1;
        }
    }
    let mut ranked: Vec<(String, i32, u64)> = paper_years
        .iter()
        .map(|(id, &y)| (id.clone(), y, in_deg.get(id).copied().unwrap_or(0)))
        .collect();
    ranked.sort_by(|a, b| {
        b.2.cmp(&a.2)
            .then_with(|| a.1.cmp(&b.1))
            .then_with(|| a.0.cmp(&b.0))
    });
    ranked.truncate(max_nodes);
    let kept: BTreeSet<String> = ranked.iter().map(|r| r.0.clone()).collect();
    let mut nodes: Vec<HistoriographNode> = ranked
        .into_iter()
        .map(|(paper_id, year, local_citations)| HistoriographNode {
            paper_id,
            year,
            local_citations,
        })
        .collect();
    nodes.sort_by(|a, b| {
        a.year
            .cmp(&b.year)
            .then_with(|| a.paper_id.cmp(&b.paper_id))
    });
    let kept_edges = edges
        .iter()
        .filter(|e| kept.contains(&e.citing) && kept.contains(&e.cited))
        .cloned()
        .collect();
    Historiograph {
        nodes,
        edges: kept_edges,
    }
}
