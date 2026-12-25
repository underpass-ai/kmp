//! The labels of a catalogue that name one memory each, such as a run id: a
//! wake pages them last, after the memories a reader came for.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use super::scalars::u64_at;

/// How many single-entry values a key needs before they read as identifiers
/// rather than as topics that are still new.
const MANY_SINGLE_VALUES: usize = 8;

/// The keys whose values are mostly used once, per about. A label under one
/// of them that stands in a single entry has nothing left to reuse.
pub(super) struct OneOffLabels {
    keys: BTreeSet<(String, String)>,
}

impl OneOffLabels {
    pub(super) fn read(catalogue: &[Value]) -> Self {
        let mut uses: BTreeMap<(String, String), (usize, usize)> = BTreeMap::new();
        for label in catalogue {
            let (values, single) = uses.entry(about_and_key(label)).or_default();
            *values += 1;
            *single += usize::from(stands_once(label));
        }
        Self {
            keys: uses
                .into_iter()
                .filter(|(_, (values, single))| {
                    *single >= MANY_SINGLE_VALUES && single * 2 > *values
                })
                .map(|(key, _)| key)
                .collect(),
        }
    }

    pub(super) fn holds(&self, label: &Value) -> bool {
        stands_once(label) && self.keys.contains(&about_and_key(label))
    }
}

fn stands_once(label: &Value) -> bool {
    u64_at(label, "/entries") == 1
}

fn about_and_key(label: &Value) -> (String, String) {
    let text = |field: &str| {
        label
            .get(field)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string()
    };
    (text("about"), text("key"))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn labels(key: &str, uses: &[u64]) -> Vec<Value> {
        uses.iter()
            .enumerate()
            .map(|(index, entries)| {
                json!({"about": "project:a", "key": key, "value": format!("{key}-{index}"),
                       "entries": entries})
            })
            .collect()
    }

    fn held(catalogue: &[Value]) -> usize {
        let one_off = OneOffLabels::read(catalogue);
        catalogue
            .iter()
            .filter(|label| one_off.holds(label))
            .count()
    }

    #[test]
    fn a_key_of_run_ids_is_one_off_and_its_reused_value_is_not() {
        let mut catalogue = labels("run", &[3, 1, 1, 1, 1, 1, 1, 1, 1]);
        catalogue.extend(labels("topic", &[9, 4, 1]));
        assert_eq!(held(&catalogue), 8);
        assert!(!OneOffLabels::read(&catalogue).holds(&catalogue[0]));
    }

    #[test]
    fn a_young_or_mostly_reused_key_keeps_its_single_values() {
        assert_eq!(held(&labels("topic", &[1; 7])), 0, "few values yet");
        let mut uses = vec![2; 8];
        uses.extend([1; 8]);
        assert_eq!(held(&labels("topic", &uses)), 0, "half are reused");
    }

    #[test]
    fn each_about_is_read_apart() {
        let mut catalogue = labels("run", &[1; 4]);
        catalogue.extend(labels("run", &[1; 4]).into_iter().map(|mut label| {
            label["about"] = json!("project:b");
            label
        }));
        assert_eq!(held(&catalogue), 0);
    }
}
