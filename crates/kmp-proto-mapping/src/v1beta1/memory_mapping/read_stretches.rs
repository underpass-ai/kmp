use std::collections::BTreeMap;
use std::sync::Arc;

use kmp_proto::v1beta1::MemoryEvidence;

use super::answer_candidate_terms::AnswerCandidateTerms;
use super::bundle_stretches::BundleStretches;
use super::entry_words::EntryWords;
use super::stretch_directory::StretchDirectory;
use super::term_counts::TermCounts;

/// The stretches of an about whose every candidate the ask read.
pub(super) struct ReadStretches<'a> {
    stretches: &'a BundleStretches,
    words: BTreeMap<String, Arc<EntryWords>>,
}

impl<'a> ReadStretches<'a> {
    /// Keeps, of each entry in a stretch, how often it says what the question
    /// weighs: nothing else is read of it.
    pub(super) fn read(
        stretches: &'a BundleStretches,
        weights: &BTreeMap<String, f64>,
        prepared: &[(MemoryEvidence, AnswerCandidateTerms)],
    ) -> Self {
        let mut words = BTreeMap::new();
        if stretches.is_empty() {
            return Self { stretches, words };
        }
        // An entry's own text stands for it; its detail when it has none.
        for prefix in ["entry:", "detail:"] {
            for (item, terms) in prepared {
                let Some(entry) = item.id.strip_prefix(prefix) else {
                    continue;
                };
                if stretches.of(entry).is_some() && !words.contains_key(entry) {
                    let counts = &terms.content_counts;
                    let asked = weights
                        .keys()
                        .map(|term| (term, counts.count(term)))
                        .filter(|(_, count)| *count > 0)
                        .map(|(term, count)| (term.clone(), count))
                        .collect();
                    let counts = TermCounts::from_counts(asked, counts.length());
                    words.insert(entry.to_string(), Arc::new(EntryWords::new(counts)));
                }
            }
        }
        Self { stretches, words }
    }
}

impl StretchDirectory for ReadStretches<'_> {
    fn stretch(&self, entry: &str) -> Result<Option<Arc<Vec<String>>>, String> {
        Ok(self.stretches.of(entry).cloned())
    }

    /// The candidates were read as the ask reads them, aliased or not.
    fn words(&self, entry: &str, _aliased: bool) -> Result<Option<Arc<EntryWords>>, String> {
        Ok(self.words.get(entry).cloned())
    }
}
