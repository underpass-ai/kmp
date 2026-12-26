use std::collections::BTreeMap;

use super::counted_text::CountedText;
use super::term_counts::TermCounts;

/// Okapi BM25 over the candidates of one question.
///
/// The ranker used to count how many distinct concepts a candidate shared
/// with the question, unweighted. Matching `valkey` scored exactly what
/// matching `store` scored, a candidate that said a word four times scored
/// what one that said it once scored, and a long entry beat a short one for
/// having more surface to hit. BM25 is the thirty-year-old answer to all
/// three: rare terms weigh more, repetition saturates, and length is
/// normalized away.
///
/// The collection is this question's own candidates, not a global corpus.
/// That is deliberate: inside an about whose every entry mentions deploys,
/// `deploy` genuinely carries no information, and an IDF measured here says
/// so. The weights move as memory grows; reuse therefore belongs to one
/// revision and exactly the same admitted collection.
#[derive(Debug, Default)]
pub(super) struct LexicalField {
    documents: usize,
    document_frequency: BTreeMap<String, usize>,
    average_length: f64,
}

/// Standard Okapi parameters. `k1` sets how fast repetition saturates and `b`
/// how hard length is normalized; these are the values the literature settled
/// on, and nothing here is tuned against a benchmark that does not exist yet.
const K1: f64 = 1.2;
const B: f64 = 0.75;

/// Ordering runs on tenths of a BM25 point.
///
/// Fine enough that a clearly better text match wins on its own, coarse
/// enough that two candidates the question cannot separate fall through to
/// the typed relation and the clock instead of being decided by float noise.
const SCORE_SCALE: f64 = 10.0;

impl LexicalField {
    pub(super) fn retained_bytes(&self) -> usize {
        self.document_frequency
            .keys()
            .map(|term| 128 + term.capacity())
            .sum()
    }

    /// Builds the field statistics from every candidate's term counts.
    pub(super) fn build<'a>(documents: impl IntoIterator<Item = &'a TermCounts>) -> Self {
        let mut document_frequency = BTreeMap::<String, usize>::new();
        let mut total_length = 0usize;
        let mut count = 0usize;
        for document in documents {
            count += 1;
            total_length += document.length();
            for term in document.terms() {
                *document_frequency.entry(term.clone()).or_default() += 1;
            }
        }
        Self {
            documents: count,
            document_frequency,
            average_length: if count == 0 {
                0.0
            } else {
                total_length as f64 / count as f64
            },
        }
    }

    /// The field as the lexical sidecar measured it over the whole about
    /// (DESIGN L6, P13): N, Σ length and df of the terms an ask can meet.
    /// The average is the same division [`Self::build`] makes, so equal
    /// integers give equal scores to the bit.
    pub(super) fn from_stats(
        documents: u64,
        total_length: i64,
        document_frequency: &BTreeMap<String, u64>,
    ) -> Self {
        let count = documents as usize;
        let total_length = total_length.max(0) as usize;
        Self {
            documents: count,
            document_frequency: document_frequency
                .iter()
                .filter(|(_, frequency)| **frequency > 0)
                .map(|(term, frequency)| (term.clone(), *frequency as usize))
                .collect(),
            average_length: if count == 0 {
                0.0
            } else {
                total_length as f64 / count as f64
            },
        }
    }

    /// How many candidates the field was measured over.
    pub(super) fn documents(&self) -> usize {
        self.documents
    }

    /// How many of this question's candidates carry a term. A whole
    /// identifier is a term of its own, so this is also how many candidates
    /// name an anchor such as `c6.24` exactly.
    pub(super) fn document_frequency(&self, term: &str) -> usize {
        self.document_frequency.get(term).copied().unwrap_or(0)
    }

    /// How much one concept tells us, by the smoothed probabilistic IDF that
    /// keeps every weight positive.
    pub(super) fn inverse_document_frequency(&self, term: &str) -> f64 {
        let documents = self.documents as f64;
        let frequency = self.document_frequency(term) as f64;
        (1.0 + (documents - frequency + 0.5) / (frequency + 0.5)).ln()
    }

    /// The BM25 score of one candidate against one question, every term
    /// weighing the same. Retrieval always weighs them, so only the tests of
    /// the formula itself ask for the plain form.
    #[cfg(test)]
    pub(super) fn score(&self, question: &TermCounts, document: &TermCounts) -> f64 {
        self.score_weighted(
            &question.terms().map(|term| (term.clone(), 1.0)).collect(),
            document,
        )
    }

    /// The same, where a term may count for less than a whole one.
    ///
    /// A word the reader wrote weighs one. A word this memory associates with
    /// it weighs a fraction, so an expansion can lift a candidate the question
    /// nearly reached and can never outvote the words actually typed.
    pub(super) fn score_weighted<D: CountedText + ?Sized>(
        &self,
        weights: &BTreeMap<String, f64>,
        document: &D,
    ) -> f64 {
        if self.documents == 0 || self.average_length <= 0.0 {
            return 0.0;
        }
        let length_ratio = document.length() as f64 / self.average_length;
        weights
            .iter()
            .map(|(term, weight)| {
                let frequency = document.count(term) as f64;
                if frequency == 0.0 {
                    return 0.0;
                }
                let saturation =
                    frequency * (K1 + 1.0) / (frequency + K1 * (1.0 - B + B * length_ratio));
                weight * self.inverse_document_frequency(term) * saturation
            })
            .sum()
    }

    /// [`Self::score_weighted`] of a document read with its neighbours: a
    /// term counts as said when the document says it or, for `share` of it,
    /// a neighbour does (a noisy or), so what both say is not counted twice.
    pub(super) fn score_covered(
        &self,
        weights: &BTreeMap<String, f64>,
        document: &TermCounts,
        neighbours: &[&TermCounts],
        share: f64,
    ) -> f64 {
        if self.documents == 0 || self.average_length <= 0.0 {
            return 0.0;
        }
        let said = |counts: &TermCounts, term: &str| {
            let frequency = counts.count(term) as f64;
            let length_ratio = counts.length() as f64 / self.average_length;
            frequency / (frequency + K1 * (1.0 - B + B * length_ratio))
        };
        weights
            .iter()
            .map(|(term, weight)| {
                let unsaid = neighbours
                    .iter()
                    .fold(1.0 - said(document, term), |unsaid, neighbour| {
                        unsaid * (1.0 - share * said(neighbour, term))
                    });
                weight * self.inverse_document_frequency(term) * (K1 + 1.0) * (1.0 - unsaid)
            })
            .sum()
    }

    /// The score of a text of another size than this field's documents, its
    /// length left out: repetition saturates and rare terms weigh more.
    pub(super) fn score_unmeasured(
        &self,
        weights: &BTreeMap<String, f64>,
        text: &TermCounts,
    ) -> f64 {
        weights
            .iter()
            .map(|(term, weight)| {
                let frequency = text.count(term) as f64;
                weight * self.inverse_document_frequency(term) * frequency * (K1 + 1.0)
                    / (frequency + K1)
            })
            .sum()
    }

    /// What one occurrence is worth in a document of this length.
    ///
    /// Length normalization belongs to how well a candidate answers, not to
    /// whether it may answer at all. A floor fixed at the average length
    /// refuses a longer-than-average candidate that matches exactly the
    /// concept the floor is made of — which is a cliff again, wearing the
    /// units of the thing meant to remove one.
    pub(super) fn single_occurrence_factor<D: CountedText + ?Sized>(&self, document: &D) -> f64 {
        if self.documents == 0 || self.average_length <= 0.0 {
            return 1.0;
        }
        let length_ratio = document.length() as f64 / self.average_length;
        (K1 + 1.0) / (1.0 + K1 * (1.0 - B + B * length_ratio))
    }

    /// What a candidate must earn to be answering the question at all.
    ///
    /// The old floor counted words: one shared concept for a short question,
    /// two for a longer one. That is a rule about question length pretending
    /// to be a rule about relevance, and it is what discarded — unscored —
    /// the candidate that matched the single word actually identifying the
    /// subject.
    ///
    /// The floor is the median informativeness of the question's concepts, met
    /// at one occurrence in an average-length candidate. Matching one rare
    /// word clears it; matching only words every candidate uses does not.
    ///
    /// Two details keep it from becoming a new cliff. Concepts nothing in the
    /// collection carries are left out: no candidate can ever earn them, so
    /// letting them raise the bar would refuse everyone. And the middle is
    /// taken rather than the mean, because one very rare word in an otherwise
    /// ordinary question would drag a mean up until only that word mattered —
    /// an AND on a single term wearing a threshold's clothes.
    pub(super) fn eligibility_floor(&self, question: &TermCounts) -> f64 {
        if self.documents == 0 {
            return 0.0;
        }
        let mut weights = question
            .terms()
            .filter(|term| self.document_frequency.contains_key(term.as_str()))
            .map(|term| self.inverse_document_frequency(term))
            .collect::<Vec<_>>();
        if weights.is_empty() {
            return 0.0;
        }
        weights.sort_by(|left, right| left.partial_cmp(right).unwrap_or(std::cmp::Ordering::Equal));
        let middle = weights.len() / 2;
        if weights.len() % 2 == 0 {
            (weights[middle - 1] + weights[middle]) / 2.0
        } else {
            weights[middle]
        }
    }
}

/// Quantizes a score for ordering, so comparison is exact and reproducible
/// rather than a float comparison that could panic on a value that cannot
/// occur but is not forbidden by the type.
pub(super) fn ranked_score(score: f64) -> i64 {
    if !score.is_finite() {
        return 0;
    }
    (score * SCORE_SCALE).round() as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn counts(terms: &[&str]) -> TermCounts {
        terms.iter().map(|term| (*term).to_string()).collect()
    }

    #[test]
    fn a_rare_concept_weighs_more_than_a_common_one() {
        let documents = [
            counts(&["store", "valkey"]),
            counts(&["store", "sqlite"]),
            counts(&["store", "redb"]),
            counts(&["store", "backup"]),
        ];
        let field = LexicalField::build(documents.iter());

        assert!(
            field.inverse_document_frequency("valkey") > field.inverse_document_frequency("store")
        );
    }

    #[test]
    fn matching_the_rare_concept_outscores_matching_the_common_one() {
        let documents = [
            counts(&["store", "valkey"]),
            counts(&["store", "sqlite"]),
            counts(&["store", "redb"]),
            counts(&["store", "backup"]),
        ];
        let field = LexicalField::build(documents.iter());
        let question = counts(&["store", "valkey"]);

        assert!(field.score(&question, &documents[0]) > field.score(&question, &documents[1]));
    }

    #[test]
    fn repetition_saturates_instead_of_accumulating() {
        let once = counts(&["valkey", "store"]);
        let many = counts(&["valkey", "valkey", "valkey", "valkey", "store"]);
        let field = LexicalField::build([&once, &many]);
        let question = counts(&["valkey"]);

        let single = field.score(&question, &once);
        let repeated = field.score(&question, &many);
        assert!(repeated > single);
        assert!(
            repeated < single * 4.0,
            "four occurrences must not score four times one"
        );
    }

    #[test]
    fn length_does_not_buy_relevance() {
        let short = counts(&["valkey", "store"]);
        let padded = counts(&[
            "valkey", "store", "note", "meeting", "agenda", "calendar", "invite", "room",
        ]);
        let field = LexicalField::build([&short, &padded]);
        let question = counts(&["valkey"]);

        assert!(
            field.score(&question, &short) > field.score(&question, &padded),
            "the longer candidate must not win for having more surface"
        );
    }

    #[test]
    fn one_rare_match_clears_the_floor_that_one_common_match_does_not() {
        let documents = [
            counts(&["store", "valkey"]),
            counts(&["store", "sqlite"]),
            counts(&["store", "sqlite"]),
            counts(&["store", "backup"]),
            counts(&["store", "snapshot"]),
        ];
        let field = LexicalField::build(documents.iter());
        // Three concepts, so the rule this replaces demanded two shared words
        // and would have discarded the rare single match unscored.
        let question = counts(&["store", "valkey", "sqlite"]);
        let floor = field.eligibility_floor(&question);

        assert!(field.score(&question, &counts(&["valkey", "note"])) >= floor);
        assert!(field.score(&question, &counts(&["store", "note"])) < floor);
    }

    /// A word nobody wrote cannot be part of what everyone must earn.
    #[test]
    fn a_concept_absent_from_the_collection_does_not_raise_the_bar() {
        let documents = [counts(&["store", "valkey"]), counts(&["store", "sqlite"])];
        let field = LexicalField::build(documents.iter());

        let grounded = counts(&["store", "valkey"]);
        let with_absent_word = counts(&["store", "valkey", "kubernetes"]);

        assert_eq!(
            field.eligibility_floor(&grounded),
            field.eligibility_floor(&with_absent_word)
        );
    }

    /// The floor has to speak the same units as the score it is compared
    /// against, or length normalization turns into a membership rule.
    #[test]
    fn the_floor_follows_the_length_of_what_it_judges() {
        let short = counts(&["valkey", "store"]);
        let long = counts(&[
            "valkey", "store", "note", "meeting", "agenda", "calendar", "invite", "room",
        ]);
        let field = LexicalField::build([&short, &long]);
        let question = counts(&["valkey"]);
        let floor = field.eligibility_floor(&question);

        assert!(field.single_occurrence_factor(&long) < field.single_occurrence_factor(&short));
        assert!(
            field.score(&question, &long) < floor,
            "the fixture must exercise the case a fixed floor refuses"
        );
        assert!(field.score(&question, &long) >= floor * field.single_occurrence_factor(&long));
    }

    #[test]
    fn an_empty_collection_scores_nothing_and_refuses_no_one() {
        let field = LexicalField::build(std::iter::empty());

        assert_eq!(field.score(&counts(&["valkey"]), &counts(&["valkey"])), 0.0);
        assert_eq!(field.eligibility_floor(&counts(&[])), 0.0);
        assert_eq!(field.eligibility_floor(&counts(&["valkey"])), 0.0);
    }

    #[test]
    fn ordering_runs_on_tenths_and_survives_a_value_that_cannot_occur() {
        assert_eq!(ranked_score(1.24), 12);
        assert_eq!(ranked_score(1.26), 13);
        assert_eq!(ranked_score(f64::NAN), 0);
    }
}
