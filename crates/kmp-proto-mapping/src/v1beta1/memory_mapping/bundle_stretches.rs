use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use kmp_domain::KmpBundle;

use super::stretch_directory::MAX_STRETCH;

/// The stretches the labels of a bundle make of its entries
/// ([`super::stretch_directory::StretchDirectory`]): for each entry, the
/// narrowest label that is one, in the order the label holds.
#[derive(Debug, Default)]
pub(super) struct BundleStretches(BTreeMap<String, Arc<Vec<String>>>);

impl BundleStretches {
    pub(super) fn from_bundle(bundle: &KmpBundle) -> Self {
        let mut entries = BTreeSet::new();
        let mut labels = BTreeMap::<&str, BTreeSet<(u32, &str)>>::new();
        for relationship in bundle
            .relationships()
            .iter()
            .filter(|relationship| relationship.relationship_type() == "contains_entry")
        {
            entries.insert(relationship.target_node_id());
            if let Some(sequence) = relationship.explanation().sequence() {
                labels
                    .entry(relationship.source_node_id())
                    .or_default()
                    .insert((sequence, relationship.target_node_id()));
            }
        }
        let mut stretches = labels
            .into_values()
            .filter(|held| (2..=MAX_STRETCH).contains(&held.len()) && held.len() < entries.len())
            .collect::<Vec<_>>();
        // Stable: labels of one size keep the order of their refs.
        stretches.sort_by_key(BTreeSet::len);
        let mut by_entry = BTreeMap::new();
        for held in stretches {
            let stretch = Arc::new(
                held.into_iter()
                    .map(|(_, entry)| entry.to_string())
                    .collect::<Vec<_>>(),
            );
            for entry in stretch.iter() {
                by_entry
                    .entry(entry.clone())
                    .or_insert_with(|| Arc::clone(&stretch));
            }
        }
        Self(by_entry)
    }

    pub(super) fn of(&self, entry: &str) -> Option<&Arc<Vec<String>>> {
        self.0.get(entry)
    }

    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}
