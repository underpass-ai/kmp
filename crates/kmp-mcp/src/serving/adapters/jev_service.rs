//! How messages name the service a store's Jev requests go to.

use crate::serving::jev_provider::JevProvider;

/// `TypeSafe` or `OpenRouter`: the service a request to `provider` reaches
/// first, as every message about it names it. A store without a provider
/// reads `TypeSafe`, exactly as before the choice existed.
pub(crate) fn service_label(provider: JevProvider) -> &'static str {
    match provider {
        JevProvider::TypeSafe => "TypeSafe",
        JevProvider::OpenRouter => "OpenRouter",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_provider_is_named_as_its_service() {
        assert_eq!(service_label(JevProvider::TypeSafe), "TypeSafe");
        assert_eq!(service_label(JevProvider::OpenRouter), "OpenRouter");
    }
}
