use kmp_embedded::ResolvedDataDir;

use crate::lifecycle::domain::diagnostic_severity::DiagnosticSeverity;
use crate::lifecycle::domain::lifecycle_finding::LifecycleFinding;
use crate::serving::adapters::pinned_model_check;
use crate::serving::jev_provider::JevProvider;
use crate::serving::model_check::ModelCheck;

/// Whether the TypeSafe model the selected store pins is still served:
/// `doctor` asks TypeSafe's model list (`GET /v1/models`, the key and no
/// store text), so a deprecated pin warns before judgements fail. A store
/// that reaches Jev through OpenRouter is asked of OpenRouter's page of the
/// model instead (no key, no store text), and its key is found but not
/// verified: only a judgement proves it. Nothing without `typesafe.json`;
/// a service it cannot reach, or a store without its provider's key, is
/// "not checked", never a failure.
pub(crate) fn typesafe_model_finding(resolved: &ResolvedDataDir) -> Option<LifecycleFinding> {
    pinned_model_check(resolved.path()).map(|(provider, check)| match provider {
        JevProvider::TypeSafe => finding(check),
        JevProvider::OpenRouter => routed_finding(check),
    })
}

fn finding(check: ModelCheck) -> LifecycleFinding {
    match check {
        ModelCheck::Served { model } => LifecycleFinding::new(
            DiagnosticSeverity::Ok,
            format!("TypeSafe model {model}: served"),
        ),
        ModelCheck::NotServed { model, served } => LifecycleFinding::new(
            DiagnosticSeverity::Warn,
            format!(
                "TypeSafe model {model}: not served any more; pin a served version in typesafe.json"
            ),
        )
        .with_detail(format!("served: {}", served.join(", "))),
        ModelCheck::NotChecked { model, reason } => LifecycleFinding::new(
            DiagnosticSeverity::Ok,
            format!("TypeSafe model {model}: not checked ({reason})"),
        ),
    }
}

/// The finding of a store that reaches Jev through OpenRouter. OpenRouter's
/// page of the model lists no other models, so a missing pin names none.
fn routed_finding(check: ModelCheck) -> LifecycleFinding {
    match check {
        ModelCheck::Served { model } => LifecycleFinding::new(
            DiagnosticSeverity::Ok,
            format!("Jev model {model} on OpenRouter: served; key found, not verified"),
        ),
        ModelCheck::NotServed { model, .. } => LifecycleFinding::new(
            DiagnosticSeverity::Warn,
            format!(
                "Jev model {model} on OpenRouter: not served; pin a served version in typesafe.json"
            ),
        ),
        ModelCheck::NotChecked { model, reason } => LifecycleFinding::new(
            DiagnosticSeverity::Ok,
            format!("Jev model {model} on OpenRouter: not checked ({reason})"),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_pin_the_service_no_longer_lists_warns() {
        let served = finding(ModelCheck::Served {
            model: "jev-1.14.0".into(),
        });
        assert_eq!(served.severity(), DiagnosticSeverity::Ok);
        let gone = finding(ModelCheck::NotServed {
            model: "jev-1.13.0".into(),
            served: vec!["jev-1.14.0".into()],
        });
        assert_eq!(gone.severity(), DiagnosticSeverity::Warn);
        let unknown = finding(ModelCheck::NotChecked {
            model: "jev-1.14.0".into(),
            reason: "TypeSafe unreachable".into(),
        });
        assert_eq!(unknown.severity(), DiagnosticSeverity::Ok);
    }

    #[test]
    fn an_openrouter_store_is_reported_as_openrouter_and_never_as_typesafe() {
        let served = routed_finding(ModelCheck::Served {
            model: "jev-1.14".into(),
        });
        assert_eq!(served.severity(), DiagnosticSeverity::Ok);
        let gone = routed_finding(ModelCheck::NotServed {
            model: "jev-1.14".into(),
            served: Vec::new(),
        });
        assert_eq!(gone.severity(), DiagnosticSeverity::Warn);
        let no_key = routed_finding(ModelCheck::NotChecked {
            model: "jev-1.14".into(),
            reason: "OPENROUTER_API_KEY is not set".into(),
        });
        assert_eq!(no_key.severity(), DiagnosticSeverity::Ok);
        for (finding, says) in [
            (
                &served,
                "Jev model jev-1.14 on OpenRouter: served; key found, not verified",
            ),
            (
                &gone,
                "Jev model jev-1.14 on OpenRouter: not served; pin a served version in typesafe.json",
            ),
            (
                &no_key,
                "Jev model jev-1.14 on OpenRouter: not checked (OPENROUTER_API_KEY is not set)",
            ),
        ] {
            assert_eq!(finding.headline(), says);
            assert!(finding.detail().is_empty(), "{:?}", finding.detail());
        }
    }
}
