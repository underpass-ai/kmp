use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use super::answer_candidate::AnswerCandidate;
use super::answer_selection::answer_context_refs;
use super::lexical_field::{LexicalField, ranked_score};
use super::lexicon::Lexicon;
use super::stretch_directory::StretchDirectory;
use super::term_counts::TermCounts;

/// How much of a neighbour's word counts as said by a short memory.
const NEIGHBOUR: f64 = 0.2;

/// How much of a word in the reason of a link counts as said by the memories
/// it joins. A reason was written about them; a neighbour only came next.
const REASON: f64 = 0.8;

/// How much the whole stretch adds to a short memory.
const STRETCH: f64 = 0.5;

/// The length, in informative words, at which a memory leans on what
/// surrounds it half as much as the shortest does.
const HALF_LEAN: f64 = 200.0;

/// The stretch a candidate stands in, and its position there.
type Place = (Arc<Vec<String>>, usize);

/// Reads the best candidates again with what surrounds them.
///
/// A turn of a conversation, or a step of a run, often answers in words the
/// question does not use, because the turn before it said them. Each of the
/// candidates is weighed by what it and the entries right before and after it
/// say together, by the reasons written on its links, and by its stretch as a
/// whole ([`StretchDirectory`]). A long memory says what it is about itself
/// and leans on them less.
///
/// It orders candidates the question already reached and admits none, so what
/// is answered and what is UNKNOWN do not move.
pub(super) struct Surroundings<'a> {
    pub(super) stretches: &'a dyn StretchDirectory,
    pub(super) lexicon: &'a Lexicon,
    /// Whether memories are read with the alias terms they spell.
    pub(super) aliased: bool,
}

impl Surroundings<'_> {
    /// Orders `candidates` again; as they came when none stands in a stretch
    /// or has a link that says why.
    pub(super) fn order(&self, candidates: &mut [AnswerCandidate]) -> Result<(), String> {
        let (weights, content) = self.lexicon.content_reading();
        let mut places = Vec::with_capacity(candidates.len());
        for candidate in candidates.iter() {
            places.push(self.place(candidate)?);
        }
        let reasoned = candidates.iter().any(|held| !held.reasons.is_empty());
        if !reasoned && places.iter().all(Option::is_none) {
            return Ok(());
        }
        let mut whole = BTreeMap::<Vec<String>, f64>::new();
        for (candidate, place) in candidates.iter_mut().zip(places) {
            let own = &candidate.words;
            let lean = HALF_LEAN / (HALF_LEAN + own.length() as f64);
            let mut neighbours = Vec::new();
            let mut around = 0.0;
            if let Some((stretch, at)) = place {
                for near in [at.checked_sub(1), at.checked_add(1)].into_iter().flatten() {
                    if let Some(entry) = stretch.get(near) {
                        neighbours.extend(self.stretches.words(entry, self.aliased)?);
                    }
                }
                around = match whole.get(stretch.as_ref()) {
                    Some(score) => *score,
                    None => {
                        let score = self.whole(&stretch, weights, content)?;
                        whole.insert(stretch.to_vec(), score);
                        score
                    }
                };
            }
            let beside = neighbours
                .iter()
                .map(|words| (words.counts(), NEIGHBOUR * lean))
                .chain(candidate.reasons.iter().map(|said| (said, REASON * lean)))
                .collect::<Vec<_>>();
            let score = content.score_covered(weights, own, &beside) + STRETCH * lean * around;
            // The words read here already say how much of the question a
            // memory covers; counting its concepts first would undo them.
            candidate.relevance.content_focus_matches = 0;
            candidate.relevance.content_score = ranked_score(score);
        }
        candidates.sort_by(AnswerCandidate::best_first);
        Ok(())
    }

    /// The stretch a candidate stands in and its position there.
    fn place(&self, candidate: &AnswerCandidate) -> Result<Option<Place>, String> {
        for entry in answer_context_refs(&candidate.item) {
            if let Some(stretch) = self.stretches.stretch(&entry)?
                && let Some(at) = stretch.iter().position(|held| *held == entry)
            {
                return Ok(Some((stretch, at)));
            }
        }
        Ok(None)
    }

    /// What the entries of a stretch say of the question, read as one text.
    fn whole(
        &self,
        stretch: &[String],
        weights: &BTreeMap<String, f64>,
        content: &LexicalField,
    ) -> Result<f64, String> {
        let mut joined = BTreeMap::<String, u32>::new();
        for entry in stretch.iter().collect::<BTreeSet<_>>() {
            let Some(words) = self.stretches.words(entry, self.aliased)? else {
                continue;
            };
            for term in weights.keys() {
                let count = words.counts().count(term);
                if count > 0 {
                    *joined.entry(term.clone()).or_default() += count;
                }
            }
        }
        Ok(content.score_unmeasured(weights, &TermCounts::from_counts(joined, 0)))
    }
}

#[cfg(test)]
#[path = "surroundings_tests.rs"]
mod tests;
