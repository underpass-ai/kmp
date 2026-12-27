//! What a writer hands over is either refused with its reason or can be
//! answered later: clocks no read could make sense of do not get in, accents
//! written apart are the same words, a memory still to come is named with its
//! date, sessions writing at once do not share a sequence, and a directory
//! that takes no log does not stop the server.

#[path = "support/isolated_home.rs"]
mod isolated_home;
#[path = "support/unbridged_server.rs"]
mod unbridged_server;

use std::collections::BTreeSet;
use std::io::Write;
use std::process::Stdio;
use std::sync::Arc;

use kmp_mcp::KernelMcpServer;
use serde_json::{Value, json};

const ABOUT: &str = "project:answerable";
const ROUNDS: usize = 12;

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

async fn ask(server: &KernelMcpServer, question: &str) -> Value {
    let result = reply(
        server,
        "kmp_ask",
        json!({"about": ABOUT, "question": question}),
    )
    .await;
    assert_ne!(result["isError"], true, "{result}");
    result["structuredContent"].clone()
}

fn memory(id: &str, text: &str, clocks: Value) -> Value {
    let mut memory = json!({"id": id, "kind": "observation", "summary": text, "evidence": text});
    for (clock, value) in clocks.as_object().expect("clocks") {
        memory[clock] = value.clone();
    }
    json!({"about": ABOUT, "actor": "tester", "labels": {"topic": ["ops"]},
        "observed_at": "2026-09-01T08:00:00Z", "idempotency_key": format!("write:{id}"),
        "memories": [memory]})
}

fn entry(id: &str, clocks: Value) -> Value {
    let mut coordinate = json!({"dimension": "topic", "scope_id": "topic:ops"});
    for (clock, value) in clocks.as_object().expect("clocks") {
        coordinate[clock] = value.clone();
    }
    json!({"about": ABOUT, "idempotency_key": format!("ingest:{id}"),
        "provenance": {"source_kind": "agent", "source_agent": "tester",
            "observed_at": "2026-09-01T08:00:00Z"},
        "memory": {"dimensions": [{"id": "topic:ops", "kind": "topic"}],
            "entries": [{"id": format!("{ABOUT}:entry:{id}"), "kind": "observation",
                "text": format!("The freeze {id} is active."), "coordinates": [coordinate]}]}})
}

#[tokio::test]
async fn clocks_no_read_could_use_are_refused_by_both_writers() {
    let store = tempfile::tempdir().expect("store");
    let server = unbridged_server::open(store.path());
    let backwards = json!({"valid_from": "2026-03-10T00:00:00Z",
        "valid_until": "2026-03-01T00:00:00Z"});
    let ahead = json!({"observed_at": "2099-01-01T00:00:00Z"});

    for (clocks, field) in [(&backwards, "valid_until"), (&ahead, "observed_at")] {
        let written = reply(
            &server,
            "kmp_write_memory",
            memory(field, "The freeze is active.", clocks.clone()),
        )
        .await;
        assert_ne!(written["structuredContent"]["accepted"], true, "{written}");
        assert!(written.to_string().contains(field), "{written}");

        let ingested = reply(&server, "kmp_ingest", entry(field, clocks.clone())).await;
        assert_eq!(ingested["isError"], true, "{ingested}");
        assert!(ingested.to_string().contains(field), "{ingested}");
    }

    let sound = json!({"observed_at": "2026-03-01T00:00:00Z",
        "valid_from": "2026-03-01T00:00:00Z", "valid_until": "2026-03-10T00:00:00Z"});
    let ingested = reply(&server, "kmp_ingest", entry("sound", sound)).await;
    assert_ne!(ingested["isError"], true, "{ingested}");
}

#[tokio::test]
async fn accents_written_apart_are_the_same_words() {
    let composed = "José lleva la migración en Málaga.";
    let decomposed = "Jose\u{301} lleva la migracio\u{301}n en Ma\u{301}laga.";
    for stored in [composed, decomposed] {
        let store = tempfile::tempdir().expect("store");
        let server = unbridged_server::open(store.path());
        let mut arguments = entry("migration", json!({"observed_at": "2026-09-01T08:00:00Z"}));
        arguments["memory"]["entries"][0]["text"] = json!(stored);
        let ingested = reply(&server, "kmp_ingest", arguments).await;
        assert_ne!(ingested["isError"], true, "{ingested}");
        for question in [
            "¿Quién lleva la migración en Málaga?",
            "¿Quie\u{301}n lleva la migracio\u{301}n en Ma\u{301}laga?",
        ] {
            let answer = ask(&server, question).await;
            assert_ne!(answer["answer"], "UNKNOWN", "{answer}");
        }
    }
}

#[tokio::test]
async fn a_memory_still_to_come_is_named_with_the_date_it_starts() {
    let store = tempfile::tempdir().expect("store");
    let server = unbridged_server::open(store.path());
    let written = reply(
        &server,
        "kmp_write_memory",
        memory(
            "billing",
            "The billing API moves to version 3.",
            json!({"valid_from": "2099-01-01T00:00:00Z"}),
        ),
    )
    .await;
    assert_eq!(written["structuredContent"]["accepted"], true, "{written}");
    let reference = &written["structuredContent"]["generated_refs"][0];

    let answer = ask(&server, "When does the billing API move to version 3?").await;
    assert_eq!(answer["answer"], "UNKNOWN", "{answer}");
    assert_eq!(answer["unknown_reason"], "out_of_window", "{answer}");
    let nearest = &answer["proof"]["nearest_outside"];
    assert_eq!(&nearest["ref"], reference, "{answer}");
    assert_eq!(nearest["time"], "2099-01-01T00:00:00Z", "{answer}");
    assert_eq!(nearest["axis"], "validity", "{answer}");
    assert!(
        answer["summary"]
            .as_str()
            .is_some_and(|summary| summary.contains("not in force yet")),
        "{answer}"
    );

    // One that has nothing to do with the question is not offered.
    let answer = ask(&server, "Who owns the parking garage keys?").await;
    assert!(answer["proof"]["nearest_outside"].is_null(), "{answer}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn sessions_writing_at_once_do_not_share_a_sequence() {
    let store = tempfile::tempdir().expect("store");
    let sessions = (0..4)
        .map(|_| Arc::new(KernelMcpServer::embedded(store.path()).expect("session")))
        .collect::<Vec<_>>();
    // Every round starts together, so the sessions read the same highest
    // sequence unless something makes them read it again.
    let together = Arc::new(tokio::sync::Barrier::new(sessions.len()));
    let mut writers = tokio::task::JoinSet::new();
    for (session, server) in sessions.iter().enumerate() {
        let (server, together) = (server.clone(), together.clone());
        writers.spawn(async move {
            for round in 0..ROUNDS {
                let id = format!("s{session}r{round}");
                let clocks = json!({"observed_at": "2026-09-01T08:00:00Z"});
                together.wait().await;
                let written = reply(&server, "kmp_ingest", entry(&id, clocks)).await;
                assert_ne!(written["isError"], true, "{written}");
            }
        });
    }
    while let Some(writer) = writers.join_next().await {
        writer.expect("no write is refused");
    }
    let mut sequences = BTreeSet::new();
    for session in 0..4 {
        for round in 0..ROUNDS {
            let stored = reply(
                &sessions[0],
                "kmp_inspect",
                json!({"about": ABOUT, "ref": format!("{ABOUT}:entry:s{session}r{round}"),
                    "include": {"raw": true}}),
            )
            .await;
            let coordinate = &stored["structuredContent"]["raw"][0]["coordinates"][0];
            let sequence = coordinate["sequence"]
                .as_u64()
                .unwrap_or_else(|| panic!("{stored}"));
            assert!(sequences.insert(sequence), "{sequence} twice: {stored}");
        }
    }
}

#[cfg(unix)]
#[test]
fn a_place_that_takes_no_log_does_not_stop_the_server() {
    use std::os::unix::fs::PermissionsExt;

    let store = tempfile::tempdir().expect("store");
    drop(KernelMcpServer::embedded(store.path()).expect("a store"));
    let logs = store.path().join("logs");
    std::fs::create_dir_all(&logs).expect("logs");
    let allow = |mode| {
        std::fs::set_permissions(&logs, std::fs::Permissions::from_mode(mode)).expect("permissions")
    };
    allow(0o555);
    if std::fs::write(logs.join("probe"), "").is_ok() {
        // Root writes anywhere, so there is nothing to observe.
        return;
    }

    let mut child = isolated_home::command(env!("CARGO_BIN_EXE_kmp-mcp"))
        .env("KMP_MCP_BACKEND", "embedded")
        .env("KMP_MCP_DATA_DIR", store.path())
        .env("KMP_VIEWER_ADDR", "off")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the binary starts");
    let hello = json!({"jsonrpc": "2.0", "id": 1, "method": "initialize",
        "params": {"protocolVersion": "2025-06-18", "capabilities": {},
            "clientInfo": {"name": "test", "version": "1"}}});
    writeln!(child.stdin.take().expect("stdin"), "{hello}").expect("written");
    let output = child.wait_with_output().expect("it ends with its input");
    allow(0o755);
    let complaint = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{complaint}");
    assert!(
        String::from_utf8_lossy(&output.stdout).contains("serverInfo"),
        "{complaint}"
    );
    assert!(complaint.contains("no log file"), "{complaint}");
}

#[test]
fn uninstall_ends_well_when_only_the_committed_memory_stays() {
    let machine = tempfile::tempdir().expect("machine");
    let at = |relative: &str| machine.path().join(relative);
    for directory in ["home", "config", "data", "repository/.git"] {
        std::fs::create_dir_all(at(directory)).expect("directory");
    }
    let run = |arguments: &[&str], input: &str| {
        let mut child = isolated_home::command(env!("CARGO_BIN_EXE_kmp-mcp"))
            .args(arguments)
            .current_dir(at("repository"))
            // The survey finds engines on PATH, and this machine's is not ours.
            .env("PATH", at("home"))
            .env("HOME", at("home"))
            .env("XDG_CONFIG_HOME", at("config"))
            .env("XDG_DATA_HOME", at("data"))
            .env("KMP_VIEWER_ADDR", "off")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the binary starts");
        let mut stdin = child.stdin.take().expect("stdin");
        stdin.write_all(input.as_bytes()).expect("written");
        drop(stdin);
        child.wait_with_output().expect("it ends")
    };
    let write = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": {"name": "kmp_write_memory",
            "arguments": memory("port", "The gateway port is 8080.", json!({}))}});
    run(&[], &format!("{write}\n"));
    let bundle = at("repository/.kmp/memory.jsonl");
    assert!(bundle.is_file(), "a project store commits its memory");

    let output = run(&["uninstall", "--apply"], "");
    let said = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{said}");
    assert!(said.contains("Kept on purpose"), "{said}");
    assert!(bundle.is_file(), "{said}");
    assert!(!at("repository/.kernel").exists(), "{said}");
}
