//! Unified, provenance-preserving bibliographic corpus records and JSON parsers.
//!
//! Supports canonical CSL-JSON, Searchright's `pybibx-neutral-json-v1` export,
//! and Searchright `BibliographicRecord` JSONL without imputing missing fields.
#![forbid(unsafe_code)]

use std::collections::BTreeSet;
use std::io::BufRead;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest as _, Sha256};

use crate::SOURCE_SCHEMA;

/// Default maximum input size in bytes for single-document corpus parsing (64 MiB).
pub const DEFAULT_MAX_CORPUS_BYTES: usize = 67_108_864;
/// Default maximum number of records admitted into a single corpus.
pub const DEFAULT_MAX_CORPUS_RECORDS: usize = 100_000;

/// Resource bounds for corpus and format parsers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CorpusLimits {
    /// Maximum total input bytes accepted.
    pub max_bytes: usize,
    /// Maximum number of records accepted.
    pub max_records: usize,
}

impl Default for CorpusLimits {
    fn default() -> Self {
        Self {
            max_bytes: DEFAULT_MAX_CORPUS_BYTES,
            max_records: DEFAULT_MAX_CORPUS_RECORDS,
        }
    }
}

/// Redacted errors that never echo titles, abstracts or private metadata.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CorpusError {
    /// Input exceeded the configured byte budget.
    #[error("corpus input exceeds byte limit")]
    TooLarge,
    /// Input exceeded the configured record budget.
    #[error("corpus input exceeds record limit")]
    TooManyRecords,
    /// Syntactically invalid input format.
    #[error("malformed corpus input at record {0}")]
    Malformed(usize),
    /// Missing or invalid required identifier.
    #[error("missing or invalid record identifier at record {0}")]
    InvalidIdentifier(usize),
    /// Duplicate canonical record identifier within a corpus.
    #[error("duplicate record identifier at record {0}")]
    DuplicateId(usize),
    /// Unsupported upstream schema version.
    #[error("unsupported corpus schema version")]
    UnsupportedSchema,
    /// I/O read failure.
    #[error("corpus input read failed")]
    Io,
}

/// Structured funding assertion associated with a scholarly record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FundingEntry {
    /// Raw or normalised funder name.
    pub funder: String,
    /// Optional grant or award identifier.
    pub grant_id: Option<String>,
    /// Optional numeric award amount; never mixed across currencies.
    pub amount: Option<f64>,
    /// Optional ISO-4217 currency code accompanying `amount`.
    pub currency: Option<String>,
}

/// Explicit record of fields dropped, truncated, or lossy-mapped during ingest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldLossReceipt {
    /// Source format identifier.
    pub format: String,
    /// Field name affected.
    pub field: String,
    /// Number of records affected.
    pub affected_records: u64,
    /// Human-readable disposition explaining the loss or normalization.
    pub reason: String,
}

/// Unified analytical record projected from a canonical or legacy source.
///
/// Missing fields stay `None` or empty; values are never silently imputed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct CorpusRecord {
    /// Stable local or canonical record identifier.
    pub id: String,
    /// Publication title, if present.
    pub title: Option<String>,
    /// Publication year, if known.
    pub publication_year: Option<i32>,
    /// Document type (e.g. `article`, `review`, `preprint`).
    pub document_type: Option<String>,
    /// Language code or label.
    pub language: Option<String>,
    /// Publication venue / journal / container title.
    pub journal: Option<String>,
    /// Normalised DOI without `https://doi.org/` prefix.
    pub doi: Option<String>,
    /// Ordered author names as reported by the source.
    pub authors: Vec<String>,
    /// Affiliation strings as reported by the source.
    pub affiliations: Vec<String>,
    /// Distinct country labels reported or extracted from affiliations.
    pub countries: Vec<String>,
    /// Author-supplied keywords.
    pub keywords: Vec<String>,
    /// Indexer-supplied keywords (e.g. Keywords Plus, `MeSH`).
    pub keyword_plus: Vec<String>,
    /// Cited reference identifiers (DOI-first, then source-specific IDs).
    pub references: Vec<String>,
    /// Observed citation count within the declared universe.
    pub citation_count: Option<u64>,
    /// Observed self-citation count when separately reported.
    pub self_citations: Option<u64>,
    /// Open-access status label (e.g. `gold`, `green`, `closed`).
    pub open_access: Option<String>,
    /// Optional subject/field category for baseline normalisation.
    pub field: Option<String>,
    /// Structured funding assertions.
    pub funding: Vec<FundingEntry>,
    /// Linked clinical trial identifiers.
    pub trial_ids: Vec<String>,
    /// Linked patent identifiers.
    pub patent_ids: Vec<String>,
    /// Linked dataset identifiers.
    pub dataset_ids: Vec<String>,
    /// Linked software identifiers.
    pub software_ids: Vec<String>,
    /// Linked policy-document identifiers.
    pub policy_ids: Vec<String>,
    /// Whether the source flags the work as retracted.
    pub retracted: bool,
    /// Optional imported FCR value (never fabricated locally).
    pub imported_fcr: Option<f64>,
    /// Optional imported RCR value (never fabricated locally).
    pub imported_rcr: Option<f64>,
    /// Optional abstract text; excluded from redacted error surfaces.
    pub abstract_text: Option<String>,
}

/// Complete ingested corpus with exact input digest and loss receipts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IngestedCorpus {
    /// Declared input format identifier.
    pub format: String,
    /// Lowercase SHA-256 of the exact input bytes.
    pub input_sha256: String,
    /// Parsed records in deterministic order.
    pub records: Vec<CorpusRecord>,
    /// Explicit receipts for any lossy mappings or unmapped source fields.
    pub loss_receipts: Vec<FieldLossReceipt>,
}

pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

pub(crate) fn clean_doi(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let lowered = trimmed.to_ascii_lowercase();
    let stripped = lowered
        .strip_prefix("https://doi.org/")
        .or_else(|| lowered.strip_prefix("http://doi.org/"))
        .or_else(|| lowered.strip_prefix("https://dx.doi.org/"))
        .or_else(|| lowered.strip_prefix("http://dx.doi.org/"))
        .or_else(|| lowered.strip_prefix("doi:"))
        .unwrap_or(&lowered)
        .trim();
    (!stripped.is_empty()).then(|| stripped.to_owned())
}

pub(crate) fn nonblank(value: &str) -> Option<String> {
    let trimmed = value.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}

fn check_unique_and_limit(
    seen: &mut BTreeSet<String>,
    id: &str,
    index: usize,
    max_records: usize,
) -> Result<(), CorpusError> {
    if id.trim().is_empty() || id.chars().any(char::is_control) {
        return Err(CorpusError::InvalidIdentifier(index));
    }
    if seen.len() >= max_records {
        return Err(CorpusError::TooManyRecords);
    }
    if !seen.insert(id.to_owned()) {
        return Err(CorpusError::DuplicateId(index));
    }
    Ok(())
}

fn extract_csl_authors(value: Option<&Value>) -> Vec<String> {
    let Some(items) = value.and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in items {
        if let Some(literal) = item
            .get("literal")
            .and_then(Value::as_str)
            .and_then(nonblank)
        {
            out.push(literal);
            continue;
        }
        let family = item
            .get("family")
            .and_then(Value::as_str)
            .and_then(nonblank);
        let given = item.get("given").and_then(Value::as_str).and_then(nonblank);
        match (family, given) {
            (Some(f), Some(g)) => out.push(format!("{f}, {g}")),
            (Some(f), None) => out.push(f),
            (None, Some(g)) => out.push(g),
            (None, None) => {}
        }
    }
    out
}

fn extract_csl_year(item: &Value) -> Option<i32> {
    item.get("issued")
        .and_then(|v| v.get("date-parts"))
        .and_then(Value::as_array)
        .and_then(|outer| outer.first())
        .and_then(Value::as_array)
        .and_then(|inner| inner.first())
        .and_then(Value::as_i64)
        .and_then(|y| i32::try_from(y).ok())
}

fn str_list(value: Option<&Value>) -> Vec<String> {
    match value {
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(Value::as_str)
            .filter_map(nonblank)
            .collect(),
        Some(Value::String(s)) => s.split([';', ',']).filter_map(nonblank).collect(),
        _ => Vec::new(),
    }
}

/// Parse a canonical CSL-JSON array into a unified [`IngestedCorpus`].
///
/// # Errors
/// Rejects oversized inputs, malformed JSON, missing/duplicate `id` values,
/// and non-array top-level documents.
pub fn parse_csl_json(bytes: &[u8], limits: CorpusLimits) -> Result<IngestedCorpus, CorpusError> {
    if bytes.len() > limits.max_bytes {
        return Err(CorpusError::TooLarge);
    }
    let root: Value = serde_json::from_slice(bytes).map_err(|_| CorpusError::Malformed(0))?;
    let items = root.as_array().ok_or(CorpusError::Malformed(0))?;
    if items.len() > limits.max_records {
        return Err(CorpusError::TooManyRecords);
    }
    let mut seen = BTreeSet::new();
    let mut records = Vec::with_capacity(items.len());
    let mut unmapped_count = 0_u64;
    for (idx, item) in items.iter().enumerate() {
        let obj = item.as_object().ok_or(CorpusError::Malformed(idx + 1))?;
        let id = obj
            .get("id")
            .and_then(Value::as_str)
            .and_then(nonblank)
            .ok_or(CorpusError::InvalidIdentifier(idx + 1))?;
        check_unique_and_limit(&mut seen, &id, idx + 1, limits.max_records)?;
        if obj.keys().any(|k| {
            !matches!(
                k.as_str(),
                "id" | "title"
                    | "type"
                    | "language"
                    | "container-title"
                    | "DOI"
                    | "author"
                    | "issued"
                    | "abstract"
                    | "keyword"
                    | "keywords"
                    | "references"
                    | "cited-by-count"
                    | "note"
            )
        }) {
            unmapped_count += 1;
        }
        let doi = obj.get("DOI").and_then(Value::as_str).and_then(clean_doi);
        let keywords = match obj.get("keyword").or_else(|| obj.get("keywords")) {
            Some(v) => str_list(Some(v)),
            None => Vec::new(),
        };
        let citations = obj.get("cited-by-count").and_then(Value::as_u64);
        records.push(CorpusRecord {
            id,
            title: obj.get("title").and_then(Value::as_str).and_then(nonblank),
            publication_year: extract_csl_year(item),
            document_type: obj.get("type").and_then(Value::as_str).and_then(nonblank),
            language: obj
                .get("language")
                .and_then(Value::as_str)
                .and_then(nonblank),
            journal: obj
                .get("container-title")
                .and_then(Value::as_str)
                .and_then(nonblank),
            doi,
            authors: extract_csl_authors(obj.get("author")),
            keywords,
            references: str_list(obj.get("references")),
            citation_count: citations,
            abstract_text: obj
                .get("abstract")
                .and_then(Value::as_str)
                .and_then(nonblank),
            ..CorpusRecord::default()
        });
    }
    let mut loss_receipts = Vec::new();
    if unmapped_count > 0 {
        loss_receipts.push(FieldLossReceipt {
            format: "csl_json".to_owned(),
            field: "*".to_owned(),
            affected_records: unmapped_count,
            reason: "extra CSL-JSON fields retained only in original canonical source".to_owned(),
        });
    }
    Ok(IngestedCorpus {
        format: "csl_json".to_owned(),
        input_sha256: sha256_hex(bytes),
        records,
        loss_receipts,
    })
}

/// Parse a Searchright `pybibx-neutral-json-v1` consumer export artifact.
///
/// # Errors
/// Rejects oversized inputs, malformed JSON, unsupported profile versions,
/// missing/duplicate record identifiers, and exhausted record limits.
pub fn parse_searchright_pybibx_json(
    bytes: &[u8],
    limits: CorpusLimits,
) -> Result<IngestedCorpus, CorpusError> {
    if bytes.len() > limits.max_bytes {
        return Err(CorpusError::TooLarge);
    }
    let root: Value = serde_json::from_slice(bytes).map_err(|_| CorpusError::Malformed(0))?;
    let obj = root.as_object().ok_or(CorpusError::Malformed(0))?;
    if let Some(version) = obj.get("profile_version").and_then(Value::as_str)
        && version != "pybibx-neutral-json-v1"
    {
        return Err(CorpusError::UnsupportedSchema);
    }
    let items = obj
        .get("records")
        .or_else(|| obj.get("items"))
        .and_then(Value::as_array)
        .ok_or(CorpusError::Malformed(0))?;
    if items.len() > limits.max_records {
        return Err(CorpusError::TooManyRecords);
    }
    let mut seen = BTreeSet::new();
    let mut records = Vec::with_capacity(items.len());
    for (idx, item) in items.iter().enumerate() {
        let rec = item.as_object().ok_or(CorpusError::Malformed(idx + 1))?;
        let id = rec
            .get("id")
            .or_else(|| rec.get("csl_id"))
            .and_then(Value::as_str)
            .and_then(nonblank)
            .ok_or(CorpusError::InvalidIdentifier(idx + 1))?;
        check_unique_and_limit(&mut seen, &id, idx + 1, limits.max_records)?;
        let year = rec
            .get("year")
            .or_else(|| rec.get("publication_year"))
            .and_then(Value::as_i64)
            .and_then(|y| i32::try_from(y).ok());
        records.push(CorpusRecord {
            id,
            title: rec.get("title").and_then(Value::as_str).and_then(nonblank),
            publication_year: year,
            document_type: rec
                .get("document_type")
                .or_else(|| rec.get("type"))
                .and_then(Value::as_str)
                .and_then(nonblank),
            language: rec
                .get("language")
                .and_then(Value::as_str)
                .and_then(nonblank),
            journal: rec
                .get("source")
                .or_else(|| rec.get("journal"))
                .or_else(|| rec.get("source_journal"))
                .and_then(Value::as_str)
                .and_then(nonblank),
            doi: rec.get("doi").and_then(Value::as_str).and_then(clean_doi),
            authors: str_list(rec.get("authors")),
            affiliations: str_list(rec.get("affiliations")),
            countries: str_list(rec.get("countries")),
            keywords: str_list(rec.get("keywords")),
            keyword_plus: str_list(rec.get("keyword_plus")),
            references: str_list(rec.get("references")),
            citation_count: rec
                .get("citations")
                .or_else(|| rec.get("citation_count"))
                .and_then(Value::as_u64),
            abstract_text: rec
                .get("abstract")
                .and_then(Value::as_str)
                .and_then(nonblank),
            ..CorpusRecord::default()
        });
    }
    Ok(IngestedCorpus {
        format: "pybibx-neutral-json-v1".to_owned(),
        input_sha256: sha256_hex(bytes),
        records,
        loss_receipts: Vec::new(),
    })
}

/// Parse Searchright `org.searchright.bibliographic-record.v1` JSONL into a corpus.
///
/// # Errors
/// Rejects oversized streams, mismatched schema versions, malformed lines,
/// and duplicate record identities.
pub fn parse_searchright_jsonl<R: BufRead>(
    mut reader: R,
    limits: CorpusLimits,
) -> Result<IngestedCorpus, CorpusError> {
    let mut all_bytes = Vec::new();
    let mut hasher = Sha256::new();
    let mut line = String::new();
    let mut seen = BTreeSet::new();
    let mut records = Vec::new();
    let mut line_no = 0_usize;
    loop {
        line.clear();
        let n = reader.read_line(&mut line).map_err(|_| CorpusError::Io)?;
        if n == 0 {
            break;
        }
        line_no += 1;
        if all_bytes.len().saturating_add(n) > limits.max_bytes {
            return Err(CorpusError::TooLarge);
        }
        all_bytes.extend_from_slice(line.as_bytes());
        hasher.update(line.as_bytes());
        if line.trim().is_empty() {
            continue;
        }
        let val: Value =
            serde_json::from_str(&line).map_err(|_| CorpusError::Malformed(line_no))?;
        let obj = val.as_object().ok_or(CorpusError::Malformed(line_no))?;
        if obj.get("schema_version").and_then(Value::as_str) != Some(SOURCE_SCHEMA) {
            return Err(CorpusError::UnsupportedSchema);
        }
        let id = obj
            .get("record_id")
            .and_then(Value::as_str)
            .and_then(nonblank)
            .ok_or(CorpusError::InvalidIdentifier(line_no))?;
        check_unique_and_limit(&mut seen, &id, line_no, limits.max_records)?;
        let kind = obj
            .get("kind")
            .and_then(|v| {
                v.as_str()
                    .map(str::to_owned)
                    .or_else(|| v.get("other").and_then(Value::as_str).map(str::to_owned))
            })
            .and_then(|s| nonblank(&s));
        let year = obj
            .get("publication_year")
            .and_then(Value::as_i64)
            .and_then(|y| i32::try_from(y).ok());
        records.push(CorpusRecord {
            id,
            title: obj.get("title").and_then(Value::as_str).and_then(nonblank),
            publication_year: year,
            document_type: kind,
            authors: str_list(obj.get("authors")),
            doi: obj.get("doi").and_then(Value::as_str).and_then(clean_doi),
            journal: obj
                .get("container_title")
                .or_else(|| obj.get("venue"))
                .and_then(Value::as_str)
                .and_then(nonblank),
            abstract_text: obj
                .get("abstract")
                .and_then(Value::as_str)
                .and_then(nonblank),
            ..CorpusRecord::default()
        });
    }
    Ok(IngestedCorpus {
        format: SOURCE_SCHEMA.to_owned(),
        input_sha256: hex::encode(hasher.finalize()),
        records,
        loss_receipts: Vec::new(),
    })
}

/// Export unified [`CorpusRecord`] entries as deterministic standard CSL-JSON bytes.
///
/// Missing optional fields are omitted rather than fabricated. `type` defaults to
/// `"article"` only when `document_type` is absent, satisfying the CSL-JSON minimum
/// required by `sourceright`, `searchright`, Zotero, and Pandoc.
///
/// # Errors
/// Returns [`CorpusError::InvalidIdentifier`] for blank IDs or [`CorpusError::Malformed`]
/// if JSON serialization fails.
pub fn export_csl_json(records: &[CorpusRecord]) -> Result<Vec<u8>, CorpusError> {
    let mut items = Vec::with_capacity(records.len());
    for (idx, r) in records.iter().enumerate() {
        if r.id.trim().is_empty() {
            return Err(CorpusError::InvalidIdentifier(idx + 1));
        }
        let mut obj = serde_json::Map::new();
        obj.insert("id".to_owned(), Value::String(r.id.clone()));
        obj.insert(
            "type".to_owned(),
            Value::String(
                r.document_type
                    .as_deref()
                    .and_then(nonblank)
                    .unwrap_or_else(|| "article".to_owned()),
            ),
        );
        if let Some(title) = r.title.as_deref().and_then(nonblank) {
            obj.insert("title".to_owned(), Value::String(title));
        }
        if let Some(doi) = r.doi.as_deref().and_then(clean_doi) {
            obj.insert("DOI".to_owned(), Value::String(doi));
        }
        if let Some(journal) = r.journal.as_deref().and_then(nonblank) {
            obj.insert("container-title".to_owned(), Value::String(journal));
        }
        if let Some(lang) = r.language.as_deref().and_then(nonblank) {
            obj.insert("language".to_owned(), Value::String(lang));
        }
        if let Some(year) = r.publication_year {
            obj.insert(
                "issued".to_owned(),
                serde_json::json!({ "date-parts": [[year]] }),
            );
        }
        if !r.authors.is_empty() {
            let authors: Vec<Value> = r
                .authors
                .iter()
                .filter_map(|a| nonblank(a))
                .map(|a| {
                    if let Some((family, given)) = a.split_once(',') {
                        let f = family.trim();
                        let g = given.trim();
                        if !f.is_empty() && !g.is_empty() {
                            return serde_json::json!({ "family": f, "given": g });
                        }
                    }
                    serde_json::json!({ "literal": a })
                })
                .collect();
            if !authors.is_empty() {
                obj.insert("author".to_owned(), Value::Array(authors));
            }
        }
        if !r.keywords.is_empty() {
            obj.insert("keyword".to_owned(), Value::String(r.keywords.join("; ")));
        }
        if let Some(abs) = r.abstract_text.as_deref().and_then(nonblank) {
            obj.insert("abstract".to_owned(), Value::String(abs));
        }
        if let Some(cites) = r.citation_count {
            obj.insert("cited-by-count".to_owned(), Value::from(cites));
        }
        items.push(Value::Object(obj));
    }
    serde_json::to_vec_pretty(&Value::Array(items)).map_err(|_| CorpusError::Malformed(0))
}

/// Result of partitioning an ingested corpus using an `ASReview` screening-label CSV export.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AsreviewPartition {
    /// Records labeled included (`1`, `true`, `include`, `included`).
    pub included: Vec<CorpusRecord>,
    /// Records labeled excluded (`0`, `false`, `exclude`, `excluded`).
    pub excluded: Vec<CorpusRecord>,
    /// Records left unlabeled or absent from the screening CSV.
    pub unlabeled: Vec<CorpusRecord>,
    /// Label identifiers present in the CSV that matched no corpus record.
    pub unmatched_label_ids: Vec<String>,
}

fn split_simple_csv_row(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let mut chars = line.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '"' => {
                if in_quotes && chars.peek() == Some(&'"') {
                    current.push('"');
                    chars.next();
                } else {
                    in_quotes = !in_quotes;
                }
            }
            ',' if !in_quotes => {
                fields.push(current.trim().to_owned());
                current.clear();
            }
            other => current.push(other),
        }
    }
    fields.push(current.trim().to_owned());
    fields
}

/// Partition an [`IngestedCorpus`] by an ASReview-compatible screening-label CSV export.
///
/// Recognises ID columns (`record_id`, `id`, `csl_id`, `doi`) and label columns
/// (`included`, `asreview_label`, `label`) case-insensitively, matching records by
/// exact `id` or normalised `doi`.
///
/// # Errors
/// Returns [`CorpusError::TooLarge`] when CSV bytes exceed [`DEFAULT_MAX_CORPUS_BYTES`]
/// or [`CorpusError::Malformed`] when UTF-8 decoding or required headers are missing.
pub fn partition_by_asreview_labels_csv(
    corpus: &IngestedCorpus,
    csv_bytes: &[u8],
) -> Result<AsreviewPartition, CorpusError> {
    if csv_bytes.len() > DEFAULT_MAX_CORPUS_BYTES {
        return Err(CorpusError::TooLarge);
    }
    let text = std::str::from_utf8(csv_bytes).map_err(|_| CorpusError::Malformed(0))?;
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let Some(header_line) = lines.next() else {
        return Err(CorpusError::Malformed(0));
    };
    let headers: Vec<String> = split_simple_csv_row(header_line)
        .into_iter()
        .map(|h| h.trim().to_ascii_lowercase())
        .collect();
    let Some(id_col) = headers
        .iter()
        .position(|h| matches!(h.as_str(), "record_id" | "id" | "csl_id" | "doi"))
    else {
        return Err(CorpusError::Malformed(0));
    };
    let Some(label_col) = headers
        .iter()
        .position(|h| matches!(h.as_str(), "included" | "asreview_label" | "label"))
    else {
        return Err(CorpusError::Malformed(0));
    };

    let mut labels_by_key: std::collections::BTreeMap<String, Option<bool>> =
        std::collections::BTreeMap::new();
    let mut raw_keys_order: Vec<(String, String)> = Vec::new();
    for line in lines {
        let cols = split_simple_csv_row(line);
        let Some(raw_id) = cols.get(id_col).filter(|s| !s.is_empty()) else {
            continue;
        };
        let norm_id = clean_doi(raw_id).unwrap_or_else(|| raw_id.to_ascii_lowercase());
        let label = cols.get(label_col).map(|s| s.trim().to_ascii_lowercase());
        let decision = match label.as_deref() {
            Some("1" | "true" | "include" | "included") => Some(true),
            Some("0" | "false" | "exclude" | "excluded") => Some(false),
            Some("" | "unlabeled" | "unlabelled") | None => None,
            Some(_) => return Err(CorpusError::Malformed(raw_keys_order.len() + 2)),
        };
        labels_by_key.insert(norm_id.clone(), decision);
        raw_keys_order.push((raw_id.clone(), norm_id));
    }

    let mut matched = BTreeSet::new();
    let mut included = Vec::new();
    let mut excluded = Vec::new();
    let mut unlabeled = Vec::new();
    for rec in &corpus.records {
        let id_key = rec.id.trim().to_ascii_lowercase();
        let doi_key = rec.doi.as_deref().and_then(clean_doi);
        let hit = if let Some(val) = labels_by_key.get(&id_key) {
            matched.insert(id_key);
            Some(*val)
        } else if let Some(ref dk) = doi_key
            && let Some(val) = labels_by_key.get(dk)
        {
            matched.insert(dk.clone());
            Some(*val)
        } else {
            None
        };
        match hit {
            Some(Some(true)) => included.push(rec.clone()),
            Some(Some(false)) => excluded.push(rec.clone()),
            Some(None) | None => unlabeled.push(rec.clone()),
        }
    }

    let unmatched_label_ids: Vec<String> = raw_keys_order
        .into_iter()
        .filter(|(_, norm)| !matched.contains(norm))
        .map(|(raw, _)| raw)
        .collect();

    Ok(AsreviewPartition {
        included,
        excluded,
        unlabeled,
        unmatched_label_ids,
    })
}

/// Source screening platform for unified screening-return partitioning.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScreeningSourceFormat {
    /// `ASReview` active-learning screening CSV export.
    Asreview,
    /// Covidence screening CSV export.
    Covidence,
    /// Rayyan screening CSV export.
    Rayyan,
}

/// Unified screening-return partition preserving exclusion-reason tallies.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScreeningPartition {
    /// Source screening platform format.
    pub source_format: ScreeningSourceFormat,
    /// Records marked included.
    pub included: Vec<CorpusRecord>,
    /// Records marked excluded.
    pub excluded: Vec<CorpusRecord>,
    /// Records marked maybe/unlabeled or absent from the export.
    pub unlabeled: Vec<CorpusRecord>,
    /// Exclusion-reason counts suitable for PRISMA 2020 flow reporting.
    pub exclusion_reasons: std::collections::BTreeMap<String, u64>,
    /// Source identifiers present in the CSV that matched no corpus record.
    pub unmatched_label_ids: Vec<String>,
}

fn norm_title_key(s: &str) -> String {
    s.trim()
        .to_ascii_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn parse_rayyan_notes(notes: &str) -> (Option<bool>, Vec<String>) {
    let mut decision = None;
    let mut reasons = Vec::new();
    for part in notes.split('|') {
        let p = part.trim();
        let lower = p.to_ascii_lowercase();
        if let Some(idx) = lower.find("rayyan-inclusion:") {
            let val = lower[idx + "rayyan-inclusion:".len()..].trim();
            if val.contains("included") {
                decision = Some(true);
            } else if val.contains("excluded") {
                decision = Some(false);
            } else if val.contains("maybe") {
                decision = None;
            }
        }
        if let Some(idx) = lower.find("rayyan-exclusion-reasons:") {
            let val = p[idx + "rayyan-exclusion-reasons:".len()..].trim();
            for r in val.split([',', ';']) {
                let clean = r.trim();
                if !clean.is_empty() {
                    reasons.push(clean.to_owned());
                }
            }
        }
    }
    (decision, reasons)
}

type ScreeningRow = (
    String,
    Option<String>,
    Option<String>,
    Option<bool>,
    Vec<String>,
);

fn apply_screening_rows(
    corpus: &IngestedCorpus,
    source_format: ScreeningSourceFormat,
    rows: Vec<ScreeningRow>,
) -> ScreeningPartition {
    let mut by_id: std::collections::BTreeMap<String, (Option<bool>, Vec<String>)> =
        std::collections::BTreeMap::new();
    let mut by_doi: std::collections::BTreeMap<String, (Option<bool>, Vec<String>)> =
        std::collections::BTreeMap::new();
    let mut by_title: std::collections::BTreeMap<String, (Option<bool>, Vec<String>)> =
        std::collections::BTreeMap::new();
    let mut exclusion_reasons: std::collections::BTreeMap<String, u64> =
        std::collections::BTreeMap::new();

    for (raw_id, doi, title, decision, reasons) in &rows {
        if *decision == Some(false) {
            for r in reasons {
                *exclusion_reasons.entry(r.clone()).or_insert(0) += 1;
            }
        }
        let id_k = raw_id.trim().to_ascii_lowercase();
        if !id_k.is_empty() {
            by_id.insert(id_k, (*decision, reasons.clone()));
        }
        if let Some(d) = doi.as_deref().and_then(clean_doi) {
            by_doi.insert(d, (*decision, reasons.clone()));
        }
        if let Some(t) = title
            .as_deref()
            .map(norm_title_key)
            .filter(|s| !s.is_empty())
        {
            by_title.insert(t, (*decision, reasons.clone()));
        }
    }

    let mut matched_ids = BTreeSet::new();
    let mut matched_dois = BTreeSet::new();
    let mut matched_titles = BTreeSet::new();
    let mut included = Vec::new();
    let mut excluded = Vec::new();
    let mut unlabeled = Vec::new();

    for rec in &corpus.records {
        let id_k = rec.id.trim().to_ascii_lowercase();
        let doi_k = rec.doi.as_deref().and_then(clean_doi);
        let title_k = rec
            .title
            .as_deref()
            .map(norm_title_key)
            .filter(|s| !s.is_empty());

        let decision = if let Some((d, _)) = by_id.get(&id_k) {
            matched_ids.insert(id_k);
            *d
        } else if let Some(ref dk) = doi_k
            && let Some((d, _)) = by_doi.get(dk)
        {
            matched_dois.insert(dk.clone());
            *d
        } else if let Some(ref tk) = title_k
            && let Some((d, _)) = by_title.get(tk)
        {
            matched_titles.insert(tk.clone());
            *d
        } else {
            None
        };

        match decision {
            Some(true) => included.push(rec.clone()),
            Some(false) => excluded.push(rec.clone()),
            None => unlabeled.push(rec.clone()),
        }
    }

    let mut unmatched_label_ids = Vec::new();
    for (raw_id, doi, title, _, _) in rows {
        let id_hit = matched_ids.contains(&raw_id.trim().to_ascii_lowercase());
        let doi_hit = doi
            .as_deref()
            .and_then(clean_doi)
            .is_some_and(|d| matched_dois.contains(&d));
        let title_hit = title
            .as_deref()
            .map(norm_title_key)
            .is_some_and(|t| matched_titles.contains(&t));
        if !id_hit && !doi_hit && !title_hit && !raw_id.trim().is_empty() {
            unmatched_label_ids.push(raw_id);
        }
    }

    ScreeningPartition {
        source_format,
        included,
        excluded,
        unlabeled,
        exclusion_reasons,
        unmatched_label_ids,
    }
}

/// Partition an [`IngestedCorpus`] by a Covidence CSV screening export.
///
/// Matches records case-insensitively by ID (`covidence #`, `covidence_id`, `id`),
/// normalised `doi`, or normalised `title`, and tallies optional `exclusion reason` values.
///
/// # Errors
/// Returns [`CorpusError::TooLarge`] or [`CorpusError::Malformed`] on oversized or invalid CSVs.
pub fn partition_by_covidence_csv(
    corpus: &IngestedCorpus,
    csv_bytes: &[u8],
) -> Result<ScreeningPartition, CorpusError> {
    if csv_bytes.len() > DEFAULT_MAX_CORPUS_BYTES {
        return Err(CorpusError::TooLarge);
    }
    let text = std::str::from_utf8(csv_bytes).map_err(|_| CorpusError::Malformed(0))?;
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let Some(header_line) = lines.next() else {
        return Err(CorpusError::Malformed(0));
    };
    let headers: Vec<String> = split_simple_csv_row(header_line)
        .into_iter()
        .map(|h| h.trim().to_ascii_lowercase())
        .collect();
    let id_col = headers
        .iter()
        .position(|h| matches!(h.as_str(), "covidence #" | "covidence_id" | "id"));
    let doi_col = headers.iter().position(|h| h == "doi");
    let title_col = headers.iter().position(|h| h == "title");
    if id_col.is_none() && doi_col.is_none() && title_col.is_none() {
        return Err(CorpusError::Malformed(0));
    }
    let Some(status_col) = headers
        .iter()
        .position(|h| matches!(h.as_str(), "status" | "decision" | "included"))
    else {
        return Err(CorpusError::Malformed(0));
    };
    let reason_col = headers.iter().position(|h| {
        matches!(
            h.as_str(),
            "exclusion reason" | "exclusion_reason" | "reason"
        )
    });

    let mut rows = Vec::new();
    for (idx, line) in lines.enumerate() {
        let cols = split_simple_csv_row(line);
        let raw_id = id_col
            .and_then(|i| cols.get(i))
            .cloned()
            .unwrap_or_default();
        let doi = doi_col.and_then(|i| cols.get(i)).cloned();
        let title = title_col.and_then(|i| cols.get(i)).cloned();
        let status = cols
            .get(status_col)
            .map_or_default(|s| s.trim().to_ascii_lowercase());
        let decision = match status.as_str() {
            "include" | "included" | "1" | "true" => Some(true),
            "exclude" | "excluded" | "0" | "false" => Some(false),
            "" | "maybe" | "unlabeled" | "unlabelled" | "awaiting" => None,
            _ => return Err(CorpusError::Malformed(idx + 2)),
        };
        let reasons = reason_col
            .and_then(|i| cols.get(i))
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .map_or_else(Vec::new, |s| vec![s.to_owned()]);
        rows.push((raw_id, doi, title, decision, reasons));
    }
    Ok(apply_screening_rows(
        corpus,
        ScreeningSourceFormat::Covidence,
        rows,
    ))
}

/// Partition an [`IngestedCorpus`] by a Rayyan CSV screening export.
///
/// Extracts `RAYYAN-INCLUSION:` and `RAYYAN-EXCLUSION-REASONS:` tokens from the `notes`
/// column and matches records by `key`/`id`, normalised `doi`, or normalised `title`.
///
/// # Errors
/// Returns [`CorpusError::TooLarge`] or [`CorpusError::Malformed`] on oversized or invalid CSVs.
pub fn partition_by_rayyan_csv(
    corpus: &IngestedCorpus,
    csv_bytes: &[u8],
) -> Result<ScreeningPartition, CorpusError> {
    if csv_bytes.len() > DEFAULT_MAX_CORPUS_BYTES {
        return Err(CorpusError::TooLarge);
    }
    let text = std::str::from_utf8(csv_bytes).map_err(|_| CorpusError::Malformed(0))?;
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let Some(header_line) = lines.next() else {
        return Err(CorpusError::Malformed(0));
    };
    let headers: Vec<String> = split_simple_csv_row(header_line)
        .into_iter()
        .map(|h| h.trim().to_ascii_lowercase())
        .collect();
    let id_col = headers
        .iter()
        .position(|h| matches!(h.as_str(), "key" | "id" | "record_id"));
    let doi_col = headers.iter().position(|h| h == "doi");
    let title_col = headers.iter().position(|h| h == "title");
    let Some(notes_col) = headers.iter().position(|h| h == "notes") else {
        return Err(CorpusError::Malformed(0));
    };

    let mut rows = Vec::new();
    for line in lines {
        let cols = split_simple_csv_row(line);
        let raw_id = id_col
            .and_then(|i| cols.get(i))
            .cloned()
            .unwrap_or_default();
        let doi = doi_col.and_then(|i| cols.get(i)).cloned();
        let title = title_col.and_then(|i| cols.get(i)).cloned();
        let notes = cols.get(notes_col).map_or("", String::as_str);
        let (decision, reasons) = parse_rayyan_notes(notes);
        rows.push((raw_id, doi, title, decision, reasons));
    }
    Ok(apply_screening_rows(
        corpus,
        ScreeningSourceFormat::Rayyan,
        rows,
    ))
}
