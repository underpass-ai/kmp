//! Where a store's Jev requests go, bound to the provider that owns it.

use crate::serving::jev_provider::JevProvider;

/// The one endpoint a store reaching Jev through OpenRouter may name.
pub(super) const OPENROUTER_ENDPOINT: &str = "https://openrouter.ai/api/v1/systemone";

/// An endpoint that passed its provider's rule: TypeSafe's host
/// (`https://api.typesafe.ai`, any path), or OpenRouter's System One route
/// exactly. It can only be built through that rule, so a provider's key
/// never travels to another provider's host.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct JevEndpoint {
    provider: JevProvider,
    url: reqwest::Url,
}

impl JevEndpoint {
    /// `endpoint` as `provider`'s, or the refusal `typesafe.json` reports.
    pub(super) fn parse(provider: JevProvider, endpoint: &str) -> Result<Self, String> {
        let url = match provider {
            JevProvider::TypeSafe => typesafe_endpoint(endpoint)?,
            JevProvider::OpenRouter => openrouter_endpoint(endpoint)?,
        };
        Ok(Self { provider, url })
    }

    /// A loopback stand-in for `provider`'s endpoint, for tests that serve
    /// its answers locally.
    #[cfg(test)]
    pub(super) fn stub(provider: JevProvider, url: reqwest::Url) -> Self {
        assert!(
            matches!(url.host_str(), Some("127.0.0.1")),
            "a stub endpoint is loopback only"
        );
        Self { provider, url }
    }

    pub(super) fn provider(&self) -> JevProvider {
        self.provider
    }

    pub(super) fn url(&self) -> &reqwest::Url {
        &self.url
    }
}

/// TypeSafe's host, any path, as before the provider could be chosen.
fn typesafe_endpoint(endpoint: &str) -> Result<reqwest::Url, String> {
    let url = reqwest::Url::parse(endpoint).map_err(|_| "invalid TypeSafe endpoint")?;
    if url.scheme() != "https"
        || url.host_str() != Some("api.typesafe.ai")
        || url.port().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(
            "TypeSafe endpoint must be https://api.typesafe.ai without credentials, port, query or fragment"
                .into(),
        );
    }
    Ok(url)
}

/// OpenRouter's System One route and nothing else, so an OpenRouter key is
/// never sent to another host or another of its routes.
fn openrouter_endpoint(endpoint: &str) -> Result<reqwest::Url, String> {
    let url = reqwest::Url::parse(endpoint).map_err(|_| "invalid OpenRouter endpoint")?;
    if url.as_str() != OPENROUTER_ENDPOINT || !url.username().is_empty() || url.password().is_some()
    {
        return Err(format!(
            "OpenRouter endpoint must be {OPENROUTER_ENDPOINT} without credentials, port, query or fragment"
        ));
    }
    Ok(url)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_endpoint_belongs_to_the_provider_whose_rule_it_passed() {
        let typesafe = JevEndpoint::parse(
            JevProvider::TypeSafe,
            "https://api.typesafe.ai/v1/systemone",
        )
        .expect("TypeSafe's host");
        assert_eq!(typesafe.provider(), JevProvider::TypeSafe);
        let openrouter =
            JevEndpoint::parse(JevProvider::OpenRouter, OPENROUTER_ENDPOINT).expect("exact");
        assert_eq!(openrouter.provider(), JevProvider::OpenRouter);
        assert_eq!(openrouter.url().as_str(), OPENROUTER_ENDPOINT);
        // Neither provider takes the other's endpoint.
        assert!(JevEndpoint::parse(JevProvider::TypeSafe, OPENROUTER_ENDPOINT).is_err());
        assert!(
            JevEndpoint::parse(
                JevProvider::OpenRouter,
                "https://api.typesafe.ai/v1/systemone"
            )
            .is_err()
        );
    }
}
