use std::collections::{BTreeMap, BTreeSet};

use kmp_domain::{BundleRelationship, RelationExplanation};

use super::relation_clock::present_of;
use super::scalars::timestamp_from_sort_or_rfc3339;

type Instant = (i64, i32);

/// When a replacement was declared: the instant it was observed, or the best
/// other clock it carries, then the instant it was recorded.
type Declared = (Option<Instant>, Option<Instant>);

/// Which memories a set of `supersedes` relations leaves replaced.
///
/// Each relation retires its target. When a decision is taken back — SQLite
/// replaces Postgres, and later Postgres replaces SQLite — the relations form
/// a ring in which every memory is somebody's target, and reading each on its
/// own retires them all: the store then answers UNKNOWN about a decision it
/// holds. Inside a ring the last replacement declared is the one in force, so
/// its source stands. If the clocks cannot tell which was last, the sources
/// that tie stay visible: a ring must never hide every memory in it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct SupersessionOrder {
    superseded: BTreeSet<String>,
    reinstated: BTreeSet<String>,
}

impl SupersessionOrder {
    pub(super) fn read<'a>(relationships: impl Iterator<Item = &'a BundleRelationship>) -> Self {
        let edges = relationships
            .filter(|relationship| relationship.relationship_type() == "supersedes")
            .map(|relationship| {
                (
                    relationship.source_node_id(),
                    relationship.target_node_id(),
                    declared(relationship.explanation()),
                )
            })
            .collect::<Vec<_>>();
        let mut superseded = edges
            .iter()
            .map(|(_, target, _)| target.to_string())
            .collect::<BTreeSet<_>>();
        let mut reinstated = BTreeSet::new();
        for ring in rings(&edges) {
            let inside = edges
                .iter()
                .filter(|(source, target, _)| ring.contains(source) && ring.contains(target));
            let last = inside.clone().map(|(_, _, declared)| *declared).max();
            for (source, _, _) in inside.filter(|(_, _, declared)| Some(*declared) == last) {
                let replaced_from_outside = edges
                    .iter()
                    .any(|(other, target, _)| target == source && !ring.contains(other));
                if !replaced_from_outside {
                    superseded.remove(*source);
                    reinstated.insert(source.to_string());
                }
            }
        }
        Self {
            superseded,
            reinstated,
        }
    }

    /// The memories that no longer stand.
    pub(super) fn superseded(&self) -> &BTreeSet<String> {
        &self.superseded
    }

    /// The memories some relation once replaced and a later one brought back.
    pub(super) fn reinstated(&self) -> &BTreeSet<String> {
        &self.reinstated
    }
}

fn declared(explanation: &RelationExplanation) -> Declared {
    let ingested = instant(explanation.ingested_at());
    let observed = instant(explanation.observed_at())
        .or_else(|| instant(explanation.occurred_at()))
        .or_else(|| present_of(explanation));
    (observed, ingested)
}

fn instant(value: Option<&str>) -> Option<Instant> {
    timestamp_from_sort_or_rfc3339(value).map(|time| (time.seconds, time.nanos))
}

/// The groups of memories that replace one another in a ring. Chains, which
/// are nearly every supersession, are trimmed from both ends first and cost
/// one pass per link; only what is left is walked.
fn rings<'a>(edges: &[(&'a str, &'a str, Declared)]) -> Vec<BTreeSet<&'a str>> {
    let mut next = BTreeMap::<&str, BTreeSet<&str>>::new();
    let mut previous = BTreeMap::<&str, BTreeSet<&str>>::new();
    for (source, target, _) in edges {
        next.entry(source).or_default().insert(target);
        previous.entry(target).or_default().insert(source);
    }
    trim(&mut next, &mut previous);
    trim(&mut previous, &mut next);

    let mut placed = BTreeSet::new();
    let mut found = Vec::new();
    for start in next.keys().copied() {
        if placed.contains(start) {
            continue;
        }
        let ring = reach(start, &next)
            .intersection(&reach(start, &previous))
            .copied()
            .collect::<BTreeSet<_>>();
        placed.extend(ring.iter().copied());
        if !ring.is_empty() {
            found.push(ring);
        }
    }
    found
}

/// Drops from `onward` every node nothing reaches, and what that leaves
/// unreached in turn. `back` is the same graph read the other way.
fn trim<'a>(
    onward: &mut BTreeMap<&'a str, BTreeSet<&'a str>>,
    back: &mut BTreeMap<&'a str, BTreeSet<&'a str>>,
) {
    let mut ends = onward
        .keys()
        .copied()
        .filter(|node| !back.contains_key(node))
        .collect::<Vec<_>>();
    while let Some(end) = ends.pop() {
        for target in onward.remove(end).unwrap_or_default() {
            let Some(sources) = back.get_mut(target) else {
                continue;
            };
            sources.remove(end);
            if sources.is_empty() {
                back.remove(target);
                if onward.contains_key(target) {
                    ends.push(target);
                }
            }
        }
    }
}

/// Every node one or more steps from `start`; `start` itself only when a
/// ring leads back to it.
fn reach<'a>(start: &'a str, next: &BTreeMap<&'a str, BTreeSet<&'a str>>) -> BTreeSet<&'a str> {
    let mut reached = BTreeSet::new();
    let mut pending = vec![start];
    while let Some(node) = pending.pop() {
        for target in next.get(node).into_iter().flatten() {
            if reached.insert(*target) {
                pending.push(target);
            }
        }
    }
    reached
}

#[cfg(test)]
mod tests {
    use kmp_domain::RelationSemanticClass;

    use super::*;

    fn replaces(source: &str, target: &str, observed_at: Option<&str>) -> BundleRelationship {
        let explanation = RelationExplanation::new(RelationSemanticClass::Evidential)
            .with_optional_observed_at(observed_at.map(str::to_string));
        BundleRelationship::new(source, target, "supersedes", explanation)
    }

    fn superseded(edges: &[BundleRelationship]) -> Vec<String> {
        SupersessionOrder::read(edges.iter())
            .superseded()
            .iter()
            .cloned()
            .collect()
    }

    #[test]
    fn a_chain_leaves_only_its_last_link_standing_in_any_order() {
        // The first replacement is recorded after the second one: a chain
        // has one reading however its links were dated.
        let edges = [
            replaces("c", "b", Some("2026-02-01T00:00:00Z")),
            replaces("b", "a", Some("2026-03-01T00:00:00Z")),
        ];
        assert_eq!(superseded(&edges), ["a", "b"]);
        assert!(
            SupersessionOrder::read(edges.iter())
                .reinstated()
                .is_empty()
        );
    }

    #[test]
    fn a_decision_taken_back_stands_again() {
        let mut edges = vec![
            replaces("sqlite", "postgres", Some("2026-02-01T00:00:00Z")),
            replaces("postgres", "sqlite", Some("2026-03-01T00:00:00Z")),
        ];
        assert_eq!(superseded(&edges), ["sqlite"]);
        edges.reverse();
        assert_eq!(superseded(&edges), ["sqlite"]);
        assert_eq!(
            SupersessionOrder::read(edges.iter()).reinstated(),
            &BTreeSet::from(["postgres".to_string()])
        );
    }

    #[test]
    fn a_longer_way_round_returns_to_the_first() {
        let edges = [
            replaces("b", "a", Some("2026-02-01T00:00:00Z")),
            replaces("c", "b", Some("2026-03-01T00:00:00Z")),
            replaces("a", "c", Some("2026-04-01T00:00:00Z")),
        ];
        assert_eq!(superseded(&edges), ["b", "c"]);
    }

    #[test]
    fn a_replacement_from_outside_the_ring_retires_it_whole() {
        let edges = [
            replaces("b", "a", Some("2026-02-01T00:00:00Z")),
            replaces("a", "b", Some("2026-03-01T00:00:00Z")),
            replaces("z", "a", Some("2026-04-01T00:00:00Z")),
            replaces("a", "old", Some("2026-01-01T00:00:00Z")),
        ];
        let order = SupersessionOrder::read(edges.iter());
        assert_eq!(superseded(&edges), ["a", "b", "old"]);
        assert!(order.reinstated().is_empty());
    }

    #[test]
    fn a_ring_without_clocks_hides_nothing() {
        let edges = [replaces("a", "b", None), replaces("b", "a", None)];
        assert!(superseded(&edges).is_empty());
    }

    #[test]
    fn two_rings_joined_by_a_replacement_are_read_apart() {
        let edges = [
            replaces("a", "b", Some("2026-01-01T00:00:00Z")),
            replaces("b", "a", Some("2026-02-01T00:00:00Z")),
            replaces("c", "b", Some("2026-03-01T00:00:00Z")),
            replaces("c", "d", Some("2026-04-01T00:00:00Z")),
            replaces("d", "c", Some("2026-05-01T00:00:00Z")),
        ];
        assert_eq!(superseded(&edges), ["a", "b", "c"]);
    }
}
