//! Who a store reaches Jev through: TypeSafe directly, or OpenRouter, which
//! routes the same request to TypeSafe. A store chooses with the optional
//! `provider` of its `typesafe.json`; without it the store reaches TypeSafe,
//! as every store did before the choice existed. How each route is spelled
//! on the wire (its key, its pins, its answers) is the adapters' business.

/// The route to Jev a store opted into.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum JevProvider {
    /// TypeSafe, directly.
    #[default]
    TypeSafe,
    /// OpenRouter, which forwards to TypeSafe.
    OpenRouter,
}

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
}
