use kmp_application::MemoryAnswerPolicy;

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
