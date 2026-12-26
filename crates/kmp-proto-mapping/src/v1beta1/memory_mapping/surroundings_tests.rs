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

/// `TURNS` under one label, with a link that says why `from` was written.
fn explained(from: &str, to: &str, why: &str) -> KmpBundle {
    let plain = bundle(&TURNS, |_| "label:all".to_string());
    let link = BundleRelationship::new(
        from,
        to,
        "caused_by",
        RelationExplanation::new(RelationSemanticClass::Causal)
            .with_rationale(why)
            .with_evidence("Ana told it later."),
    );
    KmpBundle::new(
        CaseId::new("chat").expect("fixture"),
        Role::new("reader").expect("fixture"),
        plain.root_node().clone(),
        plain.neighbor_nodes().to_vec(),
        plain
            .relationships()
            .iter()
            .cloned()
            .chain([link])
            .collect(),
        Vec::new(),
        BundleMetadata::initial("test"),
    )
    .expect("fixture bundle")
}

/// Two turns say the same of the question; the one whose link says the word
/// neither of them does comes first, whichever of the two it is.
#[test]
fn a_memory_is_read_with_the_reasons_of_its_links() {
    let question = "Which race was finished in four hours?";
    for (reasoned, other) in [("s1:2", "s2:2"), ("s2:2", "s1:2")] {
        let bundle = explained(reasoned, "s3:1", "The race had been planned for a year.");
        let read = AnswerEvidenceRanker::from_bundle(&bundle).rank(
            question,
            MemoryAnswerPolicy::BestEffort,
            evidence(&TURNS),
        );

        assert!(
            position(&read, reasoned) < position(&read, other),
            "{reasoned}: {read:?}"
        );
    }
}

/// A reason orders what the question reached by its own words: a memory
/// whose link alone says them is no answer.
#[test]
fn the_reason_of_a_link_admits_nothing() {
    let question = "Which medal was sold?";
    let bundle = explained("s1:3", "s3:1", "The medal was sold.");
    let read = AnswerEvidenceRanker::from_bundle(&bundle).rank(
        question,
        MemoryAnswerPolicy::EvidenceOrUnknown,
        evidence(&TURNS),
    );

    assert!(read.iter().all(was_among_the_nearest), "{read:?}");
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
