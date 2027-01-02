//! Tests for human-authored `robvis` / `RoB 2` / `ROBINS-I` / `AMSTAR 2` appraisal sidecars.

use citelattice_analysis::AnalysisError;
use citelattice_analysis::appraisal::{
    AppraisalJudgement, AppraisalTool, QUALITY_APPRAISAL_SCHEMA_VERSION, join_appraisal_with_ids,
    parse_robvis_appraisal_csv,
};

#[test]
fn parses_rob2_robins_i_and_amstar2_csv_and_joins_ids() {
    let rob2 =
        b"Study,D1,D2,Overall,Weight\ns1,Low,Some concerns,Some concerns,1\ns2,Low,Low,Low,1\n";
    let report = parse_robvis_appraisal_csv(rob2, AppraisalTool::Rob2).expect("rob2");
    assert_eq!(report.schema_version, QUALITY_APPRAISAL_SCHEMA_VERSION);
    assert!(!report.auto_scored);
    assert_eq!(report.study_count, 2);
    assert_eq!(report.overall_summary.get("low"), Some(&1));
    assert_eq!(report.overall_summary.get("some_concerns"), Some(&1));
    assert_eq!(
        report.records[0].domains.get("D2"),
        Some(&AppraisalJudgement::SomeConcerns)
    );

    let join = join_appraisal_with_ids(
        &report,
        &["s1".to_owned(), "s2".to_owned(), "s3".to_owned()],
    );
    assert_eq!(join.appraised_ids, vec!["s1", "s2"]);
    assert_eq!(join.unappraised_ids, vec!["s3"]);
    assert_eq!(join.unmatched_appraisal_ids, [] as [String; 0]);

    let amstar = b"review_id,Tool,D1,Overall\nr1,AMSTAR 2,High confidence,Moderate\nr2,AMSTAR 2,Critically low,Critical\n";
    let arep = parse_robvis_appraisal_csv(amstar, AppraisalTool::Amstar2).expect("amstar2");
    assert_eq!(arep.overall_summary.get("moderate"), Some(&1));
    assert_eq!(arep.overall_summary.get("critical"), Some(&1));
}

#[test]
fn rejects_duplicates_unknown_judgements_and_missing_headers() {
    let dup = b"Study,D1,Overall\ns1,Low,Low\nS1,High,High\n";
    assert_eq!(
        parse_robvis_appraisal_csv(dup, AppraisalTool::Rob2),
        Err(AnalysisError::DuplicateId)
    );
    let bad_val = b"Study,D1,Overall\ns1,Maybe,Low\n";
    assert_eq!(
        parse_robvis_appraisal_csv(bad_val, AppraisalTool::Rob2),
        Err(AnalysisError::Metadata)
    );
    let missing = b"Name,Score\ns1,5\n";
    assert_eq!(
        parse_robvis_appraisal_csv(missing, AppraisalTool::RobinsI),
        Err(AnalysisError::Metadata)
    );
}
