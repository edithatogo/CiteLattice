//! Deterministic diffusion forecasting and Value-of-Information (VOI) interop kernels (Track 11).
#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};

/// Fitted Bass innovation-diffusion model parameters and fit errors.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BassFit {
    /// Coefficient of innovation `p`.
    pub p: f64,
    /// Coefficient of imitation `q`.
    pub q: f64,
    /// Market / cumulative adoption ceiling `m`.
    pub m: f64,
    /// Root mean squared error over supplied periods.
    pub rmse: f64,
    /// Mean absolute error over supplied periods.
    pub mae: f64,
    /// One-step-ahead cumulative predictions matching input length.
    pub fitted: Vec<f64>,
}

/// Exact Value-of-Information summary over a simulation net-benefit matrix (`[sample][strategy]`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VoiSummary {
    /// Number of Monte Carlo / scenario samples.
    pub samples: usize,
    /// Number of candidate decision strategies.
    pub strategies: usize,
    /// Index of the optimal strategy under current uncertainty.
    pub optimal_strategy: usize,
    /// Expected net benefit of the current optimal strategy.
    pub expected_best_current: f64,
    /// Expected value of perfect information (EVPI >= 0).
    pub evpi: f64,
}

/// Expected Value of Sample Information (EVSI) and Expected Net Benefit of Sampling (ENBS).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EvsiResult {
    /// Computed EVSI (per-decision or population-scaled).
    pub evsi: f64,
    /// Supplied study cost.
    pub study_cost: f64,
    /// ENBS = EVSI - `study_cost`.
    pub enbs: f64,
}

fn bass_cumulative(p: f64, q: f64, m: f64, t: f64) -> f64 {
    let exp_term = (-(p + q) * t).exp();
    m * (1.0 - exp_term) / (1.0 + (q / p.max(1e-9)) * exp_term)
}

/// Fit a deterministic Bass diffusion curve to cumulative adoption counts via bounded grid search.
#[must_use]
#[allow(clippy::cast_precision_loss)]
pub fn fit_bass_diffusion(cumulative: &[f64]) -> Option<BassFit> {
    if cumulative.len() < 3 {
        return None;
    }
    let last = *cumulative.last()?;
    if last <= 0.0 || !last.is_finite() {
        return None;
    }
    let mut best = (0.03_f64, 0.3_f64, last * 1.2, f64::INFINITY);
    for p_step in 1..=10 {
        let p = f64::from(p_step) * 0.02;
        for q_step in 1..=15 {
            let q = f64::from(q_step) * 0.05;
            for m_step in 0..=10 {
                let m = last * (1.0 + f64::from(m_step) * 0.2);
                let sse: f64 = cumulative
                    .iter()
                    .enumerate()
                    .map(|(i, &y)| {
                        let pred = bass_cumulative(p, q, m, (i + 1) as f64);
                        (pred - y).powi(2)
                    })
                    .sum();
                if sse < best.3 {
                    best = (p, q, m, sse);
                }
            }
        }
    }
    let (p, q, m, _) = best;
    let fitted: Vec<f64> = (1..=cumulative.len())
        .map(|t| bass_cumulative(p, q, m, t as f64))
        .collect();
    let n = cumulative.len() as f64;
    let rmse = (fitted
        .iter()
        .zip(cumulative)
        .map(|(a, b)| (a - b).powi(2))
        .sum::<f64>()
        / n)
        .sqrt();
    let mae = fitted
        .iter()
        .zip(cumulative)
        .map(|(a, b)| (a - b).abs())
        .sum::<f64>()
        / n;
    Some(BassFit {
        p,
        q,
        m,
        rmse,
        mae,
        fitted,
    })
}

/// Compute exact EVPI from a net-benefit matrix (`rows = samples`, `cols = strategies`).
#[must_use]
#[allow(clippy::cast_precision_loss)]
pub fn compute_evpi(net_benefits: &[Vec<f64>]) -> Option<VoiSummary> {
    let samples = net_benefits.len();
    let strategies = net_benefits.first()?.len();
    if samples == 0 || strategies == 0 || net_benefits.iter().any(|r| r.len() != strategies) {
        return None;
    }
    let mut means = vec![0.0_f64; strategies];
    let mut max_per_sample = 0.0_f64;
    for row in net_benefits {
        let mut row_max = f64::NEG_INFINITY;
        for (j, &nb) in row.iter().enumerate() {
            means[j] += nb;
            if nb > row_max {
                row_max = nb;
            }
        }
        max_per_sample += row_max;
    }
    for m in &mut means {
        *m /= samples as f64;
    }
    let (optimal_strategy, &expected_best_current) =
        means.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1))?;
    let expected_perfect = max_per_sample / samples as f64;
    let evpi = (expected_perfect - expected_best_current).max(0.0);
    Some(VoiSummary {
        samples,
        strategies,
        optimal_strategy,
        expected_best_current,
        evpi,
    })
}

/// Compute grouped EVPPI from pre-grouped conditional expectations (one row per group bin).
#[must_use]
pub fn compute_evppi_from_groups(group_means: &[Vec<f64>], baseline_best: f64) -> Option<f64> {
    let voi = compute_evpi(group_means)?;
    let expected_with_info = voi.expected_best_current + voi.evpi;
    Some((expected_with_info - baseline_best).max(0.0))
}

/// Compute ENBS given a population-scaled EVSI estimate and study cost.
#[must_use]
pub fn compute_enbs(evsi: f64, study_cost: f64) -> EvsiResult {
    EvsiResult {
        evsi,
        study_cost,
        enbs: evsi - study_cost,
    }
}
