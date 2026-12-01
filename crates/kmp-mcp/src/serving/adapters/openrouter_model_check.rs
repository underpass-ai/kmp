//! `doctor`'s check that the model a store pins is still routed by
//! OpenRouter. OpenRouter's model list has its own shape, not TypeSafe's, so
//! the check reads the model's own endpoints page instead
//! (`GET /api/v1/models/<OpenRouter id>/endpoints`), which OpenRouter
//! answers without a key: 200 when it routes the model, 404 when it does
//! not. It sends nothing else: no key, no state, no question, no store text.

use std::time::Duration;

use serde_json::Value;

use super::jev_pin::JevPin;
use crate::serving::model_check::ModelCheck;

/// How long the check waits, at most: a slow service is "not checked".
const TIMEOUT: Duration = Duration::from_secs(3);
/// The most of the page that is read.
const PAGE_BYTES: usize = 64 * 1024;

/// The endpoints page of `pin` on the OpenRouter host of `endpoint`, named
/// by OpenRouter's id of the release ([`JevPin::openrouter_id`]).
pub(super) fn endpoints_url(endpoint: &reqwest::Url, pin: &JevPin) -> reqwest::Url {
    let mut url = endpoint.clone();
    url.set_path(&format!("/api/v1/models/{}/endpoints", pin.openrouter_id()));
    url
}

/// Reads whether OpenRouter routes `model`, from its endpoints page at
/// `url`. Runs on its own thread, so it can be called from inside an async
/// runtime.
pub(super) fn check_routed_model(url: reqwest::Url, model: String) -> ModelCheck {
    let read = std::thread::spawn(move || read_page(url))
        .join()
        .unwrap_or_else(|_| Err("the check failed".to_string()));
    match read {
        Ok(Page::Routed) => ModelCheck::Served { model },
        Ok(Page::NotRouted) => ModelCheck::NotRouted { model },
        Err(reason) => ModelCheck::NotChecked { model, reason },
    }
}

/// What the endpoints page says of the model.
enum Page {
    Routed,
    NotRouted,
}

fn read_page(url: reqwest::Url) -> Result<Page, String> {
    let client = reqwest::blocking::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(TIMEOUT)
        .build()
        .map_err(|_| "cannot create the client".to_string())?;
    let response = client.get(url).send().map_err(|error| {
        if error.is_timeout() {
            "OpenRouter did not answer within 3 s".to_string()
        } else {
            "OpenRouter unreachable".to_string()
        }
    })?;
    match response.status().as_u16() {
        200 => {}
        404 => return Ok(Page::NotRouted),
        code => return Err(format!("OpenRouter answered HTTP {code}")),
    }
    let bytes = response
        .bytes()
        .map_err(|_| "OpenRouter answer interrupted".to_string())?;
    if bytes.len() > PAGE_BYTES {
        return Err("OpenRouter model page exceeds 64 KiB".into());
    }
    let page: Value =
        serde_json::from_slice(&bytes).map_err(|_| "invalid OpenRouter model page".to_string())?;
    // A page that lists its endpoints and lists none routes nowhere.
    match page["data"]["endpoints"].as_array() {
        Some(endpoints) if endpoints.is_empty() => Ok(Page::NotRouted),
        _ => Ok(Page::Routed),
    }
}

#[cfg(test)]
mod tests {
    use super::super::typesafe_fixture::{Reply, serve};
    use super::*;
    use crate::serving::jev_provider::JevProvider;

    fn reply(status: u16, body: &str) -> Reply {
        Reply {
            status,
            headers: Vec::new(),
            body: body.into(),
            delay: Duration::ZERO,
        }
    }

    fn pin() -> JevPin {
        JevPin::parse(JevProvider::OpenRouter, "jev-1.14").expect("pin")
    }

    fn check(replies: Vec<Reply>) -> (ModelCheck, Vec<(String, Value)>) {
        let (url, fixture) = serve(replies);
        let checked = check_routed_model(endpoints_url(&url, &pin()), "jev-1.14".into());
        (checked, fixture.join().expect("fixture"))
    }

    #[test]
    fn the_page_asked_is_the_models_endpoints_on_the_same_host() {
        let endpoint =
            reqwest::Url::parse("https://openrouter.ai/api/v1/systemone").expect("endpoint");
        assert_eq!(
            endpoints_url(&endpoint, &pin()).as_str(),
            "https://openrouter.ai/api/v1/models/typesafe/jev-1.14/endpoints"
        );
    }

    #[test]
    fn a_routed_model_reads_served_and_nothing_is_sent_not_even_the_key() {
        let (checked, received) = check(vec![reply(
            200,
            r#"{"data":{"id":"typesafe/jev-1.14","endpoints":[{"provider_name":"TypeSafe"}]}}"#,
        )]);
        assert_eq!(
            checked,
            ModelCheck::Served {
                model: "jev-1.14".into()
            }
        );
        let (headers, body) = &received[0];
        assert!(
            headers.starts_with("GET /api/v1/models/typesafe/jev-1.14/endpoints"),
            "{headers}"
        );
        assert!(
            !headers.to_ascii_lowercase().contains("authorization"),
            "{headers}"
        );
        assert_eq!(*body, Value::Null, "no body: no store text");
    }

    #[test]
    fn a_model_openrouter_does_not_know_or_routes_nowhere_reads_not_served() {
        let not_served = ModelCheck::NotRouted {
            model: "jev-1.14".into(),
        };
        let (checked, _) = check(vec![reply(404, r#"{"error":{"code":404}}"#)]);
        assert_eq!(checked, not_served);
        let (checked, _) = check(vec![reply(200, r#"{"data":{"endpoints":[]}}"#)]);
        assert_eq!(checked, not_served);
    }

    #[test]
    fn a_refusal_a_bad_page_or_no_service_is_not_checked_never_a_verdict() {
        let (checked, _) = check(vec![reply(503, "{}")]);
        assert!(
            matches!(&checked, ModelCheck::NotChecked { reason, .. } if reason == "OpenRouter answered HTTP 503"),
            "{checked:?}"
        );
        let (checked, _) = check(vec![reply(200, "not json")]);
        assert!(
            matches!(&checked, ModelCheck::NotChecked { reason, .. } if reason == "invalid OpenRouter model page"),
            "{checked:?}"
        );
        let (checked, _) = check(Vec::new());
        assert!(
            matches!(&checked, ModelCheck::NotChecked { reason, .. } if reason == "OpenRouter unreachable"),
            "{checked:?}"
        );
    }
}
