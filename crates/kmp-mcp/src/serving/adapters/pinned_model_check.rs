//! `doctor`'s check that the model a store pins is still served, asked of
//! the provider the store reaches Jev through. The one place that decides
//! which provider is asked and how.

use std::path::Path;

use super::jev_key_source::JevKeySource;
use super::openrouter_model_check::{check_routed_model, endpoints_url};
use super::typesafe_api_key::TypeSafeApiKey;
use super::typesafe_judgement::read_opt_in;
use super::typesafe_model_check::{check_models, models_url};
use crate::serving::jev_model_check::JevModelCheck;
use crate::serving::jev_provider::JevProvider;
use crate::serving::model_check::ModelCheck;

/// The check for the store at `data_dir`: `None` when it has no
/// `typesafe.json` or the file does not validate (the store config section
/// already says why). Without the provider's key nothing is asked: Jev is
/// off for that store, and the check says so.
pub(crate) fn pinned_model_check(data_dir: &Path) -> Option<JevModelCheck> {
    pinned_model_check_with(data_dir, |source| {
        TypeSafeApiKey::load(source, std::env::var(source.variable()).ok())
    })
}

/// `pinned_model_check` with the key resolution given, so a test does not
/// depend on a key the machine happens to hold.
pub(super) fn pinned_model_check_with(
    data_dir: &Path,
    resolve: impl FnOnce(JevKeySource) -> Result<TypeSafeApiKey, String>,
) -> Option<JevModelCheck> {
    let opt_in = read_opt_in(data_dir).ok()??;
    let provider = opt_in.provider();
    let model = opt_in.pin().as_str().to_string();
    let key = match resolve(JevKeySource::of(provider)) {
        Ok(key) => key,
        Err(reason) => {
            return Some(JevModelCheck {
                provider,
                check: ModelCheck::NotChecked { model, reason },
                key_verified: false,
            });
        }
    };
    Some(match provider {
        // TypeSafe lists its models only to a valid key: any answer proves it.
        JevProvider::TypeSafe => {
            let check = check_models(models_url(opt_in.endpoint()), key, model);
            JevModelCheck {
                provider,
                key_verified: !matches!(check, ModelCheck::NotChecked { .. }),
                check,
            }
        }
        // OpenRouter's page of the model needs no key, and is sent none.
        JevProvider::OpenRouter => JevModelCheck {
            provider,
            check: check_routed_model(endpoints_url(opt_in.endpoint(), &model), model),
            key_verified: false,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_store_without_typesafe_json_is_not_asked() {
        let directory = tempfile::tempdir().expect("store");
        assert_eq!(pinned_model_check(directory.path()), None);
    }

    /// A store opted in through `typesafe.json` holding `config`.
    fn store(config: &str) -> tempfile::TempDir {
        let directory = tempfile::tempdir().expect("store");
        std::fs::write(directory.path().join("typesafe.json"), config).expect("config");
        directory
    }

    #[test]
    fn without_its_providers_key_a_store_is_not_checked_and_nothing_is_asked() {
        let typesafe = store(
            r#"{"endpoint":"https://api.typesafe.ai/v1/systemone","model":"jev-1.14.0","timeout_ms":20000}"#,
        );
        let openrouter = store(
            r#"{"provider":"openrouter","endpoint":"https://openrouter.ai/api/v1/systemone","model":"jev-1.14","timeout_ms":20000}"#,
        );
        for (directory, provider, model, variable) in [
            (
                &typesafe,
                JevProvider::TypeSafe,
                "jev-1.14.0",
                "TYPESAFE_API_KEY",
            ),
            (
                &openrouter,
                JevProvider::OpenRouter,
                "jev-1.14",
                "OPENROUTER_API_KEY",
            ),
        ] {
            let mut asked = None;
            // The key is refused, so no request can follow: a request here
            // would go to the real host.
            let checked = pinned_model_check_with(directory.path(), |source| {
                asked = Some(source);
                TypeSafeApiKey::from_env(source, None)
            });
            assert_eq!(asked, Some(JevKeySource::of(provider)));
            assert_eq!(
                checked,
                Some(JevModelCheck {
                    provider,
                    check: ModelCheck::NotChecked {
                        model: model.into(),
                        reason: format!("{variable} is not set"),
                    },
                    key_verified: false,
                })
            );
        }
    }

    #[test]
    fn a_store_whose_file_does_not_validate_is_not_asked() {
        let unknown = store(
            r#"{"provider":"openai","endpoint":"https://openrouter.ai/api/v1/systemone","model":"jev-1.14","timeout_ms":20000}"#,
        );
        assert_eq!(
            pinned_model_check_with(unknown.path(), |_| panic!("no key is read")),
            None
        );
    }
}
