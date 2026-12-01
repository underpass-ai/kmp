use super::jev_provider::JevProvider;
use super::model_check::ModelCheck;

/// `doctor`'s check of the model a store pins, with who was asked: the
/// provider the store reaches Jev through, what it said, and whether the
/// check itself proved the key.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct JevModelCheck {
    pub provider: JevProvider,
    pub check: ModelCheck,
    key_verified: bool,
}

impl JevModelCheck {
    /// A check sent with the key (TypeSafe's list answers only to a valid
    /// one): any answer proves the key, and no answer proves nothing.
    pub(crate) fn asked_with_key(provider: JevProvider, check: ModelCheck) -> Self {
        let key_verified = !matches!(check, ModelCheck::NotChecked { .. });
        Self {
            provider,
            check,
            key_verified,
        }
    }

    /// A check that never presented the key (OpenRouter's page of a model,
    /// or no key found at all): it proves nothing about the key.
    pub(crate) fn asked_without_key(provider: JevProvider, check: ModelCheck) -> Self {
        Self {
            provider,
            check,
            key_verified: false,
        }
    }

    /// Whether the check proved the key works.
    pub(crate) fn key_verified(&self) -> bool {
        self.key_verified
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_answer_to_a_check_sent_with_the_key_proves_it() {
        let served = || ModelCheck::Served {
            model: "jev-1.14.0".into(),
        };
        let unanswered = ModelCheck::NotChecked {
            model: "jev-1.14.0".into(),
            reason: "TypeSafe unreachable".into(),
        };
        assert!(JevModelCheck::asked_with_key(JevProvider::TypeSafe, served()).key_verified());
        assert!(!JevModelCheck::asked_with_key(JevProvider::TypeSafe, unanswered).key_verified());
        assert!(
            !JevModelCheck::asked_without_key(JevProvider::OpenRouter, served()).key_verified()
        );
    }
}
