//! Additional `pybibx` analytical workflows: term growth, portfolio, collaboration impact/brokerage,
//! knowledge diffusion, sleeping-beauty princes, reference citation matrix, and temporal slices.
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};

use citelattice_ingest::corpus::CorpusRecord;
use citelattice_ingest::transforms::EntityField;
use citelattice_network::DirectedCitation;
use citelattice_network::centrality::{UndirectedEdge, node_centralities};
use citelattice_network::cooccurrence::{SimilarityMetric, build_cooccurrence};
use serde::{Deserialize, Serialize};

use crate::emergence::SleepingBeautyCandidate;

/// Annual and cumulative term-growth time series.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TermGrowthSeries {
    /// Lowercase keyword/term.
    pub term: String,
    /// Per-year document counts.
    pub annual: BTreeMap<i32, u64>,
    /// Cumulative document counts ordered by year.
    pub cumulative: BTreeMap<i32, u64>,
    /// Total document count across all observed years.
    pub total: u64,
}

/// Strategic quadrant for productivity vs mean observed citation impact.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PortfolioQuadrant {
    /// At or above median productivity and impact.
    Star,
    /// Below median productivity, at or above median impact.
    QuestionMark,
    /// At or above median productivity, below median impact.
    CashCow,
    /// Below median productivity and impact.
    LowActivity,
}

/// Single entity row inside a portfolio quadrant summary.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PortfolioEntry {
    /// Entity label.
    pub entity: String,
    /// Distinct publications attributed to this entity.
    pub publications: u64,
    /// Sum of observed (non-null) citation counts.
    pub observed_citations: u64,
    /// Number of works with missing (`None`) citation counts (never imputed as zero).
    pub missing_citation_works: u64,
    /// Mean citation count over observed works only (`None` when zero works observed).
    pub mean_citations: Option<f64>,
    /// Strategic quadrant classification.
    pub quadrant: PortfolioQuadrant,
}

/// Corpus-wide portfolio matrix comparing productivity and mean observed impact.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PortfolioSummary {
    /// Median publication count across included entities.
    pub median_publications: f64,
    /// Median mean-observed citation count across entities with observed citations.
    pub median_mean_citations: f64,
    /// Sorted entity entries.
    pub entries: Vec<PortfolioEntry>,
}

/// Solo vs collaborative citation impact per entity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CollaborationImpactRow {
    /// Entity label.
    pub entity: String,
    /// Works with a single entity in this field.
    pub solo_works: u64,
    /// Works with >= 2 distinct entities in this field.
    pub collaborative_works: u64,
    /// Mean observed citations on solo works.
    pub solo_mean_citations: Option<f64>,
    /// Mean observed citations on collaborative works.
    pub collaborative_mean_citations: Option<f64>,
    /// Number of works with missing (`None`) citation counts.
    pub missing_citation_works: u64,
}

/// Network brokerage profile delegating directly to `citelattice-network`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BrokerageRow {
    /// Entity label.
    pub entity: String,
    /// Distinct documents containing this entity.
    pub documents: u64,
    /// Co-occurrence degree.
    pub degree: usize,
    /// Brandes betweenness centrality.
    pub betweenness: f64,
    /// Burt constraint (lower indicates higher brokerage).
    pub burt_constraint: f64,
    /// Burt effective size.
    pub effective_size: f64,
}

/// First-adoption lag table describing cross-entity concept diffusion.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KnowledgeDiffusionRow {
    /// Lowercase keyword/concept.
    pub concept: String,
    /// Earliest observed entity adopting this concept.
    pub origin_entity: String,
    /// First observed year of the concept.
    pub first_year: i32,
    /// Subsequent adopting entities as `(entity, first_year, lag_years)`.
    pub adopters: Vec<(String, i32, i32)>,
}

/// Candidate "prince" paper awakening a sleeping beauty during its awakening window.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SleepingBeautyPrince {
    /// Sleeping beauty work identifier.
    pub sleeping_beauty_id: String,
    /// Awakening citer identifier.
    pub prince_id: String,
    /// Publication year of the prince paper.
    pub awakening_year: i32,
    /// Count of co-citation partners shared with the sleeping beauty.
    pub co_citations: u64,
}

/// Annual citation counts accrued by a cited reference within the corpus.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RefCitationMatrixRow {
    /// Cited reference identifier.
    pub reference_id: String,
    /// Total citing works referencing this ID.
    pub total_citations: u64,
    /// Per-year citing work counts.
    pub by_year: BTreeMap<i32, u64>,
}

/// Fixed-width temporal slice summary for longitudinal profiling.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TemporalSlice {
    /// Inclusive slice start year.
    pub start_year: i32,
    /// Inclusive slice end year.
    pub end_year: i32,
    /// Works published within `[start_year, end_year]`.
    pub works: u64,
    /// Distinct authors appearing in this slice.
    pub distinct_authors: usize,
    /// Top `(keyword, count)` terms in this slice.
    pub top_terms: Vec<(String, u64)>,
    /// Share of works with >= 2 distinct authors.
    pub collaboration_rate: f64,
}

fn entity_values(r: &CorpusRecord, field: EntityField) -> Vec<String> {
    let raw = match field {
        EntityField::Author => r.authors.clone(),
        EntityField::Institution => r.affiliations.clone(),
        EntityField::Country => r.countries.clone(),
        EntityField::Language => r.language.iter().cloned().collect(),
        EntityField::Source => r.journal.iter().cloned().collect(),
        EntityField::Reference => r.references.clone(),
        EntityField::Keyword => r.keywords.clone(),
        EntityField::KeywordPlus => r.keyword_plus.clone(),
    };
    let mut seen = BTreeSet::new();
    raw.into_iter()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty() && seen.insert(s.clone()))
        .collect()
}

fn median(values: &mut [f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    values.sort_by(f64::total_cmp);
    let mid = values.len() / 2;
    if values.len() % 2 == 1 {
        values[mid]
    } else {
        f64::midpoint(values[mid - 1], values[mid])
    }
}

/// Compute annual and cumulative term-growth curves for the top `top_n` keywords.
#[must_use]
pub fn compute_term_growth(records: &[CorpusRecord], top_n: usize) -> Vec<TermGrowthSeries> {
    let mut counts = BTreeMap::<String, BTreeMap<i32, u64>>::new();
    for r in records {
        let Some(year) = r.publication_year else {
            continue;
        };
        let uniq: BTreeSet<String> = r
            .keywords
            .iter()
            .chain(r.keyword_plus.iter())
            .map(|k| k.trim().to_ascii_lowercase())
            .filter(|k| !k.is_empty())
            .collect();
        for term in uniq {
            *counts.entry(term).or_default().entry(year).or_default() += 1;
        }
    }
    let mut out: Vec<TermGrowthSeries> = counts
        .into_iter()
        .map(|(term, annual)| {
            let mut cum = 0_u64;
            let mut cumulative = BTreeMap::new();
            for (&y, &c) in &annual {
                cum += c;
                cumulative.insert(y, cum);
            }
            TermGrowthSeries {
                term,
                annual,
                cumulative,
                total: cum,
            }
        })
        .collect();
    out.sort_by(|a, b| b.total.cmp(&a.total).then_with(|| a.term.cmp(&b.term)));
    out.truncate(top_n);
    out
}

/// Build a productivity-vs-impact portfolio matrix without imputing missing citation counts.
#[must_use]
#[allow(clippy::cast_precision_loss)]
pub fn analyze_portfolio(
    records: &[CorpusRecord],
    field: EntityField,
    top_n: usize,
) -> PortfolioSummary {
    let mut stats = BTreeMap::<String, (u64, u64, u64, u64)>::new();
    for r in records {
        for entity in entity_values(r, field) {
            let entry = stats.entry(entity).or_insert((0, 0, 0, 0));
            entry.0 += 1;
            if let Some(c) = r.citation_count {
                entry.1 += c;
                entry.2 += 1;
            } else {
                entry.3 += 1;
            }
        }
    }
    let mut raw: Vec<(String, u64, u64, u64, Option<f64>)> = stats
        .into_iter()
        .map(|(entity, (pubs, cite_sum, obs_n, miss_n))| {
            let mean = (obs_n > 0).then_some(cite_sum as f64 / obs_n as f64);
            (entity, pubs, cite_sum, miss_n, mean)
        })
        .collect();
    raw.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    raw.truncate(top_n);

    let mut pub_vals: Vec<f64> = raw.iter().map(|r| r.1 as f64).collect();
    let mut mean_vals: Vec<f64> = raw.iter().filter_map(|r| r.4).collect();
    let med_p = median(&mut pub_vals);
    let med_c = median(&mut mean_vals);

    let entries = raw
        .into_iter()
        .map(
            |(entity, publications, observed_citations, missing_citation_works, mean_citations)| {
                let high_p = publications as f64 >= med_p;
                let high_c = mean_citations.is_some_and(|m| m >= med_c);
                let quadrant = match (high_p, high_c) {
                    (true, true) => PortfolioQuadrant::Star,
                    (false, true) => PortfolioQuadrant::QuestionMark,
                    (true, false) => PortfolioQuadrant::CashCow,
                    (false, false) => PortfolioQuadrant::LowActivity,
                };
                PortfolioEntry {
                    entity,
                    publications,
                    observed_citations,
                    missing_citation_works,
                    mean_citations,
                    quadrant,
                }
            },
        )
        .collect();

    PortfolioSummary {
        median_publications: med_p,
        median_mean_citations: med_c,
        entries,
    }
}

/// Compare solo vs collaborative mean observed citation impact per entity.
#[must_use]
#[allow(clippy::cast_precision_loss)]
pub fn analyze_collaboration_impact(
    records: &[CorpusRecord],
    field: EntityField,
    min_docs: u64,
) -> Vec<CollaborationImpactRow> {
    let mut stats = BTreeMap::<String, (u64, u64, u64, u64, u64, u64, u64)>::new();
    for r in records {
        let ents = entity_values(r, field);
        let is_solo = ents.len() == 1;
        for entity in ents {
            // (solo_n, solo_obs, solo_sum, collab_n, collab_obs, collab_sum, missing)
            let s = stats.entry(entity).or_default();
            if is_solo {
                s.0 += 1;
                if let Some(c) = r.citation_count {
                    s.1 += 1;
                    s.2 += c;
                } else {
                    s.6 += 1;
                }
            } else {
                s.3 += 1;
                if let Some(c) = r.citation_count {
                    s.4 += 1;
                    s.5 += c;
                } else {
                    s.6 += 1;
                }
            }
        }
    }
    let mut rows: Vec<CollaborationImpactRow> = stats
        .into_iter()
        .filter(|&(_, s)| s.0 + s.3 >= min_docs)
        .map(|(entity, s)| CollaborationImpactRow {
            entity,
            solo_works: s.0,
            collaborative_works: s.3,
            solo_mean_citations: (s.1 > 0).then_some(s.2 as f64 / s.1 as f64),
            collaborative_mean_citations: (s.4 > 0).then_some(s.5 as f64 / s.4 as f64),
            missing_citation_works: s.6,
        })
        .collect();
    rows.sort_by(|a, b| {
        (b.solo_works + b.collaborative_works)
            .cmp(&(a.solo_works + a.collaborative_works))
            .then_with(|| a.entity.cmp(&b.entity))
    });
    rows
}

/// Compute entity collaboration brokerage metrics by reusing `citelattice-network`.
#[must_use]
pub fn analyze_collaboration_brokerage(
    records: &[CorpusRecord],
    field: EntityField,
    min_docs: u64,
) -> Vec<BrokerageRow> {
    let doc_lists: Vec<Vec<String>> = records.iter().map(|r| entity_values(r, field)).collect();
    let Ok(coocc) = build_cooccurrence(
        "collaboration",
        &doc_lists,
        SimilarityMetric::RawCount,
        min_docs.max(1),
        5_000_000,
    ) else {
        return Vec::new();
    };
    let occ_map: BTreeMap<String, u64> = coocc
        .nodes
        .iter()
        .map(|n| (n.id.clone(), n.occurrences))
        .collect();
    let nodes: Vec<String> = coocc.nodes.iter().map(|n| n.id.clone()).collect();
    let edges: Vec<UndirectedEdge> = coocc
        .edges
        .iter()
        .map(|e| UndirectedEdge {
            a: e.a.clone(),
            b: e.b.clone(),
            weight: e.weight,
        })
        .collect();
    let mut rows: Vec<BrokerageRow> = node_centralities(&nodes, &edges, 0.85, 50)
        .into_iter()
        .map(|c| BrokerageRow {
            documents: occ_map.get(&c.id).copied().unwrap_or(0),
            entity: c.id,
            degree: c.degree,
            betweenness: c.betweenness,
            burt_constraint: c.burt_constraint,
            effective_size: c.effective_size,
        })
        .collect();
    rows.sort_by(|a, b| {
        b.betweenness
            .total_cmp(&a.betweenness)
            .then_with(|| a.entity.cmp(&b.entity))
    });
    rows
}

/// Track first-adoption year and lag across entities for the top `top_concepts` keywords.
#[must_use]
pub fn analyze_knowledge_diffusion(
    records: &[CorpusRecord],
    entity_field: EntityField,
    top_concepts: usize,
) -> Vec<KnowledgeDiffusionRow> {
    let mut concept_counts = BTreeMap::<String, u64>::new();
    let mut first_seen = BTreeMap::<String, BTreeMap<String, i32>>::new();
    for r in records {
        let Some(year) = r.publication_year else {
            continue;
        };
        let ents = entity_values(r, entity_field);
        if ents.is_empty() {
            continue;
        }
        let concepts: BTreeSet<String> = r
            .keywords
            .iter()
            .chain(r.keyword_plus.iter())
            .map(|k| k.trim().to_ascii_lowercase())
            .filter(|k| !k.is_empty())
            .collect();
        for c in concepts {
            *concept_counts.entry(c.clone()).or_default() += 1;
            let e_map = first_seen.entry(c).or_default();
            for e in &ents {
                e_map
                    .entry(e.clone())
                    .and_modify(|y| {
                        if year < *y {
                            *y = year;
                        }
                    })
                    .or_insert(year);
            }
        }
    }
    let mut ranked: Vec<(String, u64)> = concept_counts.into_iter().collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    ranked.truncate(top_concepts);

    ranked
        .into_iter()
        .filter_map(|(concept, _)| {
            let e_map = first_seen.remove(&concept)?;
            let mut order: Vec<(String, i32)> = e_map.into_iter().collect();
            order.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
            let (origin_entity, first_year) = order.first()?.clone();
            let adopters = order
                .into_iter()
                .skip(1)
                .map(|(ent, y)| (ent, y, y - first_year))
                .collect();
            Some(KnowledgeDiffusionRow {
                concept,
                origin_entity,
                first_year,
                adopters,
            })
        })
        .collect()
}

/// Detect awakening "prince" papers for sleeping-beauty candidates using citation edges and years.
#[must_use]
pub fn detect_sleeping_beauty_princes(
    edges: &[DirectedCitation],
    beauties: &[SleepingBeautyCandidate],
    pub_years: &BTreeMap<String, i32>,
) -> Vec<SleepingBeautyPrince> {
    let mut citers = BTreeMap::<String, BTreeSet<String>>::new();
    let mut refs = BTreeMap::<String, BTreeSet<String>>::new();
    for e in edges {
        citers
            .entry(e.cited.clone())
            .or_default()
            .insert(e.citing.clone());
        refs.entry(e.citing.clone())
            .or_default()
            .insert(e.cited.clone());
    }
    let mut out = Vec::new();
    for sb in beauties {
        if !sb.meets_threshold {
            continue;
        }
        let Some(&sb_year) = pub_years.get(&sb.paper_id) else {
            continue;
        };
        let Ok(offset) = i32::try_from(sb.awakening_offset) else {
            continue;
        };
        let win_start = sb_year + offset;
        let win_end = win_start + 2;
        let Some(sb_citers) = citers.get(&sb.paper_id) else {
            continue;
        };
        let sb_refs = refs.get(&sb.paper_id).cloned().unwrap_or_default();
        let mut best: Vec<SleepingBeautyPrince> = sb_citers
            .iter()
            .filter_map(|p| {
                let py = *pub_years.get(p)?;
                if py < win_start || py > win_end {
                    return None;
                }
                let p_refs = refs.get(p)?;
                let shared = p_refs.intersection(&sb_refs).count() as u64;
                Some(SleepingBeautyPrince {
                    sleeping_beauty_id: sb.paper_id.clone(),
                    prince_id: p.clone(),
                    awakening_year: py,
                    co_citations: shared,
                })
            })
            .collect();
        best.sort_by(|a, b| {
            b.co_citations
                .cmp(&a.co_citations)
                .then_with(|| a.awakening_year.cmp(&b.awakening_year))
                .then_with(|| a.prince_id.cmp(&b.prince_id))
        });
        out.extend(best);
    }
    out
}

/// Build an annual reference-by-year citation matrix for the top `top_n` cited references.
#[must_use]
pub fn build_reference_citation_matrix(
    records: &[CorpusRecord],
    top_n: usize,
) -> Vec<RefCitationMatrixRow> {
    let mut refs = BTreeMap::<String, BTreeMap<i32, u64>>::new();
    for r in records {
        let Some(year) = r.publication_year else {
            continue;
        };
        let uniq: BTreeSet<&str> = r
            .references
            .iter()
            .map(String::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect();
        for rf in uniq {
            *refs
                .entry(rf.to_owned())
                .or_default()
                .entry(year)
                .or_default() += 1;
        }
    }
    let mut rows: Vec<RefCitationMatrixRow> = refs
        .into_iter()
        .map(|(reference_id, by_year)| {
            let total_citations = by_year.values().sum();
            RefCitationMatrixRow {
                reference_id,
                total_citations,
                by_year,
            }
        })
        .collect();
    rows.sort_by(|a, b| {
        b.total_citations
            .cmp(&a.total_citations)
            .then_with(|| a.reference_id.cmp(&b.reference_id))
    });
    rows.truncate(top_n);
    rows
}

/// Partition corpus records into fixed-width temporal slices summarizing growth and collaboration.
#[must_use]
#[allow(clippy::cast_precision_loss)]
pub fn build_temporal_slices(records: &[CorpusRecord], window_years: i32) -> Vec<TemporalSlice> {
    let step = window_years.max(1);
    let min_year = records.iter().filter_map(|r| r.publication_year).min();
    let max_year = records.iter().filter_map(|r| r.publication_year).max();
    let (Some(min_y), Some(max_y)) = (min_year, max_year) else {
        return Vec::new();
    };
    let mut slices = Vec::new();
    let mut start = min_y;
    while start <= max_y {
        let end = (start + step - 1).min(max_y);
        let mut works = 0_u64;
        let mut collab = 0_u64;
        let mut authors = BTreeSet::new();
        let mut terms = BTreeMap::<String, u64>::new();
        for r in records {
            if let Some(y) = r.publication_year
                && y >= start
                && y <= end
            {
                works += 1;
                let a = entity_values(r, EntityField::Author);
                if a.len() >= 2 {
                    collab += 1;
                }
                authors.extend(a);
                for kw in r.keywords.iter().chain(r.keyword_plus.iter()) {
                    let norm = kw.trim().to_ascii_lowercase();
                    if !norm.is_empty() {
                        *terms.entry(norm).or_default() += 1;
                    }
                }
            }
        }
        let mut top_terms: Vec<(String, u64)> = terms.into_iter().collect();
        top_terms.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        top_terms.truncate(10);
        if works > 0 {
            slices.push(TemporalSlice {
                start_year: start,
                end_year: end,
                works,
                distinct_authors: authors.len(),
                top_terms,
                collaboration_rate: collab as f64 / works as f64,
            });
        }
        start = end.saturating_add(1);
    }
    slices
}
