//! A store's Jev opt-in once `typesafe.json` has validated.

use std::time::Duration;

use crate::serving::jev_provider::JevProvider;

use super::jev_pin::JevPin;

/// What a valid `typesafe.json` opts the store into: the pinned release (and
/// with it the provider), the endpoint that provider is reached at, and how
/// long a request may take. The file's own shape ends where this begins.
#[derive(Clone, Debug)]
pub(super) struct JevOptIn {
    pin: JevPin,
    endpoint: reqwest::Url,
    timeout: Duration,
}

impl JevOptIn {
    pub(super) fn new(pin: JevPin, endpoint: reqwest::Url, timeout: Duration) -> Self {
        Self {
            pin,
            endpoint,
            timeout,
        }
    }

    pub(super) fn provider(&self) -> JevProvider {
        self.pin.provider()
    }

    pub(super) fn pin(&self) -> &JevPin {
        &self.pin
    }

    pub(super) fn endpoint(&self) -> &reqwest::Url {
        &self.endpoint
    }

    pub(super) fn timeout(&self) -> Duration {
        self.timeout
    }
}
