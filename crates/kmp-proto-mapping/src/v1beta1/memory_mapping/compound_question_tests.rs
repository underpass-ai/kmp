//! A question that asks what a memory states and then one more thing (#955).
//!
//! The memory states the question's subject; the clause after it asks what no
//! memory states. Asked alone, the subject is answered. Asked with the clause,
//! the answer is the subject and the words of the clause are named as not
//! found, as the anchored gate already does when the subject is an identifier.
use kmp_proto::v1beta1::AnswerStatus;

use super::anchored_gate_tests::{ask_in, cited, missing, status, store_related};
use super::ask_gate::AskGate;
use super::morphology::Morphology;
use super::question_contract::QuestionContract;
use super::responses::UNANSWERED;

const STAGING: &[(&str, &str, &str)] = &[(
    "observation:staging-host",
    "observation",
    "The staging database host is db-a.internal.",
)];

fn ask(question: &str) -> kmp_proto::v1beta1::AskResponse {
    ask_over(STAGING, question)
}

fn ask_over(entries: &[(&str, &str, &str)], question: &str) -> kmp_proto::v1beta1::AskResponse {
    ask_in(
        Some(AskGate::anchored(true)),
        question,
        store_related(entries, &[]),
    )
}

fn leads(question: &str) -> bool {
    QuestionContract::read(question, &Morphology::for_language(None))
        .leading_clause()
        .is_some()
}

#[test]
fn the_subject_asked_alone_is_answered() {
    let response = ask("What is the staging database host?");

    assert_eq!(status(&response), AnswerStatus::Answered);
    assert_eq!(cited(&response), ["observation:staging-host"]);
}

#[test]
fn the_subject_asked_with_one_more_clause_is_partial_and_names_the_rest() {
    for (question, not_found) in [
        (
            "What is the staging database host, and is any older value marked replaced?",
            &["older", "value", "marked", "replaced"][..],
        ),
        (
            "What is the staging database host and who changed it last?",
            &["changed", "last"][..],
        ),
        (
            "Tell me the staging database host please, I need it for the deployment checklist tonight",
            &["need", "deployment", "checklist", "tonight"][..],
        ),
    ] {
        let response = ask(question);

        assert_eq!(status(&response), AnswerStatus::Partial, "{question}");
        assert_ne!(response.answer, UNANSWERED, "{question}");
        assert_eq!(cited(&response), ["observation:staging-host"], "{question}");
        let missing = missing(&response);
        for word in not_found {
            assert!(missing.iter().any(|m| m == word), "{question}: {missing:?}");
        }
        for word in ["staging", "database", "host"] {
            assert!(
                !missing.iter().any(|m| m == word),
                "{question}: {missing:?}"
            );
        }
        assert!(
            response.summary.contains("for part of:"),
            "{}",
            response.summary
        );
        assert!(
            response.summary.contains("; not found: "),
            "{}",
            response.summary
        );
    }
}

#[test]
fn a_long_tail_after_the_subject_does_not_hide_it() {
    let question = "What is the staging database host, and is any older value for it marked replaced by the migration team during the last quarterly review of the platform?";
    let response = ask(question);

    assert_eq!(status(&response), AnswerStatus::Partial);
    assert_eq!(cited(&response), ["observation:staging-host"]);
    let missing = missing(&response);
    for word in ["older", "migration", "quarterly", "platform"] {
        assert!(missing.iter().any(|m| m == word), "{missing:?}");
    }
}

#[test]
fn a_memory_that_states_the_rest_too_answers_the_whole_question() {
    let entries = [(
        "observation:staging-host",
        "observation",
        "The staging database host is db-a.internal; Alice changed it last.",
    )];
    let response = ask_over(
        &entries,
        "What is the staging database host and who changed it last?",
    );

    assert_eq!(status(&response), AnswerStatus::Answered);
    assert_eq!(cited(&response), ["observation:staging-host"]);
    assert!(missing(&response).is_empty(), "{:?}", missing(&response));
}

#[test]
fn a_memory_about_neither_clause_stays_unknown() {
    let entries = [(
        "observation:billing-retry",
        "observation",
        "The billing service retry policy is three attempts.",
    )];
    for question in [
        "What is the staging database host, and is any older value marked replaced?",
        "What is the staging database host and who changed it last?",
    ] {
        let response = ask_over(&entries, question);

        assert_eq!(status(&response), AnswerStatus::Unknown, "{question}");
        assert_eq!(response.answer, UNANSWERED, "{question}");
    }
}

#[test]
fn a_memory_that_states_only_the_rest_is_not_cited_for_the_subject() {
    // The clause after the subject is never a focus of its own: a memory
    // that says who changed something is not an answer about the host.
    let entries = [(
        "observation:changed",
        "observation",
        "Alice changed the billing retry policy last week.",
    )];
    let response = ask_over(
        &entries,
        "What is the staging database host and who changed it last?",
    );

    assert_eq!(status(&response), AnswerStatus::Unknown);
    assert_eq!(response.answer, UNANSWERED);
}

#[test]
fn without_the_gate_the_question_reads_as_it_always_did() {
    let response = ask_in(
        None,
        "What is the staging database host, and is any older value marked replaced?",
        store_related(STAGING, &[]),
    );

    assert_eq!(response.answer, UNANSWERED);
    assert!(response.because.is_empty());
}

#[test]
fn a_gate_that_allows_no_partial_answer_reads_the_whole_question() {
    // Half an answer is not one there: the clause is never read apart, so
    // the memory is neither cited nor reported as the whole answer.
    let response = ask_in(
        Some(AskGate::anchored(false)),
        "What is the staging database host and who changed it last?",
        store_related(STAGING, &[]),
    );

    assert_eq!(status(&response), AnswerStatus::Unknown);
    assert_eq!(response.answer, UNANSWERED);
}

#[test]
fn a_spanish_question_is_read_by_its_clauses_too() {
    let entries = [(
        "observation:host-staging",
        "observation",
        "El host de la base de datos de staging es db-a.internal.",
    )];
    let response = ask_over(
        &entries,
        "¿Cuál es el host de la base de datos de staging, y quién lo cambió por última vez?",
    );

    assert_eq!(status(&response), AnswerStatus::Partial);
    assert_eq!(cited(&response), ["observation:host-staging"]);
    assert!(
        missing(&response).iter().any(|m| m == "cambió"),
        "{:?}",
        missing(&response)
    );
}

#[test]
fn a_list_or_a_one_word_subject_opens_no_clause() {
    // Coordinated nouns are one subject, and a lone word is no subject a
    // memory is found by.
    assert!(!leads(
        "What is the retry and backoff policy of the staging database?"
    ));
    assert!(!leads(
        "Which decisions, contracts, limits and pending work exist?"
    ));
    assert!(!leads("What is the host, and who changed it last?"));
    assert!(!leads("What is the staging database host?"));
    // What follows the clause must ask something.
    assert!(!leads("What is the staging database host, and why?"));
    assert!(leads(
        "What is the staging database host and who changed it last?"
    ));
    assert!(leads(
        "Tell me the staging database host please, I need it tonight"
    ));
}

#[test]
fn an_identifier_question_is_still_decided_by_its_anchor() {
    let entries = [(
        "observation:svc-137-owner",
        "observation",
        "The payments team owns svc-137.",
    )];
    let response = ask_over(
        &entries,
        "Which team owns svc-137, and is any older owner marked replaced?",
    );

    assert_eq!(status(&response), AnswerStatus::Partial);
    assert_eq!(cited(&response), ["observation:svc-137-owner"]);
    assert!(
        response.summary.contains("not found: "),
        "{}",
        response.summary
    );
}

#[test]
fn a_word_the_clause_asks_is_never_dropped_from_its_bar() {
    // `current`, `release` and `version` ask what the memory does not
    // state: the clause asks four concepts, the memory states two.
    let response =
        ask("What is the current release version of the staging database, and who approved it?");

    assert_eq!(status(&response), AnswerStatus::Unknown);
    assert_eq!(response.answer, UNANSWERED);
}

#[test]
fn what_the_clause_asks_and_no_memory_states_is_named_too() {
    let response = ask("What is the staging database host port, and who approved it?");

    assert_eq!(status(&response), AnswerStatus::Partial);
    let missing = missing(&response);
    assert!(missing.iter().any(|m| m == "port"), "{missing:?}");
    assert!(missing.iter().any(|m| m == "approved"), "{missing:?}");
}

#[test]
fn a_framing_phrase_before_the_question_is_not_its_subject() {
    let response = ask("In the staging database, what is the retry policy?");

    assert_eq!(status(&response), AnswerStatus::Unknown);
    assert!(!leads("In the staging database, what is the retry policy?"));
}
