use std::{path::Path, pin::Pin, sync::Arc, time::Duration};

use tokio::sync::Semaphore;
use tokio::task::JoinSet;

use super::jev_key_source::JevKeySource;
use super::jev_opt_in::JevOptIn;
use super::jev_pin::JevPin;
use super::jev_service::service_label;
use super::typesafe_api_key::TypeSafeApiKey;
use super::typesafe_batches::TypeSafeBatches;
use super::typesafe_config::TypeSafeConfig;
use super::typesafe_request_body::typesafe_request_body;
use super::typesafe_transport::TypeSafeTransport;
use crate::serving::jev_provider::JevProvider;
use crate::serving::judgement_request::JudgementRequest;
use crate::serving::judgement_response::JudgementResponse;
use crate::serving::ports::judgement_model::JudgementModel;

/// Provider requests in flight at once, over every caller of the process
/// (DESIGN L4 4b: 3–4, well inside 1,200 requests a minute).
pub(super) const CONCURRENT_REQUESTS: usize = 4;

/// TypeSafe Jev behind an explicit per-store opt-in, reached directly or
/// through OpenRouter as the store's `typesafe.json` says. Answers are
/// validated against the questions sent; failures name the service the
/// store reaches and carry no key and no provider body. The batches of one
/// judgement go out in parallel, at most `CONCURRENT_REQUESTS` at a time
/// for the whole process.
#[derive(Debug)]
pub(super) struct TypeSafeJudgement {
    pin: JevPin,
    transport: Arc<TypeSafeTransport>,
    permits: Arc<Semaphore>,
}

impl TypeSafeJudgement {
    /// The store's judgement model, its key read with `env` from the
    /// variable of the provider the store names, and only after the file
    /// says which: a store without `typesafe.json` reads no key.
    pub(super) fn load(
        data_dir: &Path,
        env: impl Fn(&str) -> Option<String>,
    ) -> Result<Option<Self>, String> {
        Self::load_with(data_dir, env, TypeSafeApiKey::load)
    }

    /// `load` with the key resolution given, so tests do not depend on a key
    /// file the machine happens to hold.
    pub(super) fn load_with(
        data_dir: &Path,
        env: impl Fn(&str) -> Option<String>,
        resolve: impl FnOnce(JevKeySource, Option<String>) -> Result<TypeSafeApiKey, String>,
    ) -> Result<Option<Self>, String> {
        let Some(opt_in) = read_opt_in(data_dir)? else {
            return Ok(None);
        };
        let source = JevKeySource::of(opt_in.provider());
        let key = resolve(source, env(source.variable()))?;
        Ok(Some(Self::new(opt_in, key)?))
    }

    /// The pinned model the store opted into, validated like a live load but
    /// without a key: what a replayed cassette must have been recorded for.
    /// Each provider spells its pins its own way (`jev-1.14.0`, `jev-1.14`),
    /// so a cassette recorded through one never replays for the other.
    #[cfg(any(debug_assertions, feature = "eval-hooks"))]
    pub(super) fn configured_pin(data_dir: &Path) -> Result<Option<JevPin>, String> {
        Ok(read_opt_in(data_dir)?.map(|opt_in| opt_in.pin().clone()))
    }

    pub(super) fn new(opt_in: JevOptIn, key: TypeSafeApiKey) -> Result<Self, String> {
        let service = service_label(opt_in.provider());
        let client = reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(3))
            .timeout(opt_in.timeout())
            .build()
            .map_err(|_| format!("cannot create {service} client"))?;
        Ok(Self {
            pin: opt_in.pin().clone(),
            transport: Arc::new(TypeSafeTransport {
                service,
                endpoint: opt_in.endpoint().clone(),
                key,
                client,
            }),
            permits: Arc::new(Semaphore::new(CONCURRENT_REQUESTS)),
        })
    }

    /// The provider the store reaches Jev through.
    pub(super) fn provider(&self) -> JevProvider {
        self.pin.provider()
    }
}

/// The store's validated opt-in, `None` without `typesafe.json`.
pub(super) fn read_opt_in(data_dir: &Path) -> Result<Option<JevOptIn>, String> {
    read_config(data_dir)?
        .map(|config| config.validate())
        .transpose()
}

fn read_config(data_dir: &Path) -> Result<Option<TypeSafeConfig>, String> {
    let bytes = match std::fs::read(data_dir.join("typesafe.json")) {
        Ok(bytes) if bytes.len() <= 8192 => bytes,
        Ok(_) => return Err("TypeSafe configuration exceeds 8192 bytes".into()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err("cannot read TypeSafe configuration".into()),
    };
    serde_json::from_slice(&bytes)
        .map(Some)
        // serde names the field that is missing or of the wrong type; the
        // file holds no secret, so its words are safe to repeat.
        .map_err(|error| format!("invalid TypeSafe configuration: {error}"))
}

impl JudgementModel for TypeSafeJudgement {
    fn model(&self) -> &str {
        self.pin.as_str()
    }

    fn evaluate<'a>(
        &'a self,
        request: &'a JudgementRequest,
    ) -> Pin<Box<dyn std::future::Future<Output = Result<JudgementResponse, String>> + Send + 'a>>
    {
        Box::pin(async move {
            let service = self.transport.service;
            let model = self.pin.as_str();
            let mut merged = JudgementResponse::empty(model);
            let mut sent = JoinSet::new();
            let TypeSafeBatches { state, batches, .. } = TypeSafeBatches::plan(request)?;
            for (index, batch) in batches.iter().enumerate() {
                let body = serde_json::to_vec(&typesafe_request_body(model, &state, batch))
                    .map_err(|_| format!("cannot encode {service} request"))?;
                let transport = Arc::clone(&self.transport);
                let permits = Arc::clone(&self.permits);
                sent.spawn(async move {
                    let _permit = permits
                        .acquire_owned()
                        .await
                        .map_err(|_| format!("{service} requests closed"))?;
                    Ok::<_, String>((index, transport.send(body).await))
                });
            }
            let mut replies = (0..batches.len()).map(|_| None).collect::<Vec<_>>();
            while let Some(joined) = sent.join_next().await {
                let (index, reply) =
                    joined.map_err(|_| format!("{service} request task failed"))??;
                replies[index] = Some(reply);
            }
            // Merged in batch order, and the first failing batch in that
            // order names the failure, however the replies interleaved.
            for (batch, reply) in batches.iter().zip(replies) {
                let reply = reply.ok_or_else(|| format!("{service} request task lost"))?;
                let part = reply?.into_response(&self.pin, batch)?;
                merged.answers.extend(part.answers);
                merged.input_tokens += part.input_tokens;
                merged.requests += 1;
            }
            Ok(merged)
        })
    }
}
