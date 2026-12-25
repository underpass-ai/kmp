use std::collections::BTreeMap;

use kmp_domain::KmpBundle;
use kmp_proto::v1beta1::MemoryEvidence;

use super::answer_selection::answer_context_refs;
use super::scalars::timestamp_from_sort_or_rfc3339;

/// When what each entry records happened, from the `occurred_at` of the
/// coordinates that hold it.
///
/// An entry's text is a candidate without a clock of its own: its time lives
/// on its `contains_entry` edges, never on the node.
#[derive(Debug, Default)]
pub(super) struct EntryOccurrences(BTreeMap<String, (i64, i32)>);

impl EntryOccurrences {
    pub(super) fn from_bundle(bundle: &KmpBundle) -> Self {
        let mut occurrences = BTreeMap::<String, (i64, i32)>::new();
        for relationship in bundle
            .relationships()
            .iter()
            .filter(|relationship| relationship.relationship_type() == "contains_entry")
        {
            let Some(time) =
                timestamp_from_sort_or_rfc3339(relationship.explanation().occurred_at())
            else {
                continue;
            };
            let when = (time.seconds, time.nanos);
            occurrences
                .entry(relationship.target_node_id().to_string())
                .and_modify(|latest| *latest = (*latest).max(when))
                .or_insert(when);
        }
        Self(occurrences)
    }

    /// When what a candidate states happened: the latest of the entries it
    /// states or supports, else the time it carries itself.
    pub(super) fn of(&self, item: &MemoryEvidence) -> Option<(i64, i32)> {
        answer_context_refs(item)
            .iter()
            .filter_map(|entry| self.0.get(entry).copied())
            .max()
            .or_else(|| item.time.as_ref().map(|time| (time.seconds, time.nanos)))
    }
}
