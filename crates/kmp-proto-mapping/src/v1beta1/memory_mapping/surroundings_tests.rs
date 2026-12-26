use kmp_application::MemoryAnswerPolicy;
use kmp_domain::{
    BundleMetadata, BundleNode, BundleRelationship, CaseId, KmpBundle, RelationExplanation,
    RelationSemanticClass, Role,
};
use kmp_proto::v1beta1::MemoryEvidence;

use crate::v1beta1::memory_mapping::answer_ranker::AnswerEvidenceRanker;
use crate::v1beta1::memory_mapping::answer_selection::was_among_the_nearest;
use crate::v1beta1::memory_mapping::bundle_stretches::BundleStretches;
use crate::v1beta1::memory_mapping::stretch_directory::MAX_STRETCH;

const TURNS: [(&str, &str); 8] = [
    ("s1:1", "Ana: How was the marathon in Lisbon?"),
    ("s1:2", "Bea: Great, Ana! I finished in four hours."),
    ("s1:3", "Ana: Well done, rest now."),
    ("s2:1", "Ana: Did the plumber come?"),
    ("s2:2", "Bea: Yes, he finished in four hours."),
    ("s2:3", "Ana: Good, the kitchen was a mess."),
    ("s3:1", "Ana: The garden needs water."),
    ("s3:2", "Bea: Tomorrow."),
];

/// The bundle of `turns`, each under the label `label` gives it.
fn bundle(turns: &[(&str, &str)], label: impl Fn(&str) -> String) -> KmpBundle {
    let node = |id: &str| {
        BundleNode::new(
            id,
            "observation",
            id,
            id,
            "ACTIVE",
            vec![],
            Default::default(),
        )
    };
    let mut nodes = std::collections::BTreeSet::new();
    let mut relationships = Vec::new();
    for (sequence, (id, _)) in turns.iter().enumerate() {
        let label = label(id);
        nodes.extend([label.clone(), id.to_string()]);
        relationships.push(BundleRelationship::new(
            label,
            *id,
            "contains_entry",
            RelationExplanation::new(RelationSemanticClass::Structural)
                .with_sequence(sequence as u32 + 1),
        ));
    }
    KmpBundle::new(
        CaseId::new("chat").expect("fixture"),
        Role::new("reader").expect("fixture"),
        node("chat"),
        nodes.iter().map(|id| node(id)).collect(),
        relationships,
        Vec::new(),
        BundleMetadata::initial("test"),
    )
    .expect("fixture bundle")
}

fn evidence(turns: &[(&str, &str)]) -> Vec<MemoryEvidence> {
    turns
        .iter()
        .map(|(id, text)| MemoryEvidence {
            id: format!("entry:{id}"),
            supports: vec![id.to_string()],
            text: text.to_string(),
            source: id.to_string(),
            ..Default::default()
        })
        .collect()
}

fn session(id: &str) -> String {
    format!("label:{}", id.split(':').next().unwrap_or_default())
}

fn ranked(
    label: impl Fn(&str) -> String,
    question: &str,
    policy: MemoryAnswerPolicy,
) -> Vec<MemoryEvidence> {
    AnswerEvidenceRanker::from_bundle(&bundle(&TURNS, label)).rank(
        question,
        policy,
        evidence(&TURNS),
    )
}

fn position(ranked: &[MemoryEvidence], id: &str) -> usize {
    ranked
        .iter()
        .position(|item| item.id == format!("entry:{id}"))
        .unwrap_or(usize::MAX)
}

/// Two turns say the same of the question; the one that answers a turn
/// about the marathon comes first.
#[test]
fn a_turn_is_read_with_the_turn_it_answers() {
    let question = "In how many hours was the Lisbon marathon finished?";
    let read = ranked(session, question, MemoryAnswerPolicy::BestEffort);

    assert!(
        position(&read, "s1:2") < position(&read, "s2:2"),
        "{read:?}"
    );
}

/// A label over the whole memory tells no turn from another, so the order is
/// the one the words alone give.
#[test]
fn a_label_that_holds_everything_changes_nothing() {
    let question = "In how many hours was the plumber finished?";
    let everything = BundleStretches::from_bundle(&bundle(&TURNS, |_| "label:all".to_string()));
    let alone = BundleStretches::from_bundle(&bundle(&TURNS, |id| format!("label:{id}")));

    assert!(everything.is_empty());
    assert!(alone.is_empty());
    assert_eq!(
        ranked(
            |_| "label:all".to_string(),
            question,
            MemoryAnswerPolicy::BestEffort
        ),
        ranked(
            |id| format!("label:{id}"),
            question,
            MemoryAnswerPolicy::BestEffort
        ),
    );
}

/// What surrounds a memory orders it; it never makes one answer. A strict
/// policy refuses what it refused, and shows the same as leads.
#[test]
fn what_stands_around_admits_nothing() {
    let question = "Which medal did the marathon winner sell in Lisbon?";
    let strict = MemoryAnswerPolicy::EvidenceOrUnknown;
    let with = ranked(session, question, strict);
    let without = ranked(|_| "label:all".to_string(), question, strict);

    assert!(!with.is_empty());
    assert!(with.iter().all(was_among_the_nearest), "{with:?}");
    let ids = |items: &[MemoryEvidence]| {
        items
            .iter()
            .map(|item| item.id.clone())
            .collect::<std::collections::BTreeSet<_>>()
    };
    assert_eq!(ids(&with), ids(&without));
}

/// An entry stands in the narrowest label that is a stretch, and one of too
/// many entries is none.
#[test]
fn the_narrowest_label_of_a_few_entries_is_the_stretch() {
    let ids = (0..MAX_STRETCH + 3)
        .map(|index| format!("e{index:03}"))
        .collect::<Vec<_>>();
    let turns = ids
        .iter()
        .map(|id| (id.as_str(), "text"))
        .collect::<Vec<_>>();
    let stretches = BundleStretches::from_bundle(&bundle(&turns, |id| {
        if id < "e002" {
            "label:few"
        } else {
            "label:many"
        }
        .to_string()
    }));

    assert_eq!(
        stretches.of("e001").map(|held| held.as_slice()),
        Some(["e000".to_string(), "e001".to_string()].as_slice())
    );
    assert_eq!(stretches.of("e010"), None);
}
