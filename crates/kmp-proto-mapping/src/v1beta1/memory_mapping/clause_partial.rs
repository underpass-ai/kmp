use kmp_proto::v1beta1::{AnswerStatus, MemoryEvidence, UnknownReason};

use super::answer_ranker::{ANSWER_CORE_LIMIT, AnswerEvidenceRanker};
use super::gate_verdict::GateVerdict;
use super::question_contract::QuestionContract;

/// PARTIAL for a compound question no identifier decides (#955).
///
/// A question that names an identifier is read by the anchored gate, which
/// answers part of an enumeration and names the rest: `Which team owns
/// svc-137, and is any older owner marked replaced?` cites the owner and
/// says `older`, `marked` and `replaced` were not found. The same question
/// in plain words (`What is the staging database host, and is any older
/// value marked replaced?`) is ranked by the ⌈2/3⌉ rule, which now admits a
/// memory that answers its leading clause ([`super::leading_clause`]). What
/// that memory cites is the answer to the clause, not to the question, so
/// the answer says so: when the cited memories leave a concept the question
/// asked after the clause unstated, the reading is PARTIAL and every
/// concept of the subject no cited memory states is named, in the reader's
/// words.
///
/// Half an answer is an answer only when half of it was found, in the
/// memories' own words: a core that states none of the subject decides
/// nothing here, and the reading stays as the ⌈2/3⌉ rule left it.
pub(super) struct ClausePartial<'a> {
    contract: &'a QuestionContract,
    ranker: &'a AnswerEvidenceRanker<'a>,
}

impl<'a> ClausePartial<'a> {
    pub(super) fn new(
        contract: &'a QuestionContract,
        ranker: &'a AnswerEvidenceRanker<'a>,
    ) -> Self {
        Self { contract, ranker }
    }

    /// The verdict over the answer core the ⌈2/3⌉ rule cited, in rank order,
    /// or `None` when the question has no leading clause or the core states
    /// all it asked after it.
    pub(super) fn decide(&self, core: &[MemoryEvidence]) -> Option<GateVerdict> {
        let clause = self.contract.leading_clause()?;
        let cited = &core[..core.len().min(ANSWER_CORE_LIMIT)];
        if cited.is_empty() {
            return None;
        }
        let stated = |key: &str| {
            cited
                .iter()
                .any(|item| self.ranker.memory_states(item, key))
        };
        if clause.rest().iter().all(|concept| stated(&concept.key)) {
            return None;
        }
        let subject = self.contract.subject();
        if !subject.iter().any(|concept| stated(&concept.key)) {
            return None;
        }
        let missing = subject
            .iter()
            .filter(|concept| !stated(&concept.key))
            .map(|concept| concept.written.clone())
            .collect();
        Some(GateVerdict {
            status: AnswerStatus::Partial,
            reason: UnknownReason::Unspecified,
            core: cited.iter().map(|item| item.id.clone()).collect(),
            missing,
            translated: false,
        })
    }
}
