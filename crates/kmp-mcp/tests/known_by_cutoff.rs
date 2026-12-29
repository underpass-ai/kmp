//! What was in force on Tuesday, by what the memory held on Tuesday: one
//! read bounded on two clocks at once.
//!
//! MySQL is the database since December 1. Postgres is approved on Monday
//! 21, in force from Tuesday 22, seen on Wednesday 23 and recorded on
//! Thursday 24: four days, four clocks.

use kmp_mcp::KernelMcpServer;
use serde_json::{Value, json};

const ABOUT: &str = "project:db";
const MYSQL: &str = "project:db:decision:1";
const POSTGRES: &str = "project:db:decision:2";
const TUESDAY: &str = "2026-12-22T12:00:00Z";

async fn reply(server: &KernelMcpServer, name: &str, arguments: Value) -> Value {
    let reply = server
        .handle_json_line(
            &json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                    "params": {"name": name, "arguments": arguments}})
            .to_string(),
        )
        .await
        .expect("answered");
    serde_json::from_str(&reply).expect("JSON")
}

async fn call(server: &KernelMcpServer, name: &str, arguments: Value) -> Value {
    let reply = reply(server, name, arguments).await;
    assert_ne!(reply["result"]["isError"], true, "{name}: {reply}");
    reply["result"]["structuredContent"].clone()
}

fn decision(
    id: &str,
    sequence: u32,
    text: &str,
    [occurred, valid, observed, ingested]: [&str; 4],
) -> Value {
    json!({"id": id, "kind": "decision", "text": text, "coordinates": [{
        "dimension": "process", "scope_id": "process:db", "sequence": sequence,
        "occurred_at": occurred, "valid_from": valid,
        "observed_at": observed, "ingested_at": ingested}]})
}

fn postgres() -> Value {
    decision(
        POSTGRES,
        2,
        "The main database is Postgres. It replaces MySQL.",
        [
            "2026-12-21T09:00:00Z",
            "2026-12-22T00:00:00Z",
            "2026-12-23T09:00:00Z",
            "2026-12-24T09:00:00Z",
        ],
    )
}

async fn store(dir: &std::path::Path, entries: Value, relations: Value) -> KernelMcpServer {
    let server = KernelMcpServer::embedded(dir).expect("embedded");
    call(
        &server,
        "kmp_ingest",
        json!({"about": ABOUT, "idempotency_key": "four-days",
            "memory": {
                "dimensions": [{"id": "process:db", "kind": "process"}],
                "entries": entries,
                "relations": relations,
                "evidence": [{"id": format!("evidence:{ABOUT}:2"), "supports": [POSTGRES],
                    "text": "Approval note: the main database is Postgres from Tuesday.",
                    "source": "approval note"}]},
            "provenance": {"source_kind": "human", "source_agent": "tester",
                "observed_at": "2026-12-24T09:00:00Z"}}),
    )
    .await;
    server
}

async fn four_days(dir: &std::path::Path) -> KernelMcpServer {
    let since = "2026-12-01T09:00:00Z";
    store(
        dir,
        json!([
            decision(MYSQL, 1, "The main database is MySQL.", [since; 4]),
            postgres()
        ]),
        json!([{"from": POSTGRES, "to": MYSQL, "rel": "supersedes", "class": "evidential",
            "why": "Postgres was approved to replace MySQL.", "evidence": "Approval on Monday.",
            "confidence": "high"}]),
    )
    .await
}

fn on_tuesday(verb: &str, known_by: Option<(&str, &str)>) -> Value {
    let mut arguments = json!({"about": ABOUT, "as_of": {"time": TUESDAY}, "axis": "validity"});
    if verb == "kmp_ask" {
        arguments["question"] = json!("What is the main database?");
    }
    if let Some((time, axis)) = known_by {
        arguments["known_by"] = json!({"time": time, "axis": axis});
    }
    arguments
}

fn cites(answer: &Value, entry: &str) -> bool {
    answer["because"].to_string().contains(entry)
}

#[tokio::test]
async fn the_cutoff_separates_what_was_true_on_tuesday_from_what_could_be_said_on_tuesday() {
    let dir = tempfile::tempdir().expect("store");
    let server = four_days(dir.path()).await;

    let true_then = call(&server, "kmp_ask", on_tuesday("kmp_ask", None)).await;
    assert!(cites(&true_then, POSTGRES), "{true_then}");
    assert!(!cites(&true_then, MYSQL), "{true_then}");
    assert!(true_then["proof"].get("known_by").is_none(), "{true_then}");

    for axis in ["ingested", "observed"] {
        let sayable = call(
            &server,
            "kmp_ask",
            on_tuesday("kmp_ask", Some((TUESDAY, axis))),
        )
        .await;
        assert!(cites(&sayable, MYSQL), "{axis}: {sayable}");
        assert!(
            !sayable["proof"]["evidence"].to_string().contains(POSTGRES),
            "nothing learned later is proof: {axis}: {sayable}"
        );
        assert_eq!(
            sayable["proof"]["superseded"],
            json!([]),
            "a replacement nobody knew of retires nothing: {axis}: {sayable}"
        );
        assert_eq!(
            sayable["proof"]["known_by"],
            json!({"time": TUESDAY, "axis": axis})
        );
        assert_eq!(sayable["proof"]["axis"], "validity");
        assert_eq!(sayable["proof"]["as_of"], TUESDAY);
    }
}

#[tokio::test]
async fn each_clock_moves_its_own_cutoff() {
    let dir = tempfile::tempdir().expect("store");
    let server = four_days(dir.path()).await;
    // Seen on Wednesday, recorded on Thursday: on Wednesday night the two
    // clocks disagree.
    let wednesday = "2026-12-23T20:00:00Z";
    for (axis, standing) in [("observed", POSTGRES), ("ingested", MYSQL)] {
        let answer = call(
            &server,
            "kmp_ask",
            on_tuesday("kmp_ask", Some((wednesday, axis))),
        )
        .await;
        assert!(cites(&answer, standing), "{axis}: {answer}");
    }
    // The cutoff is inclusive.
    let recorded = "2026-12-24T09:00:00Z";
    let answer = call(
        &server,
        "kmp_ask",
        on_tuesday("kmp_ask", Some((recorded, "ingested"))),
    )
    .await;
    assert!(cites(&answer, POSTGRES), "{answer}");
}

#[tokio::test]
async fn an_unknown_the_cutoff_caused_names_what_was_learned_later() {
    let dir = tempfile::tempdir().expect("store");
    let server = store(dir.path(), json!([postgres()]), json!([])).await;

    let too_early = call(
        &server,
        "kmp_ask",
        on_tuesday("kmp_ask", Some((TUESDAY, "ingested"))),
    )
    .await;
    assert_eq!(too_early["answer"], "UNKNOWN", "{too_early}");
    assert_eq!(too_early["unknown_reason"], "out_of_window", "{too_early}");
    assert_eq!(
        too_early["proof"]["nearest_outside"],
        json!({"ref": POSTGRES, "time": "2026-12-24T09:00:00Z", "axis": "ingested"}),
        "{too_early}"
    );
    assert!(
        too_early["summary"]
            .as_str()
            .is_some_and(|summary| summary.contains("became known after the cutoff")),
        "{too_early}"
    );

    let mut never = on_tuesday("kmp_ask", Some((TUESDAY, "ingested")));
    never["question"] = json!("Who audits the payroll spreadsheet?");
    let never = call(&server, "kmp_ask", never).await;
    assert_eq!(never["answer"], "UNKNOWN", "{never}");
    assert_eq!(never["proof"]["nearest_outside"], Value::Null, "{never}");
    assert_ne!(never["unknown_reason"], "out_of_window", "{never}");
}

#[tokio::test]
async fn wake_stands_on_the_same_two_clocks() {
    let dir = tempfile::tempdir().expect("store");
    let server = four_days(dir.path()).await;
    let woken = call(
        &server,
        "kmp_wake",
        on_tuesday("kmp_wake", Some((TUESDAY, "ingested"))),
    )
    .await;
    let evidence = woken["proof"]["evidence"].to_string();
    assert!(evidence.contains(MYSQL), "{woken}");
    assert!(!evidence.contains(POSTGRES), "{woken}");
    assert_eq!(woken["proof"]["superseded"], json!([]), "{woken}");
    assert_eq!(woken["proof"]["known_by"]["axis"], "ingested", "{woken}");
}

#[tokio::test]
async fn a_cutoff_that_cannot_be_read_is_refused_with_its_reason() {
    let dir = tempfile::tempdir().expect("store");
    let server = four_days(dir.path()).await;

    let mut alone = on_tuesday("kmp_ask", Some((TUESDAY, "ingested")));
    let arguments = alone.as_object_mut().expect("arguments");
    arguments.remove("as_of");
    arguments.remove("axis");
    let refused = reply(&server, "kmp_ask", alone).await;
    assert!(refused.to_string().contains("as_of"), "{refused}");
    assert!(refused["result"]["isError"] == true || refused.get("error").is_some());

    let wrong = on_tuesday("kmp_ask", Some((TUESDAY, "validity")));
    let refused = reply(&server, "kmp_ask", wrong).await;
    assert!(refused.to_string().contains("known_by"), "{refused}");
    assert!(refused["result"]["isError"] == true || refused.get("error").is_some());
}

#[tokio::test]
async fn a_continuation_keeps_the_cutoff_and_dropping_it_is_another_question() {
    let dir = tempfile::tempdir().expect("store");
    let server = four_days(dir.path()).await;
    let mut small = on_tuesday("kmp_wake", Some(("2026-12-31T00:00:00Z", "ingested")));
    small["page"] = json!({"entries": 1});
    let first = call(&server, "kmp_wake", small.clone()).await;
    let next = first["projection"]["next_action"]["arguments"].clone();
    call(&server, "kmp_wake", next).await;

    small["page"]["cursor"] = first["projection"]["page"]["next_cursor"].clone();
    call(&server, "kmp_wake", small.clone()).await;
    small.as_object_mut().expect("arguments").remove("known_by");
    let refused = reply(&server, "kmp_wake", small).await;
    assert!(
        refused["result"]["isError"] == true || refused.get("error").is_some(),
        "{refused}"
    );
}
