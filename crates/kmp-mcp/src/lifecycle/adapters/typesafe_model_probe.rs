use kmp_embedded::ResolvedDataDir;

use crate::lifecycle::domain::diagnostic_severity::DiagnosticSeverity;
use crate::lifecycle::domain::lifecycle_finding::LifecycleFinding;
use crate::serving::adapters::{pinned_model_check, service_label};
use crate::serving::jev_model_check::JevModelCheck;
use crate::serving::model_check::ModelCheck;

/// Whether the model the selected store pins is still served, asked of the
/// provider the store reaches Jev through: TypeSafe's model list
/// (`GET /v1/models`, the key and no store text), or OpenRouter's page of
/// the model (no key, no store text). A deprecated pin warns before
/// judgements fail. Nothing without `typesafe.json`; a service it cannot
/// reach, or a store without its provider's key, is "not checked", never a
/// failure.
pub(crate) fn typesafe_model_finding(resolved: &ResolvedDataDir) -> Option<LifecycleFinding> {
    pinned_model_check(resolved.path()).map(finding)
}

/// The finding of one check, worded the same for every provider: the
/// service named, a key the check did not prove said so, and the served
/// releases listed when the service lists releases.
fn finding(checked: JevModelCheck) -> LifecycleFinding {
    let service = service_label(checked.provider);
    let key_verified = checked.key_verified();
    match checked.check {
        ModelCheck::Served { model } => LifecycleFinding::new(
            DiagnosticSeverity::Ok,
            if key_verified {
                format!("{service} model {model}: served")
            } else {
                format!("{service} model {model}: served; key found, not verified")
            },
        ),
        ModelCheck::NotRouted { model } => LifecycleFinding::new(
            DiagnosticSeverity::Warn,
            format!("{service} model {model}: not served; pin a served version in typesafe.json"),
        ),
        ModelCheck::NotServed { model, served } => LifecycleFinding::new(
            DiagnosticSeverity::Warn,
            format!(
                "{service} model {model}: not served any more; pin a served version in typesafe.json"
            ),
        )
        .with_detail(format!("served: {}", served.join(", "))),
        ModelCheck::NotChecked { model, reason } => LifecycleFinding::new(
            DiagnosticSeverity::Ok,
            format!("{service} model {model}: not checked ({reason})"),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::serving::jev_provider::JevProvider;

    fn typesafe(check: ModelCheck) -> LifecycleFinding {
        finding(JevModelCheck::asked_with_key(JevProvider::TypeSafe, check))
    }

    fn openrouter(check: ModelCheck) -> LifecycleFinding {
        finding(JevModelCheck::asked_without_key(
            JevProvider::OpenRouter,
            check,
        ))
    }

    #[test]
    fn an_empty_typesafe_list_keeps_typesafes_wording() {
        let gone = typesafe(ModelCheck::NotServed {
            model: "jev-1.14.0".into(),
            served: Vec::new(),
        });
        assert_eq!(
            gone.headline(),
            "TypeSafe model jev-1.14.0: not served any more; pin a served version in typesafe.json"
        );
    }

    #[test]
    fn only_a_pin_the_service_no_longer_lists_warns() {
        let served = typesafe(ModelCheck::Served {
            model: "jev-1.14.0".into(),
        });
        assert_eq!(served.severity(), DiagnosticSeverity::Ok);
        assert_eq!(served.headline(), "TypeSafe model jev-1.14.0: served");
        let gone = typesafe(ModelCheck::NotServed {
            model: "jev-1.13.0".into(),
            served: vec!["jev-1.14.0".into()],
        });
        assert_eq!(gone.severity(), DiagnosticSeverity::Warn);
        assert_eq!(
            gone.headline(),
            "TypeSafe model jev-1.13.0: not served any more; pin a served version in typesafe.json"
        );
        assert_eq!(gone.detail(), ["served: jev-1.14.0"]);
        let unknown = typesafe(ModelCheck::NotChecked {
            model: "jev-1.14.0".into(),
            reason: "TypeSafe unreachable".into(),
        });
        assert_eq!(unknown.severity(), DiagnosticSeverity::Ok);
        assert_eq!(
            unknown.headline(),
            "TypeSafe model jev-1.14.0: not checked (TypeSafe unreachable)"
        );
    }

    #[test]
    fn an_openrouter_store_is_reported_as_openrouter_and_never_as_typesafe() {
        let served = openrouter(ModelCheck::Served {
            model: "jev-1.14".into(),
        });
        assert_eq!(served.severity(), DiagnosticSeverity::Ok);
        let gone = openrouter(ModelCheck::NotRouted {
            model: "jev-1.14".into(),
        });
        assert_eq!(gone.severity(), DiagnosticSeverity::Warn);
        let no_key = openrouter(ModelCheck::NotChecked {
            model: "jev-1.14".into(),
            reason: "OPENROUTER_API_KEY is not set".into(),
        });
        assert_eq!(no_key.severity(), DiagnosticSeverity::Ok);
        for (finding, says) in [
            (
                &served,
                "OpenRouter model jev-1.14: served; key found, not verified",
            ),
            (
                &gone,
                "OpenRouter model jev-1.14: not served; pin a served version in typesafe.json",
            ),
            (
                &no_key,
                "OpenRouter model jev-1.14: not checked (OPENROUTER_API_KEY is not set)",
            ),
        ] {
            assert_eq!(finding.headline(), says);
            assert!(finding.detail().is_empty(), "{:?}", finding.detail());
        }
    }
}
