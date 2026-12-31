//! Generic bounded undirected co-occurrence networks and similarity normalisations.
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::NetworkError;

/// Similarity normalisation schemes for undirected co-occurrence edges.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SimilarityMetric {
    /// Raw co-occurrence count.
    RawCount,
    /// Salton's cosine: `shared / sqrt(left * right)`.
    SaltonCosine,
    /// Jaccard index: `shared / (left + right - shared)`.
    Jaccard,
    /// Association strength (VOSviewer): `shared / (left * right)`.
    AssociationStrength,
    /// Equivalence index: `shared^2 / (left * right)`.
    EquivalenceIndex,
    /// Inclusion (overlap) index: `shared / min(left, right)`.
    InclusionIndex,
}

/// Node occurrence count in a co-occurrence network.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OccurrenceNode {
    /// Entity label (author, keyword, institution, or country).
    pub id: String,
    /// Number of distinct records containing this entity.
    pub occurrences: u64,
}

/// Normalised undirected edge between two entities.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SimilarityEdge {
    /// Lexicographically smaller entity label.
    pub a: String,
    /// Lexicographically larger entity label.
    pub b: String,
    /// Raw co-occurrence count.
    pub raw_count: u64,
    /// Normalised weight according to the declared [`SimilarityMetric`].
    pub weight: f64,
}

/// Bounded undirected co-occurrence graph with exact counts and normalised weights.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CooccurrenceNetwork {
    /// Semantic layer label (e.g. `coauthorship`, `co_word`, `institution`, `country`).
    pub layer: String,
    /// Normalisation applied to edge weights.
    pub metric: SimilarityMetric,
    /// Distinct nodes with occurrence counts.
    pub nodes: Vec<OccurrenceNode>,
    /// Undirected weighted edges in deterministic order.
    pub edges: Vec<SimilarityEdge>,
}

/// Compute a normalised edge weight from raw co-occurrence and node occurrences.
#[must_use]
#[allow(clippy::cast_precision_loss)]
pub fn similarity_weight(shared: u64, left: u64, right: u64, metric: SimilarityMetric) -> f64 {
    let s = shared as f64;
    let l = left as f64;
    let r = right as f64;
    if shared == 0 || left == 0 || right == 0 {
        return 0.0;
    }
    match metric {
        SimilarityMetric::RawCount => s,
        SimilarityMetric::SaltonCosine => s / (l * r).sqrt(),
        SimilarityMetric::Jaccard => {
            let denom = l + r - s;
            if denom > 0.0 { s / denom } else { 0.0 }
        }
        SimilarityMetric::AssociationStrength => s / (l * r),
        SimilarityMetric::EquivalenceIndex => (s * s) / (l * r),
        SimilarityMetric::InclusionIndex => s / l.min(r),
    }
}

/// Build a bounded undirected co-occurrence network from per-document entity lists.
///
/// Duplicates within a single document are ignored (binary document presence).
///
/// # Errors
/// Returns [`NetworkError::PairBudget`] if pair expansion exceeds `max_pair_operations`,
/// or [`NetworkError::Overflow`] on counter overflow.
pub fn build_cooccurrence(
    layer: &str,
    document_entities: &[Vec<String>],
    metric: SimilarityMetric,
    min_occurrence: u64,
    max_pair_operations: u64,
) -> Result<CooccurrenceNetwork, NetworkError> {
    let mut occ = BTreeMap::<String, u64>::new();
    let mut pairs = BTreeMap::<(String, String), u64>::new();
    let mut ops = 0_u64;

    for raw_list in document_entities {
        let distinct: Vec<String> = raw_list
            .iter()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        for item in &distinct {
            let entry = occ.entry(item.clone()).or_default();
            *entry = entry.checked_add(1).ok_or(NetworkError::Overflow)?;
        }
        for (i, a) in distinct.iter().enumerate() {
            for b in distinct.iter().skip(i + 1) {
                ops = ops.checked_add(1).ok_or(NetworkError::Overflow)?;
                if ops > max_pair_operations {
                    return Err(NetworkError::PairBudget);
                }
                let entry = pairs.entry((a.clone(), b.clone())).or_default();
                *entry = entry.checked_add(1).ok_or(NetworkError::Overflow)?;
            }
        }
    }

    let kept: BTreeSet<&String> = occ
        .iter()
        .filter(|(_, count)| **count >= min_occurrence)
        .map(|(id, _)| id)
        .collect();

    let nodes = occ
        .iter()
        .filter(|(id, _)| kept.contains(id))
        .map(|(id, count)| OccurrenceNode {
            id: id.clone(),
            occurrences: *count,
        })
        .collect();

    let edges = pairs
        .into_iter()
        .filter(|((a, b), _)| kept.contains(a) && kept.contains(b))
        .map(|((a, b), raw_count)| {
            let weight = similarity_weight(raw_count, occ[&a], occ[&b], metric);
            SimilarityEdge {
                a,
                b,
                raw_count,
                weight,
            }
        })
        .collect();

    Ok(CooccurrenceNetwork {
        layer: layer.to_owned(),
        metric,
        nodes,
        edges,
    })
}
