//! Extended citation impact indices, baseline normalisation and RPYS spectroscopy.
#![forbid(unsafe_code)]

use std::collections::BTreeMap;

use citelattice_ingest::corpus::CorpusRecord;
use serde::{Deserialize, Serialize};

/// Reference Publication Year Spectroscopy (RPYS) row.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RpysRow {
    /// Cited reference publication year.
    pub year: i32,
    /// Raw count of cited references in this year.
    pub count: u64,
    /// Deviation from the 5-year rolling median (positive peaks mark seminal years).
    pub deviation_from_median: f64,
}

/// Complete extended citation suite (Track 02).
///
/// `m_index` requires an explicit caller-supplied `reference_year` (never wall clock).
/// Field-normalised impact (`mncs`) strictly requires caller-supplied baselines.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExtendedCitationSuite {
    /// Total publications supplied.
    pub works: u64,
    /// Publications with observed citation counts.
    pub observed_works: u64,
    /// Exact total citations across observed works.
    pub total_citations: u128,
    /// Total self-citations when reported.
    pub total_self_citations: u128,
    /// Total citations excluding reported self-citations.
    pub net_citations_excluding_self: u128,
    /// Hirsch h-index.
    pub h_index: u64,
    /// Egghe g-index capped at actual supplied `N`.
    pub g_index: u64,
    /// Number of works with >= 10 citations.
    pub i10_index: u64,
    /// Zhang e-index: excess citations inside the h-core.
    pub e_index: f64,
    /// Hirsch m-index: `h / (reference_year - first_year + 1)`.
    pub m_index: Option<f64>,
    /// J-index: `h + sqrt(sum_h_core_excess)`.
    pub j_index: f64,
    /// Mean citations per observed work.
    pub mean_citations: f64,
    /// Median citation age relative to `reference_year`.
    pub citation_half_life_years: Option<f64>,
    /// Mean normalised citation score (FWCI/MNCS) over baseline-matched works only.
    pub mncs: Option<f64>,
    /// Count of works covered by a supplied `(field, year)` baseline.
    pub normalised_covered_works: u64,
    /// Share of baseline-covered works at or above the top-10% threshold (when supplied).
    pub top_10pct_share: Option<f64>,
    /// RPYS yearly reference counts and rolling-median deviations.
    pub rpys: Vec<RpysRow>,
}

fn core_indices(mut counts: Vec<u64>) -> (u64, u64, u64, f64, u128) {
    counts.sort_unstable_by(|a, b| b.cmp(a));
    let mut h = 0_u64;
    let mut g = 0_u64;
    let mut i10 = 0_u64;
    let mut total = 0_u128;
    for (idx, &c) in counts.iter().enumerate() {
        let rank = (idx + 1) as u64;
        total += u128::from(c);
        if c >= rank {
            h = rank;
        }
        if total >= u128::from(rank) * u128::from(rank) {
            g = rank;
        }
        if c >= 10 {
            i10 += 1;
        }
    }
    let h_usize = usize::try_from(h).unwrap_or(0);
    let h_core_sum: u128 = counts.iter().take(h_usize).map(|&c| u128::from(c)).sum();
    let h_sq = u128::from(h) * u128::from(h);
    let excess = h_core_sum.saturating_sub(h_sq);
    #[allow(clippy::cast_precision_loss)]
    let e_index = (excess as f64).sqrt();
    (h, g, i10, e_index, total)
}

fn median_5(values: &[u64]) -> f64 {
    let mut sorted = values.to_vec();
    sorted.sort_unstable();
    let mid = sorted.len() / 2;
    #[allow(clippy::cast_precision_loss)]
    if sorted.len().is_multiple_of(2) && mid > 0 {
        f64::midpoint(sorted[mid - 1] as f64, sorted[mid] as f64)
    } else {
        sorted[mid] as f64
    }
}

/// Compute RPYS series from explicit reference publication years.
#[must_use]
#[allow(clippy::cast_precision_loss)]
pub fn compute_rpys(reference_years: &[i32]) -> Vec<RpysRow> {
    let mut map = BTreeMap::<i32, u64>::new();
    for &y in reference_years {
        *map.entry(y).or_default() += 1;
    }
    let rows: Vec<(i32, u64)> = map.into_iter().collect();
    rows.iter()
        .enumerate()
        .map(|(i, &(year, count))| {
            let start = i.saturating_sub(2);
            let end = (i + 3).min(rows.len());
            let window: Vec<u64> = rows[start..end].iter().map(|r| r.1).collect();
            let med = median_5(&window);
            RpysRow {
                year,
                count,
                deviation_from_median: count as f64 - med,
            }
        })
        .collect()
}

/// Compute extended citation indices over a corpus using explicit baselines.
///
/// `field_baselines` maps `(field, year) -> expected_citations`. Works lacking
/// a matching baseline are excluded from `mncs` and reflected in `normalised_covered_works`.
#[must_use]
#[allow(clippy::cast_precision_loss)]
pub fn analyze_extended_citations(
    records: &[CorpusRecord],
    reference_year: i32,
    field_baselines: &BTreeMap<(String, i32), f64>,
    top_10pct_thresholds: &BTreeMap<(String, i32), u64>,
    reference_years: &[i32],
) -> ExtendedCitationSuite {
    let counts: Vec<u64> = records.iter().filter_map(|r| r.citation_count).collect();
    let observed_works = counts.len() as u64;
    let (h, g, i10, e_index, total) = core_indices(counts);
    let total_self: u128 = records
        .iter()
        .filter_map(|r| r.self_citations)
        .map(u128::from)
        .sum();
    let net_ex_self = total.saturating_sub(total_self);
    let first_year = records.iter().filter_map(|r| r.publication_year).min();
    let m_index = first_year.and_then(|fy| {
        let span = i64::from(reference_year) - i64::from(fy) + 1;
        (span > 0).then_some(h as f64 / span as f64)
    });

    let mut weighted_ages = Vec::new();
    let mut norm_sum = 0.0_f64;
    let mut norm_n = 0_u64;
    let mut top10_hits = 0_u64;
    let mut top10_n = 0_u64;

    for r in records {
        let Some(c) = r.citation_count else {
            continue;
        };
        if let Some(y) = r.publication_year {
            let age = (i64::from(reference_year) - i64::from(y)).max(0) as f64;
            if c > 0 {
                weighted_ages.push((age, c));
            }
            if let Some(field) = &r.field {
                let key = (field.clone(), y);
                if let Some(&expected) = field_baselines.get(&key)
                    && expected > 0.0
                {
                    norm_sum += c as f64 / expected;
                    norm_n += 1;
                }
                if let Some(&thresh) = top_10pct_thresholds.get(&key) {
                    top10_n += 1;
                    if c >= thresh {
                        top10_hits += 1;
                    }
                }
            }
        }
    }

    weighted_ages.sort_by(|a, b| a.0.total_cmp(&b.0));
    let age_total: u128 = weighted_ages.iter().map(|&(_, c)| u128::from(c)).sum();
    let citation_half_life_years = if age_total > 0 {
        let mut cum = 0_u128;
        let half = age_total / 2;
        weighted_ages
            .iter()
            .find(|&&(_, c)| {
                cum += u128::from(c);
                cum >= half
            })
            .map(|&(age, _)| age)
    } else {
        None
    };

    ExtendedCitationSuite {
        works: records.len() as u64,
        observed_works,
        total_citations: total,
        total_self_citations: total_self,
        net_citations_excluding_self: net_ex_self,
        h_index: h,
        g_index: g,
        i10_index: i10,
        e_index,
        m_index,
        j_index: h as f64 + e_index,
        mean_citations: if observed_works > 0 {
            total as f64 / observed_works as f64
        } else {
            0.0
        },
        citation_half_life_years,
        mncs: (norm_n > 0).then_some(norm_sum / norm_n as f64),
        normalised_covered_works: norm_n,
        top_10pct_share: (top10_n > 0).then_some(top10_hits as f64 / top10_n as f64),
        rpys: compute_rpys(reference_years),
    }
}

/// Multi-RPYS row stratifying reference-year counts and deviations by citing year (`CRExplorer`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MultiRpysRow {
    /// Publication year of the citing records.
    pub citing_year: i32,
    /// Extracted publication year of the cited references (`1800..=2100`).
    pub cited_year: i32,
    /// Number of reference assertions in `(citing_year, cited_year)`.
    pub count: u64,
    /// Deviation from the 5-year rolling median within `citing_year`.
    pub deviation_from_median: f64,
}

/// Compute Multi-RPYS matrix (`citing_year × cited_year`) by reusing [`compute_rpys`].
#[must_use]
pub fn compute_multi_rpys(records: &[CorpusRecord]) -> Vec<MultiRpysRow> {
    let mut by_citing = BTreeMap::<i32, Vec<i32>>::new();
    for r in records {
        let Some(cy) = r.publication_year else {
            continue;
        };
        let entry = by_citing.entry(cy).or_default();
        for raw_ref in &r.references {
            for token in raw_ref.split(|c: char| !c.is_ascii_digit()) {
                if token.len() == 4
                    && let Ok(yr) = token.parse::<i32>()
                    && (1800..=2100).contains(&yr)
                {
                    entry.push(yr);
                    break;
                }
            }
        }
    }
    let mut out = Vec::new();
    for (citing_year, ref_years) in by_citing {
        if ref_years.is_empty() {
            continue;
        }
        for row in compute_rpys(&ref_years) {
            out.push(MultiRpysRow {
                citing_year,
                cited_year: row.year,
                count: row.count,
                deviation_from_median: row.deviation_from_median,
            });
        }
    }
    out
}
