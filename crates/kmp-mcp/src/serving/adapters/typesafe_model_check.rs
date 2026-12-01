//! `doctor`'s check that a store's pinned TypeSafe model is still served,
//! asked of TypeSafe's model list. It sends the key and nothing else: no
//! state, no question, no store text. Which provider a store is checked
//! with is decided in [`super::pinned_model_check`].

use std::time::Duration;

use reqwest::header::AUTHORIZATION;
use serde_json::Value;

use super::jev_pin::JevPin;
use super::typesafe_api_key::TypeSafeApiKey;
use crate::serving::jev_provider::JevProvider;
use crate::serving::model_check::ModelCheck;

/// How long the check waits, at most: a slow service is "not checked".
const TIMEOUT: Duration = Duration::from_secs(3);
/// The most of the list that is read.
const LIST_BYTES: usize = 64 * 1024;

/// TypeSafe's model list on the host of `endpoint`.
pub(super) fn models_url(endpoint: &reqwest::Url) -> reqwest::Url {
    let mut url = endpoint.clone();
    url.set_path("/v1/models");
    url
}

/// Asks `url` for the served models with `key` and reads whether `model` is
/// among them. Runs on its own thread, so it can be called from inside an
/// async runtime.
pub(super) fn check_models(url: reqwest::Url, key: TypeSafeApiKey, model: String) -> ModelCheck {
    let asked = model.clone();
    let listed = std::thread::spawn(move || list_models(url, &key))
        .join()
        .unwrap_or_else(|_| Err("the check failed".to_string()));
    match listed {
        Ok(served) if served.contains(&asked) => ModelCheck::Served { model },
        // A list of aliases only (`jev-latest`, `jev-preview`, as TypeSafe
        // answered on 2026-11-21) says nothing about a pinned release.
        Ok(served)
            if !served
                .iter()
                .any(|name| JevPin::is_release(JevProvider::TypeSafe, name)) =>
        {
            ModelCheck::NotChecked {
                model,
                reason: format!(
                    "TypeSafe lists aliases only ({}), not pinned releases",
                    served.join(", ")
                ),
            }
        }
        Ok(served) => ModelCheck::NotServed { model, served },
        Err(reason) => ModelCheck::NotChecked { model, reason },
    }
}

fn list_models(url: reqwest::Url, key: &TypeSafeApiKey) -> Result<Vec<String>, String> {
    let client = reqwest::blocking::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(TIMEOUT)
        .build()
        .map_err(|_| "cannot create the client".to_string())?;
    let response = client
        .get(url)
        .header(AUTHORIZATION, key.header())
        .send()
        .map_err(|error| {
            if error.is_timeout() {
                "TypeSafe did not answer within 3 s".to_string()
            } else {
                "TypeSafe unreachable".to_string()
            }
        })?;
    let status = response.status();
    if !status.is_success() {
        return Err(format!("TypeSafe answered HTTP {}", status.as_u16()));
    }
    let bytes = response
        .bytes()
        .map_err(|_| "TypeSafe answer interrupted".to_string())?;
    if bytes.len() > LIST_BYTES {
        return Err("TypeSafe model list exceeds 64 KiB".into());
    }
    let list: Value =
        serde_json::from_slice(&bytes).map_err(|_| "invalid TypeSafe model list".to_string())?;
    let models = list["models"]
        .as_array()
        .ok_or("invalid TypeSafe model list")?
        .iter()
        .filter_map(|entry| entry["name"].as_str().map(str::to_string))
        .collect::<Vec<_>>();
    Ok(models)
}

#[cfg(test)]
mod tests {
    use super::super::jev_key_source::JevKeySource;
    use super::super::typesafe_fixture::{Reply, serve};
    use super::*;

    const KEY: &str = "apikey_fixture_secret";

    fn reply(status: u16, body: &str) -> Reply {
        Reply {
            status,
            headers: Vec::new(),
            body: body.into(),
            delay: Duration::ZERO,
        }
    }

    fn check(replies: Vec<Reply>) -> (ModelCheck, Vec<(String, Value)>) {
        let (url, fixture) = serve(replies);
        let source = JevKeySource::of(JevProvider::TypeSafe);
        let key = TypeSafeApiKey::from_env(source, Some(KEY.into())).expect("key");
        let checked = check_models(models_url(&url), key, "jev-1.14.0".into());
        (checked, fixture.join().expect("fixture"))
    }

    #[test]
    fn a_served_pin_reads_served_and_only_the_key_is_sent() {
        let (checked, received) = check(vec![reply(
            200,
            r#"{"models":[{"name":"jev-1.14.0","description":"d","release_date":"2026-10-14"},{"name":"jev-latest","description":"d","release_date":"2026-10-14"}]}"#,
        )]);
        assert_eq!(
            checked,
            ModelCheck::Served {
                model: "jev-1.14.0".into()
            }
        );
        let (headers, body) = &received[0];
        assert!(headers.starts_with("GET /v1/models"), "{headers}");
        assert!(
            headers
                .to_ascii_lowercase()
                .contains(&format!("bearer {KEY}"))
        );
        assert_eq!(*body, Value::Null, "no body: no store text");
    }

    #[test]
    fn a_pin_missing_from_the_list_reads_not_served() {
        let (checked, _) = check(vec![reply(200, r#"{"models":[{"name":"jev-1.15.0"}]}"#)]);
        assert_eq!(
            checked,
            ModelCheck::NotServed {
                model: "jev-1.14.0".into(),
                served: vec!["jev-1.15.0".into()]
            }
        );
    }

    #[test]
    fn a_list_of_aliases_only_is_not_checked_never_a_warning() {
        let (checked, _) = check(vec![reply(
            200,
            r#"{"models":[{"name":"jev-latest"},{"name":"jev-preview"}]}"#,
        )]);
        assert!(
            matches!(&checked, ModelCheck::NotChecked { reason, .. } if reason.contains("aliases only")),
            "{checked:?}"
        );
    }

    #[test]
    fn a_refusal_or_no_service_is_not_checked_never_a_verdict() {
        let (checked, _) = check(vec![reply(529, "{}")]);
        assert!(matches!(checked, ModelCheck::NotChecked { reason, .. } if reason.contains("529")));
        let (checked, _) = check(Vec::new());
        assert!(matches!(checked, ModelCheck::NotChecked { .. }));
    }

    #[test]
    fn the_list_asked_is_on_the_endpoints_host() {
        let endpoint =
            reqwest::Url::parse("https://api.typesafe.ai/v1/systemone").expect("endpoint");
        assert_eq!(
            models_url(&endpoint).as_str(),
            "https://api.typesafe.ai/v1/models"
        );
    }
}
