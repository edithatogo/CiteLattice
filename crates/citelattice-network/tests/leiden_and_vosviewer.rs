//! Integration tests for Leiden community detection and canonical `VOSviewer` JSON export.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use citelattice_network::centrality::{UndirectedEdge, detect_communities_leiden};
use citelattice_network::exchange::to_vosviewer_json;
use serde_json::Value;

fn edge(a: &str, b: &str, weight: f64) -> UndirectedEdge {
    UndirectedEdge {
        a: a.to_owned(),
        b: b.to_owned(),
        weight,
    }
}

#[test]
fn leiden_produces_connected_communities_and_separates_cliques() {
    let nodes: Vec<String> = ["a", "b", "c", "x", "y", "z"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    let edges = vec![
        edge("a", "b", 5.0),
        edge("b", "c", 5.0),
        edge("a", "c", 5.0),
        edge("x", "y", 5.0),
        edge("y", "z", 5.0),
        edge("x", "z", 5.0),
        edge("c", "x", 0.1),
    ];
    let part = detect_communities_leiden(&nodes, &edges, 1.0, 20);
    assert_eq!(part.community_count, 2);
    assert_eq!(part.assignments["a"], part.assignments["b"]);
    assert_eq!(part.assignments["x"], part.assignments["y"]);
    assert_ne!(part.assignments["a"], part.assignments["x"]);
    assert!(part.modularity > 0.3);

    // Every community must be internally connected.
    let mut adj = BTreeMap::<String, BTreeSet<String>>::new();
    for e in &edges {
        adj.entry(e.a.clone()).or_default().insert(e.b.clone());
        adj.entry(e.b.clone()).or_default().insert(e.a.clone());
    }
    for cid in 0..part.community_count {
        let members: BTreeSet<String> = part
            .assignments
            .iter()
            .filter(|&(_, &c)| c == cid)
            .map(|(n, _)| n.clone())
            .collect();
        let start = members.iter().next().expect("non-empty community").clone();
        let mut seen = BTreeSet::from([start.clone()]);
        let mut q = VecDeque::from([start]);
        while let Some(u) = q.pop_front() {
            for v in adj.get(&u).into_iter().flatten() {
                if members.contains(v) && seen.insert(v.clone()) {
                    q.push_back(v.clone());
                }
            }
        }
        assert_eq!(seen.len(), members.len());
    }
}

#[test]
fn vosviewer_json_has_1_based_ids_clusters_and_rejects_bad_weights() {
    let nodes = vec!["alpha".to_owned(), "beta".to_owned()];
    let edges = vec![edge("alpha", "beta", 2.5)];
    let mut clusters = BTreeMap::new();
    clusters.insert("alpha".to_owned(), 0);
    clusters.insert("beta".to_owned(), 1);

    let json_str = to_vosviewer_json(&nodes, &edges, Some(&clusters)).expect("valid export");
    let v: Value = serde_json::from_str(&json_str).expect("valid json");
    assert_eq!(v["network"]["items"][0]["id"], 1);
    assert_eq!(v["network"]["items"][1]["id"], 2);
    assert_eq!(v["network"]["items"][1]["cluster"], 2);
    assert_eq!(v["network"]["links"][0]["source_id"], 1);
    assert_eq!(v["network"]["links"][0]["target_id"], 2);

    assert!(to_vosviewer_json(&nodes, &[edge("alpha", "beta", 0.0)], None).is_err());
    assert!(to_vosviewer_json(&nodes, &[edge("alpha", "beta", f64::NAN)], None).is_err());
}
