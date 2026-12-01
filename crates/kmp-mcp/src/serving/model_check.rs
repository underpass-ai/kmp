/// Whether the model a store pins is still served, as `doctor` asks the
/// store's provider (no store text sent): a deprecated pin shows up before
/// every judgement fails.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum ModelCheck {
    /// The pinned model is served.
    Served { model: String },
    /// The service listed the releases it serves (TypeSafe's model list),
    /// and the pinned model is not among them.
    NotServed { model: String, served: Vec<String> },
    /// The service's own page of the pinned model says it is served
    /// nowhere (OpenRouter's endpoints page). Such a page lists no other
    /// release to name instead.
    NotRouted { model: String },
    /// No answer to read: no key, the service unreachable, a refusal. Never
    /// a verdict on the pin.
    NotChecked { model: String, reason: String },
}
