//! What the server knows about a call's origin for its log line: the host
//! that initialized the session and the store's fingerprint salt.

use std::sync::Arc;

use crate::serving::kernel_mcp_server::KernelMcpServer;
use crate::serving::telemetry::{CallOrigin, CallSource, FingerprintSalt};

impl KernelMcpServer {
    /// What a recorder needs for a call from `origin`: the salt, created
    /// only when `create` says the store surely exists.
    pub(super) fn call_source<'a>(
        &'a self,
        origin: &'a CallOrigin,
        create: bool,
    ) -> CallSource<'a> {
        CallSource {
            origin,
            salt: self.telemetry_salt(create),
        }
    }

    /// The store's fingerprint salt. `create` reads or creates it on first
    /// use — only after a wake or an ask succeeded, so the store exists;
    /// without it only a salt already loaded is used. A salt that cannot be
    /// had is said once and the calls go unfingerprinted.
    pub(super) fn telemetry_salt(&self, create: bool) -> Option<&FingerprintSalt> {
        if !create {
            return self.telemetry_salt.get()?.as_deref();
        }
        self.telemetry_salt
            .get_or_init(|| {
                let path = self.telemetry_salt_path.as_ref()?;
                match FingerprintSalt::load_or_create(path) {
                    Ok(salt) => Some(Arc::new(salt)),
                    Err(error) => {
                        tracing::warn!(
                            event = "kmp_telemetry_salt",
                            %error,
                            "call fingerprints are off for this process"
                        );
                        None
                    }
                }
            })
            .as_deref()
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use crate::serving::kernel_mcp_server::KernelMcpServer;
    use crate::serving::telemetry::TELEMETRY_SALT_FILE;

    #[tokio::test]
    async fn concurrent_sessions_keep_their_own_client_and_apps() {
        use crate::serving::mcp_session::McpSession;
        use crate::serving::telemetry::captured_log::CapturedLog;

        let server = KernelMcpServer::fixture();
        let (codex, claude) = (McpSession::new(), McpSession::new());
        let init = |name: &str, apps: bool| {
            let mut capabilities = json!({});
            if apps {
                capabilities = json!({"extensions": {"io.modelcontextprotocol/ui":
                    {"mimeTypes": [crate::contract::MCP_APP_MIME]}}});
            }
            json!({"jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {
                "protocolVersion": "2025-06-18", "capabilities": capabilities,
                "clientInfo": {"name": name, "version": "1"}}})
            .to_string()
        };
        let (log, _guard) = CapturedLog::start("kmp_mcp=info");
        server
            .handle_json_line_in(&init("codex", true), &codex)
            .await;
        server
            .handle_json_line_in(&init("claude-code", false), &claude)
            .await;
        let call = |id: u64| {
            json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": {
                "name": "kmp_ask", "arguments": {"about": "a", "question": "q"}}})
            .to_string()
        };
        let (one, two) = (call(1), call(2));
        tokio::join!(
            server.handle_json_line_in(&one, &codex),
            server.handle_json_line_in(&two, &claude),
            server.handle_json_line_in(&one, &codex),
        );

        let clients: Vec<String> = log
            .events("kmp_mcp_tool")
            .iter()
            .map(|line| {
                line["fields"]["client_name"]
                    .as_str()
                    .unwrap_or("")
                    .to_string()
            })
            .collect();
        assert_eq!(clients, ["codex", "claude-code", "codex"]);
        assert!(codex.apps() && !claude.apps());
        let list = json!({"jsonrpc": "2.0", "id": 3, "method": "tools/list"}).to_string();
        let with_apps = server
            .handle_json_line_in(&list, &codex)
            .await
            .expect("list");
        let without = server
            .handle_json_line_in(&list, &claude)
            .await
            .expect("list");
        assert_ne!(with_apps, without, "Apps are negotiated per session");
        assert_eq!(server.handle_json_line(&list).await.expect("list"), without);
    }

    #[test]
    fn the_salt_is_created_only_when_asked_and_only_where_the_store_is() {
        let fixture = KernelMcpServer::fixture();
        assert!(fixture.telemetry_salt(true).is_none());

        let dir = tempfile::tempdir().expect("dir");
        let mut server = KernelMcpServer::fixture();
        server.telemetry_salt_path = Some(dir.path().join(TELEMETRY_SALT_FILE));
        assert!(server.telemetry_salt(false).is_none());
        assert!(!dir.path().join(TELEMETRY_SALT_FILE).exists());
        assert!(server.telemetry_salt(true).is_some());
        assert!(server.telemetry_salt(false).is_some());
        assert!(dir.path().join(TELEMETRY_SALT_FILE).is_file());

        let mut broken = KernelMcpServer::fixture();
        broken.telemetry_salt_path = Some(dir.path().join("absent").join(TELEMETRY_SALT_FILE));
        assert!(broken.telemetry_salt(true).is_none());
        assert!(broken.telemetry_salt(false).is_none());
    }

    async fn call(server: &KernelMcpServer, id: u64, tool: &str, arguments: Value) -> String {
        let request = json!({"jsonrpc": "2.0", "id": id, "method": "tools/call",
            "params": {"name": tool, "arguments": arguments}});
        server
            .handle_json_line(&request.to_string())
            .await
            .expect("reply")
    }

    #[tokio::test]
    async fn a_write_line_tells_the_stores_waits_apart_and_a_read_line_has_none() {
        use crate::serving::telemetry::captured_log::CapturedLog;

        let dir = tempfile::tempdir().expect("dir");
        let server = KernelMcpServer::embedded(dir.path()).expect("server");
        let (log, _guard) = CapturedLog::start("kmp_mcp=info");
        let wrote = call(
            &server,
            1,
            "kmp_write_memory",
            json!({"about": "project:waits", "actor": "agent:test", "memories": [{
                "id": "valve", "kind": "observation", "summary": "The reserve valve froze.",
                "evidence": "Operator log 14.", "labels": {"component": ["valve"]}}]}),
        )
        .await;
        call(&server, 2, "kmp_wake", json!({"about": "project:waits"})).await;

        let lines = log.events("kmp_mcp_tool");
        assert_eq!(lines.len(), 2, "{lines:?}");
        let (write, wake) = (&lines[0]["fields"], &lines[1]["fields"]);
        assert_eq!(write["status"], "success", "{wrote}");
        let commit = write["store_commit_us"].as_u64().expect("committed");
        let lock = write["store_lock_us"].as_u64().expect("locked");
        assert!(commit > 0, "{write}");
        assert!(
            commit + lock <= write["duration_us"].as_u64().expect("duration"),
            "{write}"
        );
        assert!(write.get("judged_us").is_none(), "no judge: {write}");
        for field in ["store_commit_us", "store_lock_us", "judged_us"] {
            assert!(wake.get(field).is_none(), "{field}: {wake}");
        }
    }

    /// The store refuses these after planning, so both used to read as the
    /// same nameless backend failure.
    #[tokio::test]
    async fn a_write_the_store_refuses_logs_the_code_the_caller_got() {
        use crate::serving::telemetry::captured_log::CapturedLog;

        let dir = tempfile::tempdir().expect("dir");
        let server = KernelMcpServer::embedded(dir.path()).expect("server");
        let (log, _guard) = CapturedLog::start("kmp_mcp=info");
        let write = |key: &str, id: &str, team: &str| {
            json!({"about": "project:codes", "actor": "agent:test", "idempotency_key": key,
                "memories": [{"id": id, "kind": "observation",
                    "summary": format!("Check {id} passed."), "evidence": "Private log.",
                    "labels": {"team": [team]}}]})
        };
        call(&server, 1, "kmp_write_memory", write("k1", "a", "storage")).await;
        for (id, arguments, code) in [
            (2, write("k2", "b", "Storage"), "invalid_argument"),
            (3, write("k1", "c", "storage"), "conflict"),
        ] {
            let refused = call(&server, id, "kmp_write_memory", arguments).await;
            let body: Value = serde_json::from_str(&refused).expect("json");
            assert_eq!(body["result"]["isError"], true, "{body}");
            let lines = log.events("kmp_mcp_tool");
            let line = lines.last().expect("line");
            assert_eq!(line["fields"]["error_code"], code, "{line} {body}");
            assert!(!line.to_string().contains("Storage"), "{line}");
        }
    }

    #[tokio::test]
    async fn an_embedded_ask_logs_its_origin_and_creates_the_salt_beside_the_store() {
        use crate::serving::telemetry::captured_log::CapturedLog;

        let dir = tempfile::tempdir().expect("dir");
        let server = KernelMcpServer::embedded(dir.path()).expect("server");
        let guide: Vec<Value> = serde_json::from_str(include_str!(
            "../../../../plugins/kmp/guide/guide.requests.json"
        ))
        .expect("guide");
        for (id, arguments) in guide.into_iter().enumerate() {
            call(&server, id as u64, "kmp_ingest", arguments).await;
        }
        assert!(!dir.path().join(TELEMETRY_SALT_FILE).exists());
        let (log, _guard) = CapturedLog::start("kmp_mcp=info");
        server
            .handle_json_line(
                r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"telemetry-test","version":"9"}}}"#,
            )
            .await
            .expect("initialize");
        let asked = json!({"about": "guide:kmp-agent",
            "question": "How does an agent resume private work after compaction?",
            "page": {"entries": 1}, "budget": {"max_bytes": 200000}});
        let first = call(&server, 2, "kmp_ask", asked.clone()).await;
        let second = call(&server, 2, "kmp_ask", asked).await;
        assert_eq!(first, second, "telemetry never changes the answer");
        let woke = call(
            &server,
            4,
            "kmp_wake",
            json!({"about": "guide:kmp-agent", "intent": "resume", "page": {"entries": 1},
                "budget": {"max_bytes": 200000}}),
        )
        .await;
        let body: Value = serde_json::from_str(&woke).expect("json");
        let next = body
            .pointer("/result/structuredContent/projection/next_action/arguments")
            .cloned()
            .expect("a wake of the whole guide pages");
        assert!(
            next.get("continuation").is_some() || next.pointer("/page/cursor").is_some(),
            "{next}"
        );
        call(&server, 5, "kmp_wake", next).await;

        let salt = dir.path().join(TELEMETRY_SALT_FILE);
        assert!(salt.is_file());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&salt).expect("salt").permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        let lines = log.events("kmp_mcp_tool");
        assert_eq!(lines.len(), 4, "{lines:?}");
        let fields = &lines[0]["fields"];
        assert_eq!(fields["status"], "success", "{fields}");
        assert_eq!(fields["kmp_move"], "kmp_ask");
        assert_eq!(fields["client_name"], "telemetry-test");
        assert_eq!(fields["is_continuation"], false);
        assert!(fields["subject_fingerprint"].is_string());
        assert_eq!(
            fields["subject_fingerprint"],
            lines[1]["fields"]["subject_fingerprint"]
        );
        assert!(fields["citations"].is_u64());
        assert!(fields["confidence"].is_string());
        let (wake, page) = (&lines[2]["fields"], &lines[3]["fields"]);
        assert_eq!(wake["kmp_move"], "kmp_wake");
        assert_eq!(wake["is_continuation"], false, "{wake}");
        assert!(wake.get("anchored").is_none());
        assert_eq!(page["is_continuation"], true, "{page}");
        assert!(page["subject_fingerprint"].is_string(), "{page}");
        assert_eq!(page["subject_fingerprint"], wake["subject_fingerprint"]);
        assert_ne!(wake["subject_fingerprint"], fields["subject_fingerprint"]);
        for line in &lines {
            assert!(!line.to_string().contains("private work"));
        }
    }

    #[tokio::test]
    async fn a_refused_write_logs_its_feedback_codes_and_fields_only() {
        use crate::serving::telemetry::captured_log::CapturedLog;

        let dir = tempfile::tempdir().expect("dir");
        let server = KernelMcpServer::embedded(dir.path()).expect("server");
        let (log, _guard) = CapturedLog::start("kmp_mcp=info");
        server
            .session
            .initialize(&json!({"params": {"clientInfo": {"name": "codex-mcp-client"}}}));
        let refused = call(
            &server,
            1,
            "kmp_write_memory",
            json!({"about": "project:telemetry", "observed_at": "2026-09-27T10:00:00Z",
                "idempotency_key": "telemetry:refused",
                "memories": [{"id": "a", "kind": "observation",
                    "summary": "La cafetera privada falla.", "evidence": "Private evidence text."}]}),
        )
        .await;
        let body: Value = serde_json::from_str(&refused).expect("json");
        assert_eq!(body["result"]["isError"], true, "{body}");

        let lines = log.events("kmp_mcp_tool");
        assert_eq!(lines.len(), 1);
        let fields = &lines[0]["fields"];
        assert_eq!(fields["status"], "error");
        assert_eq!(fields["error_kind"], "validation");
        assert_eq!(fields["client_name"], "codex-mcp-client");
        let codes = fields["feedback_codes"].as_str().expect("codes");
        let returned = body["result"]["structuredContent"]["feedback"]
            .as_array()
            .map(Vec::len)
            .unwrap_or_default();
        assert_eq!(fields["feedback_count"], returned, "{codes}");
        assert!(!codes.is_empty());
        let text = lines[0].to_string();
        for private in ["cafetera", "Private evidence", "project:telemetry"] {
            assert!(!text.contains(private), "{text}");
        }
        assert!(!dir.path().join(TELEMETRY_SALT_FILE).exists());
    }
}
