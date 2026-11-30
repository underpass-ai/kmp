use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::Value;

use super::jev_pin::JevPin;
use super::jev_service::service_label;
use crate::serving::judgement_answer::JudgementAnswer;
use crate::serving::judgement_question::JudgementQuestion;
use crate::serving::judgement_response::JudgementResponse;

/// The provider body as received. Nothing in it is trusted until
/// `into_response` has matched every answer to the question it answers.
#[derive(Debug, Deserialize)]
pub(super) struct TypeSafeWireResponse {
    model: String,
    answers: BTreeMap<String, Value>,
    #[serde(default)]
    usage: Value,
}

impl TypeSafeWireResponse {
    /// The answers to `questions` from the pinned model `pin`. An answer
    /// naming another model is refused: TypeSafe must name the model asked;
    /// OpenRouter may name its routed id of it ([`JevPin::answered_by`]).
    /// Every refusal names the service the store reaches.
    pub(super) fn into_response(
        self,
        pin: &JevPin,
        questions: &BTreeMap<String, JudgementQuestion>,
    ) -> Result<JudgementResponse, String> {
        let service = service_label(pin.provider());
        if !pin.answered_by(&self.model) {
            return Err(format!(
                "{service} answered with a different model than configured"
            ));
        }
        if self.answers.len() != questions.len()
            || !questions.keys().all(|key| self.answers.contains_key(key))
        {
            return Err(format!("{service} answers do not match the questions sent"));
        }
        let mut answers = BTreeMap::new();
        for (key, question) in questions {
            let answer = typed_answer(&self.answers[key], question)
                .map_err(|defect| format!("{service} {defect}"))?;
            answers.insert(key.clone(), answer);
        }
        Ok(JudgementResponse {
            model: self.model,
            answers,
            input_tokens: self
                .usage
                .get("input_tokens")
                .and_then(Value::as_u64)
                .unwrap_or(0),
            requests: 1,
            elapsed_us: 0,
        })
    }
}

fn probability(value: Option<&Value>) -> Result<f64, String> {
    value
        .and_then(Value::as_f64)
        .filter(|p| p.is_finite() && (0.0..=1.0).contains(p))
        .ok_or_else(|| "returned a probability outside [0, 1]".to_string())
}

/// `raw` read as the answer to `question`, or what is wrong with it, worded
/// to follow the service's name (`returned a score outside its scale`).
fn typed_answer(raw: &Value, question: &JudgementQuestion) -> Result<JudgementAnswer, String> {
    match question {
        JudgementQuestion::Noul { .. } | JudgementQuestion::CriteriaNoul { .. } => {
            if raw.get("type").and_then(Value::as_str) != Some("noul") {
                return Err("answered a noul with another type".into());
            }
            Ok(JudgementAnswer::Noul {
                yes: probability(raw.get("noul"))?,
            })
        }
        JudgementQuestion::Choice { options, .. } => {
            if raw.get("type").and_then(Value::as_str) != Some("choice") {
                return Err("answered a choice with another type".into());
            }
            let choice = raw
                .get("choice")
                .and_then(Value::as_str)
                .filter(|choice| options.iter().any(|option| option == choice))
                .ok_or("chose an option that was not offered")?
                .to_string();
            let listed = raw
                .get("probabilities")
                .and_then(Value::as_object)
                .filter(|listed| listed.len() == options.len())
                .ok_or("probabilities do not cover the options offered")?;
            let mut probabilities = BTreeMap::new();
            for option in options {
                probabilities.insert(option.clone(), probability(listed.get(option))?);
            }
            Ok(JudgementAnswer::Choice {
                choice,
                probabilities,
                confidence: probability(raw.get("confidence"))?,
            })
        }
        JudgementQuestion::Score { levels, .. } => {
            if raw.get("type").and_then(Value::as_str) != Some("score") {
                return Err("answered a score with another type".into());
            }
            // The legend names each level by its index; it must be the
            // scale that was asked, in its order.
            let legend = raw
                .get("legend")
                .and_then(Value::as_object)
                .filter(|legend| {
                    legend.len() == levels.len()
                        && levels.iter().enumerate().all(|(index, level)| {
                            legend.get(&index.to_string()).and_then(Value::as_str)
                                == Some(level.as_str())
                        })
                })
                .ok_or("scored on another scale than the one asked")?;
            let listed = raw
                .get("probabilities")
                .and_then(Value::as_object)
                .filter(|listed| listed.len() == legend.len())
                .ok_or("probabilities do not cover the levels asked")?;
            let probabilities = (0..levels.len())
                .map(|index| probability(listed.get(&index.to_string())))
                .collect::<Result<Vec<_>, _>>()?;
            let score = raw
                .get("score")
                .and_then(Value::as_f64)
                .filter(|score| {
                    score.is_finite() && (0.0..=(levels.len() - 1) as f64).contains(score)
                })
                .ok_or("returned a score outside its scale")?;
            Ok(JudgementAnswer::Score {
                score,
                probabilities,
                confidence: probability(raw.get("confidence"))?,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::serving::jev_provider::JevProvider;
    use serde_json::json;

    fn typesafe() -> JevPin {
        JevPin::parse(JevProvider::TypeSafe, "jev-1.14.0").expect("pin")
    }

    fn openrouter() -> JevPin {
        JevPin::parse(JevProvider::OpenRouter, "jev-1.14").expect("pin")
    }

    fn questions() -> BTreeMap<String, JudgementQuestion> {
        BTreeMap::from([
            (
                "n".to_string(),
                JudgementQuestion::Noul {
                    instructions: json!("q"),
                },
            ),
            (
                "c".to_string(),
                JudgementQuestion::Choice {
                    instructions: json!("q"),
                    options: vec!["a".into(), "b".into()],
                    described: Default::default(),
                },
            ),
        ])
    }

    fn wire(body: Value) -> TypeSafeWireResponse {
        serde_json::from_value(body).expect("wire body")
    }

    fn valid() -> Value {
        json!({
            "model": "jev-1.14.0",
            "answers": {
                "n": {"type": "noul", "noul": 0.95},
                "c": {"type": "choice", "choice": "a",
                      "probabilities": {"a": 0.8, "b": 0.2}, "confidence": 0.7}
            },
            "usage": {"input_tokens": 296, "output_tokens": 20}
        })
    }

    #[test]
    fn valid_answers_are_typed_and_usage_is_kept() {
        let response = wire(valid())
            .into_response(&typesafe(), &questions())
            .expect("valid");
        assert_eq!(response.input_tokens, 296);
        assert_eq!(response.requests, 1);
        assert_eq!(response.answers["n"], JudgementAnswer::Noul { yes: 0.95 });
        assert_eq!(
            response.answers["c"],
            JudgementAnswer::Choice {
                choice: "a".into(),
                probabilities: BTreeMap::from([("a".into(), 0.8), ("b".into(), 0.2)]),
                confidence: 0.7
            }
        );
    }

    fn scored() -> BTreeMap<String, JudgementQuestion> {
        BTreeMap::from([(
            "s".to_string(),
            JudgementQuestion::Score {
                instructions: json!("q"),
                levels: vec!["answers".into(), "partly".into(), "unrelated".into()],
            },
        )])
    }

    fn valid_score() -> Value {
        json!({
            "model": "jev-1.14.0",
            "answers": {"s": {"type": "score", "score": 0.4, "confidence": 0.8,
                "legend": {"0": "answers", "1": "partly", "2": "unrelated"},
                "probabilities": {"0": 0.7, "1": 0.2, "2": 0.1}}},
            "usage": {"input_tokens": 354}
        })
    }

    #[test]
    fn a_score_keeps_its_levels_in_the_order_asked() {
        let response = wire(valid_score())
            .into_response(&typesafe(), &scored())
            .expect("valid");
        assert_eq!(
            response.answers["s"],
            JudgementAnswer::Score {
                score: 0.4,
                probabilities: vec![0.7, 0.2, 0.1],
                confidence: 0.8
            }
        );
        let mut cases = Vec::new();
        let mut other_scale = valid_score();
        other_scale["answers"]["s"]["legend"]["1"] = json!("unrelated");
        cases.push(other_scale);
        let mut short = valid_score();
        short["answers"]["s"]["probabilities"] = json!({"0": 1.0});
        cases.push(short);
        let mut outside = valid_score();
        outside["answers"]["s"]["score"] = json!(2.5);
        cases.push(outside);
        let mut noul = valid_score();
        noul["answers"]["s"] = json!({"type": "noul", "noul": 0.5});
        cases.push(noul);
        for case in cases {
            assert!(
                wire(case.clone())
                    .into_response(&typesafe(), &scored())
                    .is_err(),
                "accepted {case}"
            );
        }
    }

    #[test]
    fn an_openrouter_answer_may_name_the_routed_snapshot_of_the_model_asked() {
        // OpenRouter adds `id`, `provider` and `usage.cost`; they are read past.
        let routed = |answered: &str| {
            let mut body = valid();
            body["model"] = json!(answered);
            body["id"] = json!("gen-1");
            body["provider"] = json!("TypeSafe");
            body["usage"]["cost"] = json!(0.0001);
            wire(body)
        };
        for answered in [
            "jev-1.14",
            "typesafe/jev-1.14",
            "typesafe/jev-1.14-20261014",
        ] {
            let response = routed(answered)
                .into_response(&openrouter(), &questions())
                .expect(answered);
            assert_eq!(response.input_tokens, 296, "{answered}");
        }
        for answered in [
            "typesafe/jev-1.13-20260917",
            "typesafe/jev-1.14.0",
            "typesafe/jev-1.14-2026101",
            "other/jev-1.14",
        ] {
            let error = routed(answered)
                .into_response(&openrouter(), &questions())
                .expect_err(answered);
            assert_eq!(
                error, "OpenRouter answered with a different model than configured",
                "{answered}"
            );
        }
        // The TypeSafe route keeps its exact rule.
        let error = routed("typesafe/jev-1.14.0")
            .into_response(&typesafe(), &questions())
            .expect_err("TypeSafe names the model asked");
        assert_eq!(
            error,
            "TypeSafe answered with a different model than configured"
        );
    }

    #[test]
    fn answers_that_do_not_match_the_questions_are_rejected() {
        let mut cases = Vec::new();
        let mut other_model = valid();
        other_model["model"] = json!("jev-1.13.0");
        cases.push(other_model);
        let mut missing = valid();
        missing["answers"]
            .as_object_mut()
            .expect("answers")
            .remove("n");
        cases.push(missing);
        let mut extra = valid();
        extra["answers"]["x"] = json!({"type": "noul", "noul": 0.1});
        cases.push(extra);
        let mut out_of_range = valid();
        out_of_range["answers"]["n"]["noul"] = json!(1.2);
        cases.push(out_of_range);
        let mut wrong_type = valid();
        wrong_type["answers"]["n"] = valid()["answers"]["c"].clone();
        cases.push(wrong_type);
        let mut not_offered = valid();
        not_offered["answers"]["c"]["choice"] = json!("z");
        cases.push(not_offered);
        let mut partial = valid();
        partial["answers"]["c"]["probabilities"] = json!({"a": 1.0});
        cases.push(partial);
        let mut no_confidence = valid();
        no_confidence["answers"]["c"]
            .as_object_mut()
            .expect("choice")
            .remove("confidence");
        cases.push(no_confidence);
        for case in cases {
            assert!(
                wire(case.clone())
                    .into_response(&typesafe(), &questions())
                    .is_err(),
                "accepted {case}"
            );
        }
    }

    /// Each defect with the refusal a TypeSafe store reads, word for word as
    /// before the provider existed.
    fn defects() -> Vec<(Value, &'static str)> {
        let mut cases = Vec::new();
        let mut other_model = valid();
        other_model["model"] = json!("jev-1.13.0");
        cases.push((
            other_model,
            "TypeSafe answered with a different model than configured",
        ));
        let mut missing = valid();
        missing["answers"]
            .as_object_mut()
            .expect("answers")
            .remove("n");
        cases.push((missing, "TypeSafe answers do not match the questions sent"));
        let mut extra = valid();
        extra["answers"]["x"] = json!({"type": "noul", "noul": 0.1});
        cases.push((extra, "TypeSafe answers do not match the questions sent"));
        let mut out_of_range = valid();
        out_of_range["answers"]["n"]["noul"] = json!(1.2);
        cases.push((
            out_of_range,
            "TypeSafe returned a probability outside [0, 1]",
        ));
        let mut wrong_type = valid();
        wrong_type["answers"]["n"] = valid()["answers"]["c"].clone();
        cases.push((wrong_type, "TypeSafe answered a noul with another type"));
        let mut not_offered = valid();
        not_offered["answers"]["c"]["choice"] = json!("z");
        cases.push((not_offered, "TypeSafe chose an option that was not offered"));
        let mut partial = valid();
        partial["answers"]["c"]["probabilities"] = json!({"a": 1.0});
        cases.push((
            partial,
            "TypeSafe probabilities do not cover the options offered",
        ));
        cases
    }

    #[test]
    fn a_typesafe_store_reads_each_refusal_in_the_same_words_as_before() {
        for (case, refusal) in defects() {
            let error = wire(case.clone())
                .into_response(&typesafe(), &questions())
                .expect_err("refused");
            assert_eq!(error, refusal, "{case}");
        }
        let mut outside = valid_score();
        outside["answers"]["s"]["score"] = json!(2.5);
        let error = wire(outside)
            .into_response(&typesafe(), &scored())
            .expect_err("outside");
        assert_eq!(error, "TypeSafe returned a score outside its scale");
    }

    #[test]
    fn an_openrouter_store_reads_the_same_refusals_naming_openrouter() {
        for (mut case, refusal) in defects() {
            if case["model"] == "jev-1.14.0" {
                case["model"] = json!("typesafe/jev-1.14-20261014");
            } else {
                case["model"] = json!("typesafe/jev-1.13-20260917");
            }
            let error = wire(case.clone())
                .into_response(&openrouter(), &questions())
                .expect_err("refused");
            assert_eq!(
                error,
                refusal.replacen("TypeSafe", "OpenRouter", 1),
                "{case}"
            );
        }
    }
}
