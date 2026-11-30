use super::jev_provider::JevProvider;
use super::model_check::ModelCheck;

/// `doctor`'s check of the model a store pins, with who was asked: the
/// provider the store reaches Jev through, what it said, and whether the
/// check itself proved the key (TypeSafe's list answers only to a valid
/// key; OpenRouter's page of a model is asked without one).
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct JevModelCheck {
    pub provider: JevProvider,
    pub check: ModelCheck,
    pub key_verified: bool,
}
