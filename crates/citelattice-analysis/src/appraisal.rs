//! Human-authored quality appraisal sidecar parsing (`robvis`, `RoB 2`, `ROBINS-I`, `AMSTAR 2`).
//!
//! Never auto-scores or infers risk-of-bias judgements. Preserves explicit
//! caller-authored domain and overall judgements for downstream meta-analyses
//! and umbrella reviews.
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::AnalysisError;

/// Versioned contract identifier for quality-appraisal sidecar reports.
pub const QUALITY_APPRAISAL_SCHEMA_VERSION: &str = "org.citelattice.quality-appraisal.v1";

/// Maximum accepted appraisal CSV size in bytes (16 MiB).
pub const MAX_APPRAISAL_CSV_BYTES: usize = 16 * 1024 * 1024;

/// Supported critical-appraisal instruments.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppraisalTool {
    /// Cochrane Risk of Bias 2 (randomised trials).
    Rob2,
    /// Risk Of Bias In Non-randomised Studies of Interventions.
    RobinsI,
    /// A `MeaSurement` Tool to Assess systematic Reviews 2 (umbrella reviews).
    Amstar2,
}

/// Standardised domain or overall judgement label.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppraisalJudgement {
    /// Low risk / high confidence.
    Low,
    /// Some concerns.
    SomeConcerns,
    /// Moderate risk / moderate confidence.
    Moderate,
    /// High risk / low confidence.
    High,
    /// Serious risk (ROBINS-I).
    Serious,
    /// Critical risk / critically low confidence.
    Critical,
    /// No information / unclear.
    NoInformation,
}

impl AppraisalJudgement {
    fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::SomeConcerns => "some_concerns",
            Self::Moderate => "moderate",
            Self::High => "high",
            Self::Serious => "serious",
            Self::Critical => "critical",
            Self::NoInformation => "no_information",
        }
    }

    fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().replace('-', " ").as_str() {
            "low" | "high confidence" => Some(Self::Low),
            "some concerns" | "some_concerns" => Some(Self::SomeConcerns),
            "moderate" | "moderate confidence" => Some(Self::Moderate),
            "high" | "low confidence" => Some(Self::High),
            "serious" => Some(Self::Serious),
            "critical" | "critically low" | "critically low confidence" => Some(Self::Critical),
            "no information" | "no_information" | "ni" | "unclear" | "" => {
                Some(Self::NoInformation)
            }
            _ => None,
        }
    }
}

/// One study or systematic-review appraisal row authored by a human reviewer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StudyAppraisalRecord {
    /// Canonical study or systematic-review identifier.
    pub study_id: String,
    /// Appraisal instrument applied.
    pub tool: AppraisalTool,
    /// Ordered domain judgements keyed by column name (e.g. `D1`, `D2`).
    pub domains: BTreeMap<String, AppraisalJudgement>,
    /// Overall human-authored judgement.
    pub overall: AppraisalJudgement,
}

/// Complete quality-appraisal sidecar report and deterministic distribution counts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QualityAppraisalReport {
    /// Contract identifier.
    pub schema_version: String,
    /// Always `false`; judgements must come from human reviewers.
    pub auto_scored: bool,
    /// Explicit methodological boundary disclosure.
    pub disclaimer: String,
    /// Default instrument declared for the file.
    pub tool: AppraisalTool,
    /// Number of unique appraised studies/reviews.
    pub study_count: u64,
    /// Judgement counts grouped by domain name.
    pub domain_summaries: BTreeMap<String, BTreeMap<String, u64>>,
    /// Judgement counts for the `overall` column.
    pub overall_summary: BTreeMap<String, u64>,
    /// Individual human-authored appraisal records in deterministic order.
    pub records: Vec<StudyAppraisalRecord>,
}

/// Result of joining a [`QualityAppraisalReport`] against expected corpus/umbrella IDs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppraisalCoverageJoin {
    /// Expected IDs with a matching appraisal record.
    pub appraised_ids: Vec<String>,
    /// Expected IDs missing an appraisal record.
    pub unappraised_ids: Vec<String>,
    /// Appraisal IDs not present in the supplied expected ID set.
    pub unmatched_appraisal_ids: Vec<String>,
}

fn split_csv_row(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let mut chars = line.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '"' => {
                if in_quotes && chars.peek() == Some(&'"') {
                    current.push('"');
                    chars.next();
                } else {
                    in_quotes = !in_quotes;
                }
            }
            ',' if !in_quotes => {
                fields.push(current.trim().to_owned());
                current.clear();
            }
            other => current.push(other),
        }
    }
    fields.push(current.trim().to_owned());
    fields
}

fn parse_tool(raw: &str) -> Option<AppraisalTool> {
    match raw
        .trim()
        .to_ascii_lowercase()
        .replace(['-', ' ', '_'], "")
        .as_str()
    {
        "rob2" => Some(AppraisalTool::Rob2),
        "robinsi" => Some(AppraisalTool::RobinsI),
        "amstar2" => Some(AppraisalTool::Amstar2),
        _ => None,
    }
}

/// Parse a `robvis`-compatible CSV containing human-authored `RoB 2`, `ROBINS-I`, or `AMSTAR 2`
/// judgements.
///
/// Requires a study/review ID column (`study`, `study_id`, or `review_id`) and an `overall`
/// column. Rejects duplicate IDs, oversized files, and unrecognised judgement tokens fail-closed.
///
/// # Errors
/// Returns [`AnalysisError::Limit`], [`AnalysisError::Metadata`], or [`AnalysisError::DuplicateId`].
pub fn parse_robvis_appraisal_csv(
    csv_bytes: &[u8],
    default_tool: AppraisalTool,
) -> Result<QualityAppraisalReport, AnalysisError> {
    if csv_bytes.len() > MAX_APPRAISAL_CSV_BYTES {
        return Err(AnalysisError::Limit);
    }
    let text = std::str::from_utf8(csv_bytes).map_err(|_| AnalysisError::Metadata)?;
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let Some(header_line) = lines.next() else {
        return Err(AnalysisError::Metadata);
    };
    let raw_headers = split_csv_row(header_line);
    let lower_headers: Vec<String> = raw_headers
        .iter()
        .map(|h| h.trim().to_ascii_lowercase())
        .collect();

    let Some(id_col) = lower_headers
        .iter()
        .position(|h| matches!(h.as_str(), "study" | "study_id" | "review_id" | "id"))
    else {
        return Err(AnalysisError::Metadata);
    };
    let Some(overall_col) = lower_headers.iter().position(|h| h == "overall") else {
        return Err(AnalysisError::Metadata);
    };
    let tool_col = lower_headers.iter().position(|h| h == "tool");
    let weight_col = lower_headers.iter().position(|h| h == "weight");

    let domain_cols: Vec<(usize, String)> = raw_headers
        .iter()
        .enumerate()
        .filter(|(idx, name)| {
            *idx != id_col
                && *idx != overall_col
                && Some(*idx) != tool_col
                && Some(*idx) != weight_col
                && !name.trim().is_empty()
        })
        .map(|(idx, name)| (idx, name.trim().to_owned()))
        .collect();

    let mut seen_ids = BTreeSet::new();
    let mut records = Vec::new();
    let mut domain_summaries: BTreeMap<String, BTreeMap<String, u64>> = BTreeMap::new();
    let mut overall_summary: BTreeMap<String, u64> = BTreeMap::new();

    for line in lines {
        let cols = split_csv_row(line);
        let study_id = cols
            .get(id_col)
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .ok_or(AnalysisError::Metadata)?
            .to_owned();
        if !seen_ids.insert(study_id.to_ascii_lowercase()) {
            return Err(AnalysisError::DuplicateId);
        }
        let tool = match tool_col.and_then(|i| cols.get(i)).map(|s| s.trim()) {
            Some(s) if !s.is_empty() => parse_tool(s).ok_or(AnalysisError::Metadata)?,
            _ => default_tool,
        };
        let overall = cols
            .get(overall_col)
            .and_then(|s| AppraisalJudgement::parse(s))
            .ok_or(AnalysisError::Metadata)?;
        *overall_summary
            .entry(overall.as_str().to_owned())
            .or_insert(0) += 1;

        let mut domains = BTreeMap::new();
        for (idx, dname) in &domain_cols {
            let raw_val = cols.get(*idx).map_or("", String::as_str);
            let judgement = AppraisalJudgement::parse(raw_val).ok_or(AnalysisError::Metadata)?;
            *domain_summaries
                .entry(dname.clone())
                .or_default()
                .entry(judgement.as_str().to_owned())
                .or_insert(0) += 1;
            domains.insert(dname.clone(), judgement);
        }
        records.push(StudyAppraisalRecord {
            study_id,
            tool,
            domains,
            overall,
        });
    }

    records.sort_by(|a, b| a.study_id.cmp(&b.study_id));
    Ok(QualityAppraisalReport {
        schema_version: QUALITY_APPRAISAL_SCHEMA_VERSION.to_owned(),
        auto_scored: false,
        disclaimer: "Human-authored quality appraisal judgements only; CiteLattice never auto-scores risk of bias or review quality.".to_owned(),
        tool: default_tool,
        study_count: records.len() as u64,
        domain_summaries,
        overall_summary,
        records,
    })
}

/// Join appraised study/review IDs against expected corpus or umbrella-review IDs.
#[must_use]
pub fn join_appraisal_with_ids(
    report: &QualityAppraisalReport,
    expected_ids: &[String],
) -> AppraisalCoverageJoin {
    let expected_norm: BTreeMap<String, String> = expected_ids
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(|s| (s.to_ascii_lowercase(), s.to_owned()))
        .collect();
    let appraised_norm: BTreeMap<String, String> = report
        .records
        .iter()
        .map(|r| (r.study_id.trim().to_ascii_lowercase(), r.study_id.clone()))
        .collect();

    let mut appraised_ids = Vec::new();
    let mut unappraised_ids = Vec::new();
    for (norm, raw) in &expected_norm {
        if appraised_norm.contains_key(norm) {
            appraised_ids.push(raw.clone());
        } else {
            unappraised_ids.push(raw.clone());
        }
    }
    let unmatched_appraisal_ids: Vec<String> = appraised_norm
        .iter()
        .filter(|(norm, _)| !expected_norm.contains_key(*norm))
        .map(|(_, raw)| raw.clone())
        .collect();

    AppraisalCoverageJoin {
        appraised_ids,
        unappraised_ids,
        unmatched_appraisal_ids,
    }
}
