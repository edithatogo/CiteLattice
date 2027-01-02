//! Emergence metrics: CD disruption, sleeping beauties, burst detection, diversity and RCA.
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};

use citelattice_network::DirectedCitation;
use serde::{Deserialize, Serialize};

/// Wu–Wang–Evans disruption index (`CD`) for a focal paper.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DisruptionScore {
    /// Focal paper identifier.
    pub paper_id: String,
    /// `CD = (n_i - n_j) / (n_i + n_j + n_k) in [-1, 1]`.
    pub cd_index: Option<f64>,
    /// Subsequent papers citing only the focal paper.
    pub citing_focal_only: u64,
    /// Subsequent papers citing both the focal paper and at least one of its references.
    pub citing_both: u64,
    /// Subsequent papers citing at least one reference of the focal paper but not the focal paper.
    pub citing_refs_only: u64,
}

/// Ke et al. sleeping-beauty and awakening-year score.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SleepingBeautyCandidate {
    /// Work identifier.
    pub paper_id: String,
    /// Beauty coefficient `B`.
    pub beauty_coefficient: f64,
    /// Awakening year index (offset from publication year).
    pub awakening_offset: usize,
    /// Declared threshold supplied by caller.
    pub threshold: f64,
    /// Whether `beauty_coefficient >= threshold`.
    pub meets_threshold: bool,
}

/// Kleinberg-style burstiness score for a term or topic over time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BurstSignal {
    /// Term or topic label.
    pub label: String,
    /// Peak year of elevated frequency.
    pub peak_year: i32,
    /// Log-likelihood burst weight.
    pub burst_weight: f64,
}

/// Multidimensional diversity indices (Shannon, Simpson, effective number, Rao–Stirling).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiversityMetrics {
    /// Shannon entropy (nats).
    pub shannon: f64,
    /// Simpson diversity `1 - sum(p_i^2)`.
    pub simpson: f64,
    /// Effective number of categories `exp(shannon)`.
    pub effective_number: f64,
    /// Rao–Stirling interdisciplinarity (requires caller-supplied symmetric distance matrix).
    pub rao_stirling: Option<f64>,
}

/// Compute `CD` disruption scores from exact directed citation edges.
#[must_use]
#[allow(clippy::cast_precision_loss)]
pub fn compute_disruption(edges: &[DirectedCitation]) -> Vec<DisruptionScore> {
    let mut refs = BTreeMap::<String, BTreeSet<String>>::new();
    let mut citers = BTreeMap::<String, BTreeSet<String>>::new();
    let mut nodes = BTreeSet::<String>::new();
    for e in edges {
        nodes.insert(e.citing.clone());
        nodes.insert(e.cited.clone());
        refs.entry(e.citing.clone())
            .or_default()
            .insert(e.cited.clone());
        citers
            .entry(e.cited.clone())
            .or_default()
            .insert(e.citing.clone());
    }

    nodes
        .into_iter()
        .map(|focal| {
            let focal_refs = refs.get(&focal).cloned().unwrap_or_default();
            let focal_citers = citers.get(&focal).cloned().unwrap_or_default();
            let mut ref_citers = BTreeSet::new();
            for r in &focal_refs {
                if let Some(cs) = citers.get(r) {
                    ref_citers.extend(cs.iter().cloned());
                }
            }
            ref_citers.remove(&focal);

            let n_i = focal_citers.difference(&ref_citers).count() as u64;
            let n_j = focal_citers.intersection(&ref_citers).count() as u64;
            let n_k = ref_citers.difference(&focal_citers).count() as u64;
            let denom = n_i + n_j + n_k;
            DisruptionScore {
                paper_id: focal,
                cd_index: (denom > 0).then_some((n_i as f64 - n_j as f64) / denom as f64),
                citing_focal_only: n_i,
                citing_both: n_j,
                citing_refs_only: n_k,
            }
        })
        .collect()
}

/// Compute Ke et al. beauty coefficient `B` and awakening offset with an explicit caller threshold.
#[must_use]
#[allow(clippy::cast_precision_loss)]
pub fn detect_sleeping_beauties(
    series_by_paper: &BTreeMap<String, Vec<u64>>,
    threshold: f64,
) -> Vec<SleepingBeautyCandidate> {
    let mut out = Vec::new();
    for (paper_id, cites) in series_by_paper {
        let Some((t_m, &c_tm)) = cites.iter().enumerate().max_by_key(|&(_, c)| c) else {
            continue;
        };
        if t_m == 0 || c_tm == 0 {
            continue;
        }
        let c0 = cites[0] as f64;
        let slope = (c_tm as f64 - c0) / t_m as f64;
        let mut beauty = 0.0_f64;
        let mut best_awaken = 0_usize;
        let mut best_dist = f64::NEG_INFINITY;
        for (t, &c_t) in cites.iter().take(t_m + 1).enumerate() {
            let line = slope * t as f64 + c0;
            beauty += (line - c_t as f64) / (c_t as f64).max(1.0);
            let dist =
                ((c_tm as f64 - c0) * t as f64 - t_m as f64 * c_t as f64 + t_m as f64 * c0).abs();
            if dist > best_dist {
                best_dist = dist;
                best_awaken = t;
            }
        }
        out.push(SleepingBeautyCandidate {
            paper_id: paper_id.clone(),
            beauty_coefficient: beauty,
            awakening_offset: best_awaken,
            threshold,
            meets_threshold: beauty >= threshold,
        });
    }
    out.sort_by(|a, b| {
        b.beauty_coefficient
            .total_cmp(&a.beauty_coefficient)
            .then_with(|| a.paper_id.cmp(&b.paper_id))
    });
    out
}

/// Detect bursty terms from annual `(year -> count)` series using a two-state log-likelihood ratio.
#[must_use]
#[allow(clippy::cast_precision_loss)]
pub fn detect_bursts(
    annual_series: &BTreeMap<String, BTreeMap<i32, u64>>,
    min_weight: f64,
) -> Vec<BurstSignal> {
    let mut totals_by_year = BTreeMap::<i32, u64>::new();
    let mut grand_total = 0_u64;
    for years in annual_series.values() {
        for (&y, &c) in years {
            *totals_by_year.entry(y).or_default() += c;
            grand_total += c;
        }
    }
    if grand_total == 0 {
        return Vec::new();
    }
    let mut signals = Vec::new();
    for (label, years) in annual_series {
        let term_total: u64 = years.values().sum();
        if term_total == 0 {
            continue;
        }
        let base_p = (term_total as f64 / grand_total as f64).clamp(1e-9, 1.0 - 1e-9);
        let mut best_y = 0_i32;
        let mut best_w = 0.0_f64;
        for (&y, &c) in years {
            let n_y = totals_by_year.get(&y).copied().unwrap_or(0);
            if n_y == 0 || c == 0 {
                continue;
            }
            let obs_p = (c as f64 / n_y as f64).clamp(1e-9, 1.0 - 1e-9);
            if obs_p > base_p {
                let w = c as f64 * (obs_p / base_p).ln();
                if w > best_w {
                    best_w = w;
                    best_y = y;
                }
            }
        }
        if best_w >= min_weight {
            signals.push(BurstSignal {
                label: label.clone(),
                peak_year: best_y,
                burst_weight: best_w,
            });
        }
    }
    signals.sort_by(|a, b| {
        b.burst_weight
            .total_cmp(&a.burst_weight)
            .then_with(|| a.label.cmp(&b.label))
    });
    signals
}

/// Compute Shannon, Simpson, effective number, and optional Rao–Stirling diversity.
#[must_use]
#[allow(clippy::cast_precision_loss)]
pub fn compute_diversity(
    counts: &BTreeMap<String, u64>,
    distances: Option<&BTreeMap<(String, String), f64>>,
) -> DiversityMetrics {
    let total: u64 = counts.values().sum();
    if total == 0 {
        return DiversityMetrics {
            shannon: 0.0,
            simpson: 0.0,
            effective_number: 0.0,
            rao_stirling: None,
        };
    }
    let props: Vec<(&String, f64)> = counts
        .iter()
        .filter(|&(_, &c)| c > 0)
        .map(|(k, &c)| (k, c as f64 / total as f64))
        .collect();
    let shannon: f64 = -props.iter().map(|(_, p)| p * p.ln()).sum::<f64>();
    let simpson: f64 = 1.0 - props.iter().map(|(_, p)| p * p).sum::<f64>();
    let rao_stirling = distances.map(|dist| {
        let mut sum = 0.0_f64;
        for (i, (ki, pi)) in props.iter().enumerate() {
            for (kj, pj) in props.iter().skip(i + 1) {
                let d = dist
                    .get(&((*ki).clone(), (*kj).clone()))
                    .or_else(|| dist.get(&((*kj).clone(), (*ki).clone())))
                    .copied()
                    .unwrap_or(1.0);
                sum += 2.0 * pi * pj * d;
            }
        }
        sum
    });
    DiversityMetrics {
        shannon,
        simpson,
        effective_number: shannon.exp(),
        rao_stirling,
    }
}

/// Revealed Comparative Advantage (RCA) specialisation index.
#[must_use]
#[allow(clippy::cast_precision_loss)]
pub fn compute_rca(
    entity_field: u64,
    entity_total: u64,
    global_field: u64,
    global_total: u64,
) -> Option<f64> {
    if entity_total == 0 || global_field == 0 || global_total == 0 {
        return None;
    }
    let num = entity_field as f64 / entity_total as f64;
    let den = global_field as f64 / global_total as f64;
    (den > 0.0).then_some(num / den)
}

/// `CiteSpace` structural-temporal sigma pivot score: `(betweenness + 1)^burst_weight`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SigmaScore {
    /// Term or node label.
    pub label: String,
    /// Supplied non-negative betweenness centrality.
    pub betweenness: f64,
    /// Supplied non-negative burst weight (clamped to `<= 50.0` to prevent overflow).
    pub burst_weight: f64,
    /// Combined sigma pivot score (`>= 1.0`).
    pub sigma: f64,
}

/// Compute `CiteSpace` sigma (`Σ`) scores combining betweenness centrality and burst weight.
#[must_use]
pub fn compute_citespace_sigma(
    betweenness: &BTreeMap<String, f64>,
    bursts: &[BurstSignal],
) -> Vec<SigmaScore> {
    let mut out: Vec<SigmaScore> = bursts
        .iter()
        .map(|b| {
            let bet = betweenness.get(&b.label).copied().unwrap_or(0.0);
            let bet_safe = if bet.is_finite() { bet.max(0.0) } else { 0.0 };
            let burst_safe = if b.burst_weight.is_finite() {
                b.burst_weight.clamp(0.0, 50.0)
            } else {
                0.0
            };
            let sigma = (bet_safe + 1.0).powf(burst_safe);
            SigmaScore {
                label: b.label.clone(),
                betweenness: bet_safe,
                burst_weight: burst_safe,
                sigma: if sigma.is_finite() { sigma } else { f64::MAX },
            }
        })
        .collect();
    out.sort_by(|a, b| {
        b.sigma
            .total_cmp(&a.sigma)
            .then_with(|| a.label.cmp(&b.label))
    });
    out
}
