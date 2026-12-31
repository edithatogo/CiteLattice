//! Integration tests for Track 03 scientometric network analytics and exchange.
use std::collections::BTreeMap;

use citelattice_network::DirectedCitation;
use citelattice_network::centrality::{
    UndirectedEdge, detect_communities, ego_network, graph_statistics, node_centralities,
};
use citelattice_network::cooccurrence::{SimilarityMetric, build_cooccurrence, similarity_weight};
use citelattice_network::exchange::{to_gexf, to_graph_json, to_graphml};
use citelattice_network::main_path::{
    MainPathError, TraversalMetric, build_historiograph, extract_main_path,
};

#[test]
fn similarity_metrics_match_exact_formulas() {
    let eps = 1e-12;
    assert!((similarity_weight(2, 4, 4, SimilarityMetric::SaltonCosine) - 0.5).abs() < eps);
    assert!((similarity_weight(2, 4, 4, SimilarityMetric::Jaccard) - (2.0 / 6.0)).abs() < eps);
    assert!(
        (similarity_weight(2, 4, 4, SimilarityMetric::AssociationStrength) - 0.125).abs() < eps
    );
    assert!((similarity_weight(2, 4, 4, SimilarityMetric::EquivalenceIndex) - 0.25).abs() < eps);
    assert!((similarity_weight(2, 2, 5, SimilarityMetric::InclusionIndex) - 1.0).abs() < eps);

    let docs = vec![
        vec!["a".to_owned(), "b".to_owned(), "a".to_owned()],
        vec!["a".to_owned(), "c".to_owned()],
    ];
    let net = build_cooccurrence("co_word", &docs, SimilarityMetric::Jaccard, 1, 100).expect("net");
    assert_eq!(net.nodes.len(), 3);
    assert_eq!(net.edges.len(), 2);
}

#[test]
fn brandes_pagerank_hits_and_communities_match_known_graphs() {
    // Path graph A - B - C: B has betweenness 1.0, endpoints have 0.0.
    let nodes = vec!["A".to_owned(), "B".to_owned(), "C".to_owned()];
    let edges = vec![
        UndirectedEdge {
            a: "A".to_owned(),
            b: "B".to_owned(),
            weight: 1.0,
        },
        UndirectedEdge {
            a: "B".to_owned(),
            b: "C".to_owned(),
            weight: 1.0,
        },
    ];
    let stats = graph_statistics(&nodes, &edges);
    assert_eq!(stats.node_count, 3);
    assert_eq!(stats.edge_count, 2);
    assert_eq!(stats.connected_components, 1);
    assert!((stats.transitivity - 0.0).abs() < 1e-12);

    let cent = node_centralities(&nodes, &edges, 0.85, 200);
    let b = cent.iter().find(|c| c.id == "B").expect("B");
    let a = cent.iter().find(|c| c.id == "A").expect("A");
    assert!((b.betweenness - 1.0).abs() < 1e-9);
    assert!((a.betweenness - 0.0).abs() < 1e-9);
    assert!(b.pagerank > a.pagerank);
    assert!(b.authority > a.authority);

    // Two triangles connected by a single bridge -> positive modularity, 2 communities.
    let mut bnodes: Vec<String> = (0..6).map(|i| format!("n{i}")).collect();
    bnodes.sort();
    let bedges = vec![
        UndirectedEdge {
            a: "n0".into(),
            b: "n1".into(),
            weight: 1.0,
        },
        UndirectedEdge {
            a: "n1".into(),
            b: "n2".into(),
            weight: 1.0,
        },
        UndirectedEdge {
            a: "n0".into(),
            b: "n2".into(),
            weight: 1.0,
        },
        UndirectedEdge {
            a: "n3".into(),
            b: "n4".into(),
            weight: 1.0,
        },
        UndirectedEdge {
            a: "n4".into(),
            b: "n5".into(),
            weight: 1.0,
        },
        UndirectedEdge {
            a: "n3".into(),
            b: "n5".into(),
            weight: 1.0,
        },
        UndirectedEdge {
            a: "n2".into(),
            b: "n3".into(),
            weight: 1.0,
        },
    ];
    let part = detect_communities(&bnodes, &bedges);
    assert_eq!(part.community_count, 2);
    assert!(part.modularity > 0.3);

    let ego = ego_network(&bnodes, &bedges, "n2", 1);
    assert_eq!(ego.nodes.len(), 4);
}

#[test]
fn main_path_weights_cycles_and_historiograph() {
    // Diamond DAG: p4 -> p2 -> p1, p4 -> p3 -> p1
    let dag = vec![
        DirectedCitation {
            citing: "p4".into(),
            cited: "p2".into(),
        },
        DirectedCitation {
            citing: "p4".into(),
            cited: "p3".into(),
        },
        DirectedCitation {
            citing: "p2".into(),
            cited: "p1".into(),
        },
        DirectedCitation {
            citing: "p3".into(),
            cited: "p1".into(),
        },
    ];
    let spc = extract_main_path(&dag, TraversalMetric::Spc).expect("spc");
    assert_eq!(spc.path_nodes.len(), 3);
    assert!(spc.all_edges.iter().all(|e| e.weight == 1));

    let link_count = extract_main_path(&dag, TraversalMetric::Splc).expect("splc");
    assert!(link_count.all_edges.iter().any(|e| e.weight == 2));

    let node_pair = extract_main_path(&dag, TraversalMetric::Spnp).expect("spnp");
    assert!(node_pair.all_edges.iter().any(|e| e.weight == 2));

    let cyclic = vec![
        DirectedCitation {
            citing: "a".into(),
            cited: "b".into(),
        },
        DirectedCitation {
            citing: "b".into(),
            cited: "a".into(),
        },
    ];
    assert_eq!(
        extract_main_path(&cyclic, TraversalMetric::Spc),
        Err(MainPathError::CycleDetected)
    );

    let years = BTreeMap::from([
        ("p1".into(), 2020),
        ("p2".into(), 2021),
        ("p3".into(), 2021),
        ("p4".into(), 2023),
    ]);
    let hist = build_historiograph(&years, &dag, 10);
    assert_eq!(hist.nodes.first().expect("first").paper_id, "p1");
    assert_eq!(hist.nodes.first().expect("first").local_citations, 2);
}

#[test]
fn graphml_gexf_and_json_escape_xml_safely() {
    let nodes = vec!["A & <B>".to_owned(), "C\"D".to_owned()];
    let edges = vec![UndirectedEdge {
        a: "A & <B>".to_owned(),
        b: "C\"D".to_owned(),
        weight: 0.75,
    }];
    let gml = to_graphml("test&id", &nodes, &edges);
    assert!(gml.contains("A &amp; &lt;B&gt;"));
    assert!(gml.contains("C&quot;D"));
    let gexf = to_gexf("test<id>", &nodes, &edges);
    assert!(gexf.contains("version=\"1.3\""));
    assert!(gexf.contains("test&lt;id&gt;"));
    let js: serde_json::Value =
        serde_json::from_str(&to_graph_json("g1", &nodes, &edges)).expect("valid json");
    assert_eq!(js["nodes"].as_array().expect("nodes").len(), 2);
}

#[test]
fn e08_known_answer_dag_and_igraph_triangle_tail_crosscheck() {
    let oracle_path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../verification/graphs/known-answer.json");
    let raw = std::fs::read_to_string(&oracle_path).expect("E08 known-answer.json must exist");
    let oracle: serde_json::Value = serde_json::from_str(&raw).expect("valid E08 JSON");

    // 1. Direct citation DAG SPC weights match Python exact oracle
    let edges_arr = oracle["direct_citation_dag"]["edges"]
        .as_array()
        .expect("dag edges");
    let dag: Vec<DirectedCitation> = edges_arr
        .iter()
        .map(|e| DirectedCitation {
            citing: e[0].as_u64().expect("u").to_string(),
            cited: e[1].as_u64().expect("v").to_string(),
        })
        .collect();
    let spc = extract_main_path(&dag, TraversalMetric::Spc).expect("spc");
    let expected_weights = oracle["direct_citation_dag"]["spc_weights"]
        .as_object()
        .expect("spc_weights");
    for edge in &spc.all_edges {
        let key = format!("{}->{}", edge.from, edge.to);
        let expected = u128::from(expected_weights[&key].as_u64().expect("expected weight"));
        assert_eq!(edge.weight, expected, "SPC mismatch on edge {key}");
    }

    // 2. Undirected triangle+tail (0-1, 1-2, 2-0, 2-3) matches R igraph 1.4.3 oracle
    let nodes: Vec<String> = vec!["1".into(), "2".into(), "3".into(), "4".into()];
    let edges = vec![
        UndirectedEdge {
            a: "1".into(),
            b: "2".into(),
            weight: 1.0,
        },
        UndirectedEdge {
            a: "2".into(),
            b: "3".into(),
            weight: 1.0,
        },
        UndirectedEdge {
            a: "3".into(),
            b: "1".into(),
            weight: 1.0,
        },
        UndirectedEdge {
            a: "3".into(),
            b: "4".into(),
            weight: 1.0,
        },
    ];
    let ig = &oracle["undirected_triangle_tail_igraph"];
    let stats = graph_statistics(&nodes, &edges);
    assert_eq!(
        stats.node_count as u64,
        ig["vertices"].as_u64().expect("vertices")
    );
    assert_eq!(
        stats.edge_count as u64,
        ig["edges"].as_u64().expect("edges")
    );
    assert!((stats.density - ig["density"].as_f64().expect("density")).abs() < 1e-6);

    let cent = node_centralities(&nodes, &edges, 0.85, 200);
    let pr_sum: f64 = cent.iter().map(|c| c.pagerank).sum();
    let ig_pr_sum: f64 = ig["pagerank"]
        .as_array()
        .expect("pr")
        .iter()
        .map(|v| v.as_f64().expect("f"))
        .sum();
    assert!((pr_sum - ig_pr_sum).abs() < 1e-5);
    let hub_vertex = cent.iter().find(|c| c.id == "3").expect("node 3");
    let ig_bt3 = ig["betweenness"][2].as_f64().expect("bt3");
    assert!((hub_vertex.betweenness - ig_bt3).abs() < 1e-6);
}
