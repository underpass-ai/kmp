//! The canonical projection plan: the stable core every page repeats and
//! the expansion items, in the one total order the cursor is bound to.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use super::budget::{Detail, ProjectionBudget};
use super::json_paths::{array_at_mut, array_len, push_array, take_array};
use super::normalization::{cited_evidence_refs, rebuild_answer, wake_evidence_refs};
use super::one_off_labels::OneOffLabels;
use super::proof_on_request::settles_on_first_page;
use super::scalars::u64_at;
use super::serialized_size::serialized_size;
use super::superseded_core::{SUPERSEDED_PATH, cited_nodes, split_superseded};

/// The head of the catalogue: the labels most entries stand in, the current
/// about first, up to this many and this many serialized bytes. A writer
/// reads them before naming a label, so they are the first expansion the
/// packet fills, ahead of the state lines beyond the first; the rest of the
/// catalogue follows the causal spine, one-off labels last. Nothing enters the core: the prose
/// and the cited proof are never shortened to make room for a label.
const LABEL_HEAD_ITEMS: usize = 8;
const LABEL_HEAD_BYTES: usize = 800;

/// After every other item of the tier the caller asked for.
const ONE_OFF_LABEL_PRIORITY: u8 = u8::MAX;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum Section {
    WakeCurrentState,
    WakeCausalSpine,
    WakeOpenLoops,
    WakeNextActions,
    WakeGuardrails,
    ProofEvidence,
    ProofPath,
    ProofSuperseded,
    ProofMissing,
    Labels,
}

impl Section {
    pub(super) const ALL: [Self; 10] = [
        Self::WakeCurrentState,
        Self::WakeCausalSpine,
        Self::WakeOpenLoops,
        Self::WakeNextActions,
        Self::WakeGuardrails,
        Self::ProofEvidence,
        Self::ProofPath,
        Self::ProofSuperseded,
        Self::ProofMissing,
        Self::Labels,
    ];

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::WakeCurrentState => "wake.current_state",
            Self::WakeCausalSpine => "wake.causal_spine",
            Self::WakeOpenLoops => "wake.open_loops",
            Self::WakeNextActions => "wake.next_actions",
            Self::WakeGuardrails => "wake.guardrails",
            Self::ProofEvidence => "proof.evidence",
            Self::ProofPath => "proof.path",
            Self::ProofSuperseded => "proof.superseded",
            Self::ProofMissing => "proof.missing",
            Self::Labels => "labels",
        }
    }

    /// Whether the progress block reports this section when it has no
    /// expansion item. The supersessions were core-only until an ask began
    /// paging the ones that touch no citation (`superseded_core`); a page
    /// that pages none of them says nothing new about them.
    pub(super) fn reported_without_expansion(self) -> bool {
        self != Self::ProofSuperseded
    }

    pub(super) fn path(self) -> &'static [&'static str] {
        match self {
            Self::WakeCurrentState => &["wake", "current_state"],
            Self::WakeCausalSpine => &["wake", "causal_spine"],
            Self::WakeOpenLoops => &["wake", "open_loops"],
            Self::WakeNextActions => &["wake", "next_actions"],
            Self::WakeGuardrails => &["wake", "guardrails"],
            Self::ProofEvidence => &["proof", "evidence"],
            Self::ProofPath => &["proof", "path"],
            Self::ProofSuperseded => &SUPERSEDED_PATH,
            Self::ProofMissing => &["proof", "missing"],
            Self::Labels => &["labels"],
        }
    }
}

#[derive(Clone)]
pub(super) struct ProjectionItem {
    pub(super) section: Section,
    pub(super) value: Value,
    pub(super) min_detail: Detail,
    pub(super) priority: u8,
    pub(super) stable_key: String,
    serialized_len: usize,
}

pub(super) struct ProjectionPlan {
    pub(super) core: Value,
    pub(super) items: Vec<ProjectionItem>,
    pub(super) core_lengths: BTreeMap<Section, usize>,
    pub(super) selection_omitted: usize,
    pub(super) arguments: Value,
    pub(super) progress_bytes: usize,
    /// The gate answered this ask: its proof past the first page is on
    /// request (`proof_on_request`).
    pub(super) settled: bool,
    /// The ranking holds more evidence than this reading carries (P14): the
    /// page offers a deeper continuation, and what sorts after the evidence
    /// waits for the reading that carries the ranking to its end.
    pub(super) more_ranked: bool,
}

impl ProjectionPlan {
    pub(super) fn build(mut value: Value, budget: &ProjectionBudget) -> Self {
        let settled = settles_on_first_page(&value);
        let more_ranked = value
            .as_object_mut()
            .and_then(|object| object.remove("more_ranked"))
            .is_some_and(|more| more == Value::Bool(true));
        // Mapping may already have capped the ranked evidence. Those items
        // are no longer here to count and must not become detail exclusions.
        let mut selection_omitted =
            usize::try_from(u64_at(&value, "/projection/selection_omitted")).unwrap_or(usize::MAX);
        if let Some(max_entries) = budget.max_entries
            && let Some(reasons) = array_at_mut(&mut value, &["because"])
            && reasons.len() > max_entries
        {
            selection_omitted += reasons.len() - max_entries;
            reasons.truncate(max_entries);
            rebuild_answer(&mut value);
        }

        let mut items = Vec::new();
        if value.get("wake").is_some() {
            // State lines beyond the first sit at 1 so the catalogue head,
            // at 0, is the one expansion that precedes them.
            for (section, min_detail, priority) in [
                (Section::WakeCurrentState, Detail::Compact, 1),
                (Section::WakeCausalSpine, Detail::Compact, 5),
                (Section::WakeOpenLoops, Detail::Balanced, 10),
                (Section::WakeNextActions, Detail::Balanced, 11),
                (Section::WakeGuardrails, Detail::Balanced, 12),
            ] {
                let mut values = take_array(&mut value, section.path());
                if !values.is_empty() {
                    push_array(&mut value, section.path(), values.remove(0));
                }
                items.extend(
                    values
                        .into_iter()
                        .map(|value| ProjectionItem::new(section, value, min_detail, priority)),
                );
            }
            // The catalogue is expansion in its own order: a writer needs
            // its head before naming a label, and a filter without it is a
            // guess, so the head goes first; the tail follows the causal
            // spine, ahead of the proof path. The stable key carries the
            // catalogue's rank, so paging keeps labels by use rather than by
            // their JSON. Labels that name one memory each, such as run ids,
            // are nothing to reuse: they come last of all, so a page spends
            // its room on memories first. They are never excluded by detail.
            let catalogue = take_array(&mut value, &["labels"]);
            let one_off = OneOffLabels::read(&catalogue);
            let mut head_bytes = 0usize;
            for (index, label) in catalogue.into_iter().enumerate() {
                let bytes = serialized_size(&label);
                let in_head = index < LABEL_HEAD_ITEMS && head_bytes + bytes <= LABEL_HEAD_BYTES;
                if in_head {
                    head_bytes += bytes;
                }
                let (min_detail, priority) = if in_head {
                    (Detail::Compact, 0)
                } else if one_off.holds(&label) {
                    (budget.detail, ONE_OFF_LABEL_PRIORITY)
                } else {
                    (Detail::Compact, 6)
                };
                items.push(ProjectionItem {
                    section: Section::Labels,
                    value: label,
                    min_detail,
                    priority,
                    stable_key: format!("labels:{index:05}"),
                    serialized_len: bytes,
                });
            }
        }

        let required_refs = cited_evidence_refs(&value)
            .union(&wake_evidence_refs(&value))
            .cloned()
            .collect::<BTreeSet<_>>();
        let evidence_items = take_array(&mut value, &["proof", "evidence"]);
        let required_count = evidence_items
            .iter()
            .filter(|evidence| {
                evidence
                    .get("id")
                    .and_then(Value::as_str)
                    .is_some_and(|id| required_refs.contains(id))
            })
            .count();
        let extra_limit = budget
            .max_entries
            .map(|limit| limit.saturating_sub(required_count))
            .unwrap_or(usize::MAX);
        let mut extras_retained = 0usize;
        // Ask ranks its evidence against the question, and a focused Wake by
        // what the judge read as mattering for its intent: those orders are
        // the answer, so they survive the projection. An unfocused Wake keeps
        // the projection's order; its own prioritization measured no better
        // (jev-evaluation.md).
        let focused_wake =
            value
                .get("warnings")
                .and_then(Value::as_array)
                .is_some_and(|warnings| {
                    warnings.iter().filter_map(Value::as_str).any(|warning| {
                        warning.starts_with(crate::v1beta1::JudgedSelection::WARNING_PREFIX)
                    })
                });
        let preserve_evidence_rank = value.get("because").is_some() || focused_wake;
        for (rank, evidence) in evidence_items.into_iter().enumerate() {
            let evidence_id = evidence
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or_default();
            if required_refs.contains(evidence_id) {
                push_array(&mut value, &["proof", "evidence"], evidence);
            } else if extras_retained < extra_limit {
                let mut item =
                    ProjectionItem::new(Section::ProofEvidence, evidence, Detail::Balanced, 20);
                if preserve_evidence_rank {
                    // The mapping already ranked these candidates. JSON identity is
                    // only a tie-breaker, not a second retrieval policy. Keep
                    // the serialized value in the key so the cursor remains
                    // bound to both this order and the exact evidence content.
                    item.stable_key = format!("proof.evidence:{rank:020}:{}", item.stable_key);
                }
                items.push(item);
                extras_retained += 1;
            } else {
                selection_omitted += 1;
            }
        }
        // An ask keeps in its core only the supersessions that touch a cited
        // memory (`superseded_core`); the rest follow the ranked evidence. A
        // wake's markers stay core: its spine is the reading, not a citation.
        let cited = value.get("wake").is_none().then(|| {
            cited_nodes(
                value
                    .pointer("/proof/evidence")
                    .and_then(Value::as_array)
                    .map(Vec::as_slice)
                    .unwrap_or_default(),
            )
        });
        let paged_superseded = cited
            .as_ref()
            .map(|cited| split_superseded(&mut value, cited))
            .unwrap_or_default();
        for entry in paged_superseded {
            items.push(ProjectionItem::new(
                Section::ProofSuperseded,
                entry,
                Detail::Balanced,
                30,
            ));
        }
        for relation in take_array(&mut value, &["proof", "path"]) {
            let (min_detail, priority) = relation_priority(&relation, cited.as_ref());
            items.push(ProjectionItem::new(
                Section::ProofPath,
                relation,
                min_detail,
                priority,
            ));
        }
        // What the anchored gate did not find is its answer's other half: a
        // PARTIAL or gated UNKNOWN keeps `missing` in the core. An answered
        // reading's `missing` is only what `max_entries` withheld, detail
        // like any other, as it is without the gate.
        let missing_is_core = value
            .get("answer_status")
            .and_then(Value::as_str)
            .is_some_and(|status| status != "answered");
        let missing = if missing_is_core {
            Vec::new()
        } else {
            take_array(&mut value, &["proof", "missing"])
        };
        for missing in missing {
            items.push(ProjectionItem::new(
                Section::ProofMissing,
                missing,
                Detail::Full,
                90,
            ));
        }
        items.sort_by(|left, right| {
            (left.min_detail, left.priority, &left.stable_key).cmp(&(
                right.min_detail,
                right.priority,
                &right.stable_key,
            ))
        });
        let core_lengths = section_lengths(&value);
        Self {
            core: value,
            items,
            core_lengths,
            selection_omitted,
            arguments: Value::Null,
            progress_bytes: 0,
            settled,
            more_ranked,
        }
    }
}

impl ProjectionItem {
    fn new(section: Section, value: Value, min_detail: Detail, priority: u8) -> Self {
        let stable_key = serde_json::to_string(&value).expect("projection item should serialize");
        let serialized_len = stable_key.len();
        Self {
            section,
            value,
            min_detail,
            priority,
            stable_key,
            serialized_len,
        }
    }

    pub(super) fn serialized_len(&self) -> usize {
        self.serialized_len
    }
}

/// The relation types a page places after the evidence, with structural
/// relations.
const AFTER_EVIDENCE_RELS: [&str; 4] = ["supports", "has_evidence", "records", "contains_entry"];

/// Where a page places a hop. One that explains goes ahead of the evidence,
/// but in an ask only when it touches a cited memory (`cited`): a hop
/// between memories the page does not cite explains none of what it says, and
/// a store rich in links would spend the page on them before the memories
/// ranked next. Those follow the evidence, ahead of the paged supersessions.
fn relation_priority(relation: &Value, cited: Option<&BTreeSet<String>>) -> (Detail, u8) {
    if relation.get("class").and_then(Value::as_str) == Some("structural") {
        return (Detail::Full, 80);
    }
    let rel = relation
        .get("rel")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if AFTER_EVIDENCE_RELS.contains(&rel) {
        (Detail::Balanced, 40)
    } else if cited.is_some_and(|cited| !touches_cited(relation, cited)) {
        (Detail::Balanced, 25)
    } else {
        (Detail::Compact, 10)
    }
}

fn touches_cited(relation: &Value, cited: &BTreeSet<String>) -> bool {
    ["from", "to"].into_iter().any(|end| {
        relation
            .get(end)
            .and_then(Value::as_str)
            .is_some_and(|node| cited.contains(node))
    })
}

/// Whether a page places this hop after the evidence
/// ([`relation_priority`]): a reading that does not carry its whole ranking
/// withholds it (P14), so it is only ever paged by a reading that carries
/// every evidence item, at any depth, and may be joined to all of them. A
/// hop placed ahead of the evidence is paged at every depth, so it stays
/// joined to the head's evidence alone.
pub(super) fn sorts_after_evidence(relation: &kmp_proto::v1beta1::MemoryRelation) -> bool {
    relation.semantic_class == kmp_proto::v1beta1::MemorySemanticClass::Structural as i32
        || AFTER_EVIDENCE_RELS.contains(&relation.rel.as_str())
}

pub(super) fn section_lengths(value: &Value) -> BTreeMap<Section, usize> {
    Section::ALL
        .into_iter()
        .map(|section| (section, array_len(value, section.path())))
        .collect()
}
