//! Where the key of a store's Jev provider is found on this host.

use crate::serving::environment::{OPENROUTER_API_KEY_ENV, TYPESAFE_API_KEY_ENV};
use crate::serving::jev_provider::JevProvider;

use super::jev_service::service_label;

/// The environment variable and the owner-only file in the user's config
/// directory that may hold one provider's key: `TYPESAFE_API_KEY` and
/// `typesafe.env` for TypeSafe, `OPENROUTER_API_KEY` and `openrouter.env`
/// for OpenRouter. A provider never reads the other's.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct JevKeySource {
    provider: JevProvider,
}

impl JevKeySource {
    pub(super) const fn of(provider: JevProvider) -> Self {
        Self { provider }
    }

    /// The environment variable that holds the key.
    pub(super) fn variable(self) -> &'static str {
        match self.provider {
            JevProvider::TypeSafe => TYPESAFE_API_KEY_ENV,
            JevProvider::OpenRouter => OPENROUTER_API_KEY_ENV,
        }
    }

    /// The key file's name, holding `<variable>=<key>`.
    pub(super) fn file(self) -> &'static str {
        match self.provider {
            JevProvider::TypeSafe => "typesafe.env",
            JevProvider::OpenRouter => "openrouter.env",
        }
    }

    /// The service the key is for, as messages name it.
    pub(super) fn service(self) -> &'static str {
        service_label(self.provider)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_provider_has_its_own_key() {
        let typesafe = JevKeySource::of(JevProvider::TypeSafe);
        let openrouter = JevKeySource::of(JevProvider::OpenRouter);
        assert_eq!(
            (typesafe.variable(), typesafe.file(), typesafe.service()),
            ("TYPESAFE_API_KEY", "typesafe.env", "TypeSafe")
        );
        assert_eq!(
            (
                openrouter.variable(),
                openrouter.file(),
                openrouter.service()
            ),
            ("OPENROUTER_API_KEY", "openrouter.env", "OpenRouter")
        );
    }
}
