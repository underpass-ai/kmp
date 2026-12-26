use kmp_application::MemoryAnswerPolicy;

use kmp_proto::v1beta1::MemoryEvidence;

use super::answer_candidate::AnswerCandidate;
use super::answer_ranker::ANSWER_CORE_LIMIT;

/// The length, in characters, under which every memory costs a page the same.
const SHORT: usize = 320;

/// Added to a memory's place before its length weighs it, so the first places
/// do not stand out of reach of the ones right after them.
const PLACES: usize = 3;

/// How `best_effort` reads a question.
///
/// The caller asked for the nearest memories rather than for an answer or
/// UNKNOWN, and will read as many as its budget holds. So nothing that says a
/// word of the question is held back, and what is not cited is ordered by what
/// it is worth for the room it takes: between two memories ranked close, the
/// short one comes first, since several of them fit where one long one does.
pub(super) struct OpenReading;

impl OpenReading {
    pub(super) fn applies(policy: MemoryAnswerPolicy) -> bool {
        matches!(policy, MemoryAnswerPolicy::BestEffort)
    }

    /// The head with its cited memories where they were and the others by
    /// place and length together.
    pub(super) fn order(head: Vec<AnswerCandidate>) -> Vec<AnswerCandidate> {
        Self::by_room(head, |candidate| candidate.item.text.chars().count())
    }

    /// The same order over what several channels were fused into. Fusion reads
    /// places, so it would undo an order by room taken before it.
    pub(super) fn order_fused(evidence: Vec<MemoryEvidence>) -> Vec<MemoryEvidence> {
        Self::by_room(evidence, |item| item.text.chars().count())
    }

    fn by_room<T>(mut head: Vec<T>, length: impl Fn(&T) -> usize) -> Vec<T> {
        let mut rest = head
            .split_off(head.len().min(ANSWER_CORE_LIMIT))
            .into_iter()
            .enumerate()
            .map(|(place, held)| {
                let place = place + ANSWER_CORE_LIMIT + PLACES;
                (place.saturating_mul(length(&held).max(SHORT)), held)
            })
            .collect::<Vec<_>>();
        rest.sort_by_key(|(room, _)| *room);
        head.extend(rest.into_iter().map(|(_, held)| held));
        head
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cited_stay_and_a_short_memory_passes_a_long_one_ranked_just_above() {
        // (name, length): the first five are cited, whatever they take.
        let head = vec![
            ("c1", 9_000),
            ("c2", 100),
            ("c3", 9_000),
            ("c4", 100),
            ("c5", 9_000),
            ("long", 1_300),
            ("short", 280),
            ("shorter", 40),
        ];
        let ordered = OpenReading::by_room(head, |(_, length)| *length)
            .into_iter()
            .map(|(name, _)| name)
            .collect::<Vec<_>>();
        assert_eq!(
            ordered,
            ["c1", "c2", "c3", "c4", "c5", "short", "shorter", "long"]
        );
    }

    #[test]
    fn room_is_weighed_on_what_the_channels_fuse_into() {
        let item = |id: &str, length: usize| MemoryEvidence {
            id: id.to_string(),
            text: "x".repeat(length),
            ..MemoryEvidence::default()
        };
        let lexical = vec![
            item("c1", 900),
            item("c2", 900),
            item("c3", 900),
            item("c4", 900),
            item("c5", 900),
            item("long", 2_000),
            item("short", 100),
        ];
        // The other channel agrees with the long one: fused, it leads again.
        let fused = super::super::hybrid_evidence::fuse_evidence(
            lexical,
            vec![vec![item("long", 2_000), item("short", 100)]],
        );
        assert_eq!(fused[5].id, "long");
        let ids = OpenReading::order_fused(fused)
            .into_iter()
            .map(|item| item.id)
            .collect::<Vec<_>>();
        assert_eq!(ids, ["c1", "c2", "c3", "c4", "c5", "short", "long"]);
    }

    #[test]
    fn a_long_memory_ranked_well_above_keeps_its_place() {
        let mut head = vec![(0, 400); 5];
        head.push((1, 1_300));
        head.extend((2..60).map(|place| (place, 300)));
        let ordered = OpenReading::by_room(head, |(_, length)| *length);
        let at = ordered
            .iter()
            .position(|(place, _)| *place == 1)
            .expect("it is kept");
        assert!((25..35).contains(&at), "{at}");
    }
}
