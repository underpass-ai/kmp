use std::collections::BTreeSet;

use kmp_proto::v1beta1::MemoryEvidence;

use super::answer_ranker::AnswerEvidenceRanker;
use super::answer_selection::{
    answer_context_refs, mark_raised_by_name, mark_reached_by_name, was_reached_indirectly,
};
use super::indexed_names::IndexedNames;
use super::lexical_index_cache::LexicalIndexCache;
use super::lexical_index_identity::LexicalIndexIdentity;
use super::name_directory::NameDirectory;
use super::name_walk::NameWalk;
use super::ranked_evidence::RankedEvidence;

/// The matched memories the walk starts from.
const MATCHED: usize = 10;
/// The best matched memories no name displaces.
pub(super) const KEPT: usize = 2;
/// The entries names may bring in or bring forward.
const PLACED: usize = 8;
/// The entries considered for those places: some no longer stand.
pub(super) const CONSIDERED: usize = 16;

/// Puts what the question's names lead to behind the two memories its words
/// matched best ([`NameWalk`]), or, when they matched none, at the end of
/// the head.
///
/// An entry the ranking already holds is brought forward and stays what it
/// was: one the words matched can still be cited. An entry no word of the
/// question matched comes in marked `reached_by=name`, so it is proof and
/// never the answer. Every other candidate keeps its order, and none is
/// dropped.
pub(super) struct NamedEvidence<'a> {
    pub(super) question: &'a str,
    pub(super) ranker: &'a AnswerEvidenceRanker<'a>,
    /// Every candidate the selection admitted.
    pub(super) candidates: &'a [MemoryEvidence],
    /// Where the names of a snapshot read whole are kept.
    pub(super) cache: &'a LexicalIndexCache,
    pub(super) identity: Option<LexicalIndexIdentity>,
    /// The whole about's names, when the candidates are only those the
    /// lexical index reached.
    pub(super) indexed: Option<&'a IndexedNames>,
}

impl NamedEvidence<'_> {
    pub(super) fn place(&self, ranked: RankedEvidence) -> RankedEvidence {
        let matched = matched_entries(&ranked.evidence);
        let walked = match self.indexed {
            Some(indexed) => match indexed.directory() {
                Some(directory) => self.walk(directory, &matched),
                None => return ranked,
            },
            None => match self
                .cache
                .names(self.identity.as_ref(), self.question, self.candidates)
            {
                Some(names) => self.walk(names.as_ref(), &matched),
                None => return ranked,
            },
        };
        match walked {
            Ok(walked) if walked.is_empty() => ranked,
            Ok(walked) => self.placed(ranked, walked),
            Err(error) => {
                if let Some(indexed) = self.indexed {
                    indexed.fail(error);
                }
                ranked
            }
        }
    }

    fn walk(
        &self,
        directory: &dyn NameDirectory,
        matched: &[String],
    ) -> Result<Vec<(String, String)>, String> {
        NameWalk::new(directory).entries(self.question, matched)
    }

    fn placed(&self, ranked: RankedEvidence, walked: Vec<(String, String)>) -> RankedEvidence {
        let RankedEvidence {
            evidence, mut head, ..
        } = ranked;
        let kept = evidence
            .iter()
            .take(KEPT)
            .take_while(|item| !was_reached_indirectly(item))
            .count();
        // With nothing matched outright, what the older rescues brought
        // stands first, as it was.
        let kept = if kept == 0 { head } else { kept };
        let shown = evidence[..kept]
            .iter()
            .flat_map(answer_context_refs)
            .map(|entry| format!("entry:{entry}"))
            .collect::<BTreeSet<_>>();
        let walked = walked
            .into_iter()
            .filter(|(entry, _)| !shown.contains(entry))
            .take(CONSIDERED)
            .collect::<Vec<_>>();
        // Ask for everything missing at once: one more read brings it all.
        if let Some(indexed) = self.indexed {
            let held = walked
                .iter()
                .filter(|(entry, _)| indexed.holds(entry))
                .count();
            if held < walked.len() {
                return RankedEvidence {
                    evidence,
                    head,
                    ..RankedEvidence::default()
                };
            }
        }
        let mut rest = evidence.into_iter().map(Some).collect::<Vec<_>>();
        let mut placed = Vec::new();
        for (entry, name) in walked {
            if placed.len() == PLACED {
                break;
            }
            let at = rest
                .iter()
                .position(|item| item.as_ref().is_some_and(|item| item.id == entry));
            let item = match at {
                Some(at) => rest[at].take().map(|item| {
                    if at < head {
                        item
                    } else {
                        mark_raised_by_name(item, &name)
                    }
                }),
                None => self
                    .candidates
                    .iter()
                    .find(|item| item.id == entry && self.ranker.is_live(item))
                    .cloned()
                    .map(|item| mark_reached_by_name(item, &name)),
            };
            let Some(item) = item else { continue };
            placed.push((item, at.is_none_or(|at| at >= head)));
        }
        head += placed.iter().filter(|(_, joined)| *joined).count();
        let mut evidence = rest.drain(..kept).flatten().collect::<Vec<_>>();
        evidence.extend(placed.into_iter().map(|(item, _)| item));
        evidence.extend(rest.into_iter().flatten());
        RankedEvidence {
            evidence,
            head,
            ..RankedEvidence::default()
        }
    }
}

/// The entries behind the best matched memories, best first.
fn matched_entries(evidence: &[MemoryEvidence]) -> Vec<String> {
    let mut entries = Vec::new();
    for item in evidence
        .iter()
        .filter(|item| !was_reached_indirectly(item))
        .take(MATCHED)
    {
        for entry in answer_context_refs(item) {
            let entry = format!("entry:{entry}");
            if !entries.contains(&entry) {
                entries.push(entry);
            }
        }
    }
    entries
}
