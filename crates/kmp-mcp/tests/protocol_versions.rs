//! The MCP revisions the released binary speaks over stdio: the handshake
//! ones, answered with the revision the client asked for, and the stateless
//! one, where every request declares its own and nothing precedes it.
#[path = "support/isolated_home.rs"]
mod isolated_home;

use std::io::Write;
use std::process::Stdio;

use serde_json::{Value, json};

const STATELESS: &str = "2026-07-28";

/// The replies of one fresh server to `requests`, in order.
fn replies(requests: &[Value]) -> Vec<Value> {
    let data = tempfile::tempdir().expect("store dir");
    let home = tempfile::tempdir().expect("home dir");
    let mut child = isolated_home::command(env!("CARGO_BIN_EXE_kmp-mcp"))
        .env("KMP_MCP_DATA_DIR", data.path())
        .env("HOME", home.path())
        .env("XDG_DATA_HOME", home.path().join("data"))
        .env("XDG_CONFIG_HOME", home.path().join("config"))
        .env("KMP_VIEWER_ADDR", "off")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("server starts");
    let mut stdin = child.stdin.take().expect("stdin");
    for request in requests {
        writeln!(stdin, "{request}").expect("request written");
    }
    drop(stdin);
    let output = child.wait_with_output().expect("server exits");
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout)
        .expect("UTF-8")
        .lines()
        .map(|line| serde_json::from_str(line).expect("JSON reply"))
        .collect()
}

fn initialize(version: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
        "protocolVersion": version, "capabilities": {},
        "clientInfo": {"name": "versions", "version": "1"}}})
}

fn stateless(id: u64, method: &str, version: &str, mut params: Value) -> Value {
    params["_meta"] = json!({
        "io.modelcontextprotocol/protocolVersion": version,
        "io.modelcontextprotocol/clientInfo": {"name": "versions", "version": "1"},
        "io.modelcontextprotocol/clientCapabilities": {}
    });
    json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})
}

#[test]
fn initialize_answers_the_revision_the_client_asked_for() {
    for (requested, answered) in [
        ("2024-11-05", "2024-11-05"),
        ("2025-03-26", "2024-11-05"),
        ("2025-06-18", "2025-06-18"),
        ("2025-11-25", "2025-11-25"),
        ("2026-07-28", "2025-11-25"),
    ] {
        let replies = replies(&[
            initialize(requested),
            json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}),
        ]);
        assert_eq!(replies[0]["result"]["protocolVersion"], answered);
        // What only the stateless dialect carries stays out of this one.
        for reply in &replies {
            assert!(reply["result"].get("resultType").is_none(), "{reply}");
        }
        assert!(replies[1]["result"].get("ttlMs").is_none());
    }
}

#[test]
fn a_stateless_client_needs_no_handshake() {
    let about = "test:protocol-versions";
    let write = json!({"name": "kmp_ingest", "arguments": {
        "about": about,
        "idempotency_key": "protocol-versions-1",
        "memory": {
            "dimensions": [{"id": "timeline:versions", "kind": "timeline"}],
            "entries": [{
                "id": "test:protocol-versions:decision:handshake", "kind": "decision",
                "text": "The stateless dialect opens without a handshake.",
                "coordinates": [{"dimension": "timeline", "scope_id": "timeline:versions",
                    "occurred_at": "2026-12-27T10:00:00Z", "sequence": 1}]
            }],
            "relations": [], "evidence": []
        }
    }});
    let ask = json!({"name": "kmp_ask", "arguments": {
        "about": about, "question": "Does the stateless dialect open without a handshake?"}});
    let replies = replies(&[
        stateless(1, "server/discover", STATELESS, json!({})),
        stateless(2, "tools/list", STATELESS, json!({})),
        stateless(3, "tools/call", STATELESS, write),
        stateless(4, "tools/call", STATELESS, ask),
    ]);

    let discovered = &replies[0]["result"];
    assert_eq!(
        discovered["supportedVersions"],
        json!([STATELESS, "2025-11-25", "2025-06-18", "2024-11-05"])
    );
    assert!(discovered["capabilities"]["tools"].is_object());
    assert!(discovered["instructions"].is_string());
    assert!(
        replies[1]["result"]["tools"]
            .as_array()
            .is_some_and(|tools| !tools.is_empty())
    );
    for cacheable in &replies[..2] {
        assert!(cacheable["result"]["ttlMs"].is_u64());
        assert_eq!(cacheable["result"]["cacheScope"], "private");
    }
    for call in &replies[2..] {
        assert_ne!(call["result"]["isError"], true, "{call}");
        assert!(call["result"].get("ttlMs").is_none());
    }
    assert_eq!(
        replies[3]["result"]["structuredContent"]["answer_status"],
        "answered"
    );
    for reply in &replies {
        assert_eq!(reply["result"]["resultType"], "complete", "{reply}");
        assert_eq!(
            reply["result"]["_meta"]["io.modelcontextprotocol/serverInfo"]["name"],
            "underpass-kmp-mcp"
        );
    }
}

#[test]
fn a_stateless_request_it_cannot_serve_is_refused_by_the_book() {
    let mut undeclared = stateless(2, "tools/list", STATELESS, json!({}));
    undeclared["params"]["_meta"]
        .as_object_mut()
        .expect("meta")
        .remove("io.modelcontextprotocol/clientCapabilities");
    let mut notification = stateless(0, "notifications/cancelled", STATELESS, json!({}));
    notification.as_object_mut().expect("message").remove("id");
    let replies = replies(&[
        stateless(1, "tools/list", "1900-01-01", json!({})),
        undeclared,
        notification,
        stateless(3, "prompts/list", STATELESS, json!({})),
        // Without a version it is not that dialect: an older client's probe.
        json!({"jsonrpc": "2.0", "id": 4, "method": "server/discover"}),
    ]);
    assert_eq!(replies.len(), 4, "a notification is never answered");
    assert_eq!(replies[0]["error"]["code"], -32022);
    assert_eq!(replies[0]["error"]["data"]["supported"][0], STATELESS);
    assert_eq!(replies[1]["error"]["code"], -32602);
    assert_eq!(replies[2]["error"]["code"], -32601);
    assert_eq!(replies[3]["error"]["code"], -32601);
}
