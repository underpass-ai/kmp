use std::time::Duration;

use serde::Deserialize;

use super::jev_opt_in::JevOptIn;
use super::jev_pin::JevPin;
use super::jev_service::service_label;
use crate::serving::jev_provider::JevProvider;

/// Explicit per-store opt-in for TypeSafe judgement. Holds no credential.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct TypeSafeConfig {
    /// `typesafe` (the default when absent) or `openrouter`.
    #[serde(default)]
    pub provider: Option<String>,
    pub endpoint: String,
    pub model: String,
    pub timeout_ms: u64,
}

/// The one endpoint a store reaching Jev through OpenRouter may name.
const OPENROUTER_ENDPOINT: &str = "https://openrouter.ai/api/v1/systemone";

impl TypeSafeConfig {
    /// The opt-in this file describes, or the first value it refuses: the
    /// provider, then its endpoint, then the pinned model as that provider
    /// spells it, then the timeout. The file's shape stays here.
    pub(super) fn validate(&self) -> Result<JevOptIn, String> {
        let provider = match self.provider.as_deref() {
            None => JevProvider::TypeSafe,
            Some(name) => {
                JevProvider::named(name).ok_or("Jev provider must be typesafe or openrouter")?
            }
        };
        let url = match provider {
            JevProvider::TypeSafe => typesafe_endpoint(&self.endpoint)?,
            JevProvider::OpenRouter => openrouter_endpoint(&self.endpoint)?,
        };
        let pin = JevPin::parse(provider, &self.model)?;
        if !(1_000..=60_000).contains(&self.timeout_ms) {
            return Err(format!(
                "{} timeout_ms must be between 1000 and 60000",
                service_label(provider)
            ));
        }
        Ok(JevOptIn::new(
            pin,
            url,
            Duration::from_millis(self.timeout_ms),
        ))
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

    fn config(endpoint: &str, model: &str, timeout_ms: u64) -> TypeSafeConfig {
        TypeSafeConfig {
            provider: None,
            endpoint: endpoint.into(),
            model: model.into(),
            timeout_ms,
        }
    }

    fn routed(provider: &str, endpoint: &str, model: &str) -> TypeSafeConfig {
        TypeSafeConfig {
            provider: Some(provider.into()),
            ..config(endpoint, model, 20_000)
        }
    }

    const ENDPOINT: &str = "https://api.typesafe.ai/v1/systemone";

    #[test]
    fn only_the_provider_host_a_pinned_model_and_a_bounded_timeout_validate() {
        let opt_in = config(ENDPOINT, "jev-1.14.0", 20_000)
            .validate()
            .expect("valid");
        assert_eq!(
            opt_in.provider(),
            JevProvider::TypeSafe,
            "no provider is TypeSafe"
        );
        assert_eq!(opt_in.pin().as_str(), "jev-1.14.0");
        assert_eq!(opt_in.endpoint().as_str(), ENDPOINT);
        assert_eq!(opt_in.timeout(), Duration::from_millis(20_000));
        for pinned in ["jev-1.13.0", "jev-10.0.12"] {
            assert!(
                config(ENDPOINT, pinned, 20_000).validate().is_ok(),
                "{pinned}"
            );
        }
        for bad in [
            config("http://api.typesafe.ai/v1/systemone", "jev-1.14.0", 20_000),
            config("https://example.com/v1/systemone", "jev-1.14.0", 20_000),
            config(
                "https://api.typesafe.ai:8443/v1/systemone",
                "jev-1.14.0",
                20_000,
            ),
            config(
                "https://u:p@api.typesafe.ai/v1/systemone",
                "jev-1.14.0",
                20_000,
            ),
            config(
                "https://api.typesafe.ai/v1/systemone?x=1",
                "jev-1.14.0",
                20_000,
            ),
            config(ENDPOINT, "jev-latest", 20_000),
            config(ENDPOINT, "jev-preview", 20_000),
            config(ENDPOINT, "jev-1.14", 20_000),
            config(ENDPOINT, "jev-1.14.x", 20_000),
            config(ENDPOINT, "-1.14.0", 20_000),
            config(ENDPOINT, "jev", 20_000),
            config(ENDPOINT, "", 20_000),
            config(ENDPOINT, "jev 1.13", 20_000),
            config(ENDPOINT, "jev-1.14.0", 999),
            config(ENDPOINT, "jev-1.14.0", 60_001),
        ] {
            assert!(bad.validate().is_err(), "accepted {bad:?}");
        }
    }

    /// The refusals of a store without a provider, word for word as before
    /// the provider existed.
    #[test]
    fn a_store_without_a_provider_is_refused_in_the_same_words_as_before() {
        let refusal = |config: TypeSafeConfig| config.validate().expect_err("refused");
        assert_eq!(
            refusal(config(ENDPOINT, "jev-1.14.0", 999)),
            "TypeSafe timeout_ms must be between 1000 and 60000"
        );
        assert_eq!(
            refusal(config(ENDPOINT, "jev-latest", 20_000)),
            "TypeSafe model must be a pinned version such as jev-1.14.0"
        );
        assert_eq!(
            refusal(config(
                "https://example.com/v1/systemone",
                "jev-1.14.0",
                20_000
            )),
            "TypeSafe endpoint must be https://api.typesafe.ai without credentials, port, query or fragment"
        );
        assert_eq!(
            refusal(config("not a url", "jev-1.14.0", 20_000)),
            "invalid TypeSafe endpoint"
        );
        assert_eq!(
            refusal(TypeSafeConfig {
                timeout_ms: 999,
                ..routed("openrouter", OPENROUTER_ENDPOINT, "jev-1.14")
            }),
            "OpenRouter timeout_ms must be between 1000 and 60000"
        );
    }

    #[test]
    fn naming_typesafe_is_the_same_as_naming_nothing() {
        let opt_in = routed("typesafe", ENDPOINT, "jev-1.14.0")
            .validate()
            .expect("valid");
        assert_eq!(
            (opt_in.provider(), opt_in.endpoint().as_str()),
            (JevProvider::TypeSafe, ENDPOINT)
        );
        assert_eq!(
            routed("typesafe", ENDPOINT, "jev-1.14")
                .validate()
                .expect_err("OpenRouter's spelling"),
            "TypeSafe model must be a pinned version such as jev-1.14.0"
        );
    }

    #[test]
    fn openrouter_takes_its_own_endpoint_and_its_own_pin() {
        let opt_in = routed("openrouter", OPENROUTER_ENDPOINT, "jev-1.14")
            .validate()
            .expect("valid");
        assert_eq!(opt_in.provider(), JevProvider::OpenRouter);
        assert_eq!(opt_in.pin().as_str(), "jev-1.14");
        assert_eq!(opt_in.endpoint().as_str(), OPENROUTER_ENDPOINT);
        for model in [
            "jev-1.14.0",
            "jev-latest",
            "jev-preview",
            "typesafe/jev-1.14",
        ] {
            assert_eq!(
                routed("openrouter", OPENROUTER_ENDPOINT, model)
                    .validate()
                    .expect_err("not an OpenRouter pin"),
                "OpenRouter model must be a pinned version such as jev-1.14",
                "{model}"
            );
        }
        for endpoint in [
            ENDPOINT,
            "http://openrouter.ai/api/v1/systemone",
            "https://openrouter.ai/api/v1/chat/completions",
            "https://openrouter.ai:8443/api/v1/systemone",
            "https://u:p@openrouter.ai/api/v1/systemone",
            "https://openrouter.ai/api/v1/systemone?x=1",
            "https://openrouter.ai/api/v1/systemone#x",
            "https://evil.openrouter.ai/api/v1/systemone",
            "not a url",
        ] {
            let error = routed("openrouter", endpoint, "jev-1.14")
                .validate()
                .expect_err("not OpenRouter's System One route");
            assert!(error.contains("OpenRouter endpoint"), "{endpoint}: {error}");
        }
        // A TypeSafe store never sends its key to OpenRouter either.
        assert!(
            config(OPENROUTER_ENDPOINT, "jev-1.14.0", 20_000)
                .validate()
                .is_err()
        );
    }

    #[test]
    fn an_unknown_provider_is_refused_like_any_other_bad_value() {
        for name in ["OpenRouter", "openai", ""] {
            assert_eq!(
                routed(name, ENDPOINT, "jev-1.14.0")
                    .validate()
                    .expect_err("unknown provider"),
                "Jev provider must be typesafe or openrouter",
                "{name}"
            );
        }
        let parsed = serde_json::from_str::<TypeSafeConfig>(
            r#"{"provider":"openrouter","endpoint":"https://openrouter.ai/api/v1/systemone","model":"jev-1.14","timeout_ms":20000}"#,
        )
        .expect("the provider is a field of the file");
        assert_eq!(parsed.provider.as_deref(), Some("openrouter"));
        assert!(
            serde_json::from_str::<TypeSafeConfig>(
                r#"{"provider":7,"endpoint":"x","model":"y","timeout_ms":1000}"#
            )
            .is_err()
        );
    }

    #[test]
    fn unknown_fields_are_rejected() {
        let parsed = serde_json::from_str::<TypeSafeConfig>(
            r#"{"endpoint":"x","model":"y","timeout_ms":1000,"api_key":"z"}"#,
        );
        assert!(parsed.is_err());
    }
}
