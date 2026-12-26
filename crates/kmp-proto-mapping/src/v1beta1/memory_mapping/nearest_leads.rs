use std::collections::BTreeSet;

use kmp_proto::v1beta1::MemoryEvidence;

use super::answer_candidate::AnswerCandidate;
use super::answer_candidate_terms::AnswerCandidateTerms;
use super::answer_recall_context::AnswerRecallContext;
use super::answer_selection::{REACHED_BY_NEAREST, mark_reached_by};
use super::lead_windows::LeadWindows;
use super::lexicon::Lexicon;
use super::question_intent::QuestionIntent;
use super::ranking_focus::RankingFocus;

/// How many memories stand in for an answer nothing gave.
pub(super) const MAX_NEAREST_LEADS: usize = 8;

/// How many of the nearest are read again with what surrounds them, to
/// choose the ones shown.
pub(super) const LEAD_WINDOW: usize = 64;

/// The longest text a lead may have. One item that cannot share a default
/// page with the packet's core makes every page spend its room on it, and a
/// lead is there to be read beside the others.
const MAX_LEAD_TEXT_BYTES: usize = 4096;

/// A candidate with the terms the ranker read it with.
type ReadCandidate = (MemoryEvidence, AnswerCandidateTerms);

/// The memories nearest a question nothing answered.
///
/// A strict policy refuses a memory that states too few of the question's
/// concepts, and when it refuses them all the reader was left with UNKNOWN
/// and nothing to go on, though the memory that settles the question is
/// often the best of the refused. These are the best of them, in the order
/// `best_effort` ranks them, marked `reached_by=nearest`: proof to read, never
/// the answer, so the status stays UNKNOWN. One too long to be read beside
/// the others ([`MAX_LEAD_TEXT_BYTES`]) is passed over. Superseded and expired memories
/// stay out as they do of any answer.
pub(super) struct NearestLeads<'a> {
    pub(super) context: &'a AnswerRecallContext,
    pub(super) question: &'a str,
    pub(super) question_terms: &'a BTreeSet<String>,
    /// The focus the strict policy required.
    pub(super) strict: &'a (BTreeSet<String>, usize),
    pub(super) facet_kinds: Option<&'a BTreeSet<String>>,
    pub(super) lexicon: &'a Lexicon,
    pub(super) intent: &'a QuestionIntent,
    /// Orders the best of them again ([`super::surroundings::Surroundings`]).
    pub(super) order: &'a dyn Fn(&mut [AnswerCandidate]),
    /// Where an indexed ask's top-k learns what they were chosen from.
    pub(super) windows: Option<&'a LeadWindows>,
}

impl NearestLeads<'_> {
    /// The memories nearest the question among `rejected`, best first.
    pub(super) fn read(&self, rejected: &[ReadCandidate]) -> Vec<MemoryEvidence> {
        let counted = (self.strict.0.clone(), 0);
        let mut near = Vec::new();
        for (item, terms) in rejected
            .iter()
            .filter(|(item, _)| item.text.len() <= MAX_LEAD_TEXT_BYTES)
        {
            let read = AnswerCandidate::eligible(
                item.clone(),
                terms.clone(),
                self.question_terms,
                RankingFocus {
                    strict: Some(&counted),
                    clause: None,
                    facet_kinds: self.facet_kinds,
                },
                self.lexicon,
                self.intent,
                self.context,
            );
            if let Ok(candidate) = read {
                near.push(candidate);
            }
        }
        near.sort_by(AnswerCandidate::best_first);
        near.truncate(LEAD_WINDOW);
        if let Some(windows) = self.windows {
            windows.record(near.iter().map(|candidate| candidate.item.id.clone()));
        }
        (self.order)(&mut near);
        near.into_iter()
            .map(|candidate| {
                mark_reached_by(
                    candidate.into_item(self.question, &self.context.morphology),
                    REACHED_BY_NEAREST,
                )
            })
            .collect()
    }
}
