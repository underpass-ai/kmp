//! Reading projected JSON back onto the typed response, keeping only what
//! the page actually carried and never inventing evidence it dropped.

use std::collections::{BTreeSet, HashMap, VecDeque};

use kmp_proto::v1beta1::{
    AskResponse, MemoryEvidence, MemoryLabel, MemoryRelation, RecallProjection,
    RecallProjectionBudget, RecallProjectionPage, RecallProjectionSection, SupersededMemory,
    WakeClaim, WakeResponse,
};
use prost_types::Timestamp;
use serde_json::Value;

use super::super::proof_evidence_index::ProofEvidenceIndex;
use super::actions;
use super::canonical_json_key::canonical_json_key;
use super::normalization::{normalized_answer_reason, normalized_proof_relation};
use super::plan::sorts_after_evidence;
use super::proof_value::{expired_value, memory_evidence_value, memory_relation_value};
use super::response_value::raw_answer_reason_value;
use super::scalars::{
    answer_status_from_label, confidence_from_label, detail_from_label, string_at, strings_at,
    u32_at, u64_at, unknown_reason_from_label,
};

pub(super) fn apply_wake_value(mut response: WakeResponse, value: &Value) -> WakeResponse {
    response.summary = string_at(value, "/summary");
    if let Some(wake) = response.wake.as_mut() {
        wake.objective = string_at(value, "/wake/objective");
        wake.current_state = strings_at(value, "/wake/current_state");
        wake.open_loops = strings_at(value, "/wake/open_loops");
        wake.next_actions = strings_at(value, "/wake/next_actions");
        wake.guardrails = strings_at(value, "/wake/guardrails");
        wake.causal_spine = value
            .pointer("/wake/causal_spine")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|claim| WakeClaim {
                claim: string_at(claim, "/claim"),
                because: string_at(claim, "/because"),
                evidence_refs: strings_at(claim, "/evidence_refs"),
                evidence: string_at(claim, "/evidence"),
            })
            .collect();
    }
    if let Some(proof) = response.proof.as_mut()
        && let Some(projected) = value.get("proof")
    {
        apply_proof_value(proof, projected, &|_| true);
    }
    response.labels = value
        .get("labels")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(memory_label_from_value)
        .collect();
    response.warnings = strings_at(value, "/warnings");
    response.projection = value.get("projection").and_then(projection_from_value);
    if core_reused(&response.projection) {
        // A continuation carries no core: nothing of it survives from the
        // fresh read this page was cut from.
        response.resume_cursor = None;
        response.dimension_selection = None;
        if let Some(proof) = response.proof.as_mut() {
            clear_proof_core(proof, value, &|_| true);
        }
    }
    response
}

pub(super) fn apply_ask_value(mut response: AskResponse, value: &Value) -> AskResponse {
    response.summary = string_at(value, "/summary");
    response.asked_as = string_at(value, "/asked_as");
    response.answer_status = answer_status_from_label(&string_at(value, "/answer_status"));
    response.unknown_reason = unknown_reason_from_label(&string_at(value, "/unknown_reason"));
    response.answer = value
        .get("answer")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let projected_reasons = value
        .get("because")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let evidence = response
        .proof
        .as_ref()
        .map(|proof| proof.evidence.as_slice())
        .unwrap_or_default();
    let normalized = response
        .because
        .iter()
        .map(|reason| normalized_answer_reason(reason, evidence))
        .collect::<Vec<_>>();
    response.because = projected_reasons
        .iter()
        .filter_map(|wanted| {
            let mut reason = normalized
                .iter()
                .find(|reason| {
                    wanted["ref"].as_str() == Some(reason.r#ref.as_str())
                        && wanted["claim"].as_str() == Some(reason.claim.as_str())
                })?
                .clone();
            reason.evidence = wanted
                .get("evidence")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            (raw_answer_reason_value(&reason) == *wanted).then_some(reason)
        })
        .collect();
    if let Some(proof) = response.proof.as_mut()
        && let Some(projected) = value.get("proof")
    {
        apply_proof_value(proof, projected, &sorts_after_evidence);
    }
    response.warnings = strings_at(value, "/warnings");
    response.projection = value.get("projection").and_then(projection_from_value);
    if core_reused(&response.projection) {
        // A continuation carries no core: nothing of it survives from the
        // fresh read this page was cut from.
        if let Some(proof) = response.proof.as_mut() {
            clear_proof_core(proof, value, &sorts_after_evidence);
        }
    }
    response
}

/// `joins`: the hops the JSON joined to the proof's evidence (all of a
/// wake's; of an ask's, those a page places after the evidence: the rest
/// stay as the mapping joined them, `ask_value`).
fn apply_proof_value(
    proof: &mut kmp_proto::v1beta1::Proof,
    value: &Value,
    joins: &dyn Fn(&MemoryRelation) -> bool,
) {
    let index = proof
        .path
        .iter()
        .any(joins)
        .then(|| ProofEvidenceIndex::new(&proof.evidence));
    let path = value
        .get("path")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default();
    proof.path = select_projected_relations(&proof.path, index.as_ref(), joins, path);
    let evidence = value
        .get("evidence")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    proof.evidence = select_projected_evidence(&proof.evidence, &evidence);
    let superseded = value
        .get("superseded")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    proof.superseded = select_projected_superseded(&proof.superseded, &superseded);
    let expired = value
        .get("expired")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    proof.expired = select_projected(&proof.expired, &expired, expired_value);
    proof.conflicts = strings_at(value, "/conflicts");
    proof.missing = strings_at(value, "/missing");
    proof.matched_terms = strings_at(value, "/matched_terms");
    proof.matched_relations = strings_at(value, "/matched_relations");
    proof.frontier_size = value
        .get("frontier_size")
        .and_then(Value::as_u64)
        .and_then(|value| u32::try_from(value).ok())
        .unwrap_or_default();
    proof.confidence = confidence_from_label(
        value
            .get("confidence")
            .and_then(Value::as_str)
            .unwrap_or("unknown"),
    );
}

// Evidence bodies may be shortened in the stable core. Reconstruct the
// planned body while requiring every identity/provenance field to still match;
// equality against the unshortened body would silently drop a cited object.
fn select_projected_evidence(
    originals: &[MemoryEvidence],
    projected: &[Value],
) -> Vec<MemoryEvidence> {
    // The first original carrying each id, as the linear `find` chose it.
    let mut by_id = HashMap::with_capacity(originals.len());
    for item in originals {
        by_id.entry(item.id.as_str()).or_insert(item);
    }
    let mut used = BTreeSet::new();
    projected
        .iter()
        .filter_map(|wanted| {
            let id = wanted.get("id")?.as_str()?;
            let text = wanted.get("text")?.as_str()?;
            let original = *by_id.get(id)?;
            let mut selected = original.clone();
            selected.text = text.to_string();
            if memory_evidence_value(&selected) != *wanted || !used.insert(id.to_string()) {
                return None;
            }
            Some(selected)
        })
        .collect()
}

fn select_projected<T: Clone>(
    originals: &[T],
    projected: &[Value],
    render: impl Fn(&T) -> Value,
) -> Vec<T> {
    // Each original is rendered once. Equal renders share a canonical key and
    // queue in original order, so popping the front picks the first unused
    // original equal to the wanted item, exactly as a linear scan would.
    let mut unused: HashMap<String, VecDeque<usize>> = HashMap::with_capacity(originals.len());
    for (index, item) in originals.iter().enumerate() {
        unused
            .entry(canonical_json_key(&render(item)))
            .or_default()
            .push_back(index);
    }
    projected
        .iter()
        .filter_map(|wanted| {
            let index = unused.get_mut(&canonical_json_key(wanted))?.pop_front()?;
            Some(originals[index].clone())
        })
        .collect()
}

/// [`select_projected`] over the path, each original joined to `index`
/// when given, without rendering every original: a relation renders its
/// endpoints and type verbatim (`from`, `to`, `rel`), and joining never
/// changes them, so only the originals sharing those with a wanted item can
/// render equal to it. Each wanted item takes the first unused original
/// that does, as the full scan did; a page of a wake with tens of thousands
/// of hops renders and joins a handful.
fn select_projected_relations(
    originals: &[MemoryRelation],
    index: Option<&ProofEvidenceIndex<'_>>,
    joins: &dyn Fn(&MemoryRelation) -> bool,
    projected: &[Value],
) -> Vec<MemoryRelation> {
    let mut by_identity: HashMap<(&str, &str, &str), Vec<usize>> = HashMap::new();
    for (position, relation) in originals.iter().enumerate() {
        by_identity
            .entry((
                relation.source_ref.as_str(),
                relation.target_ref.as_str(),
                relation.rel.as_str(),
            ))
            .or_default()
            .push(position);
    }
    let mut read: HashMap<usize, (MemoryRelation, String)> = HashMap::new();
    let mut used = BTreeSet::new();
    projected
        .iter()
        .filter_map(|wanted| {
            let identity = (
                wanted.get("from")?.as_str()?,
                wanted.get("to")?.as_str()?,
                wanted.get("rel")?.as_str()?,
            );
            let key = canonical_json_key(wanted);
            for position in by_identity.get(&identity)? {
                if used.contains(position) {
                    continue;
                }
                let (relation, rendered) = read.entry(*position).or_insert_with(|| {
                    let original = &originals[*position];
                    let relation = match index {
                        Some(index) if joins(original) => {
                            normalized_proof_relation(original, index)
                        }
                        _ => original.clone(),
                    };
                    let rendered = canonical_json_key(&memory_relation_value(&relation));
                    (relation, rendered)
                });
                if *rendered == key {
                    used.insert(*position);
                    return Some(relation.clone());
                }
            }
            None
        })
        .collect()
}

fn select_projected_superseded(
    originals: &[SupersededMemory],
    projected: &[Value],
) -> Vec<SupersededMemory> {
    let mut unused: HashMap<(&str, &str), VecDeque<usize>> =
        HashMap::with_capacity(originals.len());
    for (index, item) in originals.iter().enumerate() {
        unused
            .entry((item.r#ref.as_str(), item.superseded_by.as_str()))
            .or_default()
            .push_back(index);
    }
    projected
        .iter()
        .filter_map(|wanted| {
            let r#ref = wanted.get("ref").and_then(Value::as_str)?;
            let superseded_by = wanted.get("superseded_by").and_then(Value::as_str)?;
            let index = unused.get_mut(&(r#ref, superseded_by))?.pop_front()?;
            let mut selected = originals[index].clone();
            selected.why = wanted
                .get("why")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            Some(selected)
        })
        .collect()
}

fn projection_from_value(value: &Value) -> Option<RecallProjection> {
    let sections = value
        .get("sections")?
        .as_object()?
        .iter()
        .map(|(name, section)| RecallProjectionSection {
            name: name.clone(),
            core: u64_at(section, "/core"),
            returned_on_page: u64_at(section, "/returned_on_page"),
            remaining: u64_at(section, "/remaining"),
            excluded_by_detail: u64_at(section, "/excluded_by_detail"),
        })
        .collect();
    Some(RecallProjection {
        contract: string_at(value, "/contract"),
        detail: detail_from_label(value.get("detail")?.as_str()?),
        budget: Some(RecallProjectionBudget {
            max_bytes: u64_at(value, "/budget/max_bytes"),
            used_bytes: u64_at(value, "/budget/used_bytes"),
            tokens_advisory: u32_at(value, "/budget/tokens_advisory"),
        }),
        page: Some(RecallProjectionPage {
            minimum_progress_bytes: value
                .pointer("/page/minimum_progress_bytes")
                .and_then(Value::as_u64),
            offset: u64_at(value, "/page/offset"),
            total_is_lower_bound: value
                .pointer("/page/total_is_lower_bound")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            returned: u64_at(value, "/page/returned"),
            total: u64_at(value, "/page/total"),
            has_more: value
                .pointer("/page/has_more")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            next_cursor: value
                .pointer("/page/next_cursor")
                .and_then(Value::as_str)
                .map(ToString::to_string),
        }),
        sections,
        excluded_by_detail: u64_at(value, "/excluded_by_detail"),
        selection_omitted: u64_at(value, "/selection_omitted"),
        core_text_shortened: value
            .get("core_text_shortened")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        next_action: None,
        next_call: value
            .get("next_action")
            .filter(|value| value.is_object())
            .map(actions::call_from_value),
        core_reused: value
            .get("core_reused")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        more_on_request: u64_at(value, "/more_on_request"),
    })
}

fn core_reused(projection: &Option<RecallProjection>) -> bool {
    projection
        .as_ref()
        .is_some_and(|projection| projection.core_reused)
}

/// Keep only the proof items this continuation carries.
fn clear_proof_core(
    proof: &mut kmp_proto::v1beta1::Proof,
    value: &Value,
    joins: &dyn Fn(&MemoryRelation) -> bool,
) {
    let empty = Value::Object(Default::default());
    apply_proof_value(proof, value.get("proof").unwrap_or(&empty), joins);
    proof.interval = None;
    proof.axis = 0;
    proof.as_of = None;
    proof.known_by = None;
    proof.nearest_outside = None;
    proof.abouts_selected.clear();
    proof.abouts_empty_in_selection.clear();
}

fn memory_label_from_value(value: &Value) -> MemoryLabel {
    MemoryLabel {
        about: string_at(value, "/about"),
        key: string_at(value, "/key"),
        value: string_at(value, "/value"),
        entries: u32_at(value, "/entries"),
        last_observed_at: value
            .pointer("/last_observed_at")
            .and_then(Value::as_str)
            .and_then(|instant| instant.parse::<Timestamp>().ok()),
    }
}
