//! A store's Jev opt-in once `typesafe.json` has validated.

use std::time::Duration;

use crate::serving::jev_provider::JevProvider;

use super::jev_endpoint::JevEndpoint;
use super::jev_pin::JevPin;

/// What a valid `typesafe.json` opts the store into: the pinned release (and
/// with it the provider), that same provider's endpoint, and how long a
/// request may take. It never pairs a pin with another provider's endpoint,
/// so the key read for the pin's provider only goes to that provider.
#[derive(Clone, Debug)]
pub(super) struct JevOptIn {
    pin: JevPin,
    endpoint: JevEndpoint,
    timeout: Duration,
}

impl JevOptIn {
    /// The opt-in, or a refusal when `endpoint` belongs to another provider
    /// than `pin`.
    pub(super) fn new(
        pin: JevPin,
        endpoint: JevEndpoint,
        timeout: Duration,
    ) -> Result<Self, String> {
        if pin.provider() != endpoint.provider() {
            return Err(format!(
                "the {} endpoint cannot serve a pin for {}",
                endpoint.provider().name(),
                pin.provider().name()
            ));
        }
        Ok(Self {
            pin,
            endpoint,
            timeout,
        })
    }

    pub(super) fn provider(&self) -> JevProvider {
        self.pin.provider()
    }

    pub(super) fn pin(&self) -> &JevPin {
        &self.pin
    }

    /// The address of the provider's endpoint.
    pub(super) fn endpoint(&self) -> &reqwest::Url {
        self.endpoint.url()
    }

    pub(super) fn timeout(&self) -> Duration {
        self.timeout
    }
}

#[cfg(test)]
mod tests {
    use super::super::jev_endpoint::OPENROUTER_ENDPOINT;
    use super::*;

    #[test]
    fn a_pin_and_an_endpoint_of_different_providers_never_pair() {
        let typesafe_pin = JevPin::parse(JevProvider::TypeSafe, "jev-1.14.0").expect("pin");
        let openrouter_pin = JevPin::parse(JevProvider::OpenRouter, "jev-1.14").expect("pin");
        let typesafe = JevEndpoint::parse(
            JevProvider::TypeSafe,
            "https://api.typesafe.ai/v1/systemone",
        )
        .expect("endpoint");
        let openrouter =
            JevEndpoint::parse(JevProvider::OpenRouter, OPENROUTER_ENDPOINT).expect("endpoint");
        let timeout = Duration::from_secs(20);
        assert_eq!(
            JevOptIn::new(openrouter_pin.clone(), typesafe.clone(), timeout).expect_err("mismatch"),
            "the typesafe endpoint cannot serve a pin for openrouter"
        );
        assert!(JevOptIn::new(typesafe_pin.clone(), openrouter.clone(), timeout).is_err());
        let paired = JevOptIn::new(openrouter_pin, openrouter, timeout).expect("paired");
        assert_eq!(paired.provider(), JevProvider::OpenRouter);
        assert_eq!(paired.endpoint().as_str(), OPENROUTER_ENDPOINT);
        assert!(JevOptIn::new(typesafe_pin, typesafe, timeout).is_ok());
    }
}
