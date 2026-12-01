//! The Jev release a store pins, spelled as its provider's wire spells it.

use crate::serving::jev_provider::JevProvider;

use super::jev_service::service_label;

/// What an OpenRouter answer may prefix to the model asked.
const OPENROUTER_VENDOR: &str = "typesafe/";
/// The digits of the snapshot date OpenRouter may suffix (`-20260917`).
const SNAPSHOT_DIGITS: usize = 8;
/// The longest model id a store may name.
const MAX_ID_BYTES: usize = 64;

/// A pinned Jev release bound to the provider that serves it. TypeSafe pins
/// `<family>-<major>.<minor>.<patch>` (`jev-1.14.0`); OpenRouter pins
/// `<family>-<major>.<minor>` (`jev-1.14`, routed as `typesafe/jev-1.14`).
/// Nothing is translated between them, and an alias the provider moves
/// (`jev-latest`, `jev-preview`) is never a pin.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct JevPin {
    provider: JevProvider,
    id: String,
}

impl JevPin {
    /// `id` as a pin of `provider`, or the refusal `typesafe.json` reports.
    pub(super) fn parse(provider: JevProvider, id: &str) -> Result<Self, String> {
        if id.len() > MAX_ID_BYTES
            || !id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | '_'))
            || !names_release(id, release_parts(provider))
        {
            return Err(format!(
                "{} model must be a pinned version such as {}",
                service_label(provider),
                example(provider)
            ));
        }
        Ok(Self {
            provider,
            id: id.to_string(),
        })
    }

    /// Whether `name` reads as a release of `provider` rather than an alias.
    pub(super) fn is_release(provider: JevProvider, name: &str) -> bool {
        names_release(name, release_parts(provider))
    }

    pub(super) fn provider(&self) -> JevProvider {
        self.provider
    }

    /// The id as it is sent on the wire.
    pub(super) fn as_str(&self) -> &str {
        &self.id
    }

    /// OpenRouter's id of this release, `typesafe/` + the id
    /// (`typesafe/jev-1.14`): what its model pages and answers name.
    pub(super) fn openrouter_id(&self) -> String {
        format!("{OPENROUTER_VENDOR}{}", self.id)
    }

    /// Whether an answer naming `answered` comes from this pin. TypeSafe
    /// names the model asked. OpenRouter names its own id of the snapshot
    /// that served: the model asked, under `typesafe/`, perhaps with the
    /// snapshot's date (`typesafe/jev-1.14-20261014`). Nothing else.
    pub(super) fn answered_by(&self, answered: &str) -> bool {
        if answered == self.id {
            return true;
        }
        match self.provider {
            JevProvider::TypeSafe => false,
            JevProvider::OpenRouter => {
                let Some(routed) = answered.strip_prefix(self.openrouter_id().as_str()) else {
                    return false;
                };
                routed.is_empty()
                    || routed.strip_prefix('-').is_some_and(|date| {
                        date.len() == SNAPSHOT_DIGITS && date.chars().all(|c| c.is_ascii_digit())
                    })
            }
        }
    }
}

/// How many numbers a release id of `provider` carries.
fn release_parts(provider: JevProvider) -> usize {
    match provider {
        JevProvider::TypeSafe => 3,
        JevProvider::OpenRouter => 2,
    }
}

/// A pin as `provider` spells it, for a refusal to quote.
fn example(provider: JevProvider) -> &'static str {
    match provider {
        JevProvider::TypeSafe => "jev-1.14.0",
        JevProvider::OpenRouter => "jev-1.14",
    }
}

/// `<family>-<n>.<n>…` with exactly `parts` numbers: a release, not an alias.
fn names_release(model: &str, parts: usize) -> bool {
    let Some((family, version)) = model.rsplit_once('-') else {
        return false;
    };
    let numbers: Vec<&str> = version.split('.').collect();
    !family.is_empty()
        && numbers.len() == parts
        && numbers
            .iter()
            .all(|number| !number.is_empty() && number.chars().all(|c| c.is_ascii_digit()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TYPESAFE: JevProvider = JevProvider::TypeSafe;
    const OPENROUTER: JevProvider = JevProvider::OpenRouter;

    fn pin(provider: JevProvider, id: &str) -> JevPin {
        JevPin::parse(provider, id).expect(id)
    }

    #[test]
    fn each_provider_pins_its_own_spelling_and_no_alias() {
        for id in ["jev-1.14.0", "jev-10.0.12"] {
            assert_eq!(pin(TYPESAFE, id).as_str(), id);
        }
        for id in ["jev-1.14", "jev-1.13"] {
            assert_eq!(pin(OPENROUTER, id).provider(), OPENROUTER);
        }
        assert_eq!(
            JevPin::parse(TYPESAFE, "jev-1.14").expect_err("OpenRouter's spelling"),
            "TypeSafe model must be a pinned version such as jev-1.14.0"
        );
        assert_eq!(
            JevPin::parse(OPENROUTER, "jev-1.14.0").expect_err("TypeSafe's spelling"),
            "OpenRouter model must be a pinned version such as jev-1.14"
        );
        let long = format!("jev-{}.1", "1".repeat(61));
        for provider in [TYPESAFE, OPENROUTER] {
            for alias in [
                "jev-latest",
                "jev-preview",
                "jev",
                "",
                "-1.14",
                "jev-1.x",
                "jev-1..14",
                "jev 1.14",
                "typesafe/jev-1.14",
                long.as_str(),
            ] {
                assert!(
                    JevPin::parse(provider, alias).is_err(),
                    "{provider:?} pinned {alias}"
                );
            }
        }
        assert!(JevPin::is_release(TYPESAFE, "jev-1.15.0"));
        assert!(!JevPin::is_release(TYPESAFE, "jev-latest"));
    }

    #[test]
    fn typesafe_answers_name_the_model_asked_and_nothing_else() {
        let asked = pin(TYPESAFE, "jev-1.14.0");
        assert!(asked.answered_by("jev-1.14.0"));
        for other in [
            "jev-1.13.0",
            "typesafe/jev-1.14.0",
            "typesafe/jev-1.14.0-20261014",
        ] {
            assert!(!asked.answered_by(other), "{other}");
        }
    }

    #[test]
    fn openrouter_answers_may_name_the_routed_id_and_its_snapshot_only() {
        let asked = pin(OPENROUTER, "jev-1.14");
        for accepted in [
            "jev-1.14",
            "typesafe/jev-1.14",
            "typesafe/jev-1.14-20261014",
        ] {
            assert!(asked.answered_by(accepted), "{accepted}");
        }
        assert!(pin(OPENROUTER, "jev-1.13").answered_by("typesafe/jev-1.13-20260917"));
        assert_eq!(asked.openrouter_id(), "typesafe/jev-1.14");
        for refused in [
            "jev-1.13",
            "typesafe/jev-1.13-20260917",
            "typesafe/jev-1.14.0",
            "typesafe/jev-1.140",
            "typesafe/jev-1.14-2026101",
            "typesafe/jev-1.14-202610140",
            "typesafe/jev-1.14-2026101a",
            "typesafe/jev-1.14-",
            "typesafe/jev-1.14_20261014",
            "other/jev-1.14",
            "other/jev-1.14-20261014",
            "typesafe/typesafe/jev-1.14",
            "jev-1.14-20261014",
            "TYPESAFE/jev-1.14",
            "",
        ] {
            assert!(!asked.answered_by(refused), "{refused}");
        }
    }
}
