//! Integration tests for Track 05 source-neutral cross-domain research-object graphs.

use citelattice_analysis::cross_domain::{
    CoverageStatus, RelationRights, ResearchObjectGraphError, TemporalStamp, TypedResearchObject,
    TypedResearchRelation, build_research_object_graph,
};
use citelattice_core::contracts::source::{ResearchObjectKind, RightsClass};

fn open_rights() -> RelationRights {
    RelationRights {
        metadata: RightsClass::Redistributable,
        abstracts: RightsClass::Absent,
        full_text: RightsClass::Absent,
        derived_links: RightsClass::Redistributable,
        policy_revision: "policy-2026-12-31".to_owned(),
    }
}

fn stamp(observed_at: &str, effective_date: Option<&str>) -> TemporalStamp {
    TemporalStamp {
        observed_at: observed_at.to_owned(),
        effective_date: effective_date.map(str::to_owned),
    }
}

fn sample_objects() -> Vec<TypedResearchObject> {
    vec![
        TypedResearchObject {
            id: "pub:1".to_owned(),
            kind: ResearchObjectKind::Publication,
            namespace: "openalex".to_owned(),
            coverage: CoverageStatus::Observed,
            temporal: stamp("2025-02-01T00:00:00Z", Some("2024-06-15T00:00:00Z")),
            rights: open_rights(),
        },
        TypedResearchObject {
            id: "grant:1".to_owned(),
            kind: ResearchObjectKind::Grant,
            namespace: "nhmrc".to_owned(),
            coverage: CoverageStatus::TrueZero,
            temporal: stamp("2025-01-15T00:00:00Z", Some("2023-01-01T00:00:00Z")),
            rights: open_rights(),
        },
        TypedResearchObject {
            id: "patent:1".to_owned(),
            kind: ResearchObjectKind::Patent,
            namespace: "ip-au".to_owned(),
            coverage: CoverageStatus::Unobserved,
            temporal: stamp("2025-03-01T00:00:00Z", Some("2024-01-10T00:00:00Z")),
            rights: open_rights(),
        },
        TypedResearchObject {
            id: "trial:1".to_owned(),
            kind: ResearchObjectKind::ClinicalTrial,
            namespace: "anzctr".to_owned(),
            coverage: CoverageStatus::OutOfScope,
            temporal: stamp("2025-03-05T00:00:00Z", Some("2024-02-01T00:00:00Z")),
            rights: open_rights(),
        },
        TypedResearchObject {
            id: "policy:1".to_owned(),
            kind: ResearchObjectKind::PolicyDocument,
            namespace: "qld-health".to_owned(),
            coverage: CoverageStatus::Unlicensed,
            temporal: stamp("2025-03-10T00:00:00Z", Some("2024-09-01T00:00:00Z")),
            rights: open_rights(),
        },
        TypedResearchObject {
            id: "dataset:1".to_owned(),
            kind: ResearchObjectKind::Dataset,
            namespace: "datacite".to_owned(),
            coverage: CoverageStatus::Withheld,
            temporal: stamp("2025-03-12T00:00:00Z", Some("2024-07-01T00:00:00Z")),
            rights: open_rights(),
        },
    ]
}

#[test]
fn summarises_all_track05_kinds_negative_space_and_unresolved_endpoints() {
    let objects = sample_objects();
    let relations = vec![
        TypedResearchRelation {
            from_id: "pub:1".to_owned(),
            from_kind: ResearchObjectKind::Publication,
            to_id: "grant:1".to_owned(),
            to_kind: ResearchObjectKind::Grant,
            predicate: "supports".to_owned(),
            source_field: "supporting_grant_ids".to_owned(),
            source_revision: "rev-1".to_owned(),
            temporal: stamp("2025-04-01T00:00:00Z", Some("2024-06-15T00:00:00Z")),
            confidence: None,
            coverage: CoverageStatus::ExplicitlyAbsent,
            rights: open_rights(),
        },
        TypedResearchRelation {
            from_id: "policy:1".to_owned(),
            from_kind: ResearchObjectKind::PolicyDocument,
            to_id: "pub:1".to_owned(),
            to_kind: ResearchObjectKind::Publication,
            predicate: "cites".to_owned(),
            source_field: "publication_ids".to_owned(),
            source_revision: "rev-1".to_owned(),
            temporal: stamp("2025-04-02T00:00:00Z", None),
            confidence: Some(0.85),
            coverage: CoverageStatus::Unresolved,
            rights: open_rights(),
        },
        TypedResearchRelation {
            from_id: "trial:1".to_owned(),
            from_kind: ResearchObjectKind::ClinicalTrial,
            to_id: "pub:missing".to_owned(),
            to_kind: ResearchObjectKind::Publication,
            predicate: "mentions".to_owned(),
            source_field: "publication_ids".to_owned(),
            source_revision: "rev-1".to_owned(),
            temporal: stamp("2025-04-03T00:00:00Z", None),
            confidence: None,
            coverage: CoverageStatus::Observed,
            rights: open_rights(),
        },
        TypedResearchRelation {
            from_id: "dataset:1".to_owned(),
            from_kind: ResearchObjectKind::Dataset,
            to_id: "grant:missing".to_owned(),
            to_kind: ResearchObjectKind::Grant,
            predicate: "associated_with".to_owned(),
            source_field: "associated_grant_ids".to_owned(),
            source_revision: "rev-1".to_owned(),
            temporal: stamp("2025-04-04T00:00:00Z", None),
            confidence: Some(0.5),
            coverage: CoverageStatus::Observed,
            rights: open_rights(),
        },
    ];

    let summary_a = build_research_object_graph(&objects, &relations, Some("2025-05-01T00:00:00Z"))
        .expect("valid graph");
    let summary_b = build_research_object_graph(&objects, &relations, Some("2025-05-01T00:00:00Z"))
        .expect("deterministic repeat");

    assert_eq!(summary_a.digest_sha256, summary_b.digest_sha256);
    assert_eq!(summary_a.digest_sha256.len(), 64);
    assert!(summary_a.export_permitted);
    assert_eq!(summary_a.export_denial_reasons, [] as [String; 0]);
    assert_eq!(summary_a.objects_by_kind.len(), 6);
    assert_eq!(summary_a.relations_by_predicate.len(), 4);
    assert_eq!(
        summary_a.unresolved_endpoints,
        vec!["grant:missing".to_owned(), "pub:missing".to_owned()]
    );
    assert_eq!(summary_a.coverage_counts.len(), 8);
}

#[test]
fn rejects_future_observation_even_when_effective_date_is_earlier() {
    let objects = sample_objects();
    let relations = vec![TypedResearchRelation {
        from_id: "patent:1".to_owned(),
        from_kind: ResearchObjectKind::Patent,
        to_id: "pub:1".to_owned(),
        to_kind: ResearchObjectKind::Publication,
        predicate: "cites".to_owned(),
        source_field: "publication_ids".to_owned(),
        source_revision: "rev-2".to_owned(),
        temporal: stamp("2026-01-01T00:00:00Z", Some("2020-01-01T00:00:00Z")),
        confidence: None,
        coverage: CoverageStatus::Observed,
        rights: open_rights(),
    }];

    let err = build_research_object_graph(&objects, &relations, Some("2025-12-31T23:59:59Z"))
        .expect_err("must reject future observation");
    assert_eq!(err, ResearchObjectGraphError::FutureObservationLeakage);
}

#[test]
fn default_denies_export_on_unknown_or_restricted_rights() {
    let mut objects = sample_objects();
    objects[0].rights.metadata = RightsClass::Unknown;
    objects[1].rights.abstracts = RightsClass::Restricted;
    let relations = vec![TypedResearchRelation {
        from_id: "pub:1".to_owned(),
        from_kind: ResearchObjectKind::Publication,
        to_id: "grant:1".to_owned(),
        to_kind: ResearchObjectKind::Grant,
        predicate: "supports".to_owned(),
        source_field: "supporting_grant_ids".to_owned(),
        source_revision: "rev-1".to_owned(),
        temporal: stamp("2025-04-01T00:00:00Z", None),
        confidence: None,
        coverage: CoverageStatus::Observed,
        rights: RelationRights {
            derived_links: RightsClass::Unknown,
            ..open_rights()
        },
    }];

    let summary = build_research_object_graph(&objects, &relations, None).expect("valid graph");
    assert!(!summary.export_permitted);
    assert!(
        summary
            .export_denial_reasons
            .iter()
            .any(|r| r.contains("metadata not redistributable"))
    );
    assert!(
        summary
            .export_denial_reasons
            .iter()
            .any(|r| r.contains("abstracts restricted or unknown"))
    );
    assert!(
        summary
            .export_denial_reasons
            .iter()
            .any(|r| r.contains("derived_links not redistributable"))
    );
}

#[test]
fn rejects_invalid_confidence_and_duplicate_objects() {
    let objects = sample_objects();
    let bad_rel = TypedResearchRelation {
        from_id: "pub:1".to_owned(),
        from_kind: ResearchObjectKind::Publication,
        to_id: "grant:1".to_owned(),
        to_kind: ResearchObjectKind::Grant,
        predicate: "supports".to_owned(),
        source_field: "supporting_grant_ids".to_owned(),
        source_revision: "rev-1".to_owned(),
        temporal: stamp("2025-04-01T00:00:00Z", None),
        confidence: Some(f64::NAN),
        coverage: CoverageStatus::Observed,
        rights: open_rights(),
    };
    assert_eq!(
        build_research_object_graph(&objects, &[bad_rel], None).expect_err("NaN rejected"),
        ResearchObjectGraphError::InvalidConfidence
    );

    let mut dup = objects.clone();
    dup.push(objects[0].clone());
    assert_eq!(
        build_research_object_graph(&dup, &[], None).expect_err("duplicate rejected"),
        ResearchObjectGraphError::DuplicateObjectId
    );
}
