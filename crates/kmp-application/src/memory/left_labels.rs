//! The labels an entry leaves when a write puts it down again.
//!
//! A `memories` record over a stored ref takes the entry's place: text,
//! coordinates, labels and metadata. The projection adds an edge per
//! coordinate the record carries, so a label it no longer names has to be
//! taken off, or the new text would stand at the old label's clocks — in a
//! past where nobody had written it yet. The removal goes to the log as the
//! change a relabel writes, so a replay reaches the same labels.

use std::collections::BTreeSet;

use kmp_domain::MemoryDimensionIdentity;

use super::relabel::RELABEL_ENTITY_KIND;
use super::{ExistingMemoryRefs, MemoryData, MemoryEntryData};
use crate::ApplicationError;
use crate::commands::UpdateContextChange;

const WHY: &str = "A later write of this memory does not carry this label.";

/// One change per entry of `memory` that is stored under labels the write
/// does not carry. `memory` is already normalized: its scopes are the ones
/// the projection stores.
pub(super) fn left_label_changes(
    memory: &MemoryData,
    existing: &ExistingMemoryRefs,
) -> Result<Vec<UpdateContextChange>, ApplicationError> {
    memory
        .entries
        .iter()
        .filter_map(|entry| {
            let left = left_scopes(entry, existing);
            (!left.is_empty()).then(|| change(entry, left))
        })
        .collect()
}

fn left_scopes(entry: &MemoryEntryData, existing: &ExistingMemoryRefs) -> Vec<String> {
    let kept = entry
        .coordinates
        .iter()
        .map(|coordinate| coordinate.scope_id.as_str())
        .collect::<BTreeSet<_>>();
    existing
        .standing_labels
        .get(&entry.id)
        .into_iter()
        .flatten()
        .filter(|scope| !kept.contains(scope.as_str()))
        .cloned()
        .collect()
}

fn change(
    entry: &MemoryEntryData,
    left: Vec<String>,
) -> Result<UpdateContextChange, ApplicationError> {
    let payload = serde_json::json!({
        "ref": entry.id,
        "add": [],
        "remove": left
            .iter()
            .map(|scope| serde_json::json!({
                "dimension": MemoryDimensionIdentity::parse(scope)
                    .map(|identity| identity.key().to_string()),
                "scope_id": scope,
            }))
            .collect::<Vec<_>>(),
        "why": WHY,
    });
    Ok(UpdateContextChange {
        operation: "UPSERT".to_string(),
        entity_kind: RELABEL_ENTITY_KIND.to_string(),
        entity_id: entry.id.clone(),
        payload_json: serde_json::to_string(&payload).map_err(|error| {
            ApplicationError::Validation(format!("label removal could not serialize: {error}"))
        })?,
        reason: WHY.to_string(),
        scopes: left,
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::memory::MemoryCoordinateData;

    fn memory(scopes: &[&str]) -> MemoryData {
        MemoryData {
            dimensions: Vec::new(),
            entries: vec![MemoryEntryData {
                id: "project:p:e".to_string(),
                kind: "fact".to_string(),
                text: "The port is 9090.".to_string(),
                coordinates: scopes
                    .iter()
                    .map(|scope| MemoryCoordinateData {
                        dimension: "env".to_string(),
                        scope_id: scope.to_string(),
                        occurred_at: None,
                        observed_at: Some("2026-02-01T00:00:00Z".to_string()),
                        ingested_at: None,
                        valid_from: None,
                        valid_until: None,
                        sequence: None,
                        rank: None,
                        metadata: Default::default(),
                    })
                    .collect(),
                metadata: Default::default(),
            }],
            relations: Vec::new(),
            evidence: Vec::new(),
        }
    }

    fn standing(scopes: &[&str]) -> ExistingMemoryRefs {
        ExistingMemoryRefs {
            standing_labels: BTreeMap::from([(
                "project:p:e".to_string(),
                scopes.iter().map(|scope| scope.to_string()).collect(),
            )]),
            ..ExistingMemoryRefs::default()
        }
    }

    #[test]
    fn a_label_the_write_no_longer_carries_is_taken_off() {
        let changes =
            left_label_changes(&memory(&["b", "c"]), &standing(&["a", "b"])).expect("changes");
        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0].entity_kind, RELABEL_ENTITY_KIND);
        assert_eq!(changes[0].scopes, vec!["a".to_string()]);
    }

    #[test]
    fn a_new_entry_or_the_same_labels_change_nothing() {
        for existing in [ExistingMemoryRefs::default(), standing(&["b"])] {
            assert!(
                left_label_changes(&memory(&["b"]), &existing)
                    .expect("changes")
                    .is_empty()
            );
        }
    }
}
