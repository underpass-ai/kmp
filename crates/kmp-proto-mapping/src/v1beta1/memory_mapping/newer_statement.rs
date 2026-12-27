use std::collections::BTreeSet;

use super::answer_candidate::AnswerCandidate;
use super::entry_occurrences::EntryOccurrences;
use super::search_terms::is_word_character;

/// A statement's words, and when what it states happened.
type Statement = (Vec<String>, Option<(i64, i32)>);

/// The fewest opening words two statements must share to be read as one
/// statement: `the capital of`, not `we decided`.
const MIN_SHARED_OPENING: usize = 3;

/// Words that ask for how a thing began or stood before. Such a question is
/// not answered better by the newest statement.
const EARLIER_STATE_WORDS: &[&str] = &[
    "before",
    "earlier",
    "earliest",
    "first",
    "former",
    "formerly",
    "initial",
    "initially",
    "old",
    "oldest",
    "original",
    "originally",
    "previous",
    "previously",
    "antes",
    "anterior",
    "anteriores",
    "antiguo",
    "antigua",
    "inicial",
    "inicialmente",
    "originalmente",
    "primer",
    "primera",
    "primero",
];

/// Orders undeclared restatements: when two memories open with the same
/// words and end in another value, the later one is read first.
///
/// Nobody declared a replacement, so nothing is withheld and nothing is
/// called superseded: both memories stay, in the places the text ranked them
/// into, and only trade those places. A declared `supersedes` is the
/// lifecycle's to act on, before this is ever asked.
///
/// It reads three things and no model:
/// - the two texts share their opening ([`MIN_SHARED_OPENING`] words, and at
///   least half of the longer text);
/// - the question names nothing in which they differ: asked about service A,
///   a later line about service B is another fact, not a newer one;
/// - both carry a time, and the times differ.
#[derive(Debug)]
pub(super) struct NewerStatement {
    /// The question's words, or none when it asks for an earlier state.
    asked: Option<BTreeSet<String>>,
}

impl NewerStatement {
    pub(super) fn read(question: &str) -> Self {
        let asked = words(question).into_iter().collect::<BTreeSet<_>>();
        let earlier = EARLIER_STATE_WORDS.iter().any(|word| asked.contains(*word));
        Self {
            asked: (!earlier).then_some(asked),
        }
    }

    /// The same candidates, each group of restatements newest first in the
    /// places the group held. The rest keep their places.
    pub(super) fn first(
        &self,
        candidates: Vec<AnswerCandidate>,
        occurrences: &EntryOccurrences,
    ) -> Vec<AnswerCandidate> {
        let statements = candidates
            .iter()
            .map(|candidate| (words(&candidate.item.text), occurrences.of(&candidate.item)))
            .collect::<Vec<_>>();
        let order = self.order(&statements);
        let mut held = candidates.into_iter().map(Some).collect::<Vec<_>>();
        order
            .into_iter()
            .filter_map(|index| held[index].take())
            .collect()
    }

    /// Which candidate stands in each place. Every index appears once.
    fn order(&self, statements: &[Statement]) -> Vec<usize> {
        let mut order = (0..statements.len()).collect::<Vec<_>>();
        let Some(asked) = &self.asked else {
            return order;
        };
        let mut settled = vec![false; statements.len()];
        for place in 0..statements.len() {
            if settled[place] {
                continue;
            }
            let (text, Some(_)) = &statements[place] else {
                continue;
            };
            let places = (place..statements.len())
                .filter(|&other| {
                    other == place
                        || (!settled[other]
                            && statements[other].1.is_some()
                            && restates(text, &statements[other].0, asked))
                })
                .collect::<Vec<_>>();
            if places.len() < 2 {
                continue;
            }
            // Stable: statements of one instant keep the order of their text.
            let mut newest_first = places.clone();
            newest_first.sort_by_key(|&index| std::cmp::Reverse(statements[index].1));
            for (&to, from) in places.iter().zip(newest_first) {
                order[to] = from;
                settled[to] = true;
            }
        }
        order
    }
}

/// Whether two texts state one thing with another value, as far as the
/// question can tell.
fn restates(left: &[String], right: &[String], asked: &BTreeSet<String>) -> bool {
    let shared = left
        .iter()
        .zip(right)
        .take_while(|(left, right)| left == right)
        .count();
    if shared < MIN_SHARED_OPENING || shared * 2 < left.len().max(right.len()) {
        return false;
    }
    let (left, right) = (&left[shared..], &right[shared..]);
    let named_apart = |own: &[String], other: &[String]| {
        own.iter()
            .any(|word| asked.contains(word) && !other.contains(word))
    };
    !named_apart(left, right) && !named_apart(right, left)
}

fn words(text: &str) -> Vec<String> {
    text.split(|character: char| !is_word_character(character))
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use kmp_application::MemoryAnswerPolicy;
    use kmp_application::queries::{GetContextResult, render_graph_bundle};
    use kmp_domain::{
        BundleMetadata, BundleNode, BundleRelationship, CaseId, KmpBundle, RelationExplanation,
        RelationSemanticClass, Role, TemporalSelection,
    };

    use super::super::lexical_bridge::LexicalBridge;
    use super::*;

    fn order(question: &str, statements: &[(&str, Option<i64>)]) -> Vec<usize> {
        let statements = statements
            .iter()
            .map(|(text, at)| (words(text), at.map(|seconds| (seconds, 0))))
            .collect::<Vec<_>>();
        NewerStatement::read(question).order(&statements)
    }

    const PORT: &str = "Which port does the gateway listen on?";

    #[test]
    fn the_later_value_of_one_statement_leads() {
        assert_eq!(
            order(
                PORT,
                &[
                    ("The gateway listens on port 8080", Some(1)),
                    ("The gateway listens on port 9090", Some(2)),
                ]
            ),
            [1, 0]
        );
    }

    #[test]
    fn a_group_trades_only_its_own_places() {
        assert_eq!(
            order(
                PORT,
                &[
                    ("The gateway listens on port 8080", Some(1)),
                    ("Ports are assigned by the platform team", Some(9)),
                    ("The gateway listens on port 9090", Some(3)),
                    ("The gateway listens on port 7070", Some(2)),
                ]
            ),
            [2, 1, 3, 0]
        );
    }

    #[test]
    fn a_difference_the_question_names_is_another_fact() {
        assert_eq!(
            order(
                "Did the nightly deploy of billing fail?",
                &[
                    ("The nightly deploy of billing failed", Some(1)),
                    ("The nightly deploy of search failed", Some(2)),
                ]
            ),
            [0, 1]
        );
    }

    #[test]
    fn a_question_about_an_earlier_state_keeps_the_order_of_the_text() {
        let statements = [
            ("The gateway listens on port 8080", Some(1)),
            ("The gateway listens on port 9090", Some(2)),
        ];
        assert_eq!(
            order("What was the first port of the gateway?", &statements),
            [0, 1]
        );
        assert_eq!(
            order("¿Cuál era el puerto anterior del gateway?", &statements),
            [0, 1]
        );
    }

    #[test]
    fn an_unknown_or_equal_time_moves_nothing() {
        for times in [(None, Some(2)), (Some(1), None), (Some(2), Some(2))] {
            assert_eq!(
                order(
                    PORT,
                    &[
                        ("The gateway listens on port 8080", times.0),
                        ("The gateway listens on port 9090", times.1),
                    ]
                ),
                [0, 1]
            );
        }
    }

    #[test]
    fn a_short_or_minor_shared_opening_is_not_a_restatement() {
        assert_eq!(
            order(
                "What did we decide about storage?",
                &[
                    ("We decided storage", Some(1)),
                    (
                        "We decided to move every storage bucket to the north",
                        Some(2)
                    ),
                ]
            ),
            [0, 1]
        );
        assert_eq!(
            order(
                "What happened in the review?",
                &[
                    ("In the review Ana asked for a smaller change set", Some(1)),
                    (
                        "In the review Luis found two missing tests and a leak",
                        Some(2)
                    ),
                ]
            ),
            [0, 1]
        );
    }

    /// Through the whole ask, with the clock where a store keeps it: on the
    /// edge that holds the entry, not on the candidate its text makes.
    #[test]
    fn an_ask_cites_the_later_statement_first() {
        let node = |id: &str, kind: &str, summary: &str| {
            BundleNode::new(id, kind, id, summary, "ACTIVE", Vec::new(), BTreeMap::new())
        };
        let entry = |target: &str, sequence: u32, at: &str| {
            BundleRelationship::new(
                "timeline:main",
                target,
                "contains_entry",
                RelationExplanation::new(RelationSemanticClass::Structural)
                    .with_dimension("timeline")
                    .with_scope_id("timeline:main")
                    .with_sequence(sequence)
                    .with_occurred_at(at),
            )
        };
        let bundle = KmpBundle::new(
            CaseId::new("project:kmp").expect("case id"),
            Role::new("answerer").expect("role"),
            node("project:kmp", "memory_anchor", "KMP memory"),
            vec![
                node("timeline:main", "memory_dimension", "Timeline"),
                node("fact:a", "fact", "The gateway listens on port 8080."),
                node("fact:b", "fact", "The gateway listens on port 9090."),
            ],
            vec![
                entry("fact:a", 1, "2026-09-01T10:00:00Z"),
                entry("fact:b", 2, "2026-09-02T10:00:00Z"),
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
        let response = crate::v1beta1::ask_response_from_result(
            PORT,
            None,
            MemoryAnswerPolicy::BestEffort,
            None,
            result,
            &LexicalBridge::none(),
            &TemporalSelection::Frontier,
        )
        .expect("an answer");
        let order = response
            .proof
            .expect("proof")
            .evidence
            .into_iter()
            .map(|item| item.id)
            .collect::<Vec<_>>();
        assert_eq!(order, ["entry:fact:b", "entry:fact:a"]);
    }
}
