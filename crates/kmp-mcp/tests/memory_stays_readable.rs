//! A memory that was accepted stays readable: a later write of it, a decision
//! taken back, two label changes at once or a label change in a project store
//! never hide it, move it into the past or stop the writes after it.

use std::path::Path;
use std::sync::Arc;

use kmp_adapter_embedded::EmbeddedKernelStore;
use kmp_application::projection_mutations_for_context_event;
use kmp_mcp::{EmbeddedKernelMcpBackend, KernelMcpServer};
use serde_json::{Value, json};

const ABOUT: &str = "project:readable";

async fn reply(server: &KernelMcpServer, name: &str, arguments: Value) -> Value {
    let request = json!({"jsonrpc":"2.0", "id":1, "method":"tools/call",
        "params":{"name":name,"arguments":arguments}});
    let response = server
        .handle_json_line(&request.to_string())
        .await
        .expect("response");
    let response: Value = serde_json::from_str(&response).expect("JSON");
    response["result"].clone()
}

async fn call(server: &KernelMcpServer, name: &str, arguments: Value) -> Value {
    let result = reply(server, name, arguments).await;
    assert_ne!(result["isError"], true, "{result}");
    result["structuredContent"].clone()
}

/// Commits a write, resuming the review a rich link asks for.
async fn commit(server: &KernelMcpServer, arguments: Value) -> Value {
    let mut written = call(server, "kmp_write_memory", arguments).await;
    if written["status"] == "needs_review" {
        let resume = written["next_actions"]
            .as_array()
            .expect("actions")
            .iter()
            .find(|action| action["arguments"].get("continuation").is_some())
            .expect("continuation")["arguments"]
            .clone();
        written = call(server, "kmp_write_memory", resume).await;
    }
    assert_eq!(written["accepted"], true, "{written}");
    written
}

fn port(text: &str, observed_at: &str, labels: Value) -> Value {
    json!({"about": ABOUT, "actor": "fixture", "labels": labels, "observed_at": observed_at,
        "idempotency_key": format!("port:{text}"),
        "memories": [{"id": "port", "ref": format!("{ABOUT}:entry:gateway-port"),
            "kind": "observation", "summary": format!("The gateway port is {text}."),
            "evidence": format!("Note: port {text}.")}]})
}

async fn on(server: &KernelMcpServer, instant: &str, env: &str) -> Vec<String> {
    call(
        server,
        "kmp_time",
        json!({"about": ABOUT, "move": "goto", "axis": "observed", "at": {"time": instant},
            "dimensions": {"selectors": [{"key": "env", "op": "in", "values": [env]}]}}),
    )
    .await["entries"]
        .as_array()
        .expect("entries")
        .iter()
        .map(|entry| entry["text"].as_str().expect("text").to_string())
        .collect()
}

async fn rebuilt(directory: &Path) {
    EmbeddedKernelStore::open(directory)
        .expect("store")
        .rebuild_projections(projection_mutations_for_context_event)
        .await
        .expect("rebuild");
}

#[tokio::test]
async fn an_update_under_another_label_does_not_reach_the_past() {
    let directory = tempfile::tempdir().expect("store");
    let server = KernelMcpServer::embedded(directory.path()).expect("server");
    let january = port("8080", "2026-01-01T00:00:00Z", json!({"env": ["prod"]}));
    commit(&server, january).await;
    let february = port(
        "9090",
        "2026-02-01T00:00:00Z",
        json!({"env": ["staging"], "team": ["edge"]}),
    );
    commit(&server, february.clone()).await;
    // The same write again is a replay, not another removal.
    commit(&server, february).await;

    for pass in ["live", "replayed"] {
        assert!(
            on(&server, "2026-01-15T00:00:00Z", "prod").await.is_empty(),
            "{pass}: the February value was not known in January"
        );
        assert!(on(&server, "2026-02-15T00:00:00Z", "prod").await.is_empty());
        assert_eq!(
            on(&server, "2026-02-15T00:00:00Z", "staging").await,
            ["The gateway port is 9090."]
        );
        rebuilt(directory.path()).await;
    }
}

fn decision(id: &str, text: &str, observed_at: &str) -> Value {
    json!({"about": ABOUT, "actor": "fixture", "labels": {"topic": ["storage"]},
        "observed_at": observed_at, "idempotency_key": format!("decision:{id}"),
        "memories": [{"id": id, "ref": format!("{ABOUT}:entry:{id}"), "kind": "decision",
            "summary": text, "evidence": format!("{text} (ADR)")}]})
}

fn replaces(from: &str, to: &str, observed_at: &str) -> Value {
    json!({"about": ABOUT, "actor": "fixture", "observed_at": observed_at,
        "idempotency_key": format!("replaces:{from}:{to}"),
        "relations": [{"from": format!("{ABOUT}:entry:{from}"), "to": format!("{ABOUT}:entry:{to}"),
            "rel": "supersedes", "class": "evidential",
            "why": format!("{from} takes the place of {to} after review."),
            "evidence": format!("The ADR states {from} replaces {to}.")}]})
}

#[tokio::test]
async fn a_decision_taken_back_answers_again() {
    let directory = tempfile::tempdir().expect("store");
    let server = KernelMcpServer::embedded(directory.path()).expect("server");
    for write in [
        decision(
            "postgres",
            "The storage engine is Postgres.",
            "2026-01-01T00:00:00Z",
        ),
        decision(
            "sqlite",
            "The storage engine is SQLite.",
            "2026-02-01T00:00:00Z",
        ),
        replaces("sqlite", "postgres", "2026-02-01T00:00:00Z"),
        replaces("postgres", "sqlite", "2026-03-01T00:00:00Z"),
    ] {
        commit(&server, write).await;
    }
    for (from, to, status) in [
        ("postgres", "sqlite", "ACTIVE"),
        ("sqlite", "postgres", "SUPERSEDED"),
    ] {
        let trace = call(
            &server,
            "kmp_trace",
            json!({"about": ABOUT, "from": format!("{ABOUT}:entry:{from}"),
                "to": format!("{ABOUT}:entry:{to}")}),
        )
        .await;
        let summary = trace["summary"].as_str().expect("summary");
        assert!(summary.contains(&format!("Status: {status}")), "{trace}");
    }
    let ask = |cut: Value| {
        let mut arguments = json!({"about": ABOUT, "question": "What is the storage engine?"});
        arguments
            .as_object_mut()
            .expect("object")
            .extend(cut.as_object().expect("object").clone());
        arguments
    };
    for (cut, stands, replaced) in [
        (json!({}), "postgres", "sqlite"),
        (
            json!({"axis": "observed", "as_of": {"time": "2026-02-15T00:00:00Z"}}),
            "sqlite",
            "postgres",
        ),
    ] {
        let answer = call(&server, "kmp_ask", ask(cut)).await;
        assert_eq!(answer["answer_status"], "answered", "{answer}");
        let because = answer["because"].as_array().expect("citations");
        assert!(!because.is_empty(), "{answer}");
        for cited in because {
            assert_eq!(
                cited["claim"],
                format!("{ABOUT}:entry:{stands}"),
                "{answer}"
            );
        }
        let listed = answer["proof"]["superseded"].as_array().expect("list");
        assert_eq!(listed.len(), 1, "{answer}");
        assert_eq!(listed[0]["ref"], format!("{ABOUT}:entry:{replaced}"));
    }
}

async fn relabel(server: &KernelMcpServer, key: &str, change: Value) -> bool {
    let mut arguments = json!({"about": ABOUT, "ref": format!("{ABOUT}:entry:gateway-port"),
        "actor": "fixture", "observed_at": "2026-02-01T00:00:00Z",
        "why": "The register moved the port.", "idempotency_key": key});
    arguments
        .as_object_mut()
        .expect("object")
        .extend(change.as_object().expect("object").clone());
    reply(server, "kmp_relabel", arguments).await["isError"] != true
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn two_label_changes_at_once_never_leave_a_memory_without_labels() {
    let directory = tempfile::tempdir().expect("store");
    let first = Arc::new(KernelMcpServer::embedded(directory.path()).expect("first session"));
    let second = Arc::new(KernelMcpServer::embedded(directory.path()).expect("second session"));
    commit(
        &first,
        port(
            "8080",
            "2026-01-01T00:00:00Z",
            json!({"env": ["prod", "staging"]}),
        ),
    )
    .await;
    for round in 0..12 {
        let (one, other) = (first.clone(), second.clone());
        let take = |server: Arc<KernelMcpServer>, env: &'static str| async move {
            relabel(
                &server,
                &format!("take:{round}:{env}"),
                json!({"remove": {"env": [env]}}),
            )
            .await
        };
        let (prod, staging) = tokio::join!(
            tokio::spawn(take(one, "prod")),
            tokio::spawn(take(other, "staging"))
        );
        let (prod, staging) = (prod.expect("task"), staging.expect("task"));
        assert!(prod ^ staging, "round {round}: exactly one label comes off");
        let gone = if prod { "prod" } else { "staging" };
        assert!(
            relabel(
                &first,
                &format!("back:{round}"),
                json!({"add": {"env": [gone]}})
            )
            .await,
            "round {round}: the memory still takes labels"
        );
    }
}

#[tokio::test]
async fn a_label_change_in_a_project_store_reaches_its_committed_memory() {
    let checkout = tempfile::tempdir().expect("checkout");
    let data_dir = checkout.path().join(".kernel");
    let bundle = checkout.path().join(".kmp/memory.jsonl");
    let native = kmp_embedded::CommitNativeBundle::new(&data_dir, &bundle);
    let server = KernelMcpServer::with_embedded_backend(
        EmbeddedKernelMcpBackend::open_with_engine_and_commit_native(&data_dir, None, Some(native))
            .expect("backend"),
    );
    let committed = || {
        let text = std::fs::read_to_string(&bundle).expect("bundle");
        kmp_embedded::verify_bundle(&text)
            .expect("verified")
            .event_count
    };
    commit(
        &server,
        port("8080", "2026-01-01T00:00:00Z", json!({"env": ["prod"]})),
    )
    .await;
    assert_eq!(committed(), 1);
    let add = json!({"add": {"team": ["edge"]}});
    let mut preview = add.clone();
    preview["options"] = json!({"dry_run": true});
    assert!(relabel(&server, "preview", preview).await);
    assert_eq!(committed(), 1, "a preview publishes nothing");
    assert!(relabel(&server, "add", add).await);
    assert_eq!(committed(), 2);
    commit(
        &server,
        decision("sqlite", "The engine is SQLite.", "2026-02-01T00:00:00Z"),
    )
    .await;
    assert_eq!(committed(), 3);
}
