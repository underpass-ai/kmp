//! Who a store reaches Jev through: TypeSafe directly, or OpenRouter, which
//! routes the same request to TypeSafe. A store chooses with the optional
//! `provider` of its `typesafe.json`; without it the store reaches TypeSafe,
//! as every store did before the choice existed.

use super::environment::{OPENROUTER_API_KEY_ENV, TYPESAFE_API_KEY_ENV};

/// The route to Jev a store opted into. Each route has its own key, its own
/// spelling of a pinned model and its own rule for the model an answer
/// names; nothing is translated between them.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum JevProvider {
    /// `https://api.typesafe.ai`, pinned as `jev-<major>.<minor>.<patch>`.
    #[default]
    TypeSafe,
    /// `https://openrouter.ai`, pinned as `jev-<major>.<minor>` (OpenRouter
    /// routes it as `typesafe/jev-<major>.<minor>`).
    OpenRouter,
}

/// What an OpenRouter answer may prefix to the model asked.
const OPENROUTER_VENDOR: &str = "typesafe/";
/// The digits of the snapshot date OpenRouter may suffix (`-20260917`).
const SNAPSHOT_DIGITS: usize = 8;

impl JevProvider {
    /// The provider a `typesafe.json` names, exactly as written there.
    pub(crate) fn named(value: &str) -> Option<Self> {
        match value {
            "typesafe" => Some(Self::TypeSafe),
            "openrouter" => Some(Self::OpenRouter),
            _ => None,
        }
    }

    /// The word `typesafe.json` uses for it.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::TypeSafe => "typesafe",
            Self::OpenRouter => "openrouter",
        }
    }

    /// How messages name the service a request went to.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::TypeSafe => "TypeSafe",
            Self::OpenRouter => "OpenRouter",
        }
    }

    /// The environment variable that holds this route's key.
    pub(crate) fn key_env(self) -> &'static str {
        match self {
            Self::TypeSafe => TYPESAFE_API_KEY_ENV,
            Self::OpenRouter => OPENROUTER_API_KEY_ENV,
        }
    }

    /// The owner-only file in the user's config directory that may hold the
    /// key instead, as `<key_env>=<key>`.
    pub(crate) fn key_file(self) -> &'static str {
        match self {
            Self::TypeSafe => "typesafe.env",
            Self::OpenRouter => "openrouter.env",
        }
    }

    /// A pinned model as this route spells it, for a refusal to quote.
    pub(crate) fn pinned_example(self) -> &'static str {
        match self {
            Self::TypeSafe => "jev-1.14.0",
            Self::OpenRouter => "jev-1.14",
        }
    }

    /// Whether `model` names a release this route serves unchanged. An alias
    /// the provider moves (`jev-latest`, `jev-preview`) is never a pin, and
    /// neither is the other route's spelling of one.
    pub(crate) fn pins(self, model: &str) -> bool {
        match self {
            Self::TypeSafe => names_release(model, 3),
            Self::OpenRouter => names_release(model, 2),
        }
    }

    /// Whether an answer naming `answered` comes from the model `asked`.
    /// TypeSafe names the model asked. OpenRouter names its own id of the
    /// snapshot that served: the model asked, under `typesafe/`, perhaps with
    /// the snapshot's date (`typesafe/jev-1.14-20261014`). Nothing else.
    pub(crate) fn answered_by(self, asked: &str, answered: &str) -> bool {
        if answered == asked {
            return true;
        }
        match self {
            Self::TypeSafe => false,
            Self::OpenRouter => {
                let Some(routed) = answered
                    .strip_prefix(OPENROUTER_VENDOR)
                    .and_then(|rest| rest.strip_prefix(asked))
                else {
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
    use super::JevProvider;

    #[test]
    fn the_file_names_two_providers_exactly() {
        assert_eq!(JevProvider::named("typesafe"), Some(JevProvider::TypeSafe));
        assert_eq!(
            JevProvider::named("openrouter"),
            Some(JevProvider::OpenRouter)
        );
        for unknown in ["OpenRouter", "TYPESAFE", " openrouter", "open-router", ""] {
            assert_eq!(JevProvider::named(unknown), None, "{unknown}");
        }
        assert_eq!(JevProvider::default(), JevProvider::TypeSafe);
        for provider in [JevProvider::TypeSafe, JevProvider::OpenRouter] {
            assert_eq!(JevProvider::named(provider.name()), Some(provider));
        }
    }

    #[test]
    fn each_provider_has_its_own_key() {
        assert_eq!(JevProvider::TypeSafe.key_env(), "TYPESAFE_API_KEY");
        assert_eq!(JevProvider::OpenRouter.key_env(), "OPENROUTER_API_KEY");
        assert_eq!(JevProvider::TypeSafe.key_file(), "typesafe.env");
        assert_eq!(JevProvider::OpenRouter.key_file(), "openrouter.env");
    }

    #[test]
    fn each_provider_pins_its_own_spelling_and_no_alias() {
        let typesafe = JevProvider::TypeSafe;
        let openrouter = JevProvider::OpenRouter;
        assert!(typesafe.pins("jev-1.14.0") && typesafe.pins("jev-10.0.12"));
        assert!(openrouter.pins("jev-1.14") && openrouter.pins("jev-1.13"));
        assert!(typesafe.pins(typesafe.pinned_example()));
        assert!(openrouter.pins(openrouter.pinned_example()));
        // No translation: each refuses the other's spelling.
        assert!(!typesafe.pins("jev-1.14"));
        assert!(!openrouter.pins("jev-1.14.0"));
        for provider in [typesafe, openrouter] {
            for alias in [
                "jev-latest",
                "jev-preview",
                "jev",
                "",
                "-1.14",
                "jev-1.x",
                "jev-1..14",
            ] {
                assert!(!provider.pins(alias), "{provider:?} pinned {alias}");
            }
        }
    }

    #[test]
    fn typesafe_answers_name_the_model_asked_and_nothing_else() {
        let typesafe = JevProvider::TypeSafe;
        assert!(typesafe.answered_by("jev-1.14.0", "jev-1.14.0"));
        for other in [
            "jev-1.13.0",
            "typesafe/jev-1.14.0",
            "typesafe/jev-1.14.0-20261014",
        ] {
            assert!(!typesafe.answered_by("jev-1.14.0", other), "{other}");
        }
    }

    #[test]
    fn openrouter_answers_may_name_the_routed_id_and_its_snapshot_only() {
        let openrouter = JevProvider::OpenRouter;
        for accepted in [
            "jev-1.14",
            "typesafe/jev-1.14",
            "typesafe/jev-1.14-20261014",
        ] {
            assert!(openrouter.answered_by("jev-1.14", accepted), "{accepted}");
        }
        assert!(openrouter.answered_by("jev-1.13", "typesafe/jev-1.13-20260917"));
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
            assert!(!openrouter.answered_by("jev-1.14", refused), "{refused}");
        }
    }
}
