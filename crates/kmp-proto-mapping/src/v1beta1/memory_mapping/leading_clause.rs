use std::collections::BTreeSet;

use super::subject_concept::SubjectConcept;

/// What a compound question asks first, read apart from what it asks after
/// it (#955).
///
/// `What is the staging database host, and is any older value marked
/// replaced?` asks two things. The ⌈2/3⌉ rule counted the concepts of both
/// against one memory, so a memory that states the whole of the first came
/// back UNKNOWN for not also stating the second, while the first asked alone
/// was answered. The leading clause is what the question asks before a
/// comma or a coordination that opens a clause of its own (`, and is`,
/// `and who`, `, I need`); a list (`retry and backoff policy`) opens none.
///
/// It exists only when the question opens as a question or a request does,
/// the clause carries two concepts at least and the rest of the question
/// asks one more: a one-word clause (`the host, and who changed it?`) is
/// not a subject a memory can be found by, and a framing phrase (`In the
/// staging database, what is the retry policy?`) is not what is asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct LeadingClause {
    /// The clause's focus as a strict policy reads a question, and how many
    /// of its concepts a memory must answer: ⌈2/3⌉, the bar of the clause
    /// asked alone.
    focus: (BTreeSet<String>, usize),
    /// The clause's concepts, in the reader's words, in the order it asks
    /// them.
    lead: Vec<SubjectConcept>,
    /// The concepts the question asks only after the clause, in the same
    /// form.
    rest: Vec<SubjectConcept>,
}

impl LeadingClause {
    pub(super) fn new(
        focus: (BTreeSet<String>, usize),
        lead: Vec<SubjectConcept>,
        rest: Vec<SubjectConcept>,
    ) -> Self {
        Self { focus, lead, rest }
    }

    /// The focus concepts of the clause and how many a memory must answer.
    pub(super) fn focus(&self) -> &(BTreeSet<String>, usize) {
        &self.focus
    }

    /// What the clause asks.
    pub(super) fn lead(&self) -> &[SubjectConcept] {
        &self.lead
    }

    /// What the question asks after the clause.
    pub(super) fn rest(&self) -> &[SubjectConcept] {
        &self.rest
    }
}
