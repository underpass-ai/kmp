//! A decision taken back: `a supersedes b` where `b` already replaced `a`.
//!
//! The projection marks the target of every `supersedes` as replaced and
//! nothing ever unmarked it, so a memory that came back into force kept
//! saying it had been replaced. The write that brings it back is where that
//! is known; it goes to the log as a change of its own, so a replay reaches
//! the same state and a kernel that does not know the change skips it.

use std::collections::BTreeSet;

use kmp_domain::MemoryRelationType;

use super::MemoryRelationData;
use crate::ApplicationError;
use crate::commands::UpdateContextChange;

/// The change kind that brings a replaced memory back into force.
pub(crate) const REINSTATEMENT_ENTITY_KIND: &str = "memory_reinstatement";

pub(super) const SUPERSEDES: &str = "supersedes";

pub(super) fn is_replacement(relation: &MemoryRelationData) -> bool {
    MemoryRelationType::new(&relation.rel).is_ok_and(|rel| rel.as_str() == SUPERSEDES)
}

/// One change per memory in `reinstated` that a relation of this write puts
/// back in force.
pub(super) fn reinstatement_changes(
    relations: &[MemoryRelationData],
    reinstated: &BTreeSet<String>,
) -> Result<Vec<UpdateContextChange>, ApplicationError> {
    relations
        .iter()
        .filter(|relation| is_replacement(relation) && reinstated.contains(&relation.source_ref))
        .map(|relation| {
            let payload = serde_json::json!({"ref": relation.source_ref});
            Ok(UpdateContextChange {
                operation: "UPSERT".to_string(),
                entity_kind: REINSTATEMENT_ENTITY_KIND.to_string(),
                entity_id: relation.source_ref.clone(),
                payload_json: payload.to_string(),
                reason: relation.why.clone().unwrap_or_default(),
                scopes: vec![relation.source_ref.clone()],
            })
        })
        .collect()
}
