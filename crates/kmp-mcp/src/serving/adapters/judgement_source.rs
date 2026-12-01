use std::path::{Path, PathBuf};
use std::sync::Arc;

#[cfg(any(debug_assertions, feature = "eval-hooks"))]
use super::cassette_judgement::CassetteJudgement;
#[cfg(any(debug_assertions, feature = "eval-hooks"))]
use super::cassette_mode::CassetteMode;
use super::loaded_judgement::LoadedJudgement;
use super::typesafe_judgement::TypeSafeJudgement;

/// The store's judgement model and the provider it reaches: TypeSafe over
/// the network (directly or through OpenRouter), or, for evaluation, a
/// cassette of recorded answers in front of it. Replay needs the store's
/// opt-in for the model name but no key and no network. `env` reads the key
/// variable of the provider the store names.
pub(super) fn load_judgement(
    data_dir: &Path,
    env: impl Fn(&str) -> Option<String>,
    cassette: Option<String>,
    mode: Option<String>,
) -> Result<Option<LoadedJudgement>, String> {
    let Some(cassette) = cassette.map(PathBuf::from) else {
        return live(data_dir, env);
    };
    // Only a build that carries the evaluation hooks is ever handed a
    // cassette (`crate::environment::eval_hooks::typesafe_cassette`).
    #[cfg(not(any(debug_assertions, feature = "eval-hooks")))]
    {
        let _ = (cassette, mode);
        live(data_dir, env)
    }
    #[cfg(any(debug_assertions, feature = "eval-hooks"))]
    match CassetteMode::read(mode.as_deref())? {
        CassetteMode::Replay => match TypeSafeJudgement::configured_pin(data_dir)? {
            Some(pin) => Ok(Some(LoadedJudgement {
                provider: pin.provider(),
                model: Arc::new(CassetteJudgement::replay(
                    &cassette,
                    pin.as_str().to_string(),
                )?),
            })),
            None => Ok(None),
        },
        CassetteMode::Record => match TypeSafeJudgement::load(data_dir, env)? {
            Some(inner) => Ok(Some(LoadedJudgement {
                provider: inner.provider(),
                model: Arc::new(CassetteJudgement::record(&cassette, Arc::new(inner))?),
            })),
            None => Ok(None),
        },
    }
}

/// The store's live judgement model, without a cassette.
fn live(
    data_dir: &Path,
    env: impl Fn(&str) -> Option<String>,
) -> Result<Option<LoadedJudgement>, String> {
    Ok(
        TypeSafeJudgement::load(data_dir, env)?.map(|judgement| LoadedJudgement {
            provider: judgement.provider(),
            model: Arc::new(judgement),
        }),
    )
}
