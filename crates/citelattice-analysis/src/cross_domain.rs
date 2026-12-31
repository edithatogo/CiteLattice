//! Cross-domain research objects (funding, trials, patents, policy, datasets) and opt-in demographics.
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};

use citelattice_ingest::corpus::CorpusRecord;
use serde::{Deserialize, Serialize};

/// Currency-isolated funding total (mixed currencies are never summed).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CurrencyTotal {
    /// Explicit ISO-4217 currency code.
    pub currency: String,
    /// Sum of reported award amounts in this currency.
    pub amount: f64,
    /// Number of grant assertions carrying this currency.
    pub grant_count: u64,
}

/// Funder summary with unique linked outputs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FunderSummary {
    /// Normalised funder label.
    pub funder: String,
    /// Distinct publications acknowledging this funder.
    pub output_count: u64,
    /// Distinct non-empty grant identifiers recorded.
    pub grant_count: u64,
}

/// Complete cross-domain research-object summary (Track 05).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CrossDomainSummary {
    /// Publications with at least one funding assertion.
    pub funded_outputs: u64,
    /// Funding breakdown by normalised funder name.
    pub funders: Vec<FunderSummary>,
    /// Reported funding amounts grouped strictly by currency.
    pub currency_totals: Vec<CurrencyTotal>,
    /// Distinct clinical trial IDs linked across the corpus.
    pub linked_trials: u64,
    /// Distinct patent IDs linked across the corpus.
    pub linked_patents: u64,
    /// Distinct policy document IDs linked across the corpus.
    pub linked_policies: u64,
    /// Distinct dataset IDs linked across the corpus.
    pub linked_datasets: u64,
    /// Distinct software IDs linked across the corpus.
    pub linked_software: u64,
    /// Works flagged as retracted by their source.
    pub retracted_count: u64,
    /// Open-access status counts.
    pub open_access_counts: BTreeMap<String, u64>,
    /// Mean of explicitly imported FCR values (never fabricated locally).
    pub mean_imported_fcr: Option<f64>,
    /// Mean of explicitly imported RCR values (never fabricated locally).
    pub mean_imported_rcr: Option<f64>,
}

/// Ethics-gated opt-in demographic breakdown (absorbs `sciprocessor::GenderAnalyzer`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DemographicBreakdown {
    /// Total author-instance slots evaluated.
    pub total_author_slots: u64,
    /// Counts per caller-supplied label plus `"unknown"`.
    pub label_counts: BTreeMap<String, u64>,
    /// Share of slots left `"unknown"` because no caller-supplied mapping existed.
    pub unknown_rate: f64,
    /// Mandatory ethics & non-self-reported disclosure statement.
    pub ethics_disclosure: String,
}

fn normalize_funder(raw: &str) -> String {
    raw.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_uppercase()
}

/// Aggregate funding, trials, patents, policy, datasets, software, OA and imported FCR/RCR.
#[must_use]
#[allow(clippy::cast_precision_loss, clippy::too_many_lines)]
pub fn analyze_cross_domain(records: &[CorpusRecord]) -> CrossDomainSummary {
    let mut funded_outputs = 0_u64;
    let mut outputs_by_funder = BTreeMap::<String, u64>::new();
    let mut funder_grants = BTreeMap::<String, BTreeSet<String>>::new();
    let mut currencies = BTreeMap::<String, (f64, u64)>::new();
    let mut trials = BTreeSet::new();
    let mut patents = BTreeSet::new();
    let mut policies = BTreeSet::new();
    let mut datasets = BTreeSet::new();
    let mut software = BTreeSet::new();
    let mut retracted_count = 0_u64;
    let mut oa_counts = BTreeMap::<String, u64>::new();
    let mut fcr_vals = Vec::new();
    let mut rcr_vals = Vec::new();

    for r in records {
        if !r.funding.is_empty() {
            funded_outputs += 1;
            let mut seen_funders = BTreeSet::new();
            for f in &r.funding {
                let norm = normalize_funder(&f.funder);
                if seen_funders.insert(norm.clone()) {
                    *outputs_by_funder.entry(norm.clone()).or_default() += 1;
                }
                if let Some(gid) = &f.grant_id
                    && !gid.trim().is_empty()
                {
                    funder_grants
                        .entry(norm)
                        .or_default()
                        .insert(gid.trim().to_owned());
                }
                if let (Some(amount), Some(currency)) = (f.amount, &f.currency)
                    && amount.is_finite()
                {
                    let code = currency.trim().to_ascii_uppercase();
                    if !code.is_empty() {
                        let entry = currencies.entry(code).or_insert((0.0, 0));
                        entry.0 += amount;
                        entry.1 += 1;
                    }
                }
            }
        }
        trials.extend(r.trial_ids.iter().cloned());
        patents.extend(r.patent_ids.iter().cloned());
        policies.extend(r.policy_ids.iter().cloned());
        datasets.extend(r.dataset_ids.iter().cloned());
        software.extend(r.software_ids.iter().cloned());
        if r.retracted {
            retracted_count += 1;
        }
        if let Some(oa) = &r.open_access {
            *oa_counts.entry(oa.to_ascii_lowercase()).or_default() += 1;
        }
        if let Some(fcr) = r.imported_fcr
            && fcr.is_finite()
        {
            fcr_vals.push(fcr);
        }
        if let Some(rcr) = r.imported_rcr
            && rcr.is_finite()
        {
            rcr_vals.push(rcr);
        }
    }

    let mut funders: Vec<FunderSummary> = outputs_by_funder
        .into_iter()
        .map(|(funder, output_count)| {
            let grant_count = funder_grants.get(&funder).map_or(0, |s| s.len() as u64);
            FunderSummary {
                funder,
                output_count,
                grant_count,
            }
        })
        .collect();
    funders.sort_by(|a, b| {
        b.output_count
            .cmp(&a.output_count)
            .then_with(|| a.funder.cmp(&b.funder))
    });

    let currency_totals = currencies
        .into_iter()
        .map(|(currency, (amount, grant_count))| CurrencyTotal {
            currency,
            amount,
            grant_count,
        })
        .collect();

    CrossDomainSummary {
        funded_outputs,
        funders,
        currency_totals,
        linked_trials: trials.len() as u64,
        linked_patents: patents.len() as u64,
        linked_policies: policies.len() as u64,
        linked_datasets: datasets.len() as u64,
        linked_software: software.len() as u64,
        retracted_count,
        open_access_counts: oa_counts,
        mean_imported_fcr: (!fcr_vals.is_empty())
            .then(|| fcr_vals.iter().sum::<f64>() / fcr_vals.len() as f64),
        mean_imported_rcr: (!rcr_vals.is_empty())
            .then(|| rcr_vals.iter().sum::<f64>() / rcr_vals.len() as f64),
    }
}

/// Opt-in demographic breakdown using only an explicit caller-supplied mapping.
#[must_use]
#[allow(clippy::cast_precision_loss)]
pub fn analyze_demographics_opt_in(
    records: &[CorpusRecord],
    custom_map: &BTreeMap<String, String>,
) -> DemographicBreakdown {
    let mut counts = BTreeMap::<String, u64>::new();
    let mut total = 0_u64;
    let mut unknown = 0_u64;
    for r in records {
        for author in &r.authors {
            total += 1;
            let key = author.trim().to_ascii_lowercase();
            if let Some(label) = custom_map.get(&key) {
                *counts.entry(label.clone()).or_default() += 1;
            } else {
                unknown += 1;
                *counts.entry("unknown".to_owned()).or_default() += 1;
            }
        }
    }
    DemographicBreakdown {
        total_author_slots: total,
        label_counts: counts,
        unknown_rate: if total > 0 {
            unknown as f64 / total as f64
        } else {
            0.0
        },
        ethics_disclosure: "Opt-in caller-supplied labels only; not self-reported identity. Do not use for individual evaluation or hiring decisions.".to_owned(),
    }
}
