//! Tests for evidence-linked extended SVG and Vega-Lite v5 scenes.
use citelattice_analysis::conceptual::{CallonQuadrant, EvolutionFlow, ThematicCluster};
use citelattice_analysis::indices::RpysRow;
use citelattice_ingest::ExportApproval;
use citelattice_network::centrality::UndirectedEdge;
use citelattice_visualize::SceneError;
use citelattice_visualize::scenes::{
    ThreeFieldFlow, build_bounds_scene, build_heatmap_scene, build_network_scene,
    build_ranked_bars_scene, build_rpys_scene, build_sankey_scene, build_scatter_projection_scene,
    build_thematic_map_scene, build_three_fields_sankey_scene,
};

#[test]
fn all_extended_scenes_render_escaped_and_respect_export_denial() {
    let rpys = vec![RpysRow {
        year: 2015,
        count: 5,
        deviation_from_median: 2.0,
    }];
    assert!(matches!(
        build_rpys_scene(&rpys, ExportApproval::Denied),
        Err(SceneError::Denied)
    ));
    let s1 = build_rpys_scene(&rpys, ExportApproval::Allowed).expect("rpys");
    assert!(s1.svg.contains("data-row-key=\"2015\""));

    let s2 = build_heatmap_scene(
        &["A & <B>".into()],
        &["2024".into()],
        &[vec![3]],
        ExportApproval::Allowed,
    )
    .expect("heatmap");
    assert!(s2.svg.contains("A &amp; &lt;B&gt;"));

    let clusters = vec![ThematicCluster {
        label: "telehealth".into(),
        terms: vec!["telehealth".into()],
        centrality: 0.4,
        density: 0.6,
        quadrant: CallonQuadrant::Motor,
    }];
    let s3 = build_thematic_map_scene(&clusters, ExportApproval::Allowed).expect("thematic");
    assert!(s3.svg.contains("data-row-key=\"telehealth\""));

    let s4 = build_network_scene(
        &["A".into(), "B".into()],
        &[UndirectedEdge {
            a: "A".into(),
            b: "B".into(),
            weight: 1.0,
        }],
        ExportApproval::Allowed,
    )
    .expect("network");
    assert!(s4.svg.contains("<line"));

    let flows = vec![EvolutionFlow {
        from_period: "2020-2021".into(),
        from_theme: "health".into(),
        to_period: "2022-2023".into(),
        to_theme: "health".into(),
        inclusion_index: 0.8,
        shared_terms: vec!["health".into()],
    }];
    let s5 = build_sankey_scene(&flows, ExportApproval::Allowed).expect("sankey");
    assert!(s5.svg.contains("data-row-key=\"health->health\""));

    let s6 = build_bounds_scene(
        &[("h-index".into(), 5, 8), ("g-index".into(), 7, 10)],
        ExportApproval::Allowed,
    )
    .expect("bounds");
    assert!(s6.svg.contains("h-index"));
    assert_eq!(s6.svg_sha256.len(), 64);

    let s7 = build_ranked_bars_scene(
        "Top <Terms>",
        &[("sepsis & shock".into(), 12), ("rural".into(), 7)],
        ExportApproval::Allowed,
    )
    .expect("ranked bars");
    assert!(s7.svg.contains("sepsis &amp; shock"));
    assert_eq!(s7.vega_lite["mark"], "bar");

    let s8 = build_scatter_projection_scene(
        "Projection",
        &[("w1".into(), 0.2, 0.8, "cluster_a".into())],
        ExportApproval::Allowed,
    )
    .expect("scatter");
    assert!(s8.svg.contains("data-row-key=\"w1\""));
    assert_eq!(s8.vega_lite["mark"], "point");

    assert!(matches!(
        build_ranked_bars_scene("x", &[], ExportApproval::Denied),
        Err(SceneError::Denied)
    ));
    assert!(matches!(
        build_scatter_projection_scene("x", &[], ExportApproval::Denied),
        Err(SceneError::Denied)
    ));

    let s9 = build_three_fields_sankey_scene(
        "Three Fields",
        &[ThreeFieldFlow {
            left: "Alpha & Beta".into(),
            middle: "sepsis".into(),
            right: "Lancet".into(),
            weight: 4,
        }],
        ExportApproval::Allowed,
    )
    .expect("three fields sankey");
    assert!(s9.svg.contains("Alpha &amp; Beta"));
    assert_eq!(s9.vega_lite["data"]["values"][0]["weight"], 4);
    assert!(matches!(
        build_three_fields_sankey_scene("x", &[], ExportApproval::Denied),
        Err(SceneError::Denied)
    ));
}
