//! JSON-RPC method routing: one newline-delimited message in, at most one
//! response out. Tool calls validate before anything reads the arguments.

use std::time::Instant;

use kmp_observability::CallWaits;
use serde_json::Value;

use super::write_retry;
use crate::contract::{
    ProtocolVersion, advertised_input_schemas, discover_result, initialize_result_with_apps,
    reject_invalid_arguments, resource_read_result, resources_list_result,
    tools_list_result_with_apps, with_open_world,
};
use crate::serving::json_rpc::{jsonrpc_error, jsonrpc_result};
use crate::serving::kernel_mcp_server::KernelMcpServer;
use crate::serving::mcp_session::McpSession;
use crate::serving::stateless_request::StatelessRequest;
use crate::serving::telemetry::{
    CallOrigin, ToolErrorKind, record_call_error, record_call_success,
};
use crate::serving::tool_error::ToolError;
use crate::serving::tool_result::tool_error_result;

impl KernelMcpServer {
    /// One message of this process's own session (stdio).
    pub async fn handle_json_line(&self, line: &str) -> Option<String> {
        self.handle_json_line_in(line, &self.session).await
    }

    /// One message from a host, the way the stdio loop and the HTTP gateway
    /// serve it: a request that panics is answered with a JSON-RPC error and
    /// the session goes on (B2). The guard sits here, outside the server's
    /// own calls back into `handle_json_line`.
    pub async fn serve_json_line(&self, line: &str, session: &McpSession) -> Option<String> {
        match super::panic_guard::PanicGuard::new(self.handle_json_line_in(line, session)).await {
            Ok(response) => response,
            Err(panic) => {
                tracing::error!(panic = %panic, "a request panicked; the session continues");
                let id = serde_json::from_str::<Value>(line)
                    .ok()
                    .and_then(|request| request.get("id").cloned())?;
                Some(jsonrpc_error(
                    id,
                    -32603,
                    &format!(
                        "internal error: this request failed inside the server ({panic}); the \
                         session continues and later calls are served"
                    ),
                ))
            }
        }
    }

    /// One message of `session`: what it negotiated decides the tool
    /// surface and names the host in the call log. The HTTP gateway passes
    /// the session of the request it serves.
    pub async fn handle_json_line_in(&self, line: &str, session: &McpSession) -> Option<String> {
        let request = match serde_json::from_str::<Value>(line) {
            Ok(request) => request,
            Err(error) => {
                return Some(jsonrpc_error(
                    Value::Null,
                    -32700,
                    &format!("invalid JSON-RPC message: {error}"),
                ));
            }
        };

        let Some(stateless) = StatelessRequest::read(&request) else {
            return self.dispatch(&request, session).await;
        };
        // A notification has no answer, so it cannot be refused either.
        let id = request.get("id")?;
        if let Some(refusal) = stateless.refusal(id) {
            return Some(refusal);
        }
        // What this request declares, never what an earlier one did.
        let session = McpSession::from_request_meta(&request);
        let response = if request["method"] == "server/discover" {
            jsonrpc_result(
                id.clone(),
                discover_result(self.handshake(ProtocolVersion::STATELESS, &session)),
            )
        } else {
            self.dispatch(&request, &session).await?
        };
        Some(stateless.complete(response))
    }

    /// What this server says of itself to `session`.
    fn handshake(&self, version: ProtocolVersion, session: &McpSession) -> Value {
        self.passage_initialize(initialize_result_with_apps(
            version,
            self.backend_name(),
            self.grpc_tls_mode_name(),
            session.apps(),
            self.bridges_languages(),
            self.store_disclosure(),
        ))
    }

    /// The methods both dialects share, and the `initialize` of one of them.
    async fn dispatch(&self, request: &Value, session: &McpSession) -> Option<String> {
        let id = request.get("id").cloned();
        let method = request.get("method").and_then(Value::as_str);

        match method {
            Some("initialize") => id.map(|id| {
                session.initialize(request);
                let requested = request
                    .pointer("/params/protocolVersion")
                    .and_then(Value::as_str);
                jsonrpc_result(
                    id,
                    self.handshake(ProtocolVersion::negotiate(requested), session),
                )
            }),
            Some("notifications/initialized") => None,
            // MCP's liveness check: an empty result, nothing else (E23).
            Some("ping") => id.map(|id| jsonrpc_result(id, serde_json::json!({}))),
            Some("tools/list") => id.map(|id| {
                jsonrpc_result(
                    id,
                    with_open_world(
                        self.output_schema_tools(self.passage_tools(advertised_input_schemas(
                            tools_list_result_with_apps(session.apps()),
                        ))),
                        &self.open_world_tools(),
                    ),
                )
            }),
            Some("resources/list") if session.apps() => {
                id.map(|id| jsonrpc_result(id, resources_list_result()))
            }
            Some("resources/read") if session.apps() => id.map(|id| {
                let uri = request
                    .get("params")
                    .and_then(|params| params.get("uri"))
                    .and_then(Value::as_str);
                match uri {
                    Some(uri) => match resource_read_result(uri) {
                        Ok(result) => jsonrpc_result(id, result),
                        Err(error) => jsonrpc_error(id, -32002, &error.message),
                    },
                    None => jsonrpc_error(id, -32602, "resources/read requires params.uri"),
                }
            }),
            Some("tools/call") => match id {
                Some(id) => Some(
                    CallWaits::scope(self.handle_tool_call(id, request.get("params"), session))
                        .await,
                ),
                None => None,
            },
            Some(other) => id.map(|id| {
                jsonrpc_error(
                    id,
                    -32601,
                    &format!("unsupported JSON-RPC method `{other}`"),
                )
            }),
            None => Some(jsonrpc_error(
                Value::Null,
                -32600,
                "missing JSON-RPC method",
            )),
        }
    }

    /// Handles one newline-delimited JSON-RPC message without trusting the
    /// host to supply UTF-8. A broken line receives the standard parse error;
    /// it does not terminate the stdio session or discard later requests.
    pub async fn handle_json_bytes(&self, line: &[u8]) -> Option<String> {
        match std::str::from_utf8(line) {
            Ok(line) => self.serve_json_line(line, &self.session).await,
            Err(error) => Some(jsonrpc_error(
                Value::Null,
                -32700,
                &format!("invalid JSON-RPC message: input is not valid UTF-8: {error}"),
            )),
        }
    }

    async fn handle_tool_call(
        &self,
        id: Value,
        params: Option<&Value>,
        session: &McpSession,
    ) -> String {
        let Some(params) = params.and_then(Value::as_object) else {
            return jsonrpc_error(id, -32602, "tools/call requires object params");
        };
        let Some(requested_name) = params.get("name").and_then(Value::as_str) else {
            return jsonrpc_error(id, -32602, "tools/call requires params.name");
        };
        let name = requested_name;
        // A call without `arguments` is a call with none: MCP lets a host
        // omit them for a tool that requires nothing.
        let no_arguments = Value::Object(serde_json::Map::new());
        let arguments = params.get("arguments").unwrap_or(&no_arguments);
        let start = Instant::now();
        let origin = CallOrigin::read(arguments, session.client());

        if matches!(
            name,
            "kmp_view_read_projection"
                | "kmp_view_read_nodes"
                | "kmp_view_undo"
                | "kmp_view_take_control"
        ) && !session.apps()
        {
            return jsonrpc_result(
                id,
                tool_error_result(
                    name,
                    arguments,
                    &ToolError::unknown_tool(format!(
                        "{name} is callable only by a negotiated MCP App"
                    )),
                ),
            );
        }

        // The four per-move tools became one. Their names answer with the
        // call that replaces them rather than a bare unknown tool.
        if let Some(movement) = crate::contract::TimeMove::retired(name) {
            return jsonrpc_result(
                id,
                tool_error_result(
                    name,
                    arguments,
                    &ToolError::unknown_tool(format!(
                        "{name} was replaced by kmp_time: call kmp_time with \"move\": \"{}\" and \
                         the cursor as `{}`; the other arguments are unchanged.",
                        movement.as_str(),
                        movement.cursor_key()
                    )),
                ),
            );
        }

        // Before anything reads them: the published input schema is the law
        // of the call (#921, E1). A value it refuses — a mistyped guard, an
        // out-of-range number, an argument the tool does not have, a name the
        // surface does not declare — is refused here, so no parser ever reads
        // it as "absent" and goes ahead, and nothing commits on it.
        if let Err(error) = reject_invalid_arguments(name, arguments) {
            let error = if name == "kmp_write_memory" {
                // The planner reads the actor the session would supply.
                let defaulted = super::default_actor::with_default_actor(name, arguments, session);
                self.word_write_refusal(defaulted.as_ref().unwrap_or(arguments), error)
                    .await
            } else {
                error
            };
            record_call_error(
                self.call_source(&origin, false),
                self.backend_name(),
                self.grpc_tls_mode_name(),
                name,
                arguments,
                ToolErrorKind::Validation,
                &error,
                start.elapsed(),
            );
            return jsonrpc_result(id, tool_error_result(name, arguments, &error));
        }

        if name == "kmp_guide" {
            return self.handle_kmp_guide(id, arguments, start, &origin).await;
        }

        // A bidirectional trace's one `to` sent as a list of one is that ref:
        // everything past here reads the call it means.
        let single = (name == "kmp_trace")
            .then(|| crate::contract::tools::trace::single_destination(arguments))
            .flatten();
        let arguments = single.as_ref().unwrap_or(arguments);

        let resolved = match self.resolve_read_arguments(name, arguments) {
            Ok(resolved) => resolved,
            Err(error) => return jsonrpc_result(id, tool_error_result(name, arguments, &error)),
        };
        let arguments = resolved.as_ref().unwrap_or(arguments);
        let defaulted = super::default_actor::with_default_actor(name, arguments, session);
        let memory_arguments = defaulted.as_ref().unwrap_or(arguments);
        let mut result = self
            .dispatch_memory_call(id.clone(), name, memory_arguments, start, &origin)
            .await;
        // A write that lost the race for its about applied nothing; it is
        // planned and committed again against the revision that won (S1).
        let mut attempt = 1;
        while attempt < write_retry::ATTEMPTS && write_retry::lost_the_race(&result) {
            tokio::time::sleep(write_retry::pause_before(attempt)).await;
            attempt += 1;
            result = self
                .dispatch_memory_call(id.clone(), name, memory_arguments, start, &origin)
                .await;
        }
        let result = self.shorten_read_actions(result);
        self.project_read_passages(name, result)
    }

    async fn dispatch_memory_call(
        &self,
        id: Value,
        name: &str,
        arguments: &Value,
        start: Instant,
        origin: &CallOrigin,
    ) -> String {
        if name == "kmp_write_memory" {
            return self
                .handle_kmp_write_memory(id, arguments, start, origin)
                .await;
        }

        // A relabel is a write the kernel validates against the store, so it
        // is planned from the caller's pairs and committed through the
        // backend's own relabel, never through ingest.
        if name == "kmp_relabel" {
            return self.handle_kmp_relabel(id, arguments, start, origin).await;
        }

        // Curation reviews on the backend; applying writes, so it goes
        // through the writer's own commit path from here.
        if name == "kmp_curate" && arguments.get("mode").and_then(Value::as_str) == Some("apply") {
            return self
                .handle_kmp_curate_apply(id, arguments, start, origin)
                .await;
        }

        // Raw ingest keeps the about boundary whole. The kernel admits one
        // relation across abouts — an equivalence a writer declared from a
        // kmp_relate proposal — but only `kmp_write_memory` may declare it:
        // a raw call is validated against the boundary here, before the
        // backend, and the writer's compiled ingest never passes this way.
        if name == "kmp_ingest"
            && let Err(message) = crate::write::reject_refs_outside_about(arguments)
        {
            let error = ToolError::invalid_argument(message);
            record_call_error(
                self.call_source(origin, false),
                self.backend_name(),
                self.grpc_tls_mode_name(),
                name,
                arguments,
                ToolErrorKind::Validation,
                &error,
                start.elapsed(),
            );
            return jsonrpc_result(id, tool_error_result(name, arguments, &error));
        }

        // The view tools never reach the backend's write path — they hold a
        // view registry and a read-only existence check, and nothing else.
        if crate::serving::view_tools::is_view_tool(name) {
            return self
                .handle_view_tool(id, name, arguments, start, origin)
                .await;
        }

        let caller = origin
            .client
            .as_ref()
            .map(|client| (client.name.as_str(), client.version.as_str()));
        let mut outcome = self.backend.call_tool_for(name, arguments, caller).await;
        // A guide node absent from this store is answered with the repair and
        // nothing else: a read never writes the store (kmp_inspect is
        // read-only), and kmp_guide serves every topic from the engine.
        if name == "kmp_inspect"
            && let Err(error) = &outcome
            && super::guide_repair::GuideRepair::is_missing_guide_read(arguments, error)
        {
            let node_ref = arguments["ref"].as_str().unwrap_or_default();
            outcome = Err(super::guide_repair::GuideRepair::unavailable(
                node_ref,
                error.clone(),
            ));
        }
        if let Err(error) = outcome {
            outcome = Err(self.name_unknown_about(name, arguments, error).await);
        }
        match outcome {
            Ok(result) => {
                // A wake or an ask that answered is the first moment the
                // store surely exists: its salt may be created then.
                let recall = matches!(name, "kmp_ask" | "kmp_wake");
                record_call_success(
                    self.call_source(origin, recall),
                    self.backend_name(),
                    self.grpc_tls_mode_name(),
                    name,
                    arguments,
                    &result,
                    start.elapsed(),
                );
                jsonrpc_result(id, self.disclose_store(name, result))
            }
            Err(error) => {
                if let Some(result) =
                    super::wake_unrecorded::unrecorded_wake(name, arguments, &error)
                {
                    record_call_success(
                        self.call_source(origin, false),
                        self.backend_name(),
                        self.grpc_tls_mode_name(),
                        name,
                        arguments,
                        &result,
                        start.elapsed(),
                    );
                    let result = self.disclose_store(name, result);
                    return jsonrpc_result(id, self.disclose_store_in_text(result));
                }
                record_call_error(
                    self.call_source(origin, false),
                    self.backend_name(),
                    self.grpc_tls_mode_name(),
                    name,
                    arguments,
                    ToolErrorKind::Backend,
                    &error,
                    start.elapsed(),
                );
                jsonrpc_result(
                    id,
                    self.disclose_store(name, tool_error_result(name, arguments, &error)),
                )
            }
        }
    }
}
