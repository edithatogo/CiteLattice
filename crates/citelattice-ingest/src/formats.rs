//! Pure-Rust bounded parsers for BibTeX, RIS and Web of Science tagged exports.
//!
//! Every parser records explicit [`FieldLossReceipt`] entries for unmapped or
//! lossy fields and never imputes missing values.
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};

use crate::corpus::{
    CorpusError, CorpusLimits, CorpusRecord, FieldLossReceipt, FundingEntry, IngestedCorpus,
    clean_doi, nonblank, sha256_hex,
};

fn record_loss(losses: &mut BTreeMap<String, (u64, String)>, field: &str, reason: &str) {
    let entry = losses
        .entry(field.to_owned())
        .or_insert_with(|| (0, reason.to_owned()));
    entry.0 += 1;
}

fn finalize_losses(format: &str, losses: BTreeMap<String, (u64, String)>) -> Vec<FieldLossReceipt> {
    losses
        .into_iter()
        .map(|(field, (affected_records, reason))| FieldLossReceipt {
            format: format.to_owned(),
            field,
            affected_records,
            reason,
        })
        .collect()
}

fn split_list(raw: &str, seps: &[char]) -> Vec<String> {
    raw.split(seps).filter_map(nonblank).collect()
}

fn split_authors_bibtex(raw: &str) -> Vec<String> {
    raw.split(" and ")
        .filter_map(|s| nonblank(&s.replace('\n', " ")))
        .collect()
}

fn strip_bib_wrappers(raw: &str) -> String {
    let t = raw.trim().trim_end_matches(',').trim();
    if t.len() >= 2
        && ((t.starts_with('{') && t.ends_with('}')) || (t.starts_with('"') && t.ends_with('"')))
    {
        t[1..t.len() - 1].trim().to_owned()
    } else {
        t.to_owned()
    }
}

fn parse_bibtex_fields(body: &str) -> BTreeMap<String, String> {
    let mut fields = BTreeMap::new();
    let bytes = body.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b',') {
            i += 1;
        }
        let key_start = i;
        while i < bytes.len()
            && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' || bytes[i] == b'-')
        {
            i += 1;
        }
        let key = body[key_start..i].trim().to_ascii_lowercase();
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if key.is_empty() || i >= bytes.len() || bytes[i] != b'=' {
            while i < bytes.len() && bytes[i] != b',' {
                i += 1;
            }
            continue;
        }
        i += 1; // skip '='
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let val_start = i;
        if i < bytes.len() && bytes[i] == b'{' {
            let mut depth = 0_usize;
            while i < bytes.len() {
                if bytes[i] == b'{' {
                    depth += 1;
                } else if bytes[i] == b'}' {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        i += 1;
                        break;
                    }
                }
                i += 1;
            }
        } else if i < bytes.len() && bytes[i] == b'"' {
            i += 1;
            while i < bytes.len() {
                if bytes[i] == b'"' && bytes[i.saturating_sub(1)] != b'\\' {
                    i += 1;
                    break;
                }
                i += 1;
            }
        } else {
            while i < bytes.len() && bytes[i] != b',' {
                i += 1;
            }
        }
        let val = strip_bib_wrappers(&body[val_start..i]);
        if !val.is_empty() {
            fields.insert(key, val);
        }
    }
    fields
}

fn bibtex_record_from_fields(
    key: String,
    entry_type: &str,
    fields: &BTreeMap<String, String>,
    losses: &mut BTreeMap<String, (u64, String)>,
) -> CorpusRecord {
    for k in fields.keys() {
        if !matches!(
            k.as_str(),
            "title"
                | "author"
                | "year"
                | "journal"
                | "booktitle"
                | "doi"
                | "keywords"
                | "abstract"
                | "language"
                | "references"
                | "cited_references"
        ) {
            record_loss(
                losses,
                k,
                "unmapped BibTeX field retained only in original source",
            );
        }
    }
    let year = fields
        .get("year")
        .and_then(|y| y.chars().take(4).collect::<String>().parse::<i32>().ok());
    CorpusRecord {
        id: key,
        title: fields.get("title").and_then(|v| nonblank(v)),
        publication_year: year,
        document_type: nonblank(entry_type),
        language: fields.get("language").and_then(|v| nonblank(v)),
        journal: fields
            .get("journal")
            .or_else(|| fields.get("booktitle"))
            .and_then(|v| nonblank(v)),
        doi: fields.get("doi").and_then(|v| clean_doi(v)),
        authors: fields
            .get("author")
            .map_or_default(|v| split_authors_bibtex(v)),
        keywords: fields
            .get("keywords")
            .map_or_default(|v| split_list(v, &[',', ';'])),
        references: fields
            .get("references")
            .or_else(|| fields.get("cited_references"))
            .map_or_default(|v| split_list(v, &[',', ';'])),
        abstract_text: fields.get("abstract").and_then(|v| nonblank(v)),
        ..CorpusRecord::default()
    }
}

/// Parse a bounded BibTeX file into a unified [`IngestedCorpus`].
///
/// # Errors
/// Rejects oversized inputs, exhausted record limits, and duplicate entry keys.
pub fn parse_bibtex(bytes: &[u8], limits: CorpusLimits) -> Result<IngestedCorpus, CorpusError> {
    if bytes.len() > limits.max_bytes {
        return Err(CorpusError::TooLarge);
    }
    let text = std::str::from_utf8(bytes).map_err(|_| CorpusError::Malformed(0))?;
    let mut records = Vec::new();
    let mut seen = BTreeSet::new();
    let mut losses = BTreeMap::new();
    let raw_bytes = text.as_bytes();
    let mut pos = 0_usize;
    while let Some(rel) = text[pos..].find('@') {
        let start = pos + rel;
        let Some(brace_rel) = text[start..].find('{') else {
            break;
        };
        let entry_type = text[start + 1..start + brace_rel]
            .trim()
            .to_ascii_lowercase();
        let body_start = start + brace_rel + 1;
        let mut depth = 1_usize;
        let mut i = body_start;
        while i < raw_bytes.len() && depth > 0 {
            if raw_bytes[i] == b'{' {
                depth += 1;
            } else if raw_bytes[i] == b'}' {
                depth -= 1;
            }
            i += 1;
        }
        if depth != 0 {
            return Err(CorpusError::Malformed(records.len() + 1));
        }
        pos = i;
        if matches!(entry_type.as_str(), "comment" | "preamble" | "string") {
            continue;
        }
        if records.len() >= limits.max_records {
            return Err(CorpusError::TooManyRecords);
        }
        let inner = &text[body_start..i - 1];
        let Some(comma) = inner.find(',') else {
            return Err(CorpusError::Malformed(records.len() + 1));
        };
        let key = inner[..comma].trim().to_owned();
        if key.is_empty() {
            return Err(CorpusError::InvalidIdentifier(records.len() + 1));
        }
        if !seen.insert(key.clone()) {
            return Err(CorpusError::DuplicateId(records.len() + 1));
        }
        let fields = parse_bibtex_fields(&inner[comma + 1..]);
        records.push(bibtex_record_from_fields(
            key,
            &entry_type,
            &fields,
            &mut losses,
        ));
    }
    Ok(IngestedCorpus {
        format: "bibtex".to_owned(),
        input_sha256: sha256_hex(bytes),
        records,
        loss_receipts: finalize_losses("bibtex", losses),
    })
}

fn push_ris_record(
    rec: &mut Option<CorpusRecord>,
    records: &mut Vec<CorpusRecord>,
    seen: &mut BTreeSet<String>,
    limits: CorpusLimits,
) -> Result<(), CorpusError> {
    let Some(mut item) = rec.take() else {
        return Ok(());
    };
    if records.len() >= limits.max_records {
        return Err(CorpusError::TooManyRecords);
    }
    if item.id.is_empty() {
        item.id = item
            .doi
            .clone()
            .unwrap_or_else(|| format!("ris:{}", records.len() + 1));
    }
    if !seen.insert(item.id.clone()) {
        return Err(CorpusError::DuplicateId(records.len() + 1));
    }
    records.push(item);
    Ok(())
}

/// Parse a bounded RIS file into a unified [`IngestedCorpus`].
///
/// # Errors
/// Rejects oversized inputs, invalid UTF-8, exceeded record limits, and duplicate IDs.
pub fn parse_ris(bytes: &[u8], limits: CorpusLimits) -> Result<IngestedCorpus, CorpusError> {
    if bytes.len() > limits.max_bytes {
        return Err(CorpusError::TooLarge);
    }
    let text = std::str::from_utf8(bytes).map_err(|_| CorpusError::Malformed(0))?;
    let mut records = Vec::new();
    let mut seen = BTreeSet::new();
    let mut losses = BTreeMap::new();
    let mut current: Option<CorpusRecord> = None;
    for raw_line in text.lines() {
        let line = raw_line.trim_end_matches('\r');
        if line.len() < 6 || &line[2..6] != "  - " {
            continue;
        }
        let tag = &line[..2];
        let val = line[6..].trim();
        if tag == "TY" {
            push_ris_record(&mut current, &mut records, &mut seen, limits)?;
            current = Some(CorpusRecord {
                document_type: nonblank(val),
                ..CorpusRecord::default()
            });
            continue;
        }
        if tag == "ER" {
            push_ris_record(&mut current, &mut records, &mut seen, limits)?;
            continue;
        }
        let Some(rec) = current.as_mut() else {
            continue;
        };
        match tag {
            "ID" | "AN" if rec.id.is_empty() => {
                if let Some(id) = nonblank(val) {
                    rec.id = id;
                }
            }
            "TI" | "T1" if rec.title.is_none() => rec.title = nonblank(val),
            "AU" | "A1" => {
                if let Some(a) = nonblank(val) {
                    rec.authors.push(a);
                }
            }
            "PY" | "Y1" if rec.publication_year.is_none() => {
                rec.publication_year = val.chars().take(4).collect::<String>().parse::<i32>().ok();
            }
            "JO" | "JF" | "T2" if rec.journal.is_none() => rec.journal = nonblank(val),
            "DO" if rec.doi.is_none() => rec.doi = clean_doi(val),
            "KW" => {
                if let Some(k) = nonblank(val) {
                    rec.keywords.push(k);
                }
            }
            "AB" | "N2" if rec.abstract_text.is_none() => rec.abstract_text = nonblank(val),
            "LA" if rec.language.is_none() => rec.language = nonblank(val),
            "AD" => {
                if let Some(ad) = nonblank(val) {
                    rec.affiliations.push(ad);
                }
            }
            "CR" => {
                if let Some(cr) = nonblank(val) {
                    rec.references.push(clean_doi(&cr).unwrap_or(cr));
                }
            }
            other => {
                record_loss(
                    &mut losses,
                    other,
                    "unmapped RIS tag retained only in original source",
                );
            }
        }
    }
    push_ris_record(&mut current, &mut records, &mut seen, limits)?;
    Ok(IngestedCorpus {
        format: "ris".to_owned(),
        input_sha256: sha256_hex(bytes),
        records,
        loss_receipts: finalize_losses("ris", losses),
    })
}

fn extract_wos_ref_id(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(idx) = trimmed.to_ascii_uppercase().find("DOI ") {
        let candidate = trimmed[idx + 4..].split([',', ';']).next().unwrap_or("");
        if let Some(doi) = clean_doi(candidate) {
            return Some(doi);
        }
    }
    Some(trimmed.to_owned())
}

fn parse_wos_funder(raw: &str) -> Vec<FundingEntry> {
    split_list(raw, &[';'])
        .into_iter()
        .map(|part| {
            if let Some(open) = part.find('[') {
                let funder = part[..open].trim().to_owned();
                let grant = part[open + 1..].trim_end_matches(']').trim().to_owned();
                FundingEntry {
                    funder: if funder.is_empty() {
                        part.clone()
                    } else {
                        funder
                    },
                    grant_id: (!grant.is_empty()).then_some(grant),
                    amount: None,
                    currency: None,
                }
            } else {
                FundingEntry {
                    funder: part,
                    grant_id: None,
                    amount: None,
                    currency: None,
                }
            }
        })
        .collect()
}

fn finalize_wos_record(
    rec: &mut Option<CorpusRecord>,
    records: &mut Vec<CorpusRecord>,
    seen: &mut BTreeSet<String>,
    limits: CorpusLimits,
) -> Result<(), CorpusError> {
    let Some(mut item) = rec.take() else {
        return Ok(());
    };
    if records.len() >= limits.max_records {
        return Err(CorpusError::TooManyRecords);
    }
    if item.id.is_empty() {
        item.id = item
            .doi
            .clone()
            .unwrap_or_else(|| format!("wos:{}", records.len() + 1));
    }
    if !seen.insert(item.id.clone()) {
        return Err(CorpusError::DuplicateId(records.len() + 1));
    }
    records.push(item);
    Ok(())
}

fn apply_wos_tag(
    rec: &mut CorpusRecord,
    tag: &str,
    val: &str,
    losses: &mut BTreeMap<String, (u64, String)>,
) {
    match tag {
        "UT" => {
            if let Some(id) = nonblank(val) {
                rec.id = id;
            }
        }
        "TI" => {
            rec.title = Some(match rec.title.take() {
                Some(prev) => format!("{prev} {val}"),
                None => val.to_owned(),
            });
        }
        "AU" | "AF" => {
            if let Some(a) = nonblank(val) {
                rec.authors.push(a);
            }
        }
        "SO" => rec.journal = nonblank(val),
        "PY" => rec.publication_year = val.parse::<i32>().ok(),
        "DI" => rec.doi = clean_doi(val),
        "DE" => rec.keywords.extend(split_list(val, &[';'])),
        "ID" => rec.keyword_plus.extend(split_list(val, &[';'])),
        "CR" => {
            if let Some(r) = extract_wos_ref_id(val) {
                rec.references.push(r);
            }
        }
        "TC" => rec.citation_count = val.parse::<u64>().ok(),
        "FU" => rec.funding.extend(parse_wos_funder(val)),
        "C1" => {
            if let Some(aff) = nonblank(val) {
                if let Some(country) = aff.split(',').next_back().and_then(nonblank) {
                    let c = country.trim_end_matches('.').to_owned();
                    if !c.is_empty() && !rec.countries.contains(&c) {
                        rec.countries.push(c);
                    }
                }
                rec.affiliations.push(aff);
            }
        }
        "LA" => rec.language = nonblank(val),
        "DT" => rec.document_type = nonblank(val),
        "AB" => {
            rec.abstract_text = Some(match rec.abstract_text.take() {
                Some(prev) => format!("{prev} {val}"),
                None => val.to_owned(),
            });
        }
        other => {
            record_loss(
                losses,
                other,
                "unmapped WoS tag retained only in original source",
            );
        }
    }
}

/// Parse a bounded Web of Science tagged plain-text export (`PT`/`TI`/`AU`/`SO`/`PY`/`DI`/`DE`/`ID`/`CR`/`TC`/`FU`/`C1`/`LA`/`DT`/`UT`/`ER`).
///
/// # Errors
/// Rejects oversized inputs, invalid UTF-8, exceeded record limits, and duplicate IDs.
pub fn parse_wos_tagged(bytes: &[u8], limits: CorpusLimits) -> Result<IngestedCorpus, CorpusError> {
    if bytes.len() > limits.max_bytes {
        return Err(CorpusError::TooLarge);
    }
    let text = std::str::from_utf8(bytes).map_err(|_| CorpusError::Malformed(0))?;
    let mut records = Vec::new();
    let mut seen = BTreeSet::new();
    let mut losses = BTreeMap::new();
    let mut current: Option<CorpusRecord> = None;
    let mut active_tag = String::new();

    for raw_line in text.lines() {
        let line = raw_line.trim_end_matches('\r');
        if line.is_empty() || line.starts_with("FN ") || line.starts_with("VR ") || line == "EF" {
            continue;
        }
        let (tag, val) = if line.len() >= 3 && line.as_bytes()[2] == b' ' {
            let t = line[..2].trim();
            if t.is_empty() {
                (active_tag.as_str(), line[3..].trim())
            } else {
                t.clone_into(&mut active_tag);
                (active_tag.as_str(), line[3..].trim())
            }
        } else if line == "ER" {
            finalize_wos_record(&mut current, &mut records, &mut seen, limits)?;
            active_tag.clear();
            continue;
        } else {
            continue;
        };

        if tag == "PT" {
            finalize_wos_record(&mut current, &mut records, &mut seen, limits)?;
            current = Some(CorpusRecord::default());
            continue;
        }
        if let Some(rec) = current.as_mut() {
            apply_wos_tag(rec, tag, val, &mut losses);
        }
    }
    finalize_wos_record(&mut current, &mut records, &mut seen, limits)?;
    Ok(IngestedCorpus {
        format: "wos_tagged".to_owned(),
        input_sha256: sha256_hex(bytes),
        records,
        loss_receipts: finalize_losses("wos_tagged", losses),
    })
}
