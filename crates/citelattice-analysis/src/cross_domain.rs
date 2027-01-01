//! Cross-domain research objects (funding, trials, patents, policy, datasets) and opt-in demographics.
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};

use citelattice_core::contracts::source::{ResearchObjectKind, RightsClass};
use citelattice_ingest::corpus::CorpusRecord;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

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

/// Explicit coverage and negative-space classification (Track 05).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CoverageStatus {
    /// Explicitly observed in the declared source snapshot.
    Observed,
    /// Not observed in the declared source snapshot.
    Unobserved,
    /// Outside the declared provider or collection scope.
    OutOfScope,
    /// Excluded because no verified licence or entitlement exists.
    Unlicensed,
    /// Endpoint or identity could not be resolved.
    Unresolved,
    /// Withheld or embargoed under policy or source terms.
    Withheld,
    /// Confirmed absent by the source, not merely missing.
    ExplicitlyAbsent,
    /// Confirmed numeric zero, distinct from missing or absent.
    TrueZero,
}

impl CoverageStatus {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Observed => "observed",
            Self::Unobserved => "unobserved",
            Self::OutOfScope => "out_of_scope",
            Self::Unlicensed => "unlicensed",
            Self::Unresolved => "unresolved",
            Self::Withheld => "withheld",
            Self::ExplicitlyAbsent => "explicitly_absent",
            Self::TrueZero => "true_zero",
        }
    }
}

/// Per-class rights posture attached to an object or typed relation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelationRights {
    /// Rights for structured metadata fields.
    pub metadata: RightsClass,
    /// Rights for abstract text.
    pub abstracts: RightsClass,
    /// Rights for full-text documents.
    pub full_text: RightsClass,
    /// Rights for derived cross-domain links and metrics.
    pub derived_links: RightsClass,
    /// Versioned rights-policy identifier governing this determination.
    pub policy_revision: String,
}

/// Bitemporal observation and effective date stamp.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TemporalStamp {
    /// RFC3339 timestamp when the assertion was observed/inserted by the source.
    pub observed_at: String,
    /// Optional RFC3339 effective date (award, filing, registration, publication, embargo).
    pub effective_date: Option<String>,
}

/// Source-neutral typed research object node (Track 05).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TypedResearchObject {
    /// Provider-qualified or canonical object identifier.
    pub id: String,
    /// Research object kind (`publication`, `grant`, `patent`, `clinical_trial`, `policy_document`, `dataset`, ...).
    pub kind: ResearchObjectKind,
    /// Source namespace preserving provider-native identity boundaries.
    pub namespace: String,
    /// Explicit coverage/negative-space status.
    pub coverage: CoverageStatus,
    /// Bitemporal observation and effective timestamps.
    pub temporal: TemporalStamp,
    /// Rights posture for metadata, text and derived links.
    pub rights: RelationRights,
}

/// Directed, provenance-bearing typed cross-domain relation (Track 05).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TypedResearchRelation {
    /// Source object identifier.
    pub from_id: String,
    /// Source object kind.
    pub from_kind: ResearchObjectKind,
    /// Target object identifier.
    pub to_id: String,
    /// Target object kind.
    pub to_kind: ResearchObjectKind,
    /// Source-neutral predicate (e.g. `supports`, `cites`, `mentions`, `associated_with`).
    pub predicate: String,
    /// Original source-field vocabulary preserved for audit.
    pub source_field: String,
    /// Source release or snapshot revision supporting this edge.
    pub source_revision: String,
    /// Bitemporal observation and effective timestamps.
    pub temporal: TemporalStamp,
    /// Explicitly unknown (`None`) when unjustified; never imputed.
    pub confidence: Option<f64>,
    /// Explicit coverage/negative-space status for this edge.
    pub coverage: CoverageStatus,
    /// Rights posture for metadata, text and derived links.
    pub rights: RelationRights,
}

/// Validation errors for typed cross-domain research-object graphs.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ResearchObjectGraphError {
    /// Blank, whitespace-padded, or control-character identifier/label.
    #[error("invalid identifier, namespace, predicate or source revision")]
    InvalidId,
    /// Duplicate object identifier encountered.
    #[error("duplicate research object identifier")]
    DuplicateObjectId,
    /// Timestamp is not valid RFC3339.
    #[error("invalid RFC3339 timestamp")]
    InvalidTimestamp,
    /// Confidence score is non-finite or outside `[0.0, 1.0]`.
    #[error("confidence must be finite and within [0.0, 1.0]")]
    InvalidConfidence,
    /// Missing or blank rights-policy revision.
    #[error("missing rights policy revision")]
    MissingPolicyRevision,
    /// Observation timestamp occurs after the requested `as_of_cutoff`.
    #[error("future observation leakage relative to as_of_cutoff")]
    FutureObservationLeakage,
    /// Canonical JSON encoding failed.
    #[error("canonical encoding failed")]
    Encoding,
}

/// Deterministic summary of a validated typed cross-domain research-object graph.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResearchObjectGraphSummary {
    /// Schema version identifier.
    pub schema_version: String,
    /// Count of objects grouped by `ResearchObjectKind`.
    pub objects_by_kind: BTreeMap<String, u64>,
    /// Count of relations grouped by predicate.
    pub relations_by_predicate: BTreeMap<String, u64>,
    /// Sorted, deduplicated relation endpoint IDs absent from `objects`.
    pub unresolved_endpoints: Vec<String>,
    /// Explicit counts across all declared object and relation `CoverageStatus` values.
    pub coverage_counts: BTreeMap<String, u64>,
    /// Optional RFC3339 observation cutoff enforced against all `observed_at` timestamps.
    pub as_of_cutoff: Option<String>,
    /// True only when all objects and relations pass default-deny dissemination checks.
    pub export_permitted: bool,
    /// Sorted reasons explaining why export was denied (empty iff `export_permitted` is true).
    pub export_denial_reasons: Vec<String>,
    /// Deterministic SHA-256 hex digest over the canonical JSON representation of the summary body.
    pub digest_sha256: String,
    /// Mandatory non-causal interpretation caveat.
    pub interpretation: String,
}

#[derive(Debug, Serialize)]
struct SummaryBody<'a> {
    schema_version: &'a str,
    objects_by_kind: &'a BTreeMap<String, u64>,
    relations_by_predicate: &'a BTreeMap<String, u64>,
    unresolved_endpoints: &'a [String],
    coverage_counts: &'a BTreeMap<String, u64>,
    as_of_cutoff: &'a Option<String>,
    export_permitted: bool,
    export_denial_reasons: &'a [String],
    interpretation: &'a str,
}

const fn kind_as_str(kind: &ResearchObjectKind) -> &'static str {
    match kind {
        ResearchObjectKind::Publication => "publication",
        ResearchObjectKind::Grant => "grant",
        ResearchObjectKind::Patent => "patent",
        ResearchObjectKind::ClinicalTrial => "clinical_trial",
        ResearchObjectKind::PolicyDocument => "policy_document",
        ResearchObjectKind::Dataset => "dataset",
        ResearchObjectKind::Software => "software",
        ResearchObjectKind::Report => "report",
    }
}

fn is_valid_token(value: &str) -> bool {
    !value.trim().is_empty() && value.trim() == value && !value.chars().any(char::is_control)
}

fn parse_rfc3339(value: &str) -> Result<OffsetDateTime, ResearchObjectGraphError> {
    OffsetDateTime::parse(value, &Rfc3339).map_err(|_| ResearchObjectGraphError::InvalidTimestamp)
}

fn validate_temporal(
    temporal: &TemporalStamp,
    cutoff: Option<OffsetDateTime>,
) -> Result<(), ResearchObjectGraphError> {
    let observed = parse_rfc3339(&temporal.observed_at)?;
    if let Some(effective) = &temporal.effective_date {
        let _ = parse_rfc3339(effective)?;
    }
    if let Some(as_of) = cutoff
        && observed > as_of
    {
        return Err(ResearchObjectGraphError::FutureObservationLeakage);
    }
    Ok(())
}

fn check_rights(
    label: &str,
    rights: &RelationRights,
    denial_reasons: &mut BTreeSet<String>,
) -> Result<(), ResearchObjectGraphError> {
    if !is_valid_token(&rights.policy_revision) {
        return Err(ResearchObjectGraphError::MissingPolicyRevision);
    }
    if rights.metadata != RightsClass::Redistributable {
        denial_reasons.insert(format!("{label}: metadata not redistributable"));
    }
    if rights.derived_links != RightsClass::Redistributable {
        denial_reasons.insert(format!("{label}: derived_links not redistributable"));
    }
    if matches!(
        rights.abstracts,
        RightsClass::Restricted | RightsClass::Unknown
    ) {
        denial_reasons.insert(format!("{label}: abstracts restricted or unknown"));
    }
    if matches!(
        rights.full_text,
        RightsClass::Restricted | RightsClass::Unknown
    ) {
        denial_reasons.insert(format!("{label}: full_text restricted or unknown"));
    }
    Ok(())
}

/// Validate and summarise a source-neutral typed cross-domain research-object graph.
///
/// Enforces bitemporal `as_of_cutoff` integrity against `observed_at` timestamps,
/// preserves unresolved endpoints explicitly, tracks negative-space coverage counts,
/// and applies default-deny export rights propagation.
///
/// # Errors
/// Returns [`ResearchObjectGraphError`] on invalid/duplicate IDs, missing policy
/// revisions, invalid RFC3339 timestamps, out-of-range/non-finite confidence values,
/// future observation leakage relative to `as_of_cutoff`, or canonical encoding failure.
pub fn build_research_object_graph(
    objects: &[TypedResearchObject],
    relations: &[TypedResearchRelation],
    as_of_cutoff: Option<&str>,
) -> Result<ResearchObjectGraphSummary, ResearchObjectGraphError> {
    let cutoff_dt = match as_of_cutoff {
        Some(raw) => Some(parse_rfc3339(raw)?),
        None => None,
    };

    let mut object_ids = BTreeSet::new();
    let mut objects_by_kind = BTreeMap::<String, u64>::new();
    let mut coverage_counts = BTreeMap::<String, u64>::new();
    let mut denial_reasons = BTreeSet::<String>::new();

    for obj in objects {
        if !is_valid_token(&obj.id) || !is_valid_token(&obj.namespace) {
            return Err(ResearchObjectGraphError::InvalidId);
        }
        if !object_ids.insert(obj.id.clone()) {
            return Err(ResearchObjectGraphError::DuplicateObjectId);
        }
        validate_temporal(&obj.temporal, cutoff_dt)?;
        check_rights(
            &format!("object {}", obj.id),
            &obj.rights,
            &mut denial_reasons,
        )?;
        *objects_by_kind
            .entry(kind_as_str(&obj.kind).to_owned())
            .or_default() += 1;
        *coverage_counts
            .entry(obj.coverage.as_str().to_owned())
            .or_default() += 1;
    }

    let mut relations_by_predicate = BTreeMap::<String, u64>::new();
    let mut unresolved = BTreeSet::<String>::new();

    for rel in relations {
        if !is_valid_token(&rel.from_id)
            || !is_valid_token(&rel.to_id)
            || !is_valid_token(&rel.predicate)
            || !is_valid_token(&rel.source_field)
            || !is_valid_token(&rel.source_revision)
        {
            return Err(ResearchObjectGraphError::InvalidId);
        }
        if let Some(conf) = rel.confidence
            && (!conf.is_finite() || !(0.0..=1.0).contains(&conf))
        {
            return Err(ResearchObjectGraphError::InvalidConfidence);
        }
        validate_temporal(&rel.temporal, cutoff_dt)?;
        check_rights(
            &format!("relation {}->{}", rel.from_id, rel.to_id),
            &rel.rights,
            &mut denial_reasons,
        )?;
        if !object_ids.contains(&rel.from_id) {
            unresolved.insert(rel.from_id.clone());
        }
        if !object_ids.contains(&rel.to_id) {
            unresolved.insert(rel.to_id.clone());
        }
        *relations_by_predicate
            .entry(rel.predicate.clone())
            .or_default() += 1;
        *coverage_counts
            .entry(rel.coverage.as_str().to_owned())
            .or_default() += 1;
    }

    let schema_version = "org.citelattice.research-object-graph.v1".to_owned();
    let unresolved_endpoints: Vec<String> = unresolved.into_iter().collect();
    let export_denial_reasons: Vec<String> = denial_reasons.into_iter().collect();
    let export_permitted = export_denial_reasons.is_empty();
    let as_of_cutoff = as_of_cutoff.map(str::to_owned);
    let interpretation = "Source-neutral cross-domain associations only; links do not imply causality, legal status, or licensed entitlement.".to_owned();

    let body = SummaryBody {
        schema_version: &schema_version,
        objects_by_kind: &objects_by_kind,
        relations_by_predicate: &relations_by_predicate,
        unresolved_endpoints: &unresolved_endpoints,
        coverage_counts: &coverage_counts,
        as_of_cutoff: &as_of_cutoff,
        export_permitted,
        export_denial_reasons: &export_denial_reasons,
        interpretation: &interpretation,
    };
    let canonical =
        serde_json_canonicalizer::to_vec(&body).map_err(|_| ResearchObjectGraphError::Encoding)?;
    let digest_sha256 = hex::encode(Sha256::digest(&canonical));

    Ok(ResearchObjectGraphSummary {
        schema_version,
        objects_by_kind,
        relations_by_predicate,
        unresolved_endpoints,
        coverage_counts,
        as_of_cutoff,
        export_permitted,
        export_denial_reasons,
        digest_sha256,
        interpretation,
    })
}
