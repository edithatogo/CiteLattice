//! Descriptive corpus profiling, productivity tables, bibliometric laws and missingness audit.
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};

use citelattice_ingest::corpus::CorpusRecord;
use serde::{Deserialize, Serialize};

/// Key-value count row used across distributions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LabelCount {
    /// Category label.
    pub label: String,
    /// Exact integer count.
    pub count: u64,
}

/// Annual production count and optional year-over-year growth rate.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnnualProductionRow {
    /// Publication year.
    pub year: i32,
    /// Number of works published in this year.
    pub publications: u64,
    /// Year-over-year percentage change from previous observed year, if available.
    pub yoy_growth_pct: Option<f64>,
}

/// Full and fractional productivity entry for an author, source, institution or country.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProductivityRow {
    /// Entity label.
    pub entity: String,
    /// Full (whole-count) publication tally.
    pub full_count: u64,
    /// Fractional publication tally (each paper contributes `1 / k`).
    pub fractional_count: f64,
    /// Number of papers where this entity appears first (populated for authors).
    pub first_author_count: u64,
    /// Author dominance factor (`first_author / multi_authored_works`), if defined.
    pub dominance_factor: Option<f64>,
}

/// Bradford's Law three-zone scattering summary over publication sources.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BradfordZones {
    /// Number of sources in Zone 1 (core), Zone 2, and Zone 3.
    pub zone_source_counts: [usize; 3],
    /// Number of articles in Zone 1, Zone 2, and Zone 3.
    pub zone_article_counts: [u64; 3],
}

/// Lotka's Law author-productivity frequency distribution and fitted power-law slope.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LotkaFit {
    /// Pairs of `(papers_published, number_of_authors)`.
    pub distribution: Vec<(u64, u64)>,
    /// Fitted OLS slope exponent `n` in `log(y) = log(c) - n * log(x)`, if estimable.
    pub exponent: Option<f64>,
}

/// Exact missingness audit for key bibliographic fields (zero silent imputation).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MissingnessAudit {
    /// Total records inspected.
    pub total_records: u64,
    /// Field-level `(missing_count, missing_rate)`.
    pub fields: BTreeMap<String, (u64, f64)>,
}

/// Complete descriptive corpus profile (Track 02).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CorpusProfile {
    /// Total number of records.
    pub record_count: u64,
    /// Records with a reported publication year.
    pub dated_records: u64,
    /// Earliest and latest reported publication years.
    pub year_span: Option<(i32, i32)>,
    /// Compound annual growth rate (%), if span >= 1 year and start count > 0.
    pub cagr_pct: Option<f64>,
    /// Annual production series.
    pub annual: Vec<AnnualProductionRow>,
    /// Document type distribution.
    pub document_types: Vec<LabelCount>,
    /// Language distribution.
    pub languages: Vec<LabelCount>,
    /// Share of records with a single reported author.
    pub single_authored_share: f64,
    /// Mean authors per multi-authored work (collaboration index).
    pub collaboration_index: f64,
    /// Share of works with >= 2 distinct reported countries.
    pub international_collaboration_rate: f64,
    /// Top author productivity rows.
    pub authors: Vec<ProductivityRow>,
    /// Source / journal productivity rows.
    pub sources: Vec<ProductivityRow>,
    /// Institution / affiliation productivity rows.
    pub institutions: Vec<ProductivityRow>,
    /// Country productivity rows.
    pub countries: Vec<ProductivityRow>,
    /// Bradford's Law source zones.
    pub bradford: BradfordZones,
    /// Lotka's Law author productivity distribution.
    pub lotka: LotkaFit,
    /// Zipf's Law keyword rank-frequency exponent, if estimable.
    pub zipf_exponent: Option<f64>,
    /// Exact missingness audit.
    pub missingness: MissingnessAudit,
}

fn sorted_label_counts(map: BTreeMap<String, u64>) -> Vec<LabelCount> {
    let mut rows: Vec<LabelCount> = map
        .into_iter()
        .map(|(label, count)| LabelCount { label, count })
        .collect();
    rows.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.label.cmp(&b.label)));
    rows
}

#[allow(clippy::cast_precision_loss)]
fn productivity_table(doc_entities: &[Vec<String>], track_first: bool) -> Vec<ProductivityRow> {
    let mut full = BTreeMap::<String, u64>::new();
    let mut frac = BTreeMap::<String, f64>::new();
    let mut first = BTreeMap::<String, u64>::new();
    let mut multi = BTreeMap::<String, u64>::new();
    for raw in doc_entities {
        let mut seen = BTreeSet::new();
        let ordered: Vec<&str> = raw
            .iter()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty() && seen.insert(*s))
            .collect();
        if ordered.is_empty() {
            continue;
        }
        let share = 1.0 / ordered.len() as f64;
        let is_multi = ordered.len() > 1;
        for (idx, entity) in ordered.iter().enumerate() {
            *full.entry((*entity).to_owned()).or_default() += 1;
            *frac.entry((*entity).to_owned()).or_default() += share;
            if track_first {
                if is_multi {
                    *multi.entry((*entity).to_owned()).or_default() += 1;
                }
                if idx == 0 && is_multi {
                    *first.entry((*entity).to_owned()).or_default() += 1;
                }
            }
        }
    }
    let mut rows: Vec<ProductivityRow> = full
        .into_iter()
        .map(|(entity, full_count)| {
            let f_count = frac.get(&entity).copied().unwrap_or(0.0);
            let fa = first.get(&entity).copied().unwrap_or(0);
            let dom = if track_first {
                let m = multi.get(&entity).copied().unwrap_or(0);
                (m > 0).then_some(fa as f64 / m as f64)
            } else {
                None
            };
            ProductivityRow {
                entity,
                full_count,
                fractional_count: f_count,
                first_author_count: fa,
                dominance_factor: dom,
            }
        })
        .collect();
    rows.sort_by(|a, b| {
        b.full_count
            .cmp(&a.full_count)
            .then_with(|| a.entity.cmp(&b.entity))
    });
    rows
}

#[allow(clippy::cast_precision_loss)]
fn ols_log_slope(points: &[(f64, f64)]) -> Option<f64> {
    if points.len() < 2 {
        return None;
    }
    let n = points.len() as f64;
    let sum_x: f64 = points.iter().map(|(x, _)| x.ln()).sum();
    let sum_y: f64 = points.iter().map(|(_, y)| y.ln()).sum();
    let sum_prod: f64 = points.iter().map(|(x, y)| x.ln() * y.ln()).sum();
    let sum_xx: f64 = points.iter().map(|(x, _)| x.ln() * x.ln()).sum();
    let denom = n * sum_xx - sum_x * sum_x;
    if denom.abs() < 1e-12 {
        return None;
    }
    Some(-(n * sum_prod - sum_x * sum_y) / denom)
}

#[allow(clippy::cast_precision_loss)]
fn compute_bradford(sources: &[ProductivityRow]) -> BradfordZones {
    let total: u64 = sources.iter().map(|s| s.full_count).sum();
    if total == 0 {
        return BradfordZones {
            zone_source_counts: [0, 0, 0],
            zone_article_counts: [0, 0, 0],
        };
    }
    let third = (total as f64) / 3.0;
    let mut zone_sources = [0_usize; 3];
    let mut zone_articles = [0_u64; 3];
    let mut cum = 0_u64;
    for s in sources {
        let z = if (cum as f64) < third {
            0
        } else if (cum as f64) < 2.0 * third {
            1
        } else {
            2
        };
        zone_sources[z] += 1;
        zone_articles[z] += s.full_count;
        cum += s.full_count;
    }
    BradfordZones {
        zone_source_counts: zone_sources,
        zone_article_counts: zone_articles,
    }
}

#[allow(clippy::cast_precision_loss)]
fn compute_missingness(records: &[CorpusRecord]) -> MissingnessAudit {
    let total = records.len() as u64;
    let rate = |missing: u64| {
        if total > 0 {
            missing as f64 / total as f64
        } else {
            0.0
        }
    };
    let mut fields = BTreeMap::new();
    let m_year = records
        .iter()
        .filter(|r| r.publication_year.is_none())
        .count() as u64;
    let m_doi = records.iter().filter(|r| r.doi.is_none()).count() as u64;
    let m_auth = records.iter().filter(|r| r.authors.is_empty()).count() as u64;
    let m_jour = records.iter().filter(|r| r.journal.is_none()).count() as u64;
    let m_kw = records.iter().filter(|r| r.keywords.is_empty()).count() as u64;
    let m_refs = records.iter().filter(|r| r.references.is_empty()).count() as u64;
    let m_cites = records
        .iter()
        .filter(|r| r.citation_count.is_none())
        .count() as u64;
    let m_aff = records.iter().filter(|r| r.affiliations.is_empty()).count() as u64;
    let m_abs = records.iter().filter(|r| r.abstract_text.is_none()).count() as u64;
    for (k, v) in [
        ("publication_year", m_year),
        ("doi", m_doi),
        ("authors", m_auth),
        ("journal", m_jour),
        ("keywords", m_kw),
        ("references", m_refs),
        ("citation_count", m_cites),
        ("affiliations", m_aff),
        ("abstract_text", m_abs),
    ] {
        fields.insert(k.to_owned(), (v, rate(v)));
    }
    MissingnessAudit {
        total_records: total,
        fields,
    }
}

/// Compute a complete descriptive profile, productivity tables, bibliometric laws and missingness audit.
#[must_use]
#[allow(clippy::cast_precision_loss, clippy::too_many_lines)]
pub fn analyze_corpus(records: &[CorpusRecord]) -> CorpusProfile {
    let record_count = records.len() as u64;
    let mut annual_map = BTreeMap::<i32, u64>::new();
    let mut doc_types = BTreeMap::<String, u64>::new();
    let mut langs = BTreeMap::<String, u64>::new();
    let mut kw_freq = BTreeMap::<String, u64>::new();
    let mut single_authored = 0_u64;
    let mut multi_docs = 0_u64;
    let mut multi_author_sum = 0_u64;
    let mut intl_docs = 0_u64;

    let mut author_lists = Vec::with_capacity(records.len());
    let mut source_lists = Vec::with_capacity(records.len());
    let mut inst_lists = Vec::with_capacity(records.len());
    let mut country_lists = Vec::with_capacity(records.len());

    for r in records {
        if let Some(y) = r.publication_year {
            *annual_map.entry(y).or_default() += 1;
        }
        if let Some(dt) = &r.document_type {
            *doc_types.entry(dt.clone()).or_default() += 1;
        }
        if let Some(la) = &r.language {
            *langs.entry(la.clone()).or_default() += 1;
        }
        if r.authors.len() == 1 {
            single_authored += 1;
        } else if r.authors.len() > 1 {
            multi_docs += 1;
            multi_author_sum += r.authors.len() as u64;
        }
        let distinct_countries: BTreeSet<&str> = r.countries.iter().map(String::as_str).collect();
        if distinct_countries.len() >= 2 {
            intl_docs += 1;
        }
        for kw in &r.keywords {
            *kw_freq.entry(kw.to_ascii_lowercase()).or_default() += 1;
        }
        author_lists.push(r.authors.clone());
        source_lists.push(r.journal.iter().cloned().collect());
        inst_lists.push(r.affiliations.clone());
        country_lists.push(r.countries.clone());
    }

    let mut prev_count: Option<u64> = None;
    let annual: Vec<AnnualProductionRow> = annual_map
        .iter()
        .map(|(&year, &publications)| {
            let yoy = prev_count
                .filter(|&p| p > 0)
                .map(|p| ((publications as f64 - p as f64) / p as f64) * 100.0);
            prev_count = Some(publications);
            AnnualProductionRow {
                year,
                publications,
                yoy_growth_pct: yoy,
            }
        })
        .collect();
    let dated_records: u64 = annual.iter().map(|a| a.publications).sum();
    let year_span = match (annual.first(), annual.last()) {
        (Some(f), Some(l)) => Some((f.year, l.year)),
        _ => None,
    };
    let cagr_pct = match (annual.first(), annual.last()) {
        (Some(f), Some(l)) if l.year > f.year && f.publications > 0 && l.publications > 0 => {
            let years = f64::from(l.year - f.year);
            Some(((l.publications as f64 / f.publications as f64).powf(1.0 / years) - 1.0) * 100.0)
        }
        _ => None,
    };

    let authors = productivity_table(&author_lists, true);
    let sources = productivity_table(&source_lists, false);
    let institutions = productivity_table(&inst_lists, false);
    let countries = productivity_table(&country_lists, false);
    let bradford = compute_bradford(&sources);

    let mut lotka_map = BTreeMap::<u64, u64>::new();
    for a in &authors {
        *lotka_map.entry(a.full_count).or_default() += 1;
    }
    let lotka_points: Vec<(f64, f64)> = lotka_map
        .iter()
        .map(|(&p, &cnt)| (p as f64, cnt as f64))
        .collect();
    let lotka = LotkaFit {
        distribution: lotka_map.into_iter().collect(),
        exponent: ols_log_slope(&lotka_points),
    };

    let mut kw_counts: Vec<u64> = kw_freq.into_values().collect();
    kw_counts.sort_unstable_by(|a, b| b.cmp(a));
    let zipf_pts: Vec<(f64, f64)> = kw_counts
        .into_iter()
        .enumerate()
        .map(|(i, c)| ((i + 1) as f64, c as f64))
        .collect();

    CorpusProfile {
        record_count,
        dated_records,
        year_span,
        cagr_pct,
        annual,
        document_types: sorted_label_counts(doc_types),
        languages: sorted_label_counts(langs),
        single_authored_share: if record_count > 0 {
            single_authored as f64 / record_count as f64
        } else {
            0.0
        },
        collaboration_index: if multi_docs > 0 {
            multi_author_sum as f64 / multi_docs as f64
        } else {
            0.0
        },
        international_collaboration_rate: if record_count > 0 {
            intl_docs as f64 / record_count as f64
        } else {
            0.0
        },
        authors,
        sources,
        institutions,
        countries,
        bradford,
        lotka,
        zipf_exponent: ols_log_slope(&zipf_pts),
        missingness: compute_missingness(records),
    }
}

/// Country Single-Country (SCP) vs Multiple-Country (MCP) publication row (`bibliometrix`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CountryCollaborationRow {
    /// First listed (lead / corresponding) country label.
    pub country: String,
    /// Total attributed publications (`scp + mcp`).
    pub articles: u64,
    /// Single-country publications.
    pub scp: u64,
    /// Multiple-country publications.
    pub mcp: u64,
    /// Share of multiple-country publications (`mcp / articles`).
    pub mcp_ratio: f64,
}

/// Author annual production and citation-velocity row (`bibliometrix::authorProdOverTime`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AuthorYearProductionRow {
    /// Author name.
    pub author: String,
    /// Publication year.
    pub year: i32,
    /// Distinct works published by this author in `year`.
    pub publications: u64,
    /// Sum of observed (non-null) citation counts.
    pub observed_citations: u64,
    /// Works in this `(author, year)` cell with missing citation counts.
    pub missing_citation_works: u64,
    /// Mean observed citations per year relative to explicit `reference_year`.
    pub citations_per_year: Option<f64>,
}

/// Compute country-level SCP vs MCP collaboration statistics (first-listed country attribution).
#[must_use]
#[allow(clippy::cast_precision_loss)]
pub fn compute_country_collaboration(records: &[CorpusRecord]) -> Vec<CountryCollaborationRow> {
    let mut map = BTreeMap::<String, (String, u64, u64)>::new();
    for r in records {
        let mut distinct = BTreeSet::new();
        let mut lead: Option<(String, String)> = None;
        for c in &r.countries {
            let trimmed = c.trim();
            if !trimmed.is_empty() {
                let norm = trimmed.to_ascii_lowercase();
                if lead.is_none() {
                    lead = Some((norm.clone(), trimmed.to_owned()));
                }
                distinct.insert(norm);
            }
        }
        if let Some((norm, display)) = lead {
            let entry = map.entry(norm).or_insert_with(|| (display, 0, 0));
            if distinct.len() >= 2 {
                entry.2 += 1;
            } else {
                entry.1 += 1;
            }
        }
    }
    let mut rows: Vec<CountryCollaborationRow> = map
        .into_values()
        .map(|(country, scp, mcp)| {
            let articles = scp + mcp;
            CountryCollaborationRow {
                country,
                articles,
                scp,
                mcp,
                mcp_ratio: if articles > 0 {
                    mcp as f64 / articles as f64
                } else {
                    0.0
                },
            }
        })
        .collect();
    rows.sort_by(|a, b| {
        b.articles
            .cmp(&a.articles)
            .then_with(|| a.country.cmp(&b.country))
    });
    rows
}

/// Compute annual author production and citation velocity using an explicit `reference_year`.
#[must_use]
#[allow(clippy::cast_precision_loss)]
pub fn compute_author_production_over_time(
    records: &[CorpusRecord],
    top_n: usize,
    reference_year: i32,
) -> Vec<AuthorYearProductionRow> {
    let mut totals = BTreeMap::<String, u64>::new();
    for r in records {
        let seen: BTreeSet<String> = r
            .authors
            .iter()
            .map(|a| a.trim().to_owned())
            .filter(|a| !a.is_empty())
            .collect();
        for a in seen {
            *totals.entry(a).or_default() += 1;
        }
    }
    let mut ranked: Vec<(String, u64)> = totals.into_iter().collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let keep: BTreeSet<String> = ranked.into_iter().take(top_n).map(|(a, _)| a).collect();

    let mut cells = BTreeMap::<(String, i32), (u64, u64, u64, u64)>::new();
    for r in records {
        let Some(year) = r.publication_year else {
            continue;
        };
        let seen: BTreeSet<String> = r
            .authors
            .iter()
            .map(|a| a.trim().to_owned())
            .filter(|a| !a.is_empty() && keep.contains(a))
            .collect();
        for a in seen {
            let c = cells.entry((a, year)).or_insert((0, 0, 0, 0));
            c.0 += 1;
            if let Some(cnt) = r.citation_count {
                c.1 += cnt;
                c.2 += 1;
            } else {
                c.3 += 1;
            }
        }
    }

    cells
        .into_iter()
        .map(
            |(
                (author, year),
                (publications, observed_citations, obs_n, missing_citation_works),
            )| {
                let age = f64::from((reference_year - year + 1).max(1));
                let citations_per_year =
                    (obs_n > 0).then_some((observed_citations as f64 / obs_n as f64) / age);
                AuthorYearProductionRow {
                    author,
                    year,
                    publications,
                    observed_citations,
                    missing_citation_works,
                    citations_per_year,
                }
            },
        )
        .collect()
}
