//! Umbrella review (overview of systematic reviews) overlap analysis.
//!
//! Implements Pieper et al. (2014) Corrected Covered Area (`CCA`), pairwise
//! Jaccard / pairwise CCA overlap, and repeated primary-study tracking without
//! inventing citations or mutating upstream corpora.
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};

use citelattice_ingest::corpus::CorpusRecord;
use serde::{Deserialize, Serialize};

/// Contract identifier for umbrella-review overlap reports.
pub const UMBRELLA_OVERLAP_SCHEMA_VERSION: &str = "org.citelattice.umbrella-overlap.v1";

/// One systematic review and the primary study identifiers it includes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewStudySet {
    /// Stable identifier for the included systematic review.
    pub review_id: String,
    /// Identifiers (DOI, PMID, or local key) of primary studies included in this review.
    pub primary_study_ids: Vec<String>,
}

/// Pieper et al. (2014) qualitative CCA overlap classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OverlapBand {
    /// `0%`–`5%` overlap.
    Slight,
    /// `>5%`–`10%` overlap.
    Moderate,
    /// `>10%`–`15%` overlap.
    High,
    /// `>15%` overlap.
    VeryHigh,
}

/// Pairwise primary-study overlap between two reviews.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PairwiseReviewOverlap {
    /// First review identifier (lexicographically ordered).
    pub review_a: String,
    /// Second review identifier (lexicographically ordered).
    pub review_b: String,
    /// Number of unique primary studies shared by both reviews.
    pub shared_studies: u64,
    /// Intersection divided by union (`|A ∩ B| / |A ∪ B|`).
    pub jaccard: f64,
    /// Exact two-review CCA (equals `|A ∩ B| / |A ∪ B|` when union > 0).
    pub pairwise_cca: f64,
}

/// A primary study appearing in two or more included reviews.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepeatedPrimaryStudy {
    /// Normalized primary study identifier.
    pub study_id: String,
    /// Number of distinct reviews including this study.
    pub review_count: u64,
    /// Sorted identifiers of reviews including this study.
    pub review_ids: Vec<String>,
}

/// Complete umbrella-review primary-study overlap report.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UmbrellaOverlapReport {
    /// Versioned schema identifier.
    pub schema_version: String,
    /// Number of distinct reviews analyzed (`c`).
    pub review_count: u64,
    /// Number of unique primary studies across all reviews (`r`).
    pub unique_primary_studies: u64,
    /// Total deduplicated `(review, study)` occurrences (`N`).
    pub total_study_occurrences: u64,
    /// Corrected Covered Area `(N - r) / (r * c - r)`, or `None` when `c < 2` or `r == 0`.
    pub cca: Option<f64>,
    /// Pieper et al. (2014) overlap band corresponding to `cca`.
    pub overlap_band: Option<OverlapBand>,
    /// Deterministic pairwise overlap entries for all review pairs.
    pub pairwise_overlaps: Vec<PairwiseReviewOverlap>,
    /// Primary studies included in two or more reviews, sorted by frequency descending.
    pub repeated_studies: Vec<RepeatedPrimaryStudy>,
}

fn classify_cca(cca: f64) -> OverlapBand {
    if cca <= 0.05 {
        OverlapBand::Slight
    } else if cca <= 0.10 {
        OverlapBand::Moderate
    } else if cca <= 0.15 {
        OverlapBand::High
    } else {
        OverlapBand::VeryHigh
    }
}

/// Project systematic-review [`CorpusRecord`] entries into [`ReviewStudySet`]s
/// using each review's `references` list.
#[must_use]
pub fn review_study_sets_from_corpus(records: &[CorpusRecord]) -> Vec<ReviewStudySet> {
    records
        .iter()
        .map(|r| ReviewStudySet {
            review_id: r.id.clone(),
            primary_study_ids: r.references.clone(),
        })
        .collect()
}

/// Compute exact Pieper et al. (2014) CCA, pairwise Jaccard/CCA, and repeated studies.
#[must_use]
#[allow(clippy::cast_precision_loss)]
pub fn analyze_umbrella_overlap(reviews: &[ReviewStudySet]) -> UmbrellaOverlapReport {
    let mut by_review: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for review in reviews {
        let rid = review.review_id.trim();
        if rid.is_empty() {
            continue;
        }
        let set = by_review.entry(rid.to_owned()).or_default();
        for sid in &review.primary_study_ids {
            let norm = sid.trim().to_ascii_lowercase();
            if !norm.is_empty() {
                set.insert(norm);
            }
        }
    }

    let mut study_to_reviews: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut total_occurrences = 0_u64;
    for (rid, studies) in &by_review {
        total_occurrences += studies.len() as u64;
        for sid in studies {
            study_to_reviews
                .entry(sid.clone())
                .or_default()
                .push(rid.clone());
        }
    }

    let c = by_review.len() as u64;
    let r = study_to_reviews.len() as u64;
    let cca = if c >= 2 && r > 0 {
        let denom = r.saturating_mul(c).saturating_sub(r);
        if denom > 0 {
            Some((total_occurrences.saturating_sub(r) as f64) / (denom as f64))
        } else {
            None
        }
    } else {
        None
    };
    let overlap_band = cca.map(classify_cca);

    let review_entries: Vec<(&String, &BTreeSet<String>)> = by_review.iter().collect();
    let mut pairwise_overlaps = Vec::new();
    for i in 0..review_entries.len() {
        for j in (i + 1)..review_entries.len() {
            let (ra, sa) = review_entries[i];
            let (rb, sb) = review_entries[j];
            let shared = sa.intersection(sb).count() as u64;
            let union = sa.union(sb).count() as u64;
            let ratio = if union > 0 {
                (shared as f64) / (union as f64)
            } else {
                0.0
            };
            pairwise_overlaps.push(PairwiseReviewOverlap {
                review_a: ra.clone(),
                review_b: rb.clone(),
                shared_studies: shared,
                jaccard: ratio,
                pairwise_cca: ratio,
            });
        }
    }

    let mut repeated_studies: Vec<RepeatedPrimaryStudy> = study_to_reviews
        .into_iter()
        .filter(|(_, rids)| rids.len() >= 2)
        .map(|(study_id, review_ids)| RepeatedPrimaryStudy {
            study_id,
            review_count: review_ids.len() as u64,
            review_ids,
        })
        .collect();
    repeated_studies.sort_by(|a, b| {
        b.review_count
            .cmp(&a.review_count)
            .then_with(|| a.study_id.cmp(&b.study_id))
    });

    UmbrellaOverlapReport {
        schema_version: UMBRELLA_OVERLAP_SCHEMA_VERSION.to_owned(),
        review_count: c,
        unique_primary_studies: r,
        total_study_occurrences: total_occurrences,
        cca,
        overlap_band,
        pairwise_overlaps,
        repeated_studies,
    }
}
