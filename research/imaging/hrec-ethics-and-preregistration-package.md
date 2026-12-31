# R03 — HREC / IRB Low-Risk Ethics & Pre-Registration Package

**Status:** Ready-to-submit protocol package (`hrec_package_ready_awaiting_human_ethics_submission_and_recruitment`).
**Important boundary:** No human participants have been recruited, consented, or tested yet.

## 1. Study Title & Aims
**Title:** *Evaluating Evidence-Linked Uncertainty Visualisations for Misleading Bibliometric Changes (A Randomised Crossover Study)*

**Primary Aim:** Determine whether traceable, uncertainty-aware `CiteLattice` visualisations improve detection accuracy of injected denominator, coverage, identity, and layout perturbations compared with plain static science maps using identical underlying data.

## 2. Design & Randomisation
- **Design:** Two-period, two-sequence randomised crossover experiment (`AB / BA`) with washout distractor task.
- **Conditions:**
  - **Control (Plain):** Conventional static bar/network science map without mark-to-row drill-down or explicit coverage/identity uncertainty layers.
  - **Intervention (Evidence-Linked Uncertainty):** `CiteLattice` scene with explicit mark-to-row lineage, missing-count bounds, identity-abstention markers, and static accessible equivalent table.
- **Stimuli:** Frozen ground-truth perturbation suite from `research/imaging/task-ground-truth.json` (`denominator_shift`, `label_reorder`, `restricted_record`).

## 3. Sample Size & Power
- Target sample: **N = 64** adult research-analytics, clinical-governance, or bibliometrics users (32 per sequence).
- Power calculation (paired binary outcome / McNemar-style mixed logistic model): detects a `>= 20` percentage-point improvement in perturbation detection accuracy (`60%` vs `80%`) with `80%` power at two-sided `alpha = 0.05`, allowing `~10%` incomplete sessions.
- Secondary endpoints: decision time (seconds), confidence calibration (Brier score), and NASA-TLX cognitive load score.

## 4. Inclusion / Exclusion Criteria
- **Include:** Adults (`>= 18` years) who read or interpret research output reports or dashboards in English.
- **Exclude:** Members of the `CiteLattice` core engineering team or anyone previously exposed to the perturbation ground truth.

## 5. Data Governance, Privacy & Consent
- **Risk level:** Low / negligible risk (non-clinical software comprehension tasks using synthetic/public bibliometric figures).
- **Identifiers:** No names, emails, IP addresses, or institutional HR IDs stored with response rows; random UUID session tokens generated client-side.
- **Consent & Debrief:** Electronic Participant Information Sheet + opt-in consent before task start; explicit debrief explaining the injected synthetic perturbations and providing withdrawal instructions up to anonymisation.
- **Retention & Open Science:** Anonymised response CSV + analysis script archived under CC-BY-4.0 / Apache-2.0 alongside RO-Crate 1.3 provenance.

## 6. OSF Pre-Registration Checklist
- [ ] Freeze primary/secondary endpoints, exclusion rules, and statistical model (`glmer` / mixed-effects logistic regression with participant & stimulus random intercepts) before first enrolment.
- [ ] Freeze exact stimulus SVG/HTML SHA-256 hashes from `research/imaging/results.parquet`.
- [ ] Record minimum useful effect (`+15 pp` accuracy or `-20%` time at non-inferior accuracy) and stopping rule (`N = 64` completed sessions).
- [ ] Commit to publishing null and negative results alongside positive findings.

## 7. Exact Statistical Analysis Plan
1. Primary: `accuracy ~ condition + period + sequence + (1 | participant_id) + (1 | stimulus_id)` (binomial logit link).
2. Secondary: log-transformed completion time (linear mixed model), confidence Brier score, and subgroup sensitivity by self-reported bibliometrics experience.
3. Missingness: complete-case primary with worst-case sensitivity bounds for dropped trials.
