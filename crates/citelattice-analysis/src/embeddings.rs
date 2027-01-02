//! Deterministic offline text cleaning, TF-IDF, LSA embeddings, topic reduction,
//! author-topic mapping, and extractive abstract summarization.
//!
//! shortcut: deterministic offline TF-IDF/LSA embeddings and extractive summarization instead of neural BERT/Pegasus weights; upgrade when an optional local ONNX/candle backend is qualified under Track 04 & CL-009.
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};

use citelattice_ingest::corpus::CorpusRecord;
use serde::{Deserialize, Serialize};

use crate::conceptual::{TopicSummary, tokenize};

/// Dense TF-IDF document-term matrix.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TfIdfMatrix {
    /// Ordered document IDs matching `matrix` rows.
    pub doc_ids: Vec<String>,
    /// Ordered vocabulary terms matching `matrix` columns.
    pub vocab: Vec<String>,
    /// Row-major TF-IDF weights (`[doc][term]`).
    pub matrix: Vec<Vec<f64>>,
}

/// Deterministic truncated-SVD (LSA) document and word embedding model.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LsaModel {
    /// Number of retained latent dimensions.
    pub dims: usize,
    /// Ordered document identifiers.
    pub doc_ids: Vec<String>,
    /// Ordered vocabulary terms.
    pub vocab: Vec<String>,
    /// Unit-normalized document vectors (`[doc][dim]`).
    pub doc_vectors: Vec<Vec<f64>>,
    /// Unit-normalized word vectors (`[term][dim]`).
    pub word_vectors: Vec<Vec<f64>>,
    /// Deterministic 2D document projection `(doc_id, x, y)`.
    pub doc_projection_2d: Vec<(String, f64, f64)>,
    /// Explicit non-neural method disclosure.
    pub method_disclosure: String,
}

/// Deterministic offline extractive abstract summary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtractiveSummary {
    /// Record identifier.
    pub record_id: String,
    /// Highest-scoring sentences in original order.
    pub sentences: Vec<String>,
    /// Explicit non-neural method disclosure.
    pub method_disclosure: String,
}

/// Clean and tokenize text with configurable lowercasing, digit stripping, and extra stopwords.
#[must_use]
pub fn clean_text(
    text: &str,
    lowercase: bool,
    remove_digits: bool,
    extra_stopwords: &[&str],
) -> Vec<String> {
    let extra: BTreeSet<String> = extra_stopwords
        .iter()
        .map(|s| s.trim().to_ascii_lowercase())
        .collect();
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|tok| !tok.is_empty())
        .map(|tok| {
            if lowercase {
                tok.to_ascii_lowercase()
            } else {
                tok.to_owned()
            }
        })
        .filter(|tok| !remove_digits || !tok.chars().all(|c| c.is_ascii_digit()))
        .filter(|tok| !extra.contains(&tok.to_ascii_lowercase()))
        .collect()
}

fn doc_text_tokens(r: &CorpusRecord) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(t) = &r.title {
        out.extend(tokenize(t));
    }
    if let Some(a) = &r.abstract_text {
        out.extend(tokenize(a));
    }
    for kw in r.keywords.iter().chain(r.keyword_plus.iter()) {
        out.extend(tokenize(kw));
    }
    out
}

/// Compute a deterministic TF-IDF matrix bounded by `max_vocab`.
#[must_use]
#[allow(clippy::cast_precision_loss)]
pub fn compute_tfidf_matrix(records: &[CorpusRecord], max_vocab: usize) -> TfIdfMatrix {
    let mut tf_total = BTreeMap::<String, u64>::new();
    let mut df = BTreeMap::<String, u64>::new();
    let mut doc_tfs = Vec::with_capacity(records.len());

    for r in records {
        let toks = doc_text_tokens(r);
        let mut counts = BTreeMap::<String, u64>::new();
        for t in toks {
            *counts.entry(t.clone()).or_default() += 1;
            *tf_total.entry(t).or_default() += 1;
        }
        for t in counts.keys() {
            *df.entry(t.clone()).or_default() += 1;
        }
        doc_tfs.push(counts);
    }

    let mut ranked: Vec<(String, u64)> = tf_total.into_iter().collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    ranked.truncate(max_vocab.max(1));
    let vocab: Vec<String> = ranked.into_iter().map(|(t, _)| t).collect();
    let v_idx: BTreeMap<&str, usize> = vocab
        .iter()
        .enumerate()
        .map(|(i, s)| (s.as_str(), i))
        .collect();
    let n_docs = records.len().max(1) as f64;

    let matrix = doc_tfs
        .into_iter()
        .map(|counts| {
            let mut row = vec![0.0_f64; vocab.len()];
            for (term, c) in counts {
                if let Some(&idx) = v_idx.get(term.as_str()) {
                    let idf = (n_docs / df.get(&term).copied().unwrap_or(1) as f64).ln() + 1.0;
                    row[idx] = (1.0 + (c as f64).ln()) * idf;
                }
            }
            row
        })
        .collect();

    TfIdfMatrix {
        doc_ids: records.iter().map(|r| r.id.clone()).collect(),
        vocab,
        matrix,
    }
}

fn norm(v: &[f64]) -> f64 {
    v.iter().map(|x| x * x).sum::<f64>().sqrt()
}

fn normalize_in_place(v: &mut [f64]) {
    let n = norm(v);
    if n > 1e-12 {
        for x in v {
            *x /= n;
        }
    }
}

fn cosine(a: &[f64], b: &[f64]) -> f64 {
    let na = norm(a);
    let nb = norm(b);
    if na <= 1e-12 || nb <= 1e-12 {
        return 0.0;
    }
    a.iter().zip(b).map(|(x, y)| x * y).sum::<f64>() / (na * nb)
}

/// Compute deterministic offline LSA embeddings and 2D projections via power-iteration SVD.
#[must_use]
#[allow(clippy::cast_precision_loss)]
pub fn compute_lsa_embeddings(records: &[CorpusRecord], dims: usize, max_vocab: usize) -> LsaModel {
    let tfidf = compute_tfidf_matrix(records, max_vocab);
    let n_docs = tfidf.doc_ids.len();
    let n_terms = tfidf.vocab.len();
    let k = dims.min(n_docs).min(n_terms);
    let mut residual = tfidf.matrix;
    let mut doc_vectors = vec![vec![0.0_f64; k]; n_docs];
    let mut word_vectors = vec![vec![0.0_f64; k]; n_terms];

    for d in 0..k {
        let mut v: Vec<f64> = (0..n_terms)
            .map(|j| 1.0 + (((j * 17 + d * 13 + 3) % 11) as f64) / 20.0)
            .collect();
        normalize_in_place(&mut v);
        let mut u = vec![0.0_f64; n_docs];
        for _ in 0..24 {
            for (i, row) in residual.iter().enumerate() {
                let mut sum = 0.0_f64;
                for (&val, &vj) in row.iter().zip(&v) {
                    if val != 0.0 {
                        sum += val * vj;
                    }
                }
                u[i] = sum;
            }
            let mut next_v = vec![0.0_f64; n_terms];
            for (i, row) in residual.iter().enumerate() {
                let ui = u[i];
                if ui == 0.0 {
                    continue;
                }
                for (j, &val) in row.iter().enumerate() {
                    if val != 0.0 {
                        next_v[j] += val * ui;
                    }
                }
            }
            let nv = norm(&next_v);
            if nv <= 1e-12 {
                break;
            }
            for x in &mut next_v {
                *x /= nv;
            }
            v = next_v;
        }
        let sigma = norm(&u);
        if sigma > 1e-12 {
            normalize_in_place(&mut u);
            for i in 0..n_docs {
                doc_vectors[i][d] = u[i] * sigma;
            }
            for j in 0..n_terms {
                word_vectors[j][d] = v[j] * sigma;
            }
            for (i, row) in residual.iter_mut().enumerate() {
                for (j, val) in row.iter_mut().enumerate() {
                    *val -= sigma * u[i] * v[j];
                }
            }
        }
    }

    let doc_projection_2d: Vec<(String, f64, f64)> = tfidf
        .doc_ids
        .iter()
        .enumerate()
        .map(|(i, id)| {
            let x = doc_vectors[i].first().copied().unwrap_or(0.0);
            let y = doc_vectors[i].get(1).copied().unwrap_or(0.0);
            (id.clone(), x, y)
        })
        .collect();

    for row in &mut doc_vectors {
        normalize_in_place(row);
    }
    for row in &mut word_vectors {
        normalize_in_place(row);
    }

    LsaModel {
        dims: k,
        doc_ids: tfidf.doc_ids,
        vocab: tfidf.vocab,
        doc_vectors,
        word_vectors,
        doc_projection_2d,
        method_disclosure: "offline_deterministic_tfidf_lsa_not_neural_llm".to_owned(),
    }
}

/// Cosine similarity between two vocabulary terms in an [`LsaModel`].
#[must_use]
pub fn word_similarity(model: &LsaModel, word_a: &str, word_b: &str) -> Option<f64> {
    let ka = word_a.trim().to_ascii_lowercase();
    let kb = word_b.trim().to_ascii_lowercase();
    let ia = model.vocab.iter().position(|w| w == &ka)?;
    let ib = model.vocab.iter().position(|w| w == &kb)?;
    Some(cosine(&model.word_vectors[ia], &model.word_vectors[ib]))
}

/// Vector analogy / arithmetic query (`sum(positive) - sum(negative)`) returning top neighbours.
#[must_use]
pub fn word_analogy_query(
    model: &LsaModel,
    positive: &[&str],
    negative: &[&str],
    top_n: usize,
) -> Vec<(String, f64)> {
    let mut query = vec![0.0_f64; model.dims];
    let mut excluded = BTreeSet::new();
    for w in positive {
        let key = w.trim().to_ascii_lowercase();
        if let Some(idx) = model.vocab.iter().position(|t| t == &key) {
            for (q, &v) in query.iter_mut().zip(&model.word_vectors[idx]) {
                *q += v;
            }
            excluded.insert(key);
        }
    }
    for w in negative {
        let key = w.trim().to_ascii_lowercase();
        if let Some(idx) = model.vocab.iter().position(|t| t == &key) {
            for (q, &v) in query.iter_mut().zip(&model.word_vectors[idx]) {
                *q -= v;
            }
            excluded.insert(key);
        }
    }
    if norm(&query) <= 1e-12 {
        return Vec::new();
    }
    let mut ranked: Vec<(String, f64)> = model
        .vocab
        .iter()
        .enumerate()
        .filter(|(_, w)| !excluded.contains(*w))
        .map(|(i, w)| (w.clone(), cosine(&query, &model.word_vectors[i])))
        .collect();
    ranked.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    ranked.truncate(top_n);
    ranked
}

/// Retrieve top documents matching target query terms via cosine similarity in LSA space.
#[must_use]
pub fn find_documents_by_words(
    model: &LsaModel,
    target_words: &[&str],
    top_n: usize,
) -> Vec<(String, f64)> {
    let mut query = vec![0.0_f64; model.dims];
    for w in target_words {
        let key = w.trim().to_ascii_lowercase();
        if let Some(idx) = model.vocab.iter().position(|t| t == &key) {
            for (q, &v) in query.iter_mut().zip(&model.word_vectors[idx]) {
                *q += v;
            }
        }
    }
    if norm(&query) <= 1e-12 {
        return Vec::new();
    }
    let mut ranked: Vec<(String, f64)> = model
        .doc_ids
        .iter()
        .enumerate()
        .map(|(i, id)| (id.clone(), cosine(&query, &model.doc_vectors[i])))
        .collect();
    ranked.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    ranked.truncate(top_n);
    ranked
}

/// Deterministically merge the closest overlapping topics down to `target_k`.
#[must_use]
pub fn reduce_topics(topics: &[TopicSummary], target_k: usize) -> Vec<TopicSummary> {
    let k = target_k.max(1);
    let mut current: Vec<TopicSummary> = topics.to_vec();
    while current.len() > k && current.len() >= 2 {
        let mut best_pair = (0_usize, 1_usize, -1.0_f64);
        for i in 0..current.len() {
            let si: BTreeSet<&str> = current[i].top_terms.iter().map(|t| t.0.as_str()).collect();
            for (j, other) in current.iter().enumerate().skip(i + 1) {
                let sj: BTreeSet<&str> = other.top_terms.iter().map(|t| t.0.as_str()).collect();
                let inter = si.intersection(&sj).count();
                let union = si.union(&sj).count().max(1);
                #[allow(clippy::cast_precision_loss)]
                let jaccard = inter as f64 / union as f64;
                if jaccard > best_pair.2 {
                    best_pair = (i, j, jaccard);
                }
            }
        }
        let other = current.remove(best_pair.1);
        let target = &mut current[best_pair.0];
        let mut merged = BTreeMap::<String, f64>::new();
        for (term, w) in target.top_terms.iter().chain(&other.top_terms) {
            merged
                .entry(term.clone())
                .and_modify(|acc| *acc += *w)
                .or_insert(*w);
        }
        let mut terms: Vec<(String, f64)> = merged.into_iter().collect();
        terms.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        terms.truncate(8);
        target.top_terms = terms;
        target.document_count += other.document_count;
    }
    for (idx, t) in current.iter_mut().enumerate() {
        t.topic_id = idx;
    }
    current
}

/// Map each author to document counts across dominant topics (term-overlap assignment).
#[must_use]
pub fn author_topic_distribution(
    records: &[CorpusRecord],
    topics: &[TopicSummary],
) -> Vec<(String, Vec<(usize, u64)>)> {
    let mut map = BTreeMap::<String, BTreeMap<usize, u64>>::new();
    for r in records {
        if r.authors.is_empty() || topics.is_empty() {
            continue;
        }
        let toks: BTreeSet<String> = doc_text_tokens(r).into_iter().collect();
        let best = topics
            .iter()
            .map(|t| {
                let score: f64 = t
                    .top_terms
                    .iter()
                    .filter(|(term, _)| toks.contains(term))
                    .map(|(_, w)| *w)
                    .sum();
                (t.topic_id, score)
            })
            .max_by(|a, b| a.1.total_cmp(&b.1).then_with(|| b.0.cmp(&a.0)));
        if let Some((tid, score)) = best
            && score > 0.0
        {
            for author in &r.authors {
                let a = author.trim();
                if !a.is_empty() {
                    *map.entry(a.to_owned()).or_default().entry(tid).or_default() += 1;
                }
            }
        }
    }
    map.into_iter()
        .map(|(a, dist)| (a, dist.into_iter().collect()))
        .collect()
}

/// Deterministic offline extractive abstract summarizer (top-ranked sentences by token weight).
#[must_use]
pub fn summarize_abstracts_extractive(
    records: &[CorpusRecord],
    max_sentences: usize,
) -> Vec<ExtractiveSummary> {
    let mut df = BTreeMap::<String, u64>::new();
    for r in records {
        let uniq: BTreeSet<String> = r
            .abstract_text
            .as_deref()
            .map_or_default(tokenize)
            .into_iter()
            .collect();
        for t in uniq {
            *df.entry(t).or_default() += 1;
        }
    }
    #[allow(clippy::cast_precision_loss)]
    let n_docs = records.len().max(1) as f64;
    let limit = max_sentences.max(1);

    records
        .iter()
        .filter_map(|r| {
            let abs = r.abstract_text.as_deref()?.trim();
            if abs.is_empty() {
                return None;
            }
            let sents: Vec<String> = abs
                .split(['.', '!', '?'])
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect();
            let mut scored: Vec<(usize, f64)> = sents
                .iter()
                .enumerate()
                .map(|(i, s)| {
                    let toks = tokenize(s);
                    #[allow(clippy::cast_precision_loss)]
                    let score: f64 = toks
                        .iter()
                        .map(|t| (n_docs / df.get(t).copied().unwrap_or(1) as f64).ln() + 1.0)
                        .sum::<f64>()
                        / (toks.len().max(1) as f64).sqrt();
                    (i, score)
                })
                .collect();
            scored.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
            let mut keep: Vec<usize> = scored.into_iter().take(limit).map(|(i, _)| i).collect();
            keep.sort_unstable();
            let sentences = keep.into_iter().map(|i| sents[i].clone()).collect();
            Some(ExtractiveSummary {
                record_id: r.id.clone(),
                sentences,
                method_disclosure: "offline_extractive_tfidf_not_neural_llm".to_owned(),
            })
        })
        .collect()
}

/// Term coordinate produced by deterministic Correspondence Analysis / MCA SVD.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct McaPoint {
    /// Vocabulary term.
    pub term: String,
    /// First latent correspondence dimension.
    pub dim1: f64,
    /// Second latent correspondence dimension.
    pub dim2: f64,
    /// Document frequency of `term`.
    pub document_frequency: u64,
}

/// 2D Multiple Correspondence Analysis conceptual structure map (`bibliometrix`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct McaConceptualMap {
    /// Term coordinates in deterministic 2D correspondence space.
    pub points: Vec<McaPoint>,
    /// Explicit method disclosure.
    pub method_disclosure: String,
}

/// Compute a deterministic 2D correspondence-analysis conceptual map over binary doc-term indicators.
#[must_use]
#[allow(clippy::cast_precision_loss, clippy::too_many_lines)]
pub fn compute_mca_conceptual_map(records: &[CorpusRecord], max_terms: usize) -> McaConceptualMap {
    let mut df = BTreeMap::<String, u64>::new();
    let mut doc_sets = Vec::with_capacity(records.len());
    for r in records {
        let s: BTreeSet<String> = doc_text_tokens(r).into_iter().collect();
        for t in &s {
            *df.entry(t.clone()).or_default() += 1;
        }
        doc_sets.push(s);
    }
    let mut ranked: Vec<(String, u64)> = df.into_iter().collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    ranked.truncate(max_terms.max(1));

    let n_docs = doc_sets.len();
    let n_terms = ranked.len();
    if n_docs == 0 || n_terms == 0 {
        return McaConceptualMap {
            points: Vec::new(),
            method_disclosure: "offline_deterministic_correspondence_svd".to_owned(),
        };
    }

    let term_idx: BTreeMap<&str, usize> = ranked
        .iter()
        .enumerate()
        .map(|(i, (t, _))| (t.as_str(), i))
        .collect();
    let mut col_sums = vec![0.0_f64; n_terms];
    let mut row_sums = vec![0.0_f64; n_docs];
    let mut total = 0.0_f64;
    let mut ind = vec![vec![0.0_f64; n_terms]; n_docs];
    for (i, s) in doc_sets.iter().enumerate() {
        for t in s {
            if let Some(&j) = term_idx.get(t.as_str()) {
                ind[i][j] = 1.0;
                row_sums[i] += 1.0;
                col_sums[j] += 1.0;
                total += 1.0;
            }
        }
    }
    if total <= 0.0 {
        return McaConceptualMap {
            points: Vec::new(),
            method_disclosure: "offline_deterministic_correspondence_svd".to_owned(),
        };
    }

    // Standardized Pearson residuals: (p_ij - r_i c_j) / sqrt(r_i c_j)
    let mut residual = vec![vec![0.0_f64; n_terms]; n_docs];
    for (i, row) in residual.iter_mut().enumerate() {
        let ri = row_sums[i] / total;
        for (j, val) in row.iter_mut().enumerate() {
            let cj = col_sums[j] / total;
            let denom = (ri * cj).sqrt();
            if denom > 1e-12 {
                *val = (ind[i][j] / total - ri * cj) / denom;
            }
        }
    }

    let k = 2.min(n_docs).min(n_terms);
    let mut coords = vec![[0.0_f64; 2]; n_terms];
    for d in 0..k {
        let mut v: Vec<f64> = (0..n_terms)
            .map(|j| 1.0 + (((j * 19 + d * 11 + 5) % 13) as f64) / 20.0)
            .collect();
        normalize_in_place(&mut v);
        let mut u = vec![0.0_f64; n_docs];
        for _ in 0..24 {
            for (i, row) in residual.iter().enumerate() {
                u[i] = row.iter().zip(&v).map(|(a, b)| a * b).sum();
            }
            let mut next_v = vec![0.0_f64; n_terms];
            for (i, row) in residual.iter().enumerate() {
                let ui = u[i];
                for (j, &val) in row.iter().enumerate() {
                    next_v[j] += val * ui;
                }
            }
            let nv = norm(&next_v);
            if nv <= 1e-12 {
                break;
            }
            for x in &mut next_v {
                *x /= nv;
            }
            v = next_v;
        }
        let sigma = norm(&u);
        if sigma > 1e-12 {
            normalize_in_place(&mut u);
            for (j, coord) in coords.iter_mut().enumerate() {
                coord[d] = v[j] * sigma;
            }
            for (i, row) in residual.iter_mut().enumerate() {
                for (j, val) in row.iter_mut().enumerate() {
                    *val -= sigma * u[i] * v[j];
                }
            }
        }
    }

    let points = ranked
        .into_iter()
        .enumerate()
        .map(|(j, (term, document_frequency))| McaPoint {
            term,
            dim1: coords[j][0],
            dim2: coords[j][1],
            document_frequency,
        })
        .collect();
    McaConceptualMap {
        points,
        method_disclosure: "offline_deterministic_correspondence_svd".to_owned(),
    }
}
