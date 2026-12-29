use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use kmp_application::queries::NO_RECORDED_ACTION;
use kmp_application::{
    GetContextPathResult, GetContextResult, GraphRelationshipView, InspectMemoryResult,
    MemoryAnswerPolicy, TemporalMemoryResult, TracePageRequest,
};
use kmp_domain::{
    BundleNodeDetail, KmpBundle, QuestionRendering, QuestionRenderingFault, TemporalAxis,
    TemporalCoordinate, TemporalDirection, TemporalSelection, compare_temporal_instants,
};
use kmp_proto::v1beta1::{
    AnswerReason, AnswerStatus, AskResponse, ExpiredMemory, InspectResponse, InspectedLinks,
    InspectedObject, MemoryConfidence, MemoryEvidence, MemoryRelation, MemorySemanticClass,
    PageInfo, RawMemoryRef, RecallProjection, TemporalCursor, TemporalEntry as ProtoTemporalEntry,
    TemporalMoveResponse, TemporalState, TraceResponse, UnknownReason, WakePacket, WakeResponse,
};

use super::answer_ranker::ANSWER_CORE_LIMIT;
use super::answer_selection::was_reached_indirectly;
use super::ask_setup::AskSetup;
use super::lexical_bridge::LexicalBridge;
use super::open_reading::OpenReading;
use super::scalars::ProtoMappingResult;
use super::supersession_order::SupersessionOrder;
use super::temporal_admission::TemporalAdmission;
use super::wake_claim_evidence::WakeClaimEvidence;
use super::wake_current_state::{SUPPORT_BOOKKEEPING, rendered_current_state};

/// What the `answer` field carries when memory does not answer the question.
///
/// One token, so a caller can test for it without parsing prose, and the same
/// token whether nothing was retrieved or nothing retrieved bore on the
/// question — `summary` and `proof.missing` say which.
pub const UNANSWERED: &str = "UNKNOWN";
use super::bundle_views::{
    about_by_entry, abouts_in_bundle, answer_relations_from_bundle, conflicts_from_relations,
    memory_evidence_from_bundle, memory_relation_from_bundle_relationship,
    memory_relations_from_bundle, partial_answer_relations_from_bundle, persisted_memory_metadata,
    persisted_memory_source, proof, proto_coordinate_from_domain, proto_relation_explanation,
    rendered_summary, superseded_from_relations, temporal_evidence_from_bundle,
    temporal_relations_from_bundle,
};
use super::dimensions::proto_dimension_selection_from_domain;
use super::memory_catalog::labels_from_bundle;
use super::memory_lifecycle::MemoryLifecycle;
use super::read_selection_fingerprint::ReadSelectionFingerprint;
use super::relation_signal_index::RelationSignalIndex;
use super::scalars::{
    proto_confidence, proto_direction, proto_semantic_class, proto_temporal_axis,
    timestamp_from_sort_or_rfc3339,
};

/// The newest coordinate a wake packet covers, for the caller to resume from.
///
/// Wake already walked the neighbourhood to build the packet, so it holds
/// this: handing it back turns "where was I, and what changed since" from
/// three calls into two. Ordering is by time first and sequence second, which
/// is the same order the store writes in.
///
/// `None` when nothing in the packet carries a temporal coordinate — memory
/// written without one is ordinary, and inventing a cursor for it would hand
/// the caller a bookmark that points nowhere.
fn newest_cursor(relationships: &[MemoryRelation]) -> Option<TemporalCursor> {
    relationships
        .iter()
        .filter_map(|relation| {
            let coordinate = relation.explanation.as_ref()?.coordinate.as_ref()?;
            // When it happened, else when we saw it, else when we stored it —
            // the order a reader means by "since when". A coordinate carrying
            // none of the three cannot anchor a resume.
            let time = coordinate
                .occurred_at
                .or(coordinate.observed_at)
                .or(coordinate.ingested_at)?;
            Some((time, coordinate.sequence, relation))
        })
        .max_by(
            |(left_time, left_sequence, left), (right_time, right_sequence, right)| {
                (
                    left_time.seconds,
                    left_time.nanos,
                    *left_sequence,
                    &left.target_ref,
                    &left.source_ref,
                )
                    .cmp(&(
                        right_time.seconds,
                        right_time.nanos,
                        *right_sequence,
                        &right.target_ref,
                        &right.source_ref,
                    ))
            },
        )
        .map(|(occurred_at, sequence, relation)| TemporalCursor {
            r#ref: relation.target_ref.clone(),
            time: Some(occurred_at),
            sequence,
        })
}

pub fn wake_response_from_result(
    intent: &str,
    max_entries: Option<usize>,
    result: GetContextResult,
    temporal: &TemporalSelection,
) -> ProtoMappingResult<WakeResponse> {
    wake_response_with_focus(intent, max_entries, result, temporal, None)
}

/// The live, admitted evidence of a wake: what a judge may read to focus it.
/// One source per entry and exact text, nothing the selection excludes.
pub fn wake_sources(
    result: &GetContextResult,
    temporal: &TemporalSelection,
) -> ProtoMappingResult<Vec<super::semantic_source::SemanticSource>> {
    let admission = TemporalAdmission::read(&result.bundle, temporal)?;
    let mut seen = BTreeSet::new();
    let mut sources = Vec::new();
    for item in memory_evidence_from_bundle(&result.bundle)
        .into_iter()
        .filter(|item| admission.admits(item))
    {
        let hash = format!(
            "{:x}",
            <sha2::Sha256 as sha2::Digest>::digest(item.text.as_bytes())
        );
        for entry_ref in &item.supports {
            if seen.insert((entry_ref.clone(), hash.clone())) {
                sources.push(super::semantic_source::SemanticSource {
                    entry_ref: entry_ref.clone(),
                    text: item.text.clone(),
                    text_sha256: hash.clone(),
                });
            }
        }
    }
    Ok(sources)
}

/// A wake focused on its intent: when a judge selected what matters for
/// resuming, the packet carries that evidence first and withholds the rest,
/// reported as withheld sources so a reader can still ask for them.
pub fn wake_response_with_focus(
    intent: &str,
    max_entries: Option<usize>,
    result: GetContextResult,
    temporal: &TemporalSelection,
    focus: Option<&super::judged_selection::JudgedSelection>,
) -> ProtoMappingResult<WakeResponse> {
    wake_response_rendering(intent, max_entries, result, temporal, focus, None)
}

/// [`wake_response_with_focus`] for a wake read with a summary render
/// ([`kmp_application::RenderDemand::Summary`]): `sections_render` renders
/// the flat sections from the bundle when its current state needs them, so
/// the packet is the one a structure render gives.
pub fn wake_response_rendering(
    intent: &str,
    max_entries: Option<usize>,
    result: GetContextResult,
    temporal: &TemporalSelection,
    focus: Option<&super::judged_selection::JudgedSelection>,
    sections_render: Option<super::wake_current_state::WakeSectionsRender<'_>>,
) -> ProtoMappingResult<WakeResponse> {
    // A packet bounded in time stands on the selection: its evidence, its
    // spine, its cursor and its proof are the selection's. The rendered
    // prose is the about's, because it is rendered before this reads it.
    let admission = TemporalAdmission::read(&result.bundle, temporal)?;
    let bounded = admission.bound(&result.bundle);
    let lifecycle = lifecycle_for(&bounded, &admission);
    let signals = RelationSignalIndex::read(&bounded);
    let relationships = memory_relations_from_bundle(&bounded);
    // The spine explains; containment and support edges are bookkeeping the
    // proof already carries, and a dated read can admit such an edge to a
    // source the selection itself excludes.
    let causal_spine = prioritize_wake_relationships(
        relationships
            .iter()
            .filter(|relationship| {
                relationship.semantic_class != MemorySemanticClass::Structural as i32
                    && !SUPPORT_BOOKKEEPING.contains(&relationship.rel.as_str())
            })
            .cloned()
            .collect(),
        &signals,
    );
    let full_evidence = memory_evidence_from_bundle(&result.bundle)
        .into_iter()
        .filter(|item| admission.admits(item))
        .collect::<Vec<_>>();
    let current_state = rendered_current_state(
        &result.rendered,
        &result.bundle,
        &lifecycle,
        sections_render,
    );
    let summary = rendered_summary(&result.rendered);
    // The L0 summary already selects one blocker and one next action. Leaving
    // the typed lists empty made the same packet assert `Blocker:` / `Next:`
    // in prose and deny them in structure. Project those exact selections so
    // an agent does not have to choose which half of the response to trust.
    let open_loops = l0_summary_value(&summary, "Blocker:", &["none identified"]);
    let next_actions = l0_summary_value(&summary, "Next:", &["continue", NO_RECORDED_ACTION]);
    let guardrails = relationships
        .iter()
        .filter(|relationship| {
            relationship.semantic_class == MemorySemanticClass::Constraint as i32
        })
        .filter_map(|relationship| {
            let guardrail = if !relationship.why.trim().is_empty() {
                relationship.why.trim()
            } else if !relationship.evidence.trim().is_empty() {
                relationship.evidence.trim()
            } else {
                return None;
            };
            Some(guardrail.to_string())
        })
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>();

    // Opt-in entry cap: surface `max_entries` evidence entries and report the
    // withheld sources as proof.missing and preserve their omission count for
    // the shared projection. A different cap is a new selection, not a page.
    // Unset (or not exceeded) -> every entry.
    //
    // Which ones survive the cap used to be graph-traversal order alone. Wake
    // has no question to rank against, but it does have the judgment already
    // stored on every edge, and a resume packet whose first ten entries were
    // whatever the traversal emitted first is a worse answer than one whose
    // first ten are what someone proved and has not withdrawn.
    let full_evidence = prioritize_wake_evidence(full_evidence, &lifecycle, &signals);
    let mut focus_warning = None;
    // The memories the kept evidence stands for: a focused proof keeps only
    // the relations that touch one of them.
    let mut focused_refs: Option<BTreeSet<String>> = None;
    let (full_evidence, max_entries) = match focus {
        Some(selection) => {
            let total = full_evidence.len();
            let (mut kept, rest): (Vec<_>, Vec<_>) = full_evidence
                .into_iter()
                .partition(|item| selection.position(item).is_some());
            kept.sort_by_key(|item| selection.position(item));
            let keep = kept.len();
            focused_refs = Some(
                kept.iter()
                    .flat_map(|item| item.supports.iter().cloned())
                    .collect(),
            );
            focus_warning = Some(format!(
                "{}{} on its intent: kept {keep} of {total} evidence entries it judged relevant; the others are withheld, not lost",
                super::judged_selection::JudgedSelection::WARNING_PREFIX,
                selection.model()
            ));
            let cap = max_entries.map_or(keep, |cap| cap.min(keep));
            (kept.into_iter().chain(rest).collect::<Vec<_>>(), Some(cap))
        }
        None => (full_evidence, max_entries),
    };
    let (evidence, withheld) = cap_wake_evidence(full_evidence, max_entries);
    let selection_projection = selection_cap_projection(withheld.len());
    let claim_evidence = WakeClaimEvidence::new(&bounded, &evidence);
    let causal_spine = causal_spine
        .iter()
        .take(8)
        .map(|relationship| claim_evidence.claim(relationship))
        .collect::<Vec<_>>();
    let resume_cursor = newest_cursor(&relationships);

    // The catalogue is the about's, not the selection's: what the memory
    // holds is what a writer must not rename, whichever span was asked for.
    let labels = labels_from_bundle(&result.bundle);

    Ok(WakeResponse {
        dimension_selection: None,
        projection: selection_projection,
        resume_cursor,
        labels,
        summary,
        wake: Some(WakePacket {
            objective: intent.to_string(),
            current_state,
            causal_spine,
            open_loops,
            next_actions,
            guardrails,
        }),
        proof: {
            let path = match &focused_refs {
                Some(refs) => relationships
                    .into_iter()
                    .filter(|relation| {
                        refs.contains(&relation.source_ref) || refs.contains(&relation.target_ref)
                    })
                    .collect(),
                None => relationships,
            };
            let mut wake_proof = proof(
                path,
                evidence,
                withheld,
                MemoryConfidence::Medium,
                lifecycle.reinstated_refs(),
            );
            wake_proof.conflicts =
                conflicts_from_relations(&wake_proof.path, lifecycle.superseded_refs());
            // The field has been in the contract since the proof shape
            // existed and nothing ever filled it, so a memory whose
            // applicability ended arrived as current state next to an empty
            // list asserting that none had.
            wake_proof.expired = lifecycle.expired_memories();
            let stood = admission.proof_fields();
            wake_proof.interval = stood.interval;
            wake_proof.axis = stood.axis;
            wake_proof.as_of = stood.as_of;
            wake_proof.known_by = stood.known_by;
            let abouts = abouts_in_bundle(&result.bundle);
            wake_proof.abouts_empty_in_selection =
                admission.abouts_empty_in_selection(&abouts, &about_by_entry(&result.bundle));
            wake_proof.abouts_selected = abouts;
            Some(wake_proof)
        },
        warnings: focus_warning.into_iter().collect(),
    })
}

/// The lifecycles as they stand where the recall stands: at the instant the
/// caller named, or at the memory's own frontier.
pub(super) fn lifecycle_for(bundle: &KmpBundle, admission: &TemporalAdmission) -> MemoryLifecycle {
    match admission.lifecycle_instant() {
        Some(instant) => MemoryLifecycle::read_at(bundle, instant, admission.axis()),
        None => MemoryLifecycle::read(bundle),
    }
}

/// Orders a wake packet before the entry cap decides what survives it.
///
/// Lifecycle leads: what was replaced or has stopped applying is still
/// returned — wake reports state, it does not censor it — but it goes to the
/// back, where a cap can cut it before it cuts a live decision. Then the
/// strongest relation the writer attached, then recency. Ties keep the
/// traversal order they arrived in, so nothing moves without a reason.
fn prioritize_wake_evidence(
    evidence: Vec<MemoryEvidence>,
    lifecycle: &MemoryLifecycle,
    signals: &RelationSignalIndex,
) -> Vec<MemoryEvidence> {
    let standing = |item: &MemoryEvidence| {
        let refs = memory_refs_of(item);
        if refs
            .iter()
            .any(|item_ref| lifecycle.is_superseded(item_ref))
        {
            0
        } else if refs
            .iter()
            .any(|item_ref| lifecycle.is_expired(item_ref) || lifecycle.is_pending(item_ref))
        {
            1
        } else {
            2
        }
    };

    let mut evidence = evidence;
    evidence.sort_by(|left, right| {
        standing(right)
            .cmp(&standing(left))
            .then_with(|| {
                signals
                    .strength_over(memory_refs_of(right).iter().map(String::as_str))
                    .cmp(&signals.strength_over(memory_refs_of(left).iter().map(String::as_str)))
            })
            .then_with(|| {
                lifecycle
                    .recency_rank(right.time.as_ref())
                    .cmp(&lifecycle.recency_rank(left.time.as_ref()))
            })
    });
    evidence
}

/// The memory references a response item stands for: the detail it renders
/// and the claims it supports.
fn memory_refs_of(item: &MemoryEvidence) -> Vec<String> {
    item.id
        .strip_prefix("detail:")
        .or_else(|| item.id.strip_prefix("entry:"))
        .map(str::to_string)
        .into_iter()
        .chain(item.supports.iter().cloned())
        .collect()
}

fn l0_summary_value(summary: &str, label: &str, empty_values: &[&str]) -> Vec<String> {
    summary
        .lines()
        .find_map(|line| line.trim().strip_prefix(label).map(str::trim))
        .filter(|value| !value.is_empty() && !empty_values.contains(value))
        .map(|value| vec![value.to_string()])
        .unwrap_or_default()
}

/// Opt-in entry cap for Wake: keep the first `max_entries` evidence items and
/// return the withheld sources (which become `proof.missing` → `frontier_size`).
/// The final projection must also retain the selection omission count.
/// `None`, or a limit the evidence does
/// not exceed, leaves it unbounded — the existing behavior.
fn cap_wake_evidence(
    evidence: Vec<MemoryEvidence>,
    max_entries: Option<usize>,
) -> (Vec<MemoryEvidence>, Vec<String>) {
    match max_entries {
        Some(limit) if evidence.len() > limit => {
            let withheld = evidence[limit..]
                .iter()
                .map(|item| item.source.clone())
                .collect();
            (evidence[..limit].to_vec(), withheld)
        }
        _ => (evidence, Vec::new()),
    }
}

/// The names in first-said order, each once.
fn said_once(names: Vec<String>) -> Vec<String> {
    let mut said = BTreeSet::new();
    names
        .into_iter()
        .filter(|name| said.insert(name.clone()))
        .collect()
}

/// Carry the selection-stage count into the existing projection envelope.
/// The transport fills the remaining fields when it projects the response.
fn selection_cap_projection(omitted: usize) -> Option<RecallProjection> {
    (omitted > 0).then_some(RecallProjection {
        selection_omitted: omitted as u64,
        ..Default::default()
    })
}

pub fn ask_response_from_result(
    question: &str,
    asked_as: Option<&str>,
    policy: MemoryAnswerPolicy,
    max_entries: Option<usize>,
    retrieval: impl Into<super::ask_retrieval_context::AskRetrievalContext>,
    bridge: &LexicalBridge,
    temporal: &TemporalSelection,
) -> ProtoMappingResult<AskResponse> {
    let retrieval = retrieval.into();
    if retrieval
        .semantic
        .as_ref()
        .is_some_and(|ranking| !ranking.matches_question(question))
        || retrieval
            .rerank
            .as_ref()
            .is_some_and(|ranking| !ranking.matches_question(question))
    {
        return Err(super::scalars::invalid_argument(
            "semantic or rerank ranking belongs to a different question",
        ));
    }
    let result = &retrieval.result;
    // The anchored gate reads a question that names an identifier, when the
    // store did not opt out of it and the policy promises evidence or UNKNOWN; it
    // reads every memory with the alias terms it spells.
    let strict = AskSetup::policy_is_strict(policy);
    let gated = retrieval.gate.is_some() && strict;
    let setup = AskSetup::read(
        result,
        question,
        temporal,
        bridge,
        retrieval.lexical_cache.as_deref(),
        gated,
        retrieval.witness.as_deref(),
        retrieval.indexed.as_ref(),
    )?
    .with_gate(retrieval.gate)
    .reading_for(policy, retrieval.head_window)
    .with_prepared_cache(&retrieval.prepared, false);
    let doubt = retrieval.doubt.as_ref();
    let ranker = &setup.ranker;
    let candidate_evidence = setup.candidate_evidence.clone();
    let semantic = retrieval
        .semantic
        .as_ref()
        .map(|ranking| ranker.semantic_candidates(ranking, &candidate_evidence))
        .unwrap_or_default();
    let semantic_count = semantic
        .iter()
        .flatten()
        .map(|item| &item.id)
        .collect::<std::collections::BTreeSet<_>>()
        .len();
    // A remote judgement reorders what the selection admitted. It joins the
    // fusion like any other channel: the cited core stays lexical, and an
    // entry only it reached stays indirect.
    let reranked = retrieval
        .rerank
        .as_ref()
        .map(|ranking| ranker.rerank_candidates(ranking, &candidate_evidence))
        .unwrap_or_default();
    let rerank_count = reranked.len();
    let mut supplemental = semantic;
    if !reranked.is_empty() {
        supplemental.push(reranked);
    }
    let contract = setup.contract.as_ref();
    // What the ranker reads: the question, or under the gate the question
    // without what it excluded and with its anchors' alias terms.
    let asked = setup.asked(question);
    // A doubt band's judge may promote an admitted memory the strict reading
    // left out; it is taken from what the selection admitted, never beyond.
    let judged_pool = doubt
        .map(|doubt| {
            candidate_evidence
                .iter()
                .filter(|item| doubt.promotes(item).is_some())
                .cloned()
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let (ranked, verdict) = match (contract, retrieval.gate) {
        (Some(contract), Some(gate)) if contract.requires_anchors() => {
            // The band read this very question before the judge was asked;
            // without verdicts, its reading is the answer's.
            match retrieval
                .decided
                .filter(|_| doubt.is_none())
                .and_then(|decided| decided.into_decision_for(question, policy, temporal, bridge))
            {
                Some(decision) => decision,
                None => {
                    let reading = ranker.read_anchored(
                        asked,
                        contract.anchored_asked().unwrap_or(question),
                        policy,
                        contract,
                        gate,
                        candidate_evidence,
                        doubt,
                    );
                    (
                        super::ranked_evidence::RankedEvidence {
                            evidence: reading.evidence,
                            head: reading.head,
                            ..Default::default()
                        },
                        reading.verdict,
                    )
                }
            }
        }
        // The pool a remote judge read was ranked from these very candidates;
        // the answer stands on that ranking instead of taking it again.
        _ => (
            retrieval
                .ranked
                .and_then(|ranked| ranked.into_ranking_for(asked, policy, temporal, bridge))
                .unwrap_or_else(|| ranker.rank_split(asked, policy, candidate_evidence).0),
            None,
        ),
    };
    // Another channel is fused with the order relevance gave; an open reading
    // weighs room on what the fusion gives, below.
    let fused = supplemental.iter().any(|channel| !channel.is_empty());
    let ranked = if fused {
        ranked.into_relevance_order()
    } else {
        ranked
    };
    // Where no anchor decided, the names the question says lead to entries
    // its words did not reach.
    let ranked = match &verdict {
        None => super::named_evidence::NamedEvidence {
            question,
            ranker,
            candidates: &setup.candidate_evidence,
            cache: retrieval
                .lexical_cache
                .as_deref()
                .unwrap_or(&super::lexical_index_cache::LexicalIndexCache::default()),
            identity: super::lexical_index_identity::LexicalIndexIdentity::read(result, temporal),
            indexed: retrieval.indexed.as_ref().map(|indexed| &indexed.names),
        }
        .place(ranked),
        Some(_) => ranked,
    };
    // A reading carries the head and `depth` items of the tail (P14, kmp2
    // lazy pages); the rest is read by a deeper continuation. Channels that
    // reorder the whole ranking (semantic retrieval, re-ranking) and the
    // entries cap read it all.
    let whole = !supplemental.is_empty() || max_entries.is_some();
    let (ranked, more_ranked) = ranked.carried_to(if whole { None } else { retrieval.depth });
    let head = if supplemental.is_empty() {
        ranked.head
    } else {
        usize::MAX
    };
    let relevant_evidence = super::hybrid_evidence::fuse_evidence(ranked.evidence, supplemental);
    let relevant_evidence = if fused && OpenReading::applies(policy) {
        OpenReading::order_fused(relevant_evidence)
    } else {
        relevant_evidence
    };
    let (evidence, withheld) = cap_wake_evidence(relevant_evidence, max_entries);
    let head = head.min(evidence.len());
    let selection_projection = selection_cap_projection(withheld.len());
    // A candidate the graph reached is proof, not an answer. It travels in
    // `proof.evidence` with the hop that produced it, and the answer core is
    // still built only from evidence the question matched in its own words —
    // the ranker's standing rule, now enforced where the answer is written
    // rather than by refusing to retrieve the hop at all.
    //
    // Under the anchored gate the core is what it cited. Without a required
    // anchor, a memory whose only anchor is one the question excluded
    // (`excluding C7`) stays out of it, whether its sentence or its entry's
    // details name it; one that also names an anchor the question asked
    // about stays in.
    let answer_core = evidence
        .iter()
        .filter(|item| match &verdict {
            Some(verdict) => verdict.cited().contains(item.id.as_str()),
            None => !was_reached_indirectly(item) && !setup.negated_only(item),
        })
        .cloned()
        .collect::<Vec<_>>();
    let decided_by_anchor = verdict.is_some();
    // Without a deciding anchor, a doubt band's judge acts on the core here:
    // vetoes leave it (marked, in the proof), promotions join it.
    let (evidence, answer_core, judged_answer) = match (doubt, &verdict) {
        (Some(doubt), None) => super::unanchored_doubt::apply_unanchored_doubt(
            doubt,
            &setup,
            asked,
            evidence,
            answer_core,
            judged_pool,
        ),
        _ => (evidence, answer_core, None),
    };
    // Without a deciding anchor, a compound question the ⌈2/3⌉ rule answered
    // through its leading clause is answered in part, and says what of the
    // question no cited memory states (#955). After a doubt band's judge:
    // over the core it left, and never over one it said does not bear.
    let verdict =
        match contract.and_then(super::question_contract::QuestionContract::leading_clause) {
            Some(clause)
                if verdict.is_none()
                    && gated
                    && retrieval.gate.is_some_and(|gate| gate.allows_partial())
                    && judged_answer.as_ref().is_none_or(|judged| judged.bears()) =>
            {
                super::clause_partial::ClausePartial::new(clause, ranker).decide(&answer_core)
            }
            _ => verdict,
        };
    // A doubt band's verdicts may move what the proof carries; its reading
    // is never lazy, and all of it is head.
    let head = if doubt.is_some() {
        evidence.len()
    } else {
        head
    };
    // `because` and the deterministic answer retain at most five citations.
    // Confidence must describe those surviving citations, not a stronger item
    // that `max_entries` or a later transport budget omitted.
    let retained_evidence = &answer_core[..answer_core.len().min(ANSWER_CORE_LIMIT)];
    let confidence = ranker.confidence(asked, retained_evidence);
    // A judge never makes an answer surer than the words did, and a
    // citation it promoted is never `high`.
    let confidence = match judged_answer {
        Some(judged) => judged.confidence(confidence),
        None if retained_evidence
            .iter()
            .any(super::doubt_verdicts::DoubtVerdicts::was_promoted) =>
        {
            super::judged_core::at_most(confidence, MemoryConfidence::Medium)
        }
        None => confidence,
    };
    let status = verdict
        .as_ref()
        .map_or(AnswerStatus::Unspecified, |verdict| verdict.status);
    // A partial answer is never as sure as a whole one.
    let confidence = if status == AnswerStatus::Partial && confidence == MemoryConfidence::High {
        MemoryConfidence::Medium
    } else {
        confidence
    };
    // Nor is one the lexical bridge had to carry: the gate answered only
    // because the table translated what a cited memory states in another
    // language, and the coverage above counted the anchors it named in the
    // reader's words, never the concept the table stood in for.
    let confidence = if verdict.as_ref().is_some_and(|verdict| verdict.translated)
        && confidence == MemoryConfidence::High
    {
        MemoryConfidence::Medium
    } else {
        confidence
    };
    // A store that asked for it (`attribute_check`) holds an unanchored
    // `high` to a citation that states the asked attribute itself.
    let confidence = match (retrieval.gate, &verdict) {
        (Some(gate), None) if gate.checks_attribute() && confidence == MemoryConfidence::High => {
            match super::asked_attribute::AskedAttribute::read(question, ranker.morphology()) {
                Some(attribute)
                    if !retained_evidence
                        .iter()
                        .any(|item| ranker.memory_states_all(item, attribute.terms())) =>
                {
                    MemoryConfidence::Medium
                }
                _ => confidence,
            }
        }
        _ => confidence,
    };
    // A store that asked for it states confidence through the calibration
    // table (P16): a `high` its rules do not stand behind reads `medium`.
    let confidence = match retrieval
        .gate
        .and_then(|gate| gate.confidence_calibration())
    {
        Some(table) => table.apply(
            confidence,
            &super::confidence_traits::ConfidenceTraits {
                branch: super::confidence_branch::ConfidenceBranch::read(
                    decided_by_anchor,
                    retained_evidence,
                ),
                coverage: ranker.concept_coverage(asked, retained_evidence),
                negated_anchor: setup.excludes_an_anchor(),
                cited: retained_evidence.len(),
                enumerative: contract.is_some_and(|contract| {
                    contract.form() == super::question_form::QuestionForm::Enumerative
                }),
            },
        ),
        None => confidence,
    };
    let matched_terms = ranker.matched_query_terms(asked, retained_evidence);
    let matched_relations = ranker.matched_relations(asked, retained_evidence);
    let because = answer_core
        .iter()
        .take(ANSWER_CORE_LIMIT)
        .map(|item| AnswerReason {
            claim: item
                .supports
                .first()
                .cloned()
                .unwrap_or_else(|| item.source.clone()),
            // The complete body already lives in `proof.evidence`. Keeping it
            // here made answer packets repeat the same allocation and wire
            // text; v1beta1 retains the field as an empty compatibility slot.
            evidence: String::new(),
            r#ref: item.id.clone(),
        })
        .collect::<Vec<_>>();

    // Retrieval succeeding is not the same event as the question being
    // answered, and only one of those is what the caller asked about.
    //
    // UNKNOWN used to fire on `because.is_empty()` — the selector finding
    // nothing at all. It could not fire when the selector found evidence with
    // no bearing on the question, which is the commoner case and the one that
    // matters: a question dense in words this store happens to contain came
    // back with five citations, `confidence: high`, and `missing: []`, about
    // something else entirely. That is a generated-looking answer from a
    // kernel whose whole claim is that it does not generate.
    //
    // `Low` confidence is the kernel saying the best thing it found barely
    // shares a term with the question. Under a policy that promises evidence
    // or UNKNOWN, that is UNKNOWN. `best_effort` exists for callers who want
    // the neighbourhood anyway, and keeps what it always returned.
    //
    // The anchored gate decides for itself: its citations name the anchor
    // and stand beside every concept the question asked of it, whatever the
    // share of the question's other words they carry.
    let bears_on_the_question = match (&verdict, judged_answer) {
        (Some(verdict), _) => verdict.status != AnswerStatus::Unknown && !because.is_empty(),
        (None, Some(judged)) => judged.bears() && !because.is_empty(),
        (None, None) => {
            !because.is_empty()
                && !(matches!(
                    policy,
                    MemoryAnswerPolicy::EvidenceOrUnknown | MemoryAnswerPolicy::ShowConflicts
                ) && confidence == MemoryConfidence::Low)
        }
    };

    let answer = if bears_on_the_question {
        deterministic_answer_from_reasons(&because)
    } else {
        UNANSWERED.to_string()
    };
    let answer = if answer.trim().is_empty() {
        UNANSWERED.to_string()
    } else {
        answer
    };
    let unknown = !bears_on_the_question;
    let retrieved = because.len();
    // How much the proof actually carries, which is not what `retrieved`
    // counts. The answer core drops every candidate a hop reached, so a packet
    // built entirely out of bridged or associated memories has a zero there
    // while `proof.evidence` shows every one of them. Saying nothing was
    // retrieved over a proof holding related memories is the kernel
    // contradicting its own evidence, and it is the wrong next move to
    // suggest: that memory has been written, this question just cannot cite it.
    // Counted over the head (P14): what a reading carries past it depends on
    // how deep the reading went.
    let evidence_retained = head;
    // Citations belong to an answer. Returning five of them beside UNKNOWN is
    // how an unsupported answer looked supported in the first place; what was
    // retrieved is still visible in `proof.evidence`.
    let because = if unknown { Vec::new() } else { because };
    // What the gate did not find, in the reader's words: the absent anchor,
    // or the concepts no cited memory states beside it.
    let not_found = verdict
        .as_ref()
        .map(|verdict| verdict.missing.clone())
        .unwrap_or_default();
    // A PARTIAL says what the question asked that it did not find, and only
    // that: the sources `max_entries` withheld are not what was missing, and
    // named beside the reader's words they read as if they were.
    let missing = if (unknown && !not_found.is_empty()) || status == AnswerStatus::Partial {
        not_found.clone()
    } else if unknown {
        vec![if evidence_retained == 0 {
            format!("any stored memory for: {question}")
        } else {
            format!("stored memory that bears on: {question}")
        }]
    } else {
        not_found.iter().cloned().chain(withheld).collect()
    };
    // Under the gate each name is said once. The withheld sources of an
    // ANSWERED reading are one per withheld entry, and a writer's source
    // stands behind many entries. Without the gate the list stays as it
    // always was.
    let missing = if verdict.is_some() {
        said_once(missing)
    } else {
        missing
    };
    let path = if unknown {
        Vec::new()
    } else if status == AnswerStatus::Partial {
        partial_answer_relations_from_bundle(&setup.bounded, &answer_core, &evidence[..head])
    } else {
        answer_relations_from_bundle(&setup.bounded, &evidence[..head])
    };
    // The path is the head's (P14): relations incident to the tail would
    // change with the depth a reading carries.
    let mut answer_proof = super::bundle_views::proof_of_head(
        path,
        evidence,
        head,
        missing,
        if unknown && verdict.is_some() {
            MemoryConfidence::Unknown
        } else {
            confidence
        },
        &setup.reinstated_refs,
    );
    answer_proof.matched_terms = matched_terms;
    // A replacement can lie outside the retained answer path. Use lifecycle
    // from the whole admitted bundle when deciding which conflicts are live.
    answer_proof.conflicts = conflicts_from_relations(&answer_proof.path, &setup.superseded_refs);
    answer_proof.matched_relations = matched_relations;
    // Ask withholds an entry whose applicability ended rather than offering it
    // as current. Saying so is what separates that from having nothing.
    answer_proof.expired = ranker.expired_memories();
    let admission = &setup.admission;
    let stood = admission.proof_fields();
    answer_proof.interval = stood.interval;
    answer_proof.axis = stood.axis;
    answer_proof.as_of = stood.as_of;
    answer_proof.known_by = stood.known_by;
    // Which abouts were looked at, and which of them had nothing where the
    // recall stood: an answer read from three abouts that cites one should
    // say the other two were read, or their silence reads as absence.
    let abouts = abouts_in_bundle(&result.bundle);
    answer_proof.abouts_empty_in_selection =
        admission.abouts_empty_in_selection(&abouts, &about_by_entry(&result.bundle));
    answer_proof.abouts_selected = abouts;
    // UNKNOWN within a span is one of two things: not known, or not then.
    // When what lies outside the span does bear on the question, the proof
    // names the closest of it, so the caller can widen the span on purpose
    // instead of concluding the memory was never written.
    //
    // A cutoff on what was known adds a third, said first: the memory stands
    // where the question asks and became known only after the cutoff. No
    // wider span would reach it.
    let bearing = |outside: Vec<MemoryEvidence>| {
        let core = ranker
            .rank(asked, policy, outside)
            .into_iter()
            .filter(|item| !was_reached_indirectly(item))
            .take(ANSWER_CORE_LIMIT)
            .collect::<Vec<_>>();
        let bears = !core.is_empty()
            && !(matches!(
                policy,
                MemoryAnswerPolicy::EvidenceOrUnknown | MemoryAnswerPolicy::ShowConflicts
            ) && ranker.confidence(asked, &core) == MemoryConfidence::Low);
        if bears { core } else { Vec::new() }
    };
    let mut is_learned_later = false;
    if unknown && !setup.outside_evidence.is_empty() {
        let (later, outside): (Vec<_>, Vec<_>) = setup
            .outside_evidence
            .iter()
            .cloned()
            .partition(|item| admission.became_known_later(item));
        if !later.is_empty() {
            answer_proof.nearest_outside = admission.first_learned_later(&bearing(later));
            is_learned_later = answer_proof.nearest_outside.is_some();
        }
        if !is_learned_later && admission.bounds_a_span() && !outside.is_empty() {
            answer_proof.nearest_outside = admission.nearest_outside(&bearing(outside));
        }
    }
    // So is a memory that answers to the question and is not in force yet:
    // withheld in silence, it read as one nobody had written.
    let not_yet_in_force = (unknown && answer_proof.nearest_outside.is_none())
        .then(|| ranker.nearest_pending(asked, &setup.candidate_evidence))
        .flatten();
    let is_pending = not_yet_in_force.is_some();
    if is_pending {
        answer_proof.nearest_outside = not_yet_in_force;
        if not_found.is_empty() {
            answer_proof.missing = vec![format!("stored memory already in force for: {question}")];
        }
    }
    let nearest_outside_note = answer_proof
        .nearest_outside
        .as_ref()
        .map(|nearest| {
            format!(
                "; {} {} {} {}",
                if is_pending {
                    "a match not in force yet is"
                } else if is_learned_later {
                    "a match that became known after the cutoff is"
                } else {
                    "the nearest match outside the interval is"
                },
                nearest.r#ref,
                if is_pending { "from" } else { "at" },
                nearest
                    .time
                    .map(|time| time.to_string())
                    .unwrap_or_else(|| "an unread instant".to_string())
            )
        })
        .unwrap_or_default();

    // How the question settled and, unknown, why: only under the gate, so a
    // store that opted out of it answers byte for byte as v0.23.0 did.
    let (answer_status, unknown_reason) = match retrieval.gate {
        None => (AnswerStatus::Unspecified, UnknownReason::Unspecified),
        Some(_) if !unknown => (
            if status == AnswerStatus::Partial {
                AnswerStatus::Partial
            } else {
                AnswerStatus::Answered
            },
            UnknownReason::Unspecified,
        ),
        Some(_) => (
            AnswerStatus::Unknown,
            super::unknown_cause::unknown_cause(
                answer_proof.nearest_outside.is_some(),
                verdict.as_ref().map(|verdict| verdict.reason),
                evidence_retained,
            ),
        ),
    };
    let not_found_note = if not_found.is_empty() {
        String::new()
    } else {
        format!("; not found: {}", not_found.join(", "))
    };
    // A cross-language rescue cites a memory on a judge's word, not on the
    // question's: the summary says so, so the answer reads as a judgement.
    let judged_note = match doubt {
        Some(doubt)
            if !unknown
                && doubt.entry() == super::doubt_entry::DoubtEntry::CrossLanguageUnknown =>
        {
            format!(
                "; cited on {}'s judgement that it states the answer in another language, not on the question's own words",
                doubt.model()
            )
        }
        _ => String::new(),
    };

    let nearest = answer_proof
        .evidence
        .iter()
        .filter(|item| super::answer_selection::was_among_the_nearest(item))
        .count();
    let mut warnings = question_rendering_warnings(question, asked_as);
    if let Some(ranking) = &retrieval.rerank {
        warnings.push(format!(
            "evidence rerank by {} ordered {rerank_count}/{} judged entries against admitted live text; it orders proof after the cited core and does not establish an answer",
            ranking.model(),
            ranking.len()
        ));
    }
    if let Some(doubt) = doubt {
        let marked = |mark: fn(&MemoryEvidence) -> bool| {
            answer_proof
                .evidence
                .iter()
                .filter(|item| mark(item))
                .count()
        };
        warnings.push(format!(
            "{} ({}) asked {} about {} passages: {} citations vetoed, {} promoted; its verdicts are frozen in the store's verdict book",
            if doubt.entry().is_cross_language() {
                "cross-language judge"
            } else {
                "doubt band"
            },
            doubt.entry().as_str(),
            doubt.model(),
            doubt.len(),
            marked(super::doubt_verdicts::DoubtVerdicts::was_vetoed),
            marked(super::doubt_verdicts::DoubtVerdicts::was_promoted),
        ));
    }
    if let Some(ranking) = &retrieval.semantic {
        warnings.push(format!(
            "semantic retrieval resolved {semantic_count}/{} proposed entries against admitted live text; similarity extends proof and does not establish an answer",
            ranking.len()
        ));
    }
    // The path is joined to the head's evidence (P14), whatever depth of the
    // tail a reading carries, so a lazy page renders every hop as every
    // deeper page does. A reading that carries its whole ranking (the
    // entries cap, semantic retrieval, re-ranking) has no deeper page: it
    // joins its path to all of it, as its JSON always rendered it.
    if whole && selection_projection.is_none() {
        answer_proof.path = super::bundle_views::normalize_proof_path(
            std::mem::take(&mut answer_proof.path),
            &answer_proof.evidence,
        );
    }
    Ok(AskResponse {
        projection: selection_projection,
        summary: if answer == UNANSWERED {
            // Say which of the two happened. "Found nothing" and "found
            // things that do not answer this" lead to different next moves:
            // one is a memory that has not been written yet, the other is a
            // question this memory cannot settle.
            if retrieved == 0 && semantic_count > 0 {
                format!(
                    "Resolved {semantic_count} semantic candidates; none establishes an answer for: {question}{nearest_outside_note}{not_found_note}"
                )
            } else if evidence_retained == 0 {
                format!(
                    "Nothing in this memory was retrieved for: {question}{nearest_outside_note}{not_found_note}"
                )
            } else if nearest > 0 {
                // The memory that settles the question is often among them,
                // and only a reader can tell: do not send it away.
                format!(
                    "No memory answers outright; read the {nearest} nearest in proof.evidence before saying it is not stored: {question}{nearest_outside_note}{not_found_note}"
                )
            } else {
                format!(
                    "Retrieved {evidence_retained} memory {}, none of which bears on: {question}{nearest_outside_note}{not_found_note}",
                    if evidence_retained == 1 {
                        "item"
                    } else {
                        "items"
                    }
                )
            }
        } else {
            format!(
                "Retrieved {} memory {} for{}: {question}{not_found_note}{judged_note}",
                because.len(),
                if because.len() == 1 { "item" } else { "items" },
                if answer_status == AnswerStatus::Partial {
                    " part of"
                } else {
                    ""
                }
            )
        },
        answer,
        because,
        proof: Some(answer_proof),
        warnings,
        asked_as: asked_as.unwrap_or_default().to_string(),
        answer_status: answer_status as i32,
        unknown_reason: unknown_reason as i32,
        more_ranked,
        total_is_lower_bound: more_ranked,
    })
}

/// What a rendered question lost of the user's words, said on the answer.
///
/// The kernel searched the question as given whatever this says; the warning
/// is for the agent that rendered it, so the next ask keeps the identifier or
/// the language the user's words carried.
fn question_rendering_warnings(question: &str, asked_as: Option<&str>) -> Vec<String> {
    let Some(asked_as) = asked_as else {
        return Vec::new();
    };
    match QuestionRendering::lint(asked_as, question) {
        Ok(_) => Vec::new(),
        Err(faults) => vec![format!(
            "question is a rendering of asked_as that {}; the kernel searched it as given",
            QuestionRenderingFault::describe(&faults)
        )],
    }
}

/// Orders the causal spine, which is then cut to eight.
///
/// The declared salience of the class leads, as it always did. What is new is
/// the second key: among two causal edges, the one the writer proved goes
/// first, instead of whichever endpoint happened to sort earlier in the
/// alphabet.
fn prioritize_wake_relationships(
    mut relationships: Vec<MemoryRelation>,
    signals: &RelationSignalIndex,
) -> Vec<MemoryRelation> {
    relationships.sort_by(|left, right| {
        let priority = |relationship: &MemoryRelation| match MemorySemanticClass::try_from(
            relationship.semantic_class,
        ) {
            Ok(MemorySemanticClass::Causal) => 0,
            Ok(MemorySemanticClass::Motivational) => 1,
            Ok(MemorySemanticClass::Evidential) => 2,
            Ok(MemorySemanticClass::Constraint) => 3,
            Ok(MemorySemanticClass::Procedural) => 4,
            Ok(MemorySemanticClass::Structural) => 5,
            _ => 6,
        };
        let strength = |relationship: &MemoryRelation| {
            signals.strength_of_edge(
                &relationship.source_ref,
                &relationship.target_ref,
                &relationship.rel,
            )
        };
        priority(left)
            .cmp(&priority(right))
            .then_with(|| strength(right).cmp(&strength(left)))
            .then_with(|| {
                (
                    &left.source_ref,
                    &left.target_ref,
                    &left.rel,
                    &left.why,
                    &left.evidence,
                    left.sequence,
                )
                    .cmp(&(
                        &right.source_ref,
                        &right.target_ref,
                        &right.rel,
                        &right.why,
                        &right.evidence,
                        right.sequence,
                    ))
            })
    });
    relationships
}

/// What the kernel actually did, said in the `answer` field.
///
/// This used to open "Memory answer supported by cited evidence". The kernel
/// cannot know that: it retrieved by term overlap, and whether those items
/// answer the question is a judgement it does not make. Asserting support it
/// has not established is the one thing a kernel-not-a-model must never do,
/// and it is what made an unsupported answer read as a supported one.
///
/// So it says what it has: these items were retrieved for this question, the
/// text is in `proof.evidence`, and the reading is the caller's.
fn deterministic_answer_from_reasons(reasons: &[AnswerReason]) -> String {
    let mut seen = BTreeSet::new();
    let citations = reasons
        .iter()
        .filter_map(|reason| {
            let evidence_ref = reason.r#ref.trim();
            if evidence_ref.is_empty() || !seen.insert(evidence_ref.to_string()) {
                None
            } else {
                let claim = reason.claim.trim();
                Some(if claim.is_empty() {
                    evidence_ref.to_string()
                } else {
                    format!("{claim} [{evidence_ref}]")
                })
            }
        })
        .collect::<Vec<_>>();

    match citations.as_slice() {
        [] => String::new(),
        [single] => format!(
            "Retrieved for this question by term overlap; read proof.evidence and judge whether \
             it answers: {single}"
        ),
        many => format!(
            "Retrieved for this question by term overlap; read proof.evidence and judge whether it answers:\n{}",
            many.iter()
                .map(|item| format!("- {item}"))
                .collect::<Vec<_>>()
                .join("\n")
        ),
    }
}

pub fn temporal_response_from_result(
    requested_cursor: kmp_proto::v1beta1::TemporalCursor,
    direction: TemporalDirection,
    result: TemporalMemoryResult,
) -> TemporalMoveResponse {
    let traversal = result.traversal;
    let proof_selection = traversal.proof_selection();
    let goto_instant = (direction == TemporalDirection::Goto)
        .then(|| traversal.resolved_cursor())
        .flatten()
        .and_then(|cursor| cursor_instant(cursor, traversal.axis()));
    let admission = TemporalAdmission::read(&result.source_bundle, &proof_selection)
        .expect("a validated interval or resolved time needs no reference lookup");
    let proof_bundle = admission.bound(&result.source_bundle);
    let goto_as_of = matches!(proof_selection, TemporalSelection::AsOf { .. });
    let expiry_boundary = if goto_as_of {
        goto_instant.map(|instant| (instant, true))
    } else if let Some(interval) = traversal.interval() {
        interval.end().map(|end| (end, false))
    } else {
        traversal
            .resolved_cursor()
            .and_then(|cursor| cursor_instant(cursor, traversal.axis()))
            .map(|instant| (instant, true))
    };
    let expired = expired_at_boundary(
        traversal.entries(),
        if goto_as_of {
            &result.source_bundle
        } else {
            &proof_bundle
        },
        traversal.axis(),
        expiry_boundary,
    );
    let source_nodes = super::bundle_node_index::BundleNodeIndex::new(&result.source_bundle);
    let entries = traversal
        .entries()
        .iter()
        .map(|entry| ProtoTemporalEntry {
            r#ref: entry.ref_id().to_string(),
            kind: entry.kind().to_string(),
            text: entry.text().to_string(),
            coordinates: entry
                .coordinates()
                .iter()
                .map(proto_coordinate_from_domain)
                .collect(),
            metadata: source_nodes.memory_metadata(entry.ref_id()),
        })
        .collect::<Vec<_>>();
    let selected_refs = entries
        .iter()
        .map(|entry| entry.r#ref.clone())
        .collect::<BTreeSet<_>>();
    let (dependency_groups, mut proof_refs, dependency_entries) = if result.include.dependencies {
        super::temporal_dependencies::select(
            &result.source_bundle,
            &admission,
            &entries,
            &traversal,
        )
    } else {
        (Vec::new(), BTreeSet::new(), Vec::new())
    };
    proof_refs.extend(selected_refs.iter().cloned());
    // Lifecycle is part of temporal truth even when the caller does not ask
    // for the full relation path. Keep the selected entries' supersession
    // edges long enough to populate proof.superseded, then honor `include`
    // for the visible path itself.
    let selected_relationships = temporal_relations_from_bundle(&proof_bundle, &selected_refs);
    let relationships = if result.include.relations || result.include.dependencies {
        temporal_relations_from_bundle(&proof_bundle, &proof_refs)
    } else {
        Vec::new()
    };
    let evidence = if result.include.evidence || result.include.dependencies {
        temporal_evidence_from_bundle(&proof_bundle, &proof_refs)
            .into_iter()
            .filter(|item| admission.admits(item))
            .collect()
    } else {
        Vec::new()
    };
    let count = entries.len();
    let raw_refs = if result.include.raw_refs {
        raw_refs_from_temporal_entries(&entries, &result.source_bundle)
    } else {
        Vec::new()
    };
    let page = traversal.page();
    let mut warnings = Vec::new();
    if result.include.dependencies {
        warnings.push("dependency groups cover evidenced links in the selected scoped graph, up to two hops and eight members per seed; complete every response page before using them. Coverage is structural, not semantic sufficiency".to_string());
    }
    let expiry_unassessed = !goto_as_of
        && traversal
            .interval()
            .is_some_and(|interval| interval.end().is_none());
    if expiry_unassessed {
        warnings.push(
            "open-ended temporal interval has no expiry boundary; set interval.end to assess expiry before that instant"
                .to_string(),
        );
    }
    if page.has_more() {
        warnings.push(
            "temporal selection is limited; use the transport's continuation to read remaining history"
                .to_string(),
        );
    }
    if !requested_cursor.r#ref.trim().is_empty()
        && traversal
            .missing()
            .iter()
            .any(|item| item == "temporal_positions")
        && let Some(clock) = traversal
            .resolved_cursor()
            .and_then(|cursor| missing_explicit_clock(traversal.axis(), cursor))
    {
        warnings.push(format!(
            "temporal cursor ref `{}` exists but carries no `{clock}` clock",
            requested_cursor.r#ref
        ));
    }
    let absent_requested_clock = if count == 0
        && requested_cursor.r#ref.trim().is_empty()
        && traversal
            .missing()
            .iter()
            .any(|item| item == "temporal_positions")
    {
        explicit_clock_name(traversal.axis())
    } else {
        None
    };
    if let Some(clock) = absent_requested_clock {
        warnings.push(format!(
            "no temporal entries carry the requested `{clock}` clock"
        ));
    }

    warnings.extend(traversal.warnings().iter().cloned());

    let dimensions = temporal_dimension_coverage(
        &entries,
        traversal.included_dimensions(),
        traversal.missing_dimensions(),
    );
    let quality = response_quality(
        count as u32,
        relationships.len() as u32,
        causal_count(&relationships),
        entries_with_detail(&entries),
        page.has_more(),
    );

    // A replacement taken back since is history on the path, not a state.
    let supersession = SupersessionOrder::read(proof_bundle.relationships().iter());
    let mut temporal_proof = proof(
        relationships,
        evidence,
        traversal.missing().to_vec(),
        if count == 0 {
            MemoryConfidence::Unknown
        } else {
            MemoryConfidence::Medium
        },
        supersession.reinstated(),
    );
    temporal_proof.superseded =
        superseded_from_relations(&selected_relationships, supersession.reinstated());
    temporal_proof.expired = expired;
    if expiry_unassessed {
        temporal_proof.missing.push("expiry_boundary".to_string());
    }
    let proof_time = admission.proof_fields();
    temporal_proof.interval = proof_time.interval;
    temporal_proof.axis = proof_time.axis;
    temporal_proof.as_of = proof_time.as_of;

    TemporalMoveResponse {
        summary: match absent_requested_clock {
            Some(clock) => format!(
                "Returned 0 temporal entries; no entries carry the requested {clock} clock."
            ),
            None => format!(
                "Returned {count} temporal {}.",
                if count == 1 { "entry" } else { "entries" }
            ),
        },
        temporal: Some(TemporalState {
            interval: traversal
                .interval()
                .map(|interval| kmp_proto::v1beta1::TemporalInterval {
                    start: timestamp_from_sort_or_rfc3339(interval.start()),
                    end: timestamp_from_sort_or_rfc3339(interval.end()),
                }),
            direction: proto_direction(direction) as i32,
            axis: proto_temporal_axis(traversal.axis()) as i32,
            requested: (!requested_cursor.r#ref.is_empty()
                || requested_cursor.time.is_some()
                || requested_cursor.sequence.is_some())
            .then_some(requested_cursor),
            resolved: traversal
                .resolved_cursor()
                .map(proto_coordinate_from_domain),
        }),
        coverage: Some(kmp_proto::v1beta1::TemporalCoverage {
            requested: Some(proto_dimension_selection_from_domain(
                traversal.requested_dimensions(),
            )),
            included: traversal.included_dimensions().to_vec(),
            missing: traversal.missing_dimensions().to_vec(),
            dimensions,
        }),
        entries,
        proof: Some(temporal_proof),
        dependency_groups,
        dependency_entries,
        warnings,
        raw_refs,
        page: Some(PageInfo {
            returned: u32_saturating(page.returned()),
            total: u32_saturating(page.total()),
            has_more: page.has_more(),
            next_cursor: page.next_cursor().unwrap_or_default().to_string(),
        }),
        quality: Some(quality),
    }
}

/// What had already stopped applying when this read was positioned.
///
/// Expiry is history, so a temporal move reports it and never hides it.
///
/// On the occurred, observed and ingested clocks a move returns recorded
/// positions, so a constraint that stopped applying comes back as it was
/// written — and came back with nothing beside it saying so. Those entries
/// are named here and still returned: a history reader that silently dropped
/// them would be answering a different question.
///
/// On the validity clock the read is about what held when, so it also names
/// what an as-of view left out for having ended. That filter runs inside the
/// traversal, before this ever sees the entries, which is why the one read
/// where expiry is the whole subject used to report none of it.
fn expired_at_boundary(
    entries: &[kmp_domain::TemporalEntry],
    bundle: &KmpBundle,
    axis: TemporalAxis,
    boundary: Option<(&str, bool)>,
) -> Vec<ExpiredMemory> {
    let Some((instant, inclusive)) = boundary else {
        return Vec::new();
    };

    let mut validity_by_ref = BTreeMap::<&str, Vec<(Option<&str>, Option<&str>)>>::new();
    for entry in entries {
        for coordinate in entry.coordinates() {
            if coordinate.valid_from().is_some() || coordinate.valid_until().is_some() {
                validity_by_ref
                    .entry(entry.ref_id())
                    .or_default()
                    .push((coordinate.valid_from(), coordinate.valid_until()));
            }
        }
    }
    if axis == TemporalAxis::Validity {
        for relationship in bundle
            .relationships()
            .iter()
            .filter(|relationship| relationship.relationship_type() == "contains_entry")
        {
            let explanation = relationship.explanation();
            if explanation.valid_from().is_some() || explanation.valid_until().is_some() {
                validity_by_ref
                    .entry(relationship.target_node_id())
                    .or_default()
                    .push((explanation.valid_from(), explanation.valid_until()));
            }
        }
    }

    validity_by_ref
        .into_iter()
        .filter_map(|(ref_id, validity)| {
            // An entry standing on any one of its coordinates is not expired,
            // however many others have run out.
            let active = validity.iter().any(|(start, end)| {
                start.is_none_or(|start| {
                    compare_temporal_instants(start, instant).is_some_and(|order| {
                        order == Ordering::Less || (inclusive && order == Ordering::Equal)
                    })
                }) && end.is_none_or(|end| {
                    compare_temporal_instants(end, instant).is_some_and(|order| {
                        order == Ordering::Greater || (!inclusive && order == Ordering::Equal)
                    })
                })
            });
            if active {
                return None;
            }
            let ended = validity
                .iter()
                .filter_map(|(_, end)| *end)
                .filter(|end| {
                    compare_temporal_instants(end, instant).is_some_and(|order| {
                        order == Ordering::Less || (inclusive && order == Ordering::Equal)
                    })
                })
                .max_by(|left, right| {
                    compare_temporal_instants(left, right).unwrap_or(Ordering::Equal)
                })?;
            Some(ExpiredMemory {
                r#ref: ref_id.to_string(),
                valid_until: timestamp_from_sort_or_rfc3339(Some(ended)),
            })
        })
        .collect()
}

/// The instant a read is standing at, on whatever clock it asked for.
fn cursor_instant(cursor: &TemporalCoordinate, axis: TemporalAxis) -> Option<&str> {
    match axis {
        TemporalAxis::Validity => cursor.valid_from().or(cursor.valid_until()),
        TemporalAxis::Occurred => cursor.occurred_at(),
        TemporalAxis::Observed => cursor.observed_at(),
        TemporalAxis::Ingested => cursor.ingested_at(),
        // The default clock resolves in the order the store writes in.
        TemporalAxis::Default => cursor
            .occurred_at()
            .or(cursor.observed_at())
            .or(cursor.ingested_at())
            .or(cursor.valid_from()),
    }
}

fn missing_explicit_clock(
    axis: TemporalAxis,
    coordinate: &kmp_domain::TemporalCoordinate,
) -> Option<&'static str> {
    match axis {
        TemporalAxis::Default => None,
        TemporalAxis::Occurred if coordinate.occurred_at().is_none() => Some("occurred"),
        TemporalAxis::Observed if coordinate.observed_at().is_none() => Some("observed"),
        TemporalAxis::Ingested if coordinate.ingested_at().is_none() => Some("ingested"),
        TemporalAxis::Validity
            if coordinate.valid_from().is_none() && coordinate.valid_until().is_none() =>
        {
            Some("validity")
        }
        _ => None,
    }
}

fn explicit_clock_name(axis: TemporalAxis) -> Option<&'static str> {
    match axis {
        TemporalAxis::Default => None,
        TemporalAxis::Occurred => Some("occurred"),
        TemporalAxis::Observed => Some("observed"),
        TemporalAxis::Ingested => Some("ingested"),
        TemporalAxis::Validity => Some("validity"),
    }
}

pub fn trace_response_from_result(
    result: GetContextPathResult,
    page: TracePageRequest,
) -> TraceResponse {
    let path = result.path_relationships();
    let trace = path
        .as_ref()
        .map(|relationships| {
            relationships
                .iter()
                .map(|relationship| memory_relation_from_bundle_relationship(relationship))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let total = trace.len();
    let offset = page.offset().min(total);
    let entries = page.entries_or_default();
    let end = offset.saturating_add(entries).min(total);
    let has_more = end < total;
    let mut warnings = Vec::new();
    let partial = result.search().and_then(|search| {
        super::trace_partial::TracePartial::selection(
            search,
            result.root_node_id(),
            result.target_node_id(),
        )
        .map(|selection| (search, selection))
    });
    if let Some((search, _)) = &partial {
        warnings.push(super::trace_partial::TracePartial::warning(
            search,
            result.root_node_id(),
            result.target_node_id(),
        ));
    } else if path.is_none() {
        warnings.push(format!(
            "no directed trace reaches `{}` from `{}`; KMP does not present the explored neighborhood as proof",
            result.target_node_id(),
            result.root_node_id()
        ));
    }
    if offset >= total && total > 0 {
        warnings.push(format!(
            "trace page cursor {offset} is at or beyond total trace length {total}"
        ));
    }
    if has_more {
        warnings.push("trace response paginated; use page.next_cursor to continue".to_string());
    }

    let returned_trace = trace[offset..end].to_vec();
    let quality = response_quality(
        distinct_relation_nodes(&returned_trace),
        returned_trace.len() as u32,
        causal_count(&returned_trace),
        0,
        has_more,
    );

    let summary = rendered_summary(&result.rendered);
    let selection_fingerprint = ReadSelectionFingerprint::trace(&summary, &trace, path.is_some());
    TraceResponse {
        expansion_refusal: None,
        search: partial.map(|(_, selection)| selection),
        objects: vec![],
        supports: vec![],
        proof: None,
        gaps: vec![],
        routes: Vec::new(),
        seek: None,
        candidates: Vec::new(),
        groups: Vec::new(),
        summary,
        selection_fingerprint,
        trace: returned_trace,
        warnings,
        page: Some(PageInfo {
            returned: u32_saturating(end.saturating_sub(offset)),
            total: u32_saturating(total),
            has_more,
            next_cursor: if has_more {
                end.to_string()
            } else {
                String::new()
            },
        }),
        quality: Some(quality),
    }
}

fn u32_saturating(value: usize) -> u32 {
    value.min(u32::MAX as usize) as u32
}

fn ratio(numerator: u32, denominator: u32) -> f64 {
    if denominator > 0 {
        f64::from(numerator) / f64::from(denominator)
    } else {
        0.0
    }
}

fn causal_count(relationships: &[kmp_proto::v1beta1::MemoryRelation]) -> u32 {
    relationships
        .iter()
        .filter(|relation| {
            matches!(
                kmp_proto::v1beta1::MemorySemanticClass::try_from(relation.semantic_class),
                Ok(kmp_proto::v1beta1::MemorySemanticClass::Causal)
            )
        })
        .count() as u32
}

fn response_quality(
    nodes: u32,
    relationships: u32,
    causal: u32,
    details: u32,
    truncated: bool,
) -> kmp_proto::v1beta1::ResponseQuality {
    kmp_proto::v1beta1::ResponseQuality {
        nodes,
        relationships,
        details,
        detail_coverage: ratio(details, nodes),
        causal_density: ratio(causal, relationships),
        truncated,
    }
}

fn temporal_dimension_coverage(
    entries: &[ProtoTemporalEntry],
    included: &[String],
    missing: &[String],
) -> Vec<kmp_proto::v1beta1::DimensionCoverage> {
    let mut coverage = Vec::with_capacity(included.len() + missing.len());
    for dimension in included {
        let returned = entries
            .iter()
            .filter(|entry| {
                entry
                    .coordinates
                    .iter()
                    .any(|coordinate| &coordinate.dimension == dimension)
            })
            .count() as u32;
        coverage.push(kmp_proto::v1beta1::DimensionCoverage {
            dimension: dimension.clone(),
            returned,
            present: true,
        });
    }
    for dimension in missing {
        coverage.push(kmp_proto::v1beta1::DimensionCoverage {
            dimension: dimension.clone(),
            returned: 0,
            present: false,
        });
    }
    coverage
}

fn entries_with_detail(entries: &[ProtoTemporalEntry]) -> u32 {
    entries
        .iter()
        .filter(|entry| !entry.text.trim().is_empty())
        .count() as u32
}

fn distinct_relation_nodes(relationships: &[kmp_proto::v1beta1::MemoryRelation]) -> u32 {
    let mut refs = std::collections::BTreeSet::new();
    for relation in relationships {
        if !relation.source_ref.is_empty() {
            refs.insert(relation.source_ref.as_str());
        }
        if !relation.target_ref.is_empty() {
            refs.insert(relation.target_ref.as_str());
        }
    }
    refs.len() as u32
}

pub fn inspect_response_from_result(result: InspectMemoryResult) -> InspectResponse {
    let node_ref = result.detail.node.node_id.clone();
    let node_kind = result.detail.node.node_kind.clone();
    let metadata = super::bundle_views::searchable_memory_metadata(&result.detail.node.properties);
    let source = persisted_memory_source(&result.detail.node.properties)
        .unwrap_or_default()
        .to_string();
    let text = if result.include_details {
        result
            .detail
            .detail
            .as_ref()
            .map(|detail| detail.detail.clone())
            .filter(|detail| !detail.trim().is_empty())
            .unwrap_or_else(|| result.detail.node.summary.clone())
    } else {
        result.detail.node.summary.clone()
    };
    let evidence = result
        .evidence
        .iter()
        .map(|evidence| {
            let properties = &evidence.detail.node.properties;
            let mut metadata = persisted_memory_metadata(properties);
            metadata
                .entry("proof_role".to_string())
                .or_insert_with(|| "stored_evidence".to_string());
            MemoryEvidence {
                support_clocks: super::bundle_views::persisted_support_clocks(properties),
                id: evidence.detail.node.node_id.clone(),
                supports: evidence.supports.clone(),
                text: evidence
                    .detail
                    .detail
                    .as_ref()
                    .map(|detail| detail.detail.clone())
                    .filter(|detail| !detail.trim().is_empty())
                    .unwrap_or_else(|| evidence.detail.node.summary.clone()),
                source: persisted_memory_source(properties)
                    .unwrap_or(&evidence.detail.node.node_id)
                    .to_string(),
                time: timestamp_from_sort_or_rfc3339(
                    properties.get("payload_time").map(String::as_str),
                ),
                metadata,
            }
        })
        .collect();
    let incoming: Vec<MemoryRelation> = result
        .incoming
        .iter()
        .map(memory_relation_from_graph_relationship)
        .collect();
    let outgoing: Vec<MemoryRelation> = result
        .outgoing
        .iter()
        .map(memory_relation_from_graph_relationship)
        .collect();
    let raw = if result.include_raw {
        vec![RawMemoryRef {
            r#ref: node_ref.clone(),
            kind: node_kind.clone(),
            text: result.detail.node.summary.clone(),
            coordinates: result
                .raw_coordinates
                .iter()
                .map(proto_coordinate_from_domain)
                .collect(),
            detail: result
                .detail
                .detail
                .as_ref()
                .map(|detail| detail.detail.clone())
                .unwrap_or_default(),
            content_hash: result
                .detail
                .detail
                .as_ref()
                .map(|detail| detail.content_hash.clone())
                .unwrap_or_default(),
            revision: result
                .detail
                .detail
                .as_ref()
                .map(|detail| detail.revision)
                .unwrap_or_default(),
        }]
    } else {
        Vec::new()
    };

    let inspect_details = u32::from(!text.trim().is_empty());
    let inspect_relationships = (incoming.len() + outgoing.len()) as u32;
    let inspect_causal = causal_count(&incoming) + causal_count(&outgoing);
    let quality = response_quality(
        1,
        inspect_relationships,
        inspect_causal,
        inspect_details,
        false,
    );

    InspectResponse {
        summary: format!("Found live kernel node `{}`.", node_ref),
        object: Some(InspectedObject {
            r#ref: node_ref,
            kind: node_kind,
            text,
            metadata,
            source,
        }),
        links: Some(InspectedLinks { incoming, outgoing }),
        evidence,
        warnings: Vec::new(),
        raw,
        quality: Some(quality),
    }
}

fn raw_refs_from_temporal_entries(
    entries: &[ProtoTemporalEntry],
    bundle: &KmpBundle,
) -> Vec<RawMemoryRef> {
    let detail_by_ref = bundle
        .node_details()
        .iter()
        .map(|detail| (detail.node_id(), detail))
        .collect::<BTreeMap<_, _>>();

    entries
        .iter()
        .map(|entry| {
            let detail = detail_by_ref.get(entry.r#ref.as_str()).copied();
            raw_ref_from_temporal_entry(entry, detail)
        })
        .collect()
}

fn raw_ref_from_temporal_entry(
    entry: &ProtoTemporalEntry,
    detail: Option<&BundleNodeDetail>,
) -> RawMemoryRef {
    RawMemoryRef {
        r#ref: entry.r#ref.clone(),
        kind: entry.kind.clone(),
        text: entry.text.clone(),
        coordinates: entry.coordinates.clone(),
        detail: detail
            .map(|detail| detail.detail().to_string())
            .unwrap_or_default(),
        content_hash: detail
            .map(|detail| detail.content_hash().to_string())
            .unwrap_or_default(),
        revision: detail.map(BundleNodeDetail::revision).unwrap_or_default(),
    }
}

fn memory_relation_from_graph_relationship(relationship: &GraphRelationshipView) -> MemoryRelation {
    let explanation = &relationship.explanation;
    MemoryRelation {
        source_ref: relationship.source_node_id.clone(),
        target_ref: relationship.target_node_id.clone(),
        rel: relationship.relationship_type.clone(),
        semantic_class: proto_semantic_class(explanation.semantic_class()) as i32,
        why: explanation.rationale().unwrap_or_default().to_string(),
        evidence: explanation.evidence().unwrap_or_default().to_string(),
        confidence: proto_confidence(explanation.confidence()) as i32,
        sequence: explanation.sequence(),
        explanation: proto_relation_explanation(explanation),
        evidence_refs: Vec::new(),
    }
}

#[cfg(test)]
mod temporal_lifecycle_tests {
    use std::collections::BTreeMap;

    use kmp_application::{TemporalIncludeOptions, TemporalMemoryResult};
    use kmp_domain::{
        BundleMetadata, BundleNode, BundleRelationship, CaseId, KmpBundle, RelationExplanation,
        RelationSemanticClass, Role, TemporalAxis, TemporalCursor as DomainCursor,
        TemporalDirection, TemporalMemoryTraversal, TemporalTraversalRequest,
    };
    use kmp_proto::v1beta1::TemporalCursor;

    use super::temporal_response_from_result;

    fn lifecycle_node(id: &str, kind: &str) -> BundleNode {
        BundleNode::new(id, kind, id, id, "ACTIVE", Vec::new(), BTreeMap::new())
    }

    /// A freeze that ran for nine days, and a decision taken ten days after it
    /// lapsed.
    fn lapsed_freeze_bundle() -> KmpBundle {
        let entry =
            |target: &str, occurred_at: &str, valid_from: &str, valid_until: Option<&str>| {
                let mut explanation = RelationExplanation::new(RelationSemanticClass::Structural)
                    .with_dimension("timeline")
                    .with_scope_id("timeline:main")
                    .with_occurred_at(occurred_at)
                    .with_valid_from(valid_from);
                if let Some(valid_until) = valid_until {
                    explanation = explanation.with_valid_until(valid_until);
                }
                BundleRelationship::new("timeline:main", target, "contains_entry", explanation)
            };
        KmpBundle::new(
            CaseId::new("project:release").expect("case id"),
            Role::new("temporal-reader").expect("role"),
            lifecycle_node("project:release", "memory_anchor"),
            vec![
                lifecycle_node("timeline:main", "memory_dimension"),
                lifecycle_node("constraint:freeze", "constraint"),
                lifecycle_node("decision:cutover", "decision"),
            ],
            vec![
                entry(
                    "constraint:freeze",
                    "2026-08-01T09:00:00Z",
                    "2026-08-01T09:00:00Z",
                    Some("2026-08-10T09:00:00Z"),
                ),
                entry(
                    "decision:cutover",
                    "2026-08-20T09:00:00Z",
                    "2026-08-20T09:00:00Z",
                    None,
                ),
            ],
            Vec::new(),
            BundleMetadata::initial("test"),
        )
        .expect("bundle")
    }

    fn move_over(
        bundle: KmpBundle,
        direction: TemporalDirection,
        at: &str,
        axis: TemporalAxis,
    ) -> kmp_proto::v1beta1::TemporalMoveResponse {
        let traversal = TemporalMemoryTraversal::traverse(
            &bundle,
            &TemporalTraversalRequest::new(direction, DomainCursor::time(at).expect("cursor"))
                .with_axis(axis),
        )
        .expect("traversal");
        temporal_response_from_result(
            TemporalCursor {
                r#ref: String::new(),
                time: None,
                sequence: None,
            },
            direction,
            TemporalMemoryResult {
                traversal,
                source_bundle: bundle,
                include: TemporalIncludeOptions {
                    dependencies: false,
                    evidence: false,
                    relations: false,
                    raw_refs: false,
                },
            },
        )
    }

    /// A move on a recorded clock keeps returning history — dropping the
    /// lapsed constraint would answer a different question — but it now says
    /// which of what it returned had already stopped applying.
    #[test]
    fn a_recorded_clock_returns_the_lapsed_entry_and_names_it() {
        for direction in [
            TemporalDirection::Goto,
            TemporalDirection::Near,
            TemporalDirection::Rewind,
        ] {
            let response = move_over(
                lapsed_freeze_bundle(),
                direction,
                "2026-08-25T09:00:00Z",
                TemporalAxis::Occurred,
            );

            let refs = response
                .entries
                .iter()
                .map(|entry| entry.r#ref.as_str())
                .collect::<Vec<_>>();
            assert!(
                refs.contains(&"constraint:freeze"),
                "{direction:?} stopped returning history"
            );
            let proof = response.proof.expect("proof");
            assert_eq!(proof.expired.len(), 1, "{direction:?}");
            assert_eq!(proof.expired[0].r#ref, "constraint:freeze");
            assert_eq!(
                proof.expired[0]
                    .valid_until
                    .expect("validity end")
                    .to_string(),
                "2026-08-10T09:00:00Z"
            );
        }
    }

    /// The as-of read excludes what had ended, which is why it was the one
    /// read that could never report it.
    #[test]
    fn an_as_of_read_names_what_it_left_out_for_having_ended() {
        let response = move_over(
            lapsed_freeze_bundle(),
            TemporalDirection::Goto,
            "2026-08-25T09:00:00Z",
            TemporalAxis::Validity,
        );

        assert_eq!(
            response
                .entries
                .iter()
                .map(|entry| entry.r#ref.as_str())
                .collect::<Vec<_>>(),
            vec!["decision:cutover"]
        );
        let proof = response.proof.expect("proof");
        assert_eq!(proof.expired.len(), 1);
        assert_eq!(proof.expired[0].r#ref, "constraint:freeze");
    }

    /// Standing before the end of an interval is not standing after it.
    #[test]
    fn an_interval_that_had_not_ended_yet_is_not_reported() {
        let response = move_over(
            lapsed_freeze_bundle(),
            TemporalDirection::Forward,
            "2026-07-01T09:00:00Z",
            TemporalAxis::Validity,
        );

        assert!(response.proof.expect("proof").expired.is_empty());
    }

    #[test]
    fn temporal_proof_reports_selected_supersession_without_full_relation_path() {
        let node = |id: &str, kind: &str| {
            BundleNode::new(id, kind, id, id, "ACTIVE", Vec::new(), BTreeMap::new())
        };
        let coordinate = |target: &str, observed_at: &str| {
            BundleRelationship::new(
                "timeline:main",
                target,
                "contains_entry",
                RelationExplanation::new(RelationSemanticClass::Structural)
                    .with_dimension("timeline")
                    .with_scope_id("timeline:main")
                    .with_observed_at(observed_at)
                    .with_sequence(1),
            )
        };
        let bundle = KmpBundle::new(
            CaseId::new("project:kmp").expect("case id"),
            Role::new("temporal-reader").expect("role"),
            node("project:kmp", "memory_anchor"),
            vec![
                node("timeline:main", "memory_dimension"),
                node("decision:old", "decision"),
                node("decision:new", "decision"),
            ],
            vec![
                coordinate("decision:old", "2026-08-27T16:55:00Z"),
                coordinate("decision:new", "2026-08-27T16:55:40Z"),
                BundleRelationship::new(
                    "decision:new",
                    "decision:old",
                    "supersedes",
                    RelationExplanation::new(RelationSemanticClass::Evidential)
                        .with_rationale("Format B replaces format A."),
                ),
            ],
            Vec::new(),
            BundleMetadata::initial("test"),
        )
        .expect("bundle");
        let traversal = TemporalMemoryTraversal::traverse(
            &bundle,
            &TemporalTraversalRequest::new(
                TemporalDirection::Goto,
                DomainCursor::time("2026-08-27T17:00:00Z").expect("cursor"),
            ),
        )
        .expect("traversal");
        let result = TemporalMemoryResult {
            traversal,
            source_bundle: bundle,
            include: TemporalIncludeOptions {
                dependencies: false,
                evidence: false,
                relations: false,
                raw_refs: false,
            },
        };

        let response = temporal_response_from_result(
            TemporalCursor {
                r#ref: String::new(),
                time: Some(prost_types::Timestamp {
                    seconds: 0,
                    nanos: 0,
                }),
                sequence: None,
            },
            TemporalDirection::Goto,
            result,
        );
        let proof = response.proof.expect("proof");

        assert!(
            proof.path.is_empty(),
            "include.relations=false must be honored"
        );
        assert_eq!(proof.superseded.len(), 1);
        assert_eq!(proof.superseded[0].r#ref, "decision:old");
        assert_eq!(proof.superseded[0].superseded_by, "decision:new");
    }

    #[test]
    fn ref_cursor_historical_validity_read_marks_entries_whose_interval_ended() {
        let node = |id: &str, kind: &str| {
            BundleNode::new(id, kind, id, id, "ACTIVE", Vec::new(), BTreeMap::new())
        };
        let coordinate = |target: &str, valid_from: &str, valid_until: Option<&str>| {
            BundleRelationship::new(
                "validity:main",
                target,
                "contains_entry",
                RelationExplanation::new(RelationSemanticClass::Structural)
                    .with_dimension("validity")
                    .with_scope_id("validity:main")
                    .with_valid_from(valid_from)
                    .with_optional_valid_until(valid_until.map(ToString::to_string)),
            )
        };
        let bundle = KmpBundle::new(
            CaseId::new("project:kmp").expect("case id"),
            Role::new("temporal-reader").expect("role"),
            node("project:kmp", "memory_anchor"),
            vec![
                node("validity:main", "memory_dimension"),
                node("constraint:expired", "constraint"),
                node("constraint:current", "constraint"),
            ],
            vec![
                coordinate(
                    "constraint:expired",
                    "2026-08-20T09:00:00Z",
                    Some("2026-08-20T12:00:00Z"),
                ),
                coordinate("constraint:current", "2026-08-20T12:00:00Z", None),
            ],
            Vec::new(),
            BundleMetadata::initial("test"),
        )
        .expect("bundle");
        let traversal = TemporalMemoryTraversal::traverse(
            &bundle,
            &TemporalTraversalRequest::new(
                TemporalDirection::Rewind,
                DomainCursor::ref_id("constraint:current").expect("cursor"),
            )
            .with_axis(TemporalAxis::Validity),
        )
        .expect("historical traversal");
        let result = TemporalMemoryResult {
            traversal,
            source_bundle: bundle,
            include: TemporalIncludeOptions {
                dependencies: false,
                evidence: false,
                relations: false,
                raw_refs: false,
            },
        };

        let response = temporal_response_from_result(
            TemporalCursor {
                r#ref: "constraint:current".to_string(),
                time: None,
                sequence: None,
            },
            TemporalDirection::Rewind,
            result,
        );
        let proof = response.proof.expect("proof");

        assert_eq!(proof.expired.len(), 1);
        assert_eq!(proof.expired[0].r#ref, "constraint:expired");
        assert_eq!(
            proof.expired[0]
                .valid_until
                .expect("validity end")
                .to_string(),
            "2026-08-20T12:00:00Z"
        );
    }

    #[test]
    fn temporal_response_explains_when_ref_lacks_the_requested_clock() {
        let node = |id: &str, kind: &str| {
            BundleNode::new(id, kind, id, id, "ACTIVE", Vec::new(), BTreeMap::new())
        };
        let bundle = KmpBundle::new(
            CaseId::new("project:kmp").expect("case id"),
            Role::new("temporal-reader").expect("role"),
            node("project:kmp", "memory_anchor"),
            vec![
                node("timeline:main", "memory_dimension"),
                node("decision:sequence-only", "decision"),
            ],
            vec![BundleRelationship::new(
                "timeline:main",
                "decision:sequence-only",
                "contains_entry",
                RelationExplanation::new(RelationSemanticClass::Structural)
                    .with_dimension("timeline")
                    .with_scope_id("timeline:main")
                    .with_sequence(1),
            )],
            Vec::new(),
            BundleMetadata::initial("test"),
        )
        .expect("bundle");
        let traversal = TemporalMemoryTraversal::traverse(
            &bundle,
            &TemporalTraversalRequest::new(
                TemporalDirection::Rewind,
                DomainCursor::ref_id("decision:sequence-only").expect("cursor"),
            )
            .with_axis(TemporalAxis::Occurred),
        )
        .expect("existing ref should resolve");
        let result = TemporalMemoryResult {
            traversal,
            source_bundle: bundle,
            include: TemporalIncludeOptions {
                dependencies: false,
                evidence: false,
                relations: false,
                raw_refs: false,
            },
        };

        let response = temporal_response_from_result(
            TemporalCursor {
                r#ref: "decision:sequence-only".to_string(),
                time: None,
                sequence: None,
            },
            TemporalDirection::Rewind,
            result,
        );

        assert!(response.entries.is_empty());
        assert_eq!(
            response.warnings,
            ["temporal cursor ref `decision:sequence-only` exists but carries no `occurred` clock"]
        );
        assert_eq!(
            response.proof.expect("proof").missing,
            ["temporal_positions"]
        );
    }

    #[test]
    fn empty_time_read_names_the_explicit_clock_no_entry_carries() {
        let node = |id: &str, kind: &str| {
            BundleNode::new(id, kind, id, id, "ACTIVE", Vec::new(), BTreeMap::new())
        };
        let bundle = KmpBundle::new(
            CaseId::new("project:kmp").expect("case id"),
            Role::new("temporal-reader").expect("role"),
            node("project:kmp", "memory_anchor"),
            vec![
                node("timeline:main", "memory_dimension"),
                node("decision:sequence-only", "decision"),
            ],
            vec![BundleRelationship::new(
                "timeline:main",
                "decision:sequence-only",
                "contains_entry",
                RelationExplanation::new(RelationSemanticClass::Structural)
                    .with_dimension("timeline")
                    .with_scope_id("timeline:main")
                    .with_sequence(1),
            )],
            Vec::new(),
            BundleMetadata::initial("test"),
        )
        .expect("bundle");
        let traversal = TemporalMemoryTraversal::traverse(
            &bundle,
            &TemporalTraversalRequest::new(
                TemporalDirection::Rewind,
                DomainCursor::time("2026-08-27T12:00:00Z").expect("cursor"),
            )
            .with_axis(TemporalAxis::Validity),
        )
        .expect("empty validity traversal");
        let result = TemporalMemoryResult {
            traversal,
            source_bundle: bundle,
            include: TemporalIncludeOptions {
                dependencies: false,
                evidence: false,
                relations: false,
                raw_refs: false,
            },
        };

        let response = temporal_response_from_result(
            TemporalCursor {
                r#ref: String::new(),
                time: Some(prost_types::Timestamp {
                    seconds: 1_777_000_000,
                    nanos: 0,
                }),
                sequence: None,
            },
            TemporalDirection::Rewind,
            result,
        );

        assert_eq!(
            response.summary,
            "Returned 0 temporal entries; no entries carry the requested validity clock."
        );
        assert_eq!(
            response.warnings,
            ["no temporal entries carry the requested `validity` clock"]
        );
        assert_eq!(
            response.proof.expect("proof").missing,
            ["temporal_positions"]
        );
    }
}

#[cfg(test)]
mod ask_entry_text_tests {
    use std::collections::BTreeMap;

    use kmp_application::{GetContextResult, MemoryAnswerPolicy, queries::render_graph_bundle};
    use kmp_domain::{
        BundleMetadata, BundleNode, BundleRelationship, CaseId, KmpBundle, RelationExplanation,
        RelationSemanticClass, Role,
    };

    use super::{UNANSWERED, ask_response_from_result};

    #[test]
    fn ask_can_retrieve_a_fact_present_only_in_the_entry_text() {
        let node = |id: &str, kind: &str, summary: &str| {
            BundleNode::new(id, kind, id, summary, "ACTIVE", Vec::new(), BTreeMap::new())
        };
        let bundle = KmpBundle::new(
            CaseId::new("project:kmp").expect("case id"),
            Role::new("answerer").expect("role"),
            node("project:kmp", "memory_anchor", "KMP memory"),
            vec![
                node("timeline:main", "memory_dimension", "Timeline"),
                node(
                    "decision:format",
                    "decision",
                    "ZORBLATT is the selected durable format.",
                ),
            ],
            vec![BundleRelationship::new(
                "timeline:main",
                "decision:format",
                "contains_entry",
                RelationExplanation::new(RelationSemanticClass::Structural)
                    .with_dimension("timeline")
                    .with_scope_id("timeline:main")
                    .with_sequence(1),
            )],
            Vec::new(),
            BundleMetadata::initial("test"),
        )
        .expect("bundle");
        let rendered = render_graph_bundle(&bundle);
        let result = GetContextResult {
            read_revision: None,
            bundle,
            rendered,
            requested_scopes: Vec::new(),
            served_at: std::time::SystemTime::UNIX_EPOCH,
            timing: None,
        };

        let response = ask_response_from_result(
            "ZORBLATT",
            None,
            MemoryAnswerPolicy::EvidenceOrUnknown,
            None,
            result,
            &super::LexicalBridge::none(),
            &kmp_domain::TemporalSelection::Frontier,
        )
        .expect("an answer");

        assert_ne!(response.answer, UNANSWERED);
        let proof = response.proof.expect("proof");
        assert_eq!(proof.evidence.len(), 1);
        assert_eq!(proof.evidence[0].metadata["proof_role"], "entry_text");
        assert!(proof.matched_terms.contains(&"zorblatt".to_string()));
    }

    /// The graph may carry retrieval to a memory the question could not
    /// reach in words, and it still may not answer in that memory's name.
    /// The hop arrives as proof, with the path that produced it, and the
    /// answer keeps citing only what the question matched directly.
    #[test]
    fn a_memory_reached_through_the_graph_is_proof_and_never_the_answer() {
        let node = |id: &str, kind: &str, summary: &str| {
            BundleNode::new(id, kind, id, summary, "ACTIVE", Vec::new(), BTreeMap::new())
        };
        let entry = |target: &str| {
            BundleRelationship::new(
                "timeline:main",
                target,
                "contains_entry",
                RelationExplanation::new(RelationSemanticClass::Structural)
                    .with_dimension("timeline")
                    .with_scope_id("timeline:main")
                    .with_sequence(1),
            )
        };
        let bundle = KmpBundle::new(
            CaseId::new("project:kmp").expect("case id"),
            Role::new("answerer").expect("role"),
            node("project:kmp", "memory_anchor", "KMP memory"),
            vec![
                node("timeline:main", "memory_dimension", "Timeline"),
                node(
                    "decision:zorblatt",
                    "decision",
                    "ZORBLATT is the selected durable format.",
                ),
                node(
                    "decision:quench",
                    "decision",
                    "The overnight batch window moved to the reserve cluster.",
                ),
            ],
            vec![
                entry("decision:zorblatt"),
                entry("decision:quench"),
                BundleRelationship::new(
                    "decision:zorblatt",
                    "decision:quench",
                    "chosen_because",
                    RelationExplanation::new(RelationSemanticClass::Motivational)
                        .with_rationale("the batch window forced a durable format decision")
                        .with_evidence("recorded in the migration review")
                        .with_confidence("high"),
                ),
            ],
            Vec::new(),
            BundleMetadata::initial("test"),
        )
        .expect("bundle");
        let rendered = render_graph_bundle(&bundle);
        let result = GetContextResult {
            read_revision: None,
            bundle,
            rendered,
            requested_scopes: Vec::new(),
            served_at: std::time::SystemTime::UNIX_EPOCH,
            timing: None,
        };

        let response = ask_response_from_result(
            "ZORBLATT",
            None,
            MemoryAnswerPolicy::EvidenceOrUnknown,
            None,
            result,
            &super::LexicalBridge::none(),
            &kmp_domain::TemporalSelection::Frontier,
        )
        .expect("an answer");

        let proof = response.proof.expect("proof");
        let reached = proof
            .evidence
            .iter()
            .find(|item| item.metadata.contains_key("reached_by"))
            .expect("the graph carried retrieval to the connected memory");
        assert_eq!(reached.metadata["reached_via"], "chosen_because");
        assert_eq!(reached.metadata["reached_from"], "decision:zorblatt");
        assert!(
            response
                .because
                .iter()
                .all(|reason| reason.claim != "decision:quench"),
            "a memory reached through the graph must not be cited as the answer"
        );
        assert_eq!(response.because.len(), 1);
    }

    /// A packet can hold related memories and answer nothing at all: a hop is
    /// proof and never a citation, so UNKNOWN with an empty `because` is the
    /// right result. What it may not do is report that nothing was retrieved
    /// while the proof beside it lists what was. The two readings lead to
    /// different next moves — write this memory, or ask a question this
    /// memory can settle — and only one of them is true here.
    #[test]
    fn unknown_over_indirect_evidence_says_what_it_did_retrieve() {
        let node = |id: &str, kind: &str, summary: &str| {
            BundleNode::new(id, kind, id, summary, "ACTIVE", Vec::new(), BTreeMap::new())
        };
        let bundle = KmpBundle::new(
            CaseId::new("project:kmp").expect("case id"),
            Role::new("answerer").expect("role"),
            node("project:kmp", "memory_anchor", "KMP memory"),
            vec![
                node("timeline:main", "memory_dimension", "Timeline"),
                node(
                    "obs:valve",
                    "observation",
                    "The reserve valve failed during the night shift.",
                ),
            ],
            vec![BundleRelationship::new(
                "timeline:main",
                "obs:valve",
                "contains_entry",
                RelationExplanation::new(RelationSemanticClass::Structural)
                    .with_dimension("timeline")
                    .with_scope_id("timeline:main")
                    .with_sequence(1),
            )],
            Vec::new(),
            BundleMetadata::initial("test"),
        )
        .expect("bundle");
        let rendered = render_graph_bundle(&bundle);
        let result = GetContextResult {
            read_revision: None,
            bundle,
            rendered,
            requested_scopes: Vec::new(),
            served_at: std::time::SystemTime::UNIX_EPOCH,
            timing: None,
        };

        // One of the two concepts bridges and the other reaches nothing, so
        // the valve memory arrives as a hop and no candidate answers.
        let response = ask_response_from_result(
            "valvula canteen",
            None,
            MemoryAnswerPolicy::EvidenceOrUnknown,
            None,
            result,
            &super::super::lexical_bridge::tests::spanish_english_toy(),
            &kmp_domain::TemporalSelection::Frontier,
        )
        .expect("an answer");

        assert_eq!(response.answer, UNANSWERED);
        assert!(response.because.is_empty());
        let proof = response.proof.expect("proof");
        assert_eq!(proof.evidence.len(), 1);
        assert!(
            proof.evidence.iter().all(super::was_reached_indirectly),
            "the reproduction needs every item to be a hop"
        );
        assert!(
            response.summary.contains("Retrieved 1 memory item")
                && response.summary.contains("none of which bears on"),
            "unexpected summary: {}",
            response.summary
        );
        assert_eq!(
            proof.missing,
            ["stored memory that bears on: valvula canteen"]
        );
    }

    /// The real no-retrieval case keeps the diagnostic it always had.
    #[test]
    fn unknown_over_no_evidence_still_says_nothing_was_retrieved() {
        let node = |id: &str, kind: &str, summary: &str| {
            BundleNode::new(id, kind, id, summary, "ACTIVE", Vec::new(), BTreeMap::new())
        };
        let bundle = KmpBundle::new(
            CaseId::new("project:kmp").expect("case id"),
            Role::new("answerer").expect("role"),
            node("project:kmp", "memory_anchor", "KMP memory"),
            vec![
                node("timeline:main", "memory_dimension", "Timeline"),
                node(
                    "obs:valve",
                    "observation",
                    "The reserve valve failed during the night shift.",
                ),
            ],
            vec![BundleRelationship::new(
                "timeline:main",
                "obs:valve",
                "contains_entry",
                RelationExplanation::new(RelationSemanticClass::Structural)
                    .with_dimension("timeline")
                    .with_scope_id("timeline:main")
                    .with_sequence(1),
            )],
            Vec::new(),
            BundleMetadata::initial("test"),
        )
        .expect("bundle");
        let rendered = render_graph_bundle(&bundle);
        let result = GetContextResult {
            read_revision: None,
            bundle,
            rendered,
            requested_scopes: Vec::new(),
            served_at: std::time::SystemTime::UNIX_EPOCH,
            timing: None,
        };

        let response = ask_response_from_result(
            "Which ocean hosts the underwater coral expedition?",
            None,
            MemoryAnswerPolicy::EvidenceOrUnknown,
            None,
            result,
            &super::super::lexical_bridge::tests::spanish_english_toy(),
            &kmp_domain::TemporalSelection::Frontier,
        )
        .expect("an answer");

        assert_eq!(response.answer, UNANSWERED);
        let proof = response.proof.expect("proof");
        assert!(proof.evidence.is_empty());
        assert!(
            response
                .summary
                .contains("Nothing in this memory was retrieved"),
            "unexpected summary: {}",
            response.summary
        );
        assert_eq!(
            proof.missing,
            ["any stored memory for: Which ocean hosts the underwater coral expedition?"]
        );
    }
}

#[cfg(test)]
mod wake_cap_tests {
    use super::*;

    fn cap_result() -> GetContextResult {
        use kmp_application::queries::render_graph_bundle;
        use kmp_domain::{
            BundleMetadata, BundleNode, BundleRelationship, CaseId, RelationExplanation,
            RelationSemanticClass, Role,
        };
        let node = |id: &str, text: &str| {
            BundleNode::new(
                id,
                "observation",
                id,
                text,
                "ACTIVE",
                Vec::new(),
                BTreeMap::new(),
            )
        };
        let bundle = KmpBundle::new(
            CaseId::new("project:cap").expect("fixture"),
            Role::new("reader").expect("fixture"),
            node("project:cap", "Review packet"),
            vec![
                node(
                    "report:alpha",
                    "Offline export checksum report alpha passed.",
                ),
                node("report:beta", "Offline export checksum report beta passed."),
            ],
            ["report:alpha", "report:beta"]
                .into_iter()
                .map(|id| {
                    BundleRelationship::new(
                        "project:cap",
                        id,
                        "contains_entry",
                        RelationExplanation::new(RelationSemanticClass::Structural)
                            .with_dimension("timeline")
                            .with_scope_id("project:cap")
                            .with_observed_at("2026-09-01T08:00:00Z"),
                    )
                })
                .collect(),
            vec![
                BundleNodeDetail::new(
                    "report:alpha",
                    "Offline export checksum report alpha passed.",
                    "a",
                    1,
                ),
                BundleNodeDetail::new(
                    "report:beta",
                    "Offline export checksum report beta passed.",
                    "b",
                    1,
                ),
            ],
            BundleMetadata::initial("test"),
        )
        .expect("fixture");
        GetContextResult {
            read_revision: None,
            rendered: render_graph_bundle(&bundle),
            bundle,
            requested_scopes: Vec::new(),
            served_at: std::time::SystemTime::UNIX_EPOCH,
            timing: None,
        }
    }

    #[test]
    fn mapped_selection_omissions_survive_typed_wake_and_ask_projection() {
        use crate::v1beta1::recall_projection::{project_ask_response, project_wake_response};
        use kmp_proto::v1beta1::{AskRequest, MemoryBudget, MemoryDetailLevel, WakeRequest};
        let temporal = TemporalSelection::Frontier;
        let question = "Which offline export checksum reports passed?";
        let wake_count = wake_response_from_result("resume", None, cap_result(), &temporal)
            .expect("fixture")
            .proof
            .expect("fixture")
            .evidence
            .len();
        let ask_count = ask_response_from_result(
            question,
            None,
            MemoryAnswerPolicy::EvidenceOrUnknown,
            None,
            cap_result(),
            &LexicalBridge::none(),
            &temporal,
        )
        .expect("fixture")
        .proof
        .expect("fixture")
        .evidence
        .len();
        assert!(
            wake_count > 1 && ask_count > 1,
            "wake={wake_count}, ask={ask_count}"
        );
        for cap in [None, Some(1)] {
            for detail in [MemoryDetailLevel::Compact, MemoryDetailLevel::Full] {
                let budget = Some(MemoryBudget {
                    max_bytes: 100_000,
                    detail: detail as i32,
                    max_entries: cap.map_or(0, |n| n as u32),
                    ..Default::default()
                });
                let wake = wake_response_from_result("resume", cap, cap_result(), &temporal)
                    .expect("fixture");
                let wake = project_wake_response(
                    wake,
                    &WakeRequest {
                        about: "project:cap".into(),
                        budget,
                        ..Default::default()
                    },
                )
                .expect("fixture");
                let ask = ask_response_from_result(
                    question,
                    None,
                    MemoryAnswerPolicy::EvidenceOrUnknown,
                    cap,
                    cap_result(),
                    &LexicalBridge::none(),
                    &temporal,
                )
                .expect("fixture");
                let original_answer = (
                    ask.answer.clone(),
                    ask.because.clone(),
                    ask.proof.as_ref().expect("fixture").confidence,
                );
                let ask = project_ask_response(
                    ask,
                    &AskRequest {
                        about: "project:cap".into(),
                        question: question.into(),
                        budget,
                        ..Default::default()
                    },
                )
                .expect("fixture");
                assert_eq!(
                    (
                        ask.answer,
                        ask.because,
                        ask.proof.expect("fixture").confidence
                    ),
                    original_answer
                );
                for (projection, count) in [
                    (wake.projection.expect("fixture"), wake_count),
                    (ask.projection.expect("fixture"), ask_count),
                ] {
                    let omitted = cap.map_or(0, |_| count - 1) as u64;
                    assert_eq!(
                        projection.selection_omitted, omitted,
                        "{detail:?}, cap={cap:?}"
                    );
                    assert!(!projection.page.expect("fixture").has_more);
                }
            }
        }
    }

    fn ev(source: &str) -> MemoryEvidence {
        MemoryEvidence {
            support_clocks: None,
            id: format!("detail:{source}"),
            supports: vec![source.to_string()],
            text: source.to_string(),
            source: source.to_string(),
            time: None,
            metadata: Default::default(),
        }
    }

    #[test]
    fn unbounded_when_max_entries_is_none() {
        let (kept, withheld) = cap_wake_evidence(vec![ev("a"), ev("b")], None);
        assert_eq!(kept.len(), 2);
        assert!(withheld.is_empty());
    }

    #[test]
    fn unbounded_when_evidence_within_limit() {
        let (kept, withheld) = cap_wake_evidence(vec![ev("a"), ev("b")], Some(5));
        assert_eq!(kept.len(), 2);
        assert!(withheld.is_empty());
    }

    #[test]
    fn caps_and_reports_withheld_sources() {
        let (kept, withheld) = cap_wake_evidence(vec![ev("a"), ev("b"), ev("c")], Some(1));
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].source, "a");
        assert_eq!(withheld, vec!["b".to_string(), "c".to_string()]);
    }

    #[test]
    fn wake_prioritizes_semantic_relations_before_structural_bookkeeping() {
        let relation = |semantic_class, rel: &str| MemoryRelation {
            rel: rel.to_string(),
            semantic_class: semantic_class as i32,
            ..Default::default()
        };
        let prioritized = prioritize_wake_relationships(
            vec![
                relation(MemorySemanticClass::Structural, "contains_entry"),
                relation(MemorySemanticClass::Procedural, "follows"),
                relation(MemorySemanticClass::Evidential, "supports"),
                relation(MemorySemanticClass::Causal, "triggers"),
            ],
            &RelationSignalIndex::default(),
        );

        assert_eq!(
            prioritized
                .iter()
                .map(|relationship| relationship.rel.as_str())
                .collect::<Vec<_>>(),
            vec!["triggers", "supports", "follows", "contains_entry"]
        );
    }

    #[test]
    fn causal_count_counts_only_causal_relation_classes() {
        let relation = |semantic_class| MemoryRelation {
            semantic_class: semantic_class as i32,
            ..Default::default()
        };
        let relations = vec![
            relation(kmp_proto::v1beta1::MemorySemanticClass::Structural),
            relation(kmp_proto::v1beta1::MemorySemanticClass::Causal),
            relation(kmp_proto::v1beta1::MemorySemanticClass::Motivational),
            relation(kmp_proto::v1beta1::MemorySemanticClass::Evidential),
            relation(kmp_proto::v1beta1::MemorySemanticClass::Procedural),
        ];

        assert_eq!(causal_count(&relations), 1);
    }

    #[test]
    fn wake_structured_lists_agree_with_the_l0_summary() {
        assert_eq!(
            l0_summary_value(
                "Objective: ship\nStatus: active\nBlocker: waiting for CI\nNext: merge → main",
                "Blocker:",
                &["none identified"],
            ),
            vec!["waiting for CI"]
        );
        assert_eq!(
            l0_summary_value(
                "Objective: ship\nStatus: active\nBlocker: waiting for CI\nNext: merge → main",
                "Next:",
                &["continue"],
            ),
            vec!["merge → main"]
        );
        assert!(
            l0_summary_value(
                "Objective: ship\nStatus: active\nBlocker: none identified\nNext: continue",
                "Blocker:",
                &["none identified"],
            )
            .is_empty()
        );
    }

    #[test]
    fn one_citation_never_turns_retrieval_into_a_support_claim() {
        let answer = deterministic_answer_from_reasons(&[AnswerReason {
            claim: "claim:one".to_string(),
            evidence: String::new(),
            r#ref: "detail:evidence:one".to_string(),
        }]);

        assert!(answer.starts_with("Retrieved for this question by term overlap"));
        assert!(answer.contains("judge whether it answers"));
        assert!(!answer.contains("supported by"));
    }
}

#[cfg(test)]
mod tests {
    use super::newest_cursor;
    use kmp_proto::v1beta1::{MemoryRelation, MemoryRelationExplanation, TemporalCoordinate};
    use prost_types::Timestamp;

    fn relation(
        target: &str,
        seconds: i64,
        sequence: Option<u32>,
        observed: bool,
    ) -> MemoryRelation {
        let time = Some(Timestamp { seconds, nanos: 0 });
        let coordinate = TemporalCoordinate {
            dimension: "work".to_string(),
            scope_id: "scope".to_string(),
            occurred_at: if observed { None } else { time },
            observed_at: if observed { time } else { None },
            sequence,
            ..Default::default()
        };
        MemoryRelation {
            source_ref: "entry".to_string(),
            target_ref: target.to_string(),
            sequence,
            explanation: Some(MemoryRelationExplanation {
                coordinate: Some(coordinate),
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    #[test]
    fn the_cursor_is_the_newest_coordinate_the_packet_covers() {
        let cursor = newest_cursor(&[
            relation("older", 1_000, Some(1), false),
            relation("newest", 3_000, Some(2), false),
            relation("middle", 2_000, Some(9), false),
        ])
        .expect("a packet with coordinates has a cursor");

        assert_eq!(cursor.r#ref, "newest");
        assert_eq!(cursor.time.expect("time").seconds, 3_000);
        assert_eq!(cursor.sequence, Some(2));
    }

    #[test]
    fn sequence_breaks_a_tie_on_time() {
        let cursor = newest_cursor(&[
            relation("first", 5_000, Some(1), false),
            relation("second", 5_000, Some(7), false),
        ])
        .expect("a cursor");

        assert_eq!(cursor.r#ref, "second", "the later sequence wins the tie");
    }

    #[test]
    fn a_coordinate_without_occurrence_still_anchors_a_resume() {
        // Relations written with only `observed_at` are ordinary — the real
        // store is full of them — and used to yield no cursor at all.
        let cursor = newest_cursor(&[relation("seen", 4_000, None, true)]).expect("a cursor");
        assert_eq!(cursor.r#ref, "seen");
        assert_eq!(cursor.time.expect("time").seconds, 4_000);
    }

    #[test]
    fn memory_with_no_coordinates_gets_no_cursor() {
        let bare = MemoryRelation {
            source_ref: "entry".to_string(),
            target_ref: "target".to_string(),
            ..Default::default()
        };
        assert!(
            newest_cursor(&[bare]).is_none(),
            "a bookmark that points nowhere is worse than none"
        );
    }
}

#[cfg(test)]
mod wake_priority_tests {
    use std::collections::BTreeMap;

    use kmp_application::{GetContextResult, queries::render_graph_bundle};
    use kmp_domain::{
        BundleMetadata, BundleNode, BundleNodeDetail, BundleRelationship, CaseId, KmpBundle,
        RelationExplanation, RelationSemanticClass, Role,
    };

    use super::wake_response_from_result;

    fn node(id: &str) -> BundleNode {
        BundleNode::new(
            id,
            "decision",
            id,
            id,
            "ACTIVE",
            Vec::new(),
            BTreeMap::new(),
        )
    }

    fn detail(id: &str, text: &str) -> BundleNodeDetail {
        BundleNodeDetail::new(id, text, "hash", 1)
    }

    fn entry(target: &str, observed_at: &str, valid_until: Option<&str>) -> BundleRelationship {
        let mut explanation = RelationExplanation::new(RelationSemanticClass::Structural)
            .with_dimension("timeline")
            .with_scope_id("timeline:main")
            .with_observed_at(observed_at);
        if let Some(valid_until) = valid_until {
            explanation = explanation.with_valid_until(valid_until);
        }
        BundleRelationship::new("timeline:main", target, "contains_entry", explanation)
    }

    fn proven(class: RelationSemanticClass) -> RelationExplanation {
        RelationExplanation::new(class)
            .with_rationale("the reserve was diverted before the repair")
            .with_evidence("incident review 4711")
            .with_confidence("high")
    }

    fn wake_over(
        refs: &[&str],
        details: Vec<BundleNodeDetail>,
        relationships: Vec<BundleRelationship>,
        max_entries: Option<usize>,
    ) -> kmp_proto::v1beta1::WakeResponse {
        let bundle = KmpBundle::new(
            CaseId::new("project:kmp").expect("case id"),
            Role::new("resumer").expect("role"),
            node("project:kmp"),
            refs.iter().map(|id| node(id)).collect(),
            relationships,
            details,
            BundleMetadata::initial("test"),
        )
        .expect("bundle");
        let rendered = render_graph_bundle(&bundle);
        wake_response_from_result(
            "resume",
            max_entries,
            GetContextResult {
                read_revision: None,
                bundle,
                rendered,
                requested_scopes: Vec::new(),
                served_at: std::time::SystemTime::UNIX_EPOCH,
                timing: None,
            },
            &kmp_domain::TemporalSelection::Frontier,
        )
        .expect("a packet")
    }

    /// The cap used to keep whatever the traversal emitted first. A resume
    /// packet capped at one entry must keep the decision someone proved, not
    /// the containment record that happens to sort earlier.
    #[test]
    fn the_entry_cap_keeps_what_the_writer_proved() {
        let response = wake_over(
            &[
                "timeline:main",
                "decision:bookkeeping",
                "decision:proven",
                "outcome:restored",
            ],
            vec![
                detail("decision:bookkeeping", "A routine note was filed."),
                detail(
                    "decision:proven",
                    "Reserve capacity was diverted overnight.",
                ),
            ],
            vec![
                entry("decision:bookkeeping", "2026-03-01T00:00:00Z", None),
                entry("decision:proven", "2026-03-01T00:00:00Z", None),
                BundleRelationship::new(
                    "decision:proven",
                    "outcome:restored",
                    "triggers",
                    proven(RelationSemanticClass::Causal),
                ),
            ],
            Some(1),
        );

        let proof = response.proof.expect("proof");
        assert_eq!(proof.evidence.len(), 1);
        assert_eq!(proof.evidence[0].id, "detail:decision:proven");
        assert_eq!(proof.frontier_size, 1);
    }

    /// `proof.expired` has been in the wake contract since the proof shape
    /// existed and nothing ever filled it.
    #[test]
    fn wake_names_what_stopped_applying_instead_of_only_returning_it() {
        let response = wake_over(
            &["timeline:main", "constraint:ended", "decision:live"],
            vec![
                detail("constraint:ended", "Deploys were frozen for the audit."),
                detail("decision:live", "The audit closed and deploys resumed."),
            ],
            vec![
                entry(
                    "constraint:ended",
                    "2026-01-01T00:00:00Z",
                    Some("2026-02-01T00:00:00Z"),
                ),
                entry("decision:live", "2026-03-01T00:00:00Z", None),
            ],
            None,
        );

        let proof = response.proof.expect("proof");
        assert_eq!(proof.expired.len(), 1);
        assert_eq!(proof.expired[0].r#ref, "constraint:ended");
        assert!(proof.expired[0].valid_until.is_some());
        // Still returned — wake reports state, it does not censor it — but
        // behind what still stands, so a cap cuts the stale entry first.
        assert_eq!(
            proof
                .evidence
                .iter()
                .map(|item| item.id.as_str())
                .collect::<Vec<_>>(),
            vec!["detail:decision:live", "detail:constraint:ended"]
        );
    }

    /// Two causal edges used to be separated by the alphabet.
    #[test]
    fn the_causal_spine_leads_with_the_better_proven_edge() {
        let response = wake_over(
            &["a:source", "b:source", "z:target"],
            Vec::new(),
            vec![
                BundleRelationship::new(
                    "a:source",
                    "z:target",
                    "triggers",
                    RelationExplanation::new(RelationSemanticClass::Causal)
                        .with_rationale("a why with no evidence behind it"),
                ),
                BundleRelationship::new(
                    "b:source",
                    "z:target",
                    "triggers",
                    proven(RelationSemanticClass::Causal),
                ),
            ],
            None,
        );

        let spine = response.wake.expect("wake packet").causal_spine;
        assert_eq!(spine[0].claim, "b:source -> z:target");
    }

    /// The user's words are never searched; they are what the rendering is
    /// read against. A rendering that lost the ticket says so, and one that
    /// kept everything says nothing.
    #[test]
    fn a_rendering_that_lost_an_identifier_draws_one_warning() {
        let warnings = super::question_rendering_warnings(
            "Why was the launch postponed?",
            Some("¿Por qué se retrasó el despliegue de v0.7.0 (#469)?"),
        );

        assert_eq!(
            warnings,
            [
                "question is a rendering of asked_as that drops identifiers the user's words \
             carry: #469, v0.7.0; the kernel searched it as given"
            ]
        );
        assert!(
            super::question_rendering_warnings(
                "Why was the v0.7.0 launch (#469) postponed?",
                Some("¿Por qué se retrasó el despliegue de v0.7.0 (#469)?"),
            )
            .is_empty()
        );
        assert!(super::question_rendering_warnings("Why?", None).is_empty());
    }
}
