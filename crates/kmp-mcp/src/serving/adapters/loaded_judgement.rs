//! The judgement model a store opened with, and the provider it reaches.

use std::sync::Arc;

use crate::serving::jev_provider::JevProvider;
use crate::serving::ports::judgement_model::JudgementModel;

/// What `load_judgement` loaded for a store: the model every judging site
/// asks, and the provider its `typesafe.json` named, so the acknowledgement
/// of what took effect never reads the file a second time.
pub(super) struct LoadedJudgement {
    pub(super) model: Arc<dyn JudgementModel>,
    pub(super) provider: JevProvider,
}
