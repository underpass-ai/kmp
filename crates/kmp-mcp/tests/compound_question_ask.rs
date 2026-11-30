//! #955 through the embedded engine: a question with a memory's words and
//! one more clause answers the memory in part instead of UNKNOWN, through
//! the lexical index as through the whole about.
#[path = "support/write_neighborhood_fixture.rs"]
mod fixture;
use fixture::{call, scratch};
use kmp_mcp::KernelMcpServer;
use serde_json::{Value, json};

const ABOUT: &str = "project:k2";

async fn write(server: &KernelMcpServer, key: &str, text: &str) {
    let result = call(
        server,
        "kmp_write_memory",
        json!({"about":ABOUT,"idempotency_key":key,"labels":{"source":["qa"]},
            "memories":[{"id":"m","kind":"observation","summary":text,"summary_en":text,
                "evidence":"ops note"}]}),
    )
    .await;
    assert_eq!(result["status"], "committed", "{result}");
}

async fn ask(server: &KernelMcpServer, question: &str) -> Value {
    call(
        server,
        "kmp_ask",
        json!({"about":ABOUT,"question":question}),
    )
    .await
}

fn cites_the_host(answer: &Value) -> bool {
    let because = answer["because"].as_array().cloned().unwrap_or_default();
    let evidence = answer["proof"]["evidence"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    !because.is_empty()
        && because.iter().all(|reason| {
            evidence.iter().any(|item| {
                item["id"] == reason["ref"]
                    && item["supports"][0]
                        .as_str()
                        .is_some_and(|memory| memory.contains("staging-database-host"))
            })
        })
}

#[tokio::test]
async fn a_question_with_one_more_clause_answers_the_memory_in_part() {
    let dir = scratch();
    let server = KernelMcpServer::embedded(dir.path()).expect("server");
    write(
        &server,
        "k2-1",
        "The staging database host is db-a.internal.",
    )
    .await;
    // Memories that share the words of the clause after the subject, or
    // one word of the subject, and answer neither.
    for index in 0..12 {
        write(
            &server,
            &format!("noise-changed-{index}"),
            &format!("The billing queue was changed last on day {index}."),
        )
        .await;
        write(
            &server,
            &format!("noise-database-{index}"),
            &format!("The production database replica count is {index}."),
        )
        .await;
    }

    let short = ask(&server, "What is the staging database host?").await;
    assert_eq!(short["answer_status"], "answered", "{short}");
    assert!(cites_the_host(&short), "{short}");

    for (question, not_found) in [
        (
            "What is the staging database host, and is any older value marked replaced?",
            "older",
        ),
        (
            "What is the staging database host and who changed it last?",
            "changed",
        ),
        (
            "Tell me the staging database host please, I need it for the deployment checklist tonight",
            "deployment",
        ),
    ] {
        let answer = ask(&server, question).await;
        assert_eq!(answer["answer_status"], "partial", "{question}: {answer}");
        assert!(cites_the_host(&answer), "{question}: {answer}");
        let summary = answer["summary"].as_str().expect("summary");
        assert!(summary.contains("for part of:"), "{summary}");
        assert!(summary.contains("not found:"), "{summary}");
        assert!(summary.contains(not_found), "{summary}");
        assert!(!summary.contains("not found: staging"), "{summary}");
    }

    // A compound question about neither stays UNKNOWN.
    let neither = ask(
        &server,
        "What is the production billing endpoint, and who owns it?",
    )
    .await;
    assert_eq!(neither["answer_status"], "unknown", "{neither}");
}
