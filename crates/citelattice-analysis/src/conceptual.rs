//! Offline conceptual analysis: tokenization, n-grams, TF-IDF, NMF topics and Callon thematic maps.
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};

use citelattice_ingest::corpus::CorpusRecord;
use serde::{Deserialize, Serialize};

const STOPWORDS: &[&str] = &[
    "a", "an", "and", "are", "as", "at", "be", "by", "for", "from", "has", "have", "in", "is",
    "it", "its", "of", "on", "or", "our", "that", "the", "their", "this", "to", "was", "were",
    "which", "with", "we", "using", "based", "study", "results", "methods", "between", "into",
    "also", "can", "may", "not", "more", "than", "other", "these", "those", "both", "all", "new",
];

/// Topic extracted via deterministic seeded NMF.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TopicSummary {
    /// Zero-based topic index.
    pub topic_id: usize,
    /// Top weighted `(term, weight)` pairs describing this topic.
    pub top_terms: Vec<(String, f64)>,
    /// Number of documents whose dominant topic is this topic.
    pub document_count: usize,
}

/// Strategic quadrant in Callon's thematic map.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CallonQuadrant {
    /// High centrality, high density.
    Motor,
    /// Low centrality, high density.
    Niche,
    /// High centrality, low density.
    Basic,
    /// Low centrality, low density.
    EmergingOrDeclining,
}

/// Cluster node on Callon's strategic thematic map.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThematicCluster {
    /// Cluster label (highest-frequency member term).
    pub label: String,
    /// Member terms in the theme.
    pub terms: Vec<String>,
    /// External link strength (Callon centrality).
    pub centrality: f64,
    /// Internal link cohesion (Callon density).
    pub density: f64,
    /// Strategic quadrant assignment.
    pub quadrant: CallonQuadrant,
}

/// Thematic evolution flow between two adjacent time periods.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EvolutionFlow {
    /// Earlier period label.
    pub from_period: String,
    /// Earlier theme label.
    pub from_theme: String,
    /// Later period label.
    pub to_period: String,
    /// Later theme label.
    pub to_theme: String,
    /// Inclusion index (`|A ∩ B| / min(|A|, |B|)`).
    pub inclusion_index: f64,
    /// Shared terms driving the transition.
    pub shared_terms: Vec<String>,
}

/// Complete offline conceptual analysis output (Track 04).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConceptualSummary {
    /// Top unigram term frequencies.
    pub term_frequencies: Vec<(String, u64)>,
    /// Top bigram frequencies.
    pub bigrams: Vec<(String, u64)>,
    /// Extracted NMF topics.
    pub topics: Vec<TopicSummary>,
    /// Callon strategic thematic map clusters.
    pub thematic_map: Vec<ThematicCluster>,
    /// Thematic evolution flows across `period_breaks`.
    pub evolution: Vec<EvolutionFlow>,
}

/// Tokenise text into lowercase alphabetic tokens excluding built-in stopwords.
#[must_use]
pub fn tokenize(text: &str) -> Vec<String> {
    let stop: BTreeSet<&str> = STOPWORDS.iter().copied().collect();
    text.split(|c: char| !c.is_alphanumeric())
        .map(str::to_ascii_lowercase)
        .filter(|t| {
            t.len() >= 3 && !t.chars().all(|c| c.is_ascii_digit()) && !stop.contains(t.as_str())
        })
        .collect()
}

fn doc_tokens(rec: &CorpusRecord) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(title) = &rec.title {
        out.extend(tokenize(title));
    }
    if let Some(abs) = &rec.abstract_text {
        out.extend(tokenize(abs));
    }
    for kw in &rec.keywords {
        out.extend(tokenize(kw));
    }
    out
}

#[allow(clippy::cast_precision_loss, clippy::too_many_lines)]
fn deterministic_nmf(
    tfidf: &[Vec<f64>],
    vocab: &[String],
    k: usize,
    iters: usize,
) -> Vec<TopicSummary> {
    let n_docs = tfidf.len();
    let n_terms = vocab.len();
    if n_docs == 0 || n_terms == 0 || k == 0 {
        return Vec::new();
    }
    let k_eff = k.min(n_docs).min(n_terms);
    // Deterministic positive initialization (no RNG crate required).
    let mut w = vec![vec![0.0_f64; k_eff]; n_docs];
    let mut h = vec![vec![0.0_f64; n_terms]; k_eff];
    for (d, row) in w.iter_mut().enumerate() {
        for (t, val) in row.iter_mut().enumerate() {
            *val = 0.1 + (((d * 31 + t * 17 + 7) % 19) as f64) / 20.0;
        }
    }
    for (t, row) in h.iter_mut().enumerate() {
        for (v, val) in row.iter_mut().enumerate() {
            *val = 0.1 + (((t * 29 + v * 13 + 3) % 17) as f64) / 18.0;
        }
    }
    let eps = 1e-9;
    let mut wh = vec![0.0_f64; n_docs * n_terms];
    let mut num_h = vec![0.0_f64; k_eff * n_terms];
    let mut den_h = vec![0.0_f64; k_eff * n_terms];
    let mut num_w = vec![0.0_f64; n_docs * k_eff];
    let mut den_w = vec![0.0_f64; n_docs * k_eff];

    for _ in 0..iters {
        // Precompute WH once before updating H (identical math, avoids k_eff inner loop per term).
        for (d, w_row) in w.iter().enumerate() {
            let base = d * n_terms;
            for v in 0..n_terms {
                let mut s = 0.0_f64;
                for (j, h_row) in h.iter().enumerate() {
                    s += w_row[j] * h_row[v];
                }
                wh[base + v] = s;
            }
        }
        num_h.fill(0.0);
        den_h.fill(0.0);
        for (d, w_row) in w.iter().enumerate() {
            let base = d * n_terms;
            for (t, &wdt) in w_row.iter().enumerate() {
                let h_off = t * n_terms;
                for v in 0..n_terms {
                    let x = tfidf[d][v];
                    if x != 0.0 {
                        num_h[h_off + v] += wdt * x;
                    }
                    den_h[h_off + v] += wdt * wh[base + v];
                }
            }
        }
        for (t, h_row) in h.iter_mut().enumerate() {
            let h_off = t * n_terms;
            for (v, val) in h_row.iter_mut().enumerate() {
                *val *= num_h[h_off + v] / (den_h[h_off + v] + eps);
            }
        }

        // Recompute WH once before updating W.
        for (d, w_row) in w.iter().enumerate() {
            let base = d * n_terms;
            for v in 0..n_terms {
                let mut s = 0.0_f64;
                for (j, h_row) in h.iter().enumerate() {
                    s += w_row[j] * h_row[v];
                }
                wh[base + v] = s;
            }
        }
        num_w.fill(0.0);
        den_w.fill(0.0);
        for (d, tf_row) in tfidf.iter().enumerate() {
            let base = d * n_terms;
            let w_off = d * k_eff;
            for (v, &x) in tf_row.iter().enumerate() {
                let wh_dv = wh[base + v];
                for (t, h_row) in h.iter().enumerate() {
                    let htv = h_row[v];
                    if x != 0.0 {
                        num_w[w_off + t] += x * htv;
                    }
                    den_w[w_off + t] += wh_dv * htv;
                }
            }
        }
        for (d, w_row) in w.iter_mut().enumerate() {
            let w_off = d * k_eff;
            for (t, val) in w_row.iter_mut().enumerate() {
                *val *= num_w[w_off + t] / (den_w[w_off + t] + eps);
            }
        }
    }

    let mut doc_counts = vec![0_usize; k_eff];
    for row in &w {
        if let Some((best, _)) = row.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)) {
            doc_counts[best] += 1;
        }
    }

    (0..k_eff)
        .map(|t| {
            let mut terms: Vec<(String, f64)> = vocab
                .iter()
                .enumerate()
                .map(|(v, term)| (term.clone(), h[t][v]))
                .collect();
            terms.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
            terms.truncate(8);
            TopicSummary {
                topic_id: t,
                top_terms: terms,
                document_count: doc_counts[t],
            }
        })
        .collect()
}

#[allow(clippy::cast_precision_loss)]
fn build_thematic_map(topics: &[TopicSummary], docs: &[BTreeSet<String>]) -> Vec<ThematicCluster> {
    if topics.is_empty() {
        return Vec::new();
    }
    let mut coocc = BTreeMap::<(String, String), f64>::new();
    let mut occ = BTreeMap::<String, f64>::new();
    for doc in docs {
        let items: Vec<&String> = doc.iter().collect();
        for &a in &items {
            *occ.entry(a.clone()).or_default() += 1.0;
        }
        for (i, &a) in items.iter().enumerate() {
            for &b in items.iter().skip(i + 1) {
                let key = if a < b {
                    (a.clone(), b.clone())
                } else {
                    (b.clone(), a.clone())
                };
                *coocc.entry(key).or_default() += 1.0;
            }
        }
    }
    let assoc = |a: &str, b: &str| -> f64 {
        let key = if a < b {
            (a.to_owned(), b.to_owned())
        } else {
            (b.to_owned(), a.to_owned())
        };
        let c = coocc.get(&key).copied().unwrap_or(0.0);
        let oa = occ.get(a).copied().unwrap_or(1.0);
        let ob = occ.get(b).copied().unwrap_or(1.0);
        c / (oa * ob).max(1.0)
    };

    let raw: Vec<(String, Vec<String>, f64, f64)> = topics
        .iter()
        .map(|topic| {
            let terms: Vec<String> = topic
                .top_terms
                .iter()
                .take(5)
                .map(|t| t.0.clone())
                .collect();
            let member_set: BTreeSet<&str> = terms.iter().map(String::as_str).collect();
            let mut internal = Vec::new();
            for (i, a) in terms.iter().enumerate() {
                for b in terms.iter().skip(i + 1) {
                    internal.push(assoc(a, b));
                }
            }
            let density = if internal.is_empty() {
                0.0
            } else {
                internal.iter().sum::<f64>() / internal.len() as f64
            };
            let mut external = 0.0_f64;
            for a in &terms {
                for b in occ.keys() {
                    if !member_set.contains(b.as_str()) {
                        external += assoc(a, b);
                    }
                }
            }
            let label = terms
                .first()
                .cloned()
                .unwrap_or_else(|| format!("topic_{}", topic.topic_id));
            (label, terms, external, density)
        })
        .collect();

    let mean_c = raw.iter().map(|r| r.2).sum::<f64>() / raw.len() as f64;
    let mean_d = raw.iter().map(|r| r.3).sum::<f64>() / raw.len() as f64;
    raw.into_iter()
        .map(|(label, terms, centrality, density)| {
            let quadrant = match (centrality >= mean_c, density >= mean_d) {
                (true, true) => CallonQuadrant::Motor,
                (false, true) => CallonQuadrant::Niche,
                (true, false) => CallonQuadrant::Basic,
                (false, false) => CallonQuadrant::EmergingOrDeclining,
            };
            ThematicCluster {
                label,
                terms,
                centrality,
                density,
                quadrant,
            }
        })
        .collect()
}

/// Run offline tokenization, n-grams, TF-IDF, seeded NMF topics, Callon thematic map and period evolution.
#[must_use]
#[allow(clippy::cast_precision_loss, clippy::too_many_lines)]
pub fn analyze_conceptual(
    records: &[CorpusRecord],
    num_topics: usize,
    max_vocab: usize,
    period_breaks: &[i32],
) -> ConceptualSummary {
    let mut tf = BTreeMap::<String, u64>::new();
    let mut df = BTreeMap::<String, u64>::new();
    let mut bigrams = BTreeMap::<String, u64>::new();
    let mut tokenized = Vec::with_capacity(records.len());

    for r in records {
        let toks = doc_tokens(r);
        let uniq: BTreeSet<String> = toks.iter().cloned().collect();
        for t in &toks {
            *tf.entry(t.clone()).or_default() += 1;
        }
        for t in &uniq {
            *df.entry(t.clone()).or_default() += 1;
        }
        for pair in toks.windows(2) {
            *bigrams
                .entry(format!("{} {}", pair[0], pair[1]))
                .or_default() += 1;
        }
        tokenized.push(uniq);
    }

    let mut term_frequencies: Vec<(String, u64)> = tf.into_iter().collect();
    term_frequencies.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    let mut bigram_vec: Vec<(String, u64)> = bigrams.into_iter().collect();
    bigram_vec.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    bigram_vec.truncate(30);

    let vocab: Vec<String> = term_frequencies
        .iter()
        .take(max_vocab.max(1))
        .map(|(t, _)| t.clone())
        .collect();
    let vocab_idx: BTreeMap<&str, usize> = vocab
        .iter()
        .enumerate()
        .map(|(i, s)| (s.as_str(), i))
        .collect();
    let n_docs = records.len().max(1) as f64;
    let tfidf: Vec<Vec<f64>> = tokenized
        .iter()
        .map(|uniq| {
            let mut row = vec![0.0_f64; vocab.len()];
            for term in uniq {
                if let Some(&idx) = vocab_idx.get(term.as_str()) {
                    let doc_freq = df.get(term).copied().unwrap_or(1) as f64;
                    row[idx] = (n_docs / doc_freq).ln() + 1.0;
                }
            }
            row
        })
        .collect();

    let topics = deterministic_nmf(&tfidf, &vocab, num_topics, 12);
    let thematic_map = build_thematic_map(&topics, &tokenized);

    let mut evolution = Vec::new();
    let mut period_terms: Vec<(String, BTreeSet<String>)> = Vec::new();
    if !period_breaks.is_empty() {
        let mut bounds = vec![i32::MIN];
        bounds.extend_from_slice(period_breaks);
        bounds.push(i32::MAX);
        for w in bounds.windows(2) {
            let label = match (w[0], w[1]) {
                (i32::MIN, hi) => format!("<= {hi}"),
                (lo, i32::MAX) => format!("> {lo}"),
                (lo, hi) => format!("{}-{}", lo + 1, hi),
            };
            let mut terms = BTreeMap::<String, u64>::new();
            for r in records {
                if let Some(y) = r.publication_year
                    && y > w[0]
                    && y <= w[1]
                {
                    for t in doc_tokens(r) {
                        *terms.entry(t).or_default() += 1;
                    }
                }
            }
            let mut sorted: Vec<(String, u64)> = terms.into_iter().collect();
            sorted.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
            let top: BTreeSet<String> = sorted.into_iter().take(10).map(|(t, _)| t).collect();
            if !top.is_empty() {
                period_terms.push((label, top));
            }
        }
        for pair in period_terms.windows(2) {
            let shared: Vec<String> = pair[0].1.intersection(&pair[1].1).cloned().collect();
            let denom = pair[0].1.len().min(pair[1].1.len()).max(1);
            if !shared.is_empty() {
                evolution.push(EvolutionFlow {
                    from_period: pair[0].0.clone(),
                    from_theme: shared[0].clone(),
                    to_period: pair[1].0.clone(),
                    to_theme: shared[0].clone(),
                    inclusion_index: shared.len() as f64 / denom as f64,
                    shared_terms: shared,
                });
            }
        }
    }

    term_frequencies.truncate(50);
    ConceptualSummary {
        term_frequencies,
        bigrams: bigram_vec,
        topics,
        thematic_map,
        evolution,
    }
}
