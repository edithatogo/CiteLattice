//! Corpus filtering, DOI cleaning, fuzzy matching and caller-supplied entity normalization.
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::corpus::CorpusRecord;

const MAX_SUGGEST_ENTITIES: usize = 2_000;

/// Selectable bibliographic entity field for filtering, merge suggestions, and normalization.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntityField {
    /// Publication authors.
    Author,
    /// Author affiliations / institutions.
    Institution,
    /// Countries.
    Country,
    /// Languages.
    Language,
    /// Publication source / journal / venue.
    Source,
    /// Cited references.
    Reference,
    /// Author keywords.
    Keyword,
    /// Indexer keywords (`Keywords Plus` / `MeSH`).
    KeywordPlus,
}

/// Declarative filter predicate over [`CorpusRecord`] collections.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CorpusFilter {
    /// Inclusive lower publication-year bound.
    pub year_start: Option<i32>,
    /// Inclusive upper publication-year bound.
    pub year_end: Option<i32>,
    /// Allowed document types (case-insensitive; empty means any).
    pub doc_types: Vec<String>,
    /// Allowed source/journal names (case-insensitive; empty means any).
    pub sources: Vec<String>,
    /// Allowed languages (case-insensitive; empty means any).
    pub languages: Vec<String>,
    /// Required countries (record must match at least one if non-empty).
    pub countries: Vec<String>,
    /// Required authors (record must match at least one if non-empty).
    pub authors: Vec<String>,
    /// Required keywords (record must match at least one if non-empty).
    pub keywords: Vec<String>,
    /// Require a non-empty DOI.
    pub require_doi: bool,
    /// Exclude records marked as retracted.
    pub exclude_retracted: bool,
}

/// Suggested fuzzy entity merge pair (requires human/caller review before applying).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EntityMergeSuggestion {
    /// Higher-frequency (or lexicographically earlier) candidate label.
    pub canonical: String,
    /// Candidate alias label proposed for merging into `canonical`.
    pub variant: String,
    /// Normalized Levenshtein similarity in `[0.0, 1.0]`.
    pub similarity: f64,
    /// Distinct-record frequency of `canonical`.
    pub canonical_count: u64,
    /// Distinct-record frequency of `variant`.
    pub variant_count: u64,
}

/// Audit receipt produced when applying a caller-supplied entity normalization map.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntityNormalizationReceipt {
    /// Target entity field modified.
    pub field: EntityField,
    /// Number of mapping entries supplied.
    pub mappings_applied: usize,
    /// Number of records with at least one changed value.
    pub records_modified: u64,
    /// Total number of field values rewritten or deduplicated.
    pub values_replaced: u64,
}

/// Normalise and validate a DOI string, stripping URL/scheme prefixes.
#[must_use]
pub fn clean_doi(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_control) {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    let stripped = lower
        .strip_prefix("https://doi.org/")
        .or_else(|| lower.strip_prefix("http://doi.org/"))
        .or_else(|| lower.strip_prefix("https://dx.doi.org/"))
        .or_else(|| lower.strip_prefix("http://dx.doi.org/"))
        .or_else(|| lower.strip_prefix("doi:"))
        .unwrap_or(&lower)
        .trim();
    let (prefix, suffix) = stripped.split_once('/')?;
    let digits = prefix.strip_prefix("10.")?;
    if !(4..=9).contains(&digits.len()) || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if suffix.is_empty() || suffix.chars().any(char::is_whitespace) {
        return None;
    }
    Some(stripped.to_owned())
}

fn levenshtein_chars(ca: &[char], cb: &[char]) -> usize {
    let mut prev: Vec<usize> = (0..=cb.len()).collect();
    let mut curr = vec![0_usize; cb.len() + 1];
    for (i, &ch_a) in ca.iter().enumerate() {
        curr[0] = i + 1;
        for (j, &ch_b) in cb.iter().enumerate() {
            let cost = usize::from(ch_a != ch_b);
            curr[j + 1] = (prev[j + 1] + 1).min(curr[j] + 1).min(prev[j] + cost);
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[cb.len()]
}

/// Exact normalized Levenshtein similarity in `[0.0, 1.0]` (case-insensitive, trimmed).
#[must_use]
#[allow(clippy::cast_precision_loss)]
pub fn string_similarity(a: &str, b: &str) -> f64 {
    let ca: Vec<char> = a.trim().to_ascii_lowercase().chars().collect();
    let cb: Vec<char> = b.trim().to_ascii_lowercase().chars().collect();
    let max_len = ca.len().max(cb.len());
    if max_len == 0 {
        return 1.0;
    }
    1.0 - (levenshtein_chars(&ca, &cb) as f64 / max_len as f64)
}

fn lower_set(items: &[String]) -> BTreeSet<String> {
    items
        .iter()
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .collect()
}

/// Filter a corpus using declarative year, facet, DOI, and retraction constraints.
#[must_use]
pub fn filter_corpus(records: &[CorpusRecord], filter: &CorpusFilter) -> Vec<CorpusRecord> {
    let doc_types = lower_set(&filter.doc_types);
    let sources = lower_set(&filter.sources);
    let languages = lower_set(&filter.languages);
    let countries = lower_set(&filter.countries);
    let authors = lower_set(&filter.authors);
    let keywords = lower_set(&filter.keywords);

    records
        .iter()
        .filter(|r| {
            if let Some(ys) = filter.year_start
                && r.publication_year.is_none_or(|y| y < ys)
            {
                return false;
            }
            if let Some(ye) = filter.year_end
                && r.publication_year.is_none_or(|y| y > ye)
            {
                return false;
            }
            if !doc_types.is_empty()
                && r.document_type
                    .as_deref()
                    .is_none_or(|v| !doc_types.contains(&v.trim().to_ascii_lowercase()))
            {
                return false;
            }
            if !sources.is_empty()
                && r.journal
                    .as_deref()
                    .is_none_or(|v| !sources.contains(&v.trim().to_ascii_lowercase()))
            {
                return false;
            }
            if !languages.is_empty()
                && r.language
                    .as_deref()
                    .is_none_or(|v| !languages.contains(&v.trim().to_ascii_lowercase()))
            {
                return false;
            }
            if !countries.is_empty()
                && !r
                    .countries
                    .iter()
                    .any(|v| countries.contains(&v.trim().to_ascii_lowercase()))
            {
                return false;
            }
            if !authors.is_empty()
                && !r
                    .authors
                    .iter()
                    .any(|v| authors.contains(&v.trim().to_ascii_lowercase()))
            {
                return false;
            }
            if !keywords.is_empty()
                && !r
                    .keywords
                    .iter()
                    .chain(r.keyword_plus.iter())
                    .any(|v| keywords.contains(&v.trim().to_ascii_lowercase()))
            {
                return false;
            }
            if filter.require_doi && r.doi.as_deref().is_none_or(|d| d.trim().is_empty()) {
                return false;
            }
            if filter.exclude_retracted && r.retracted {
                return false;
            }
            true
        })
        .cloned()
        .collect()
}

fn record_values(r: &CorpusRecord, field: EntityField) -> Vec<String> {
    match field {
        EntityField::Author => r.authors.clone(),
        EntityField::Institution => r.affiliations.clone(),
        EntityField::Country => r.countries.clone(),
        EntityField::Language => r.language.iter().cloned().collect(),
        EntityField::Source => r.journal.iter().cloned().collect(),
        EntityField::Reference => r.references.clone(),
        EntityField::Keyword => r.keywords.clone(),
        EntityField::KeywordPlus => r.keyword_plus.clone(),
    }
}

/// Suggest fuzzy entity merges deterministically over the top bounded distinct labels.
#[must_use]
pub fn suggest_entity_merges(
    records: &[CorpusRecord],
    field: EntityField,
    threshold: f64,
    min_count: u64,
) -> Vec<EntityMergeSuggestion> {
    let cutoff = threshold.clamp(0.0, 1.0);
    let mut counts = BTreeMap::<String, u64>::new();
    for r in records {
        let distinct: BTreeSet<String> = record_values(r, field)
            .into_iter()
            .map(|v| v.trim().to_owned())
            .filter(|v| !v.is_empty())
            .collect();
        for v in distinct {
            *counts.entry(v).or_default() += 1;
        }
    }
    let mut ranked: Vec<(String, u64)> = counts
        .into_iter()
        .filter(|&(_, c)| c >= min_count)
        .collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    ranked.truncate(MAX_SUGGEST_ENTITIES);

    // Pre-collect normalized chars once per entity and skip pairs whose length gap cannot meet cutoff.
    let chars: Vec<Vec<char>> = ranked
        .iter()
        .map(|(s, _)| s.trim().to_ascii_lowercase().chars().collect())
        .collect();
    let mut out = Vec::new();
    for (i, (canon, canon_c)) in ranked.iter().enumerate() {
        let ca = &chars[i];
        for (j, (variant, var_c)) in ranked.iter().enumerate().skip(i + 1) {
            let cb = &chars[j];
            let max_len = ca.len().max(cb.len());
            if max_len == 0 {
                continue;
            }
            let min_dist = ca.len().abs_diff(cb.len());
            #[allow(clippy::cast_precision_loss)]
            if 1.0 - (min_dist as f64 / max_len as f64) < cutoff {
                continue;
            }
            #[allow(clippy::cast_precision_loss)]
            let sim = 1.0 - (levenshtein_chars(ca, cb) as f64 / max_len as f64);
            if sim >= cutoff {
                out.push(EntityMergeSuggestion {
                    canonical: canon.clone(),
                    variant: variant.clone(),
                    similarity: sim,
                    canonical_count: *canon_c,
                    variant_count: *var_c,
                });
            }
        }
    }
    out
}

fn rewrite_list(
    values: &mut Vec<String>,
    map: &BTreeMap<String, String>,
    replaced: &mut u64,
) -> bool {
    let mut seen = BTreeSet::new();
    let mut changed = false;
    let mut next = Vec::with_capacity(values.len());
    for v in values.iter() {
        let key = v.trim().to_ascii_lowercase();
        let mapped = map.get(&key).map_or_else(|| v.clone(), Clone::clone);
        if &mapped != v {
            changed = true;
            *replaced += 1;
        }
        if seen.insert(mapped.clone()) {
            next.push(mapped);
        } else {
            changed = true;
            *replaced += 1;
        }
    }
    if changed {
        *values = next;
    }
    changed
}

fn rewrite_opt(
    slot: &mut Option<String>,
    map: &BTreeMap<String, String>,
    replaced: &mut u64,
) -> bool {
    if let Some(current) = slot.as_ref() {
        let key = current.trim().to_ascii_lowercase();
        if let Some(mapped) = map.get(&key)
            && mapped != current
        {
            *slot = Some(mapped.clone());
            *replaced += 1;
            return true;
        }
    }
    false
}

/// Apply a caller-supplied entity alias mapping (case-insensitive keys) with an audit receipt.
#[must_use]
pub fn apply_entity_map(
    records: &[CorpusRecord],
    field: EntityField,
    mapping: &BTreeMap<String, String>,
) -> (Vec<CorpusRecord>, EntityNormalizationReceipt) {
    let norm_map: BTreeMap<String, String> = mapping
        .iter()
        .map(|(k, v)| (k.trim().to_ascii_lowercase(), v.trim().to_owned()))
        .filter(|(k, v)| !k.is_empty() && !v.is_empty())
        .collect();

    let mut out = records.to_vec();
    let mut records_modified = 0_u64;
    let mut values_replaced = 0_u64;

    for r in &mut out {
        let changed = match field {
            EntityField::Author => rewrite_list(&mut r.authors, &norm_map, &mut values_replaced),
            EntityField::Institution => {
                rewrite_list(&mut r.affiliations, &norm_map, &mut values_replaced)
            }
            EntityField::Country => rewrite_list(&mut r.countries, &norm_map, &mut values_replaced),
            EntityField::Language => rewrite_opt(&mut r.language, &norm_map, &mut values_replaced),
            EntityField::Source => rewrite_opt(&mut r.journal, &norm_map, &mut values_replaced),
            EntityField::Reference => {
                rewrite_list(&mut r.references, &norm_map, &mut values_replaced)
            }
            EntityField::Keyword => rewrite_list(&mut r.keywords, &norm_map, &mut values_replaced),
            EntityField::KeywordPlus => {
                rewrite_list(&mut r.keyword_plus, &norm_map, &mut values_replaced)
            }
        };
        if changed {
            records_modified += 1;
        }
    }

    (
        out,
        EntityNormalizationReceipt {
            field,
            mappings_applied: norm_map.len(),
            records_modified,
            values_replaced,
        },
    )
}
