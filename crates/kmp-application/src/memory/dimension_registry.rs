use std::collections::{BTreeMap, BTreeSet};

use kmp_domain::MemoryDimensionIdentity;

use crate::ApplicationError;

use super::ExistingMemoryRefs;

/// Resolves logical labels to their stored refs, refusing
/// ambiguous bare references. Coordinates have a key; arbitrary
/// relation targets do not, so only the latter can be ambiguous.
///
/// The labels the about already holds are looked up in its catalogue, never
/// copied: a stored ref is canonical, so a key and a value name the one ref
/// that can hold them. Only what a write declares is kept here.
pub(super) struct DimensionRegistry<'a> {
    about: String,
    held: &'a BTreeSet<String>,
    by_label: BTreeMap<(String, String), String>,
    by_ref: BTreeSet<String>,
    aliases: BTreeMap<String, BTreeSet<String>>,
}

impl<'a> DimensionRegistry<'a> {
    /// The registry of an about, refused when it holds a ref that is not a
    /// canonical label of its own.
    pub(super) fn new(
        about: &str,
        existing: &'a ExistingMemoryRefs,
    ) -> Result<Self, ApplicationError> {
        for reference in &existing.dimensions {
            if MemoryDimensionIdentity::resolve(about, reference).is_none() {
                return Err(ApplicationError::Validation(format!(
                    "unsupported or foreign dimension ref `{reference}`; expected a label:v1 ref in `{about}`"
                )));
            }
        }
        Ok(Self::checked(about, existing))
    }

    /// The registry of an about whose catalogue [`Self::new`] judges in the
    /// same write, so its labels are parsed once and not once per reading.
    pub(super) fn checked(about: &str, existing: &'a ExistingMemoryRefs) -> Self {
        Self {
            about: about.to_string(),
            held: &existing.dimensions,
            by_label: BTreeMap::new(),
            by_ref: BTreeSet::new(),
            aliases: BTreeMap::new(),
        }
    }

    /// The stored ref of `key=bare`, declared here or already held. A held
    /// label answers to its key exactly as stored.
    fn label(&self, key: &str, bare: &str) -> Option<String> {
        if let Some(declared) = self.by_label.get(&(key.to_string(), bare.to_string())) {
            return Some(declared.clone());
        }
        let identity = MemoryDimensionIdentity::new(&self.about, key, bare).ok()?;
        if identity.key() != key {
            return None;
        }
        self.held.get(&identity.node_id()).cloned()
    }

    /// Every label a bare value names, whatever its key.
    fn named(&self, value: &str) -> BTreeSet<String> {
        let held = self.held.iter().filter(|reference| {
            MemoryDimensionIdentity::parse(reference)
                .is_some_and(|identity| identity.dimension_id() == value)
        });
        self.aliases
            .get(value)
            .into_iter()
            .flatten()
            .chain(held)
            .cloned()
            .collect()
    }

    pub(super) fn declare(&mut self, key: &str, value: &str) -> Result<String, ApplicationError> {
        let bare = self.value(key, value)?;
        let reference = MemoryDimensionIdentity::new(&self.about, key, &bare)
            .map_err(|error| ApplicationError::Validation(error.to_string()))?
            .node_id();
        self.remember(key, &bare, &reference);
        self.aliases
            .entry(value.to_string())
            .or_default()
            .insert(reference.clone());
        Ok(reference)
    }

    pub(super) fn value(&self, key: &str, value: &str) -> Result<String, ApplicationError> {
        let Some(identity) = MemoryDimensionIdentity::parse(value) else {
            return Ok(value.trim().to_string());
        };
        if identity.about() != self.about {
            return Err(ApplicationError::Validation(format!(
                "memory dimension `{value}` belongs to another about; expected `{}`",
                self.about
            )));
        }
        let stored_key = identity.key();
        if stored_key != key {
            return Err(ApplicationError::Validation(format!(
                "memory dimension ref `{value}` names key `{stored_key}`, not `{key}`; use the bare value to declare a different label"
            )));
        }
        Ok(identity.dimension_id().to_string())
    }

    pub(super) fn coordinate(&self, key: &str, value: &str) -> Result<String, ApplicationError> {
        let bare = self.value(key, value)?;
        self.label(key, &bare).ok_or_else(|| {
            ApplicationError::Validation(format!(
                "memory coordinate references unknown dimension `{key}={value}`"
            ))
        })
    }

    pub(super) fn member(&self, value: &str) -> Result<String, ApplicationError> {
        if self.by_ref.contains(value)
            || self.held.contains(value)
            || value == self.about
            || value.starts_with(&format!("{}:", self.about))
            || value.starts_with(&format!("evidence:{}:", self.about))
        {
            return Ok(value.to_string());
        }
        let mut refs = self.named(value);
        if refs.len() > 1 {
            return Err(ApplicationError::Validation(format!(
                "memory dimension `{value}` is ambiguous across keys; use an exact dimension ref: {}",
                refs.iter().cloned().collect::<Vec<_>>().join(", ")
            )));
        }
        Ok(refs.pop_first().unwrap_or_else(|| value.to_string()))
    }

    fn remember(&mut self, key: &str, value: &str, reference: &str) {
        self.by_label
            .insert((key.to_string(), value.to_string()), reference.to_string());
        self.by_ref.insert(reference.to_string());
        self.aliases
            .entry(value.to_string())
            .or_default()
            .insert(reference.to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_existing_membership_when_a_second_key_reuses_its_value() {
        let old = "label:v1:project%3Ax:alias:neb";
        let existing = ExistingMemoryRefs {
            dimensions: BTreeSet::from([old.to_string()]),
            ..Default::default()
        };
        let mut registry = DimensionRegistry::new("project:x", &existing).expect("registry");
        assert_eq!(registry.declare("alias", "neb").expect("reuse"), old);
        let component = registry.declare("component", "neb").expect("second key");
        assert_ne!(component, old);
        assert_eq!(registry.coordinate("alias", "neb").expect("alias"), old);
        assert_eq!(
            registry.coordinate("component", "neb").expect("component"),
            component
        );
        assert!(registry.member("neb").is_err());
        assert_eq!(registry.member(old).expect("exact old ref"), old);
        assert!(registry.coordinate("component", old).is_err());
    }

    #[test]
    fn labels_with_different_keys_and_multiple_values_resolve_independently() {
        let existing = ExistingMemoryRefs::default();
        let mut registry = DimensionRegistry::new("project:x", &existing).expect("registry");
        let alias = registry.declare("alias", "neb").expect("alias");
        let full = registry
            .declare("alias", "Nébula Cache")
            .expect("full alias");
        let component = registry.declare("component", "neb").expect("component");
        assert_ne!(alias, component);
        assert_ne!(alias, full);
        assert_eq!(
            registry
                .coordinate("alias", "Nébula Cache")
                .expect("lookup"),
            full
        );
        assert_eq!(registry.declare("alias", "neb").expect("reuse"), alias);
        let foreign = MemoryDimensionIdentity::new("project:y", "alias", "neb")
            .expect("foreign")
            .node_id();
        assert!(registry.declare("alias", &foreign).is_err());
    }

    #[test]
    fn a_held_label_answers_by_key_by_value_and_by_ref() {
        let held = |key: &str, value: &str| {
            MemoryDimensionIdentity::new("project:x", key, value)
                .expect("identity")
                .node_id()
        };
        let alias = held("alias", "neb");
        let component = held("component", "neb");
        let run = held("execution_id", "exec 1");
        let existing = ExistingMemoryRefs {
            dimensions: BTreeSet::from([alias.clone(), component, run.clone()]),
            ..Default::default()
        };
        let registry = DimensionRegistry::new("project:x", &existing).expect("registry");
        assert_eq!(registry.coordinate("alias", " neb ").expect("held"), alias);
        assert!(registry.coordinate("alias", "exec 1").is_err());
        assert!(registry.coordinate("alias ", "neb").is_err());
        assert_eq!(registry.member("exec 1").expect("one key"), run);
        assert_eq!(registry.member(&run).expect("exact ref"), run);
        assert_eq!(registry.member("elsewhere").expect("unknown"), "elsewhere");
        let ambiguous = registry.member("neb").expect_err("two keys").to_string();
        assert!(ambiguous.contains("ambiguous across keys"), "{ambiguous}");
    }

    #[test]
    fn a_ref_that_is_not_a_label_of_the_about_refuses_the_catalogue() {
        for reference in [
            "about:project:x:dimension:neb",
            "label:v1:project%3Ay:alias:neb",
            "label:v1:project%3Ax:alias:%20neb",
        ] {
            let existing = ExistingMemoryRefs {
                dimensions: BTreeSet::from([reference.to_string()]),
                ..Default::default()
            };
            let refusal = DimensionRegistry::new("project:x", &existing)
                .err()
                .expect("refused")
                .to_string();
            assert!(refusal.contains(reference), "{refusal}");
        }
    }
}
