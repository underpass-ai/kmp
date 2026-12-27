//! The stateless MCP dialect: a request that declares its own protocol
//! version in `params._meta` instead of relying on an `initialize`. This is
//! what tells the two dialects apart and what the stateless one adds to an
//! answer; the methods themselves are dispatched once for both.

use serde_json::{Map, Value, json};

use crate::contract::{ProtocolVersion, SERVER_NAME, SERVER_VERSION};
use crate::serving::json_rpc::{jsonrpc_error, jsonrpc_error_with_data};

const VERSION_KEY: &str = "io.modelcontextprotocol/protocolVersion";
const CAPABILITIES_KEY: &str = "io.modelcontextprotocol/clientCapabilities";
const SERVER_INFO_KEY: &str = "io.modelcontextprotocol/serverInfo";

const INVALID_PARAMS: i64 = -32602;
const UNSUPPORTED_PROTOCOL_VERSION: i64 = -32022;
/// `resources/read` of an unknown resource, up to 2025-11-25.
const LEGACY_RESOURCE_NOT_FOUND: i64 = -32002;

/// How long a client may keep a catalogue it read. It changes only with the
/// store's opt-in files or a new engine, so minutes, not hours.
const CACHE_TTL_MS: u64 = 300_000;

/// A request of the stateless dialect.
#[derive(Clone, Copy, Debug)]
pub(crate) struct StatelessRequest<'a> {
    method: &'a str,
    version: &'a str,
    declares_capabilities: bool,
}

impl<'a> StatelessRequest<'a> {
    /// Reads `request` as stateless. `None` when it is of the handshake
    /// dialect: it names no version, or it is an `initialize`, which selects
    /// that dialect whatever its `_meta` says.
    pub(crate) fn read(request: &'a Value) -> Option<Self> {
        let method = request.get("method").and_then(Value::as_str)?;
        let meta = request.pointer("/params/_meta")?;
        let version = meta.get(VERSION_KEY).and_then(Value::as_str)?;
        (method != "initialize").then(|| Self {
            method,
            version,
            declares_capabilities: meta.get(CAPABILITIES_KEY).is_some_and(Value::is_object),
        })
    }

    /// The error this request earns before it is dispatched, if any.
    pub(crate) fn refusal(&self, id: &Value) -> Option<String> {
        if self.version != ProtocolVersion::STATELESS.as_str() {
            return Some(jsonrpc_error_with_data(
                id.clone(),
                UNSUPPORTED_PROTOCOL_VERSION,
                "Unsupported protocol version",
                json!({
                    "supported": ProtocolVersion::supported_names(),
                    "requested": self.version
                }),
            ));
        }
        (!self.declares_capabilities).then(|| {
            jsonrpc_error(
                id.clone(),
                INVALID_PARAMS,
                &format!("params._meta requires `{CAPABILITIES_KEY}`"),
            )
        })
    }

    /// `response` with what this dialect requires of every result.
    pub(crate) fn complete(&self, response: String) -> String {
        let Ok(mut response) = serde_json::from_str::<Value>(&response) else {
            return response;
        };
        if let Some(result) = response.get_mut("result").and_then(Value::as_object_mut) {
            self.complete_result(result);
        } else if response["error"]["code"] == LEGACY_RESOURCE_NOT_FOUND {
            response["error"]["code"] = json!(INVALID_PARAMS);
        }
        response.to_string()
    }

    fn complete_result(&self, result: &mut Map<String, Value>) {
        result.insert("resultType".to_string(), json!("complete"));
        if matches!(
            self.method,
            "server/discover" | "tools/list" | "resources/list" | "resources/read"
        ) {
            result.insert("ttlMs".to_string(), json!(CACHE_TTL_MS));
            // The instructions name the reader's own store.
            result.insert("cacheScope".to_string(), json!("private"));
        }
        let meta = result
            .entry("_meta")
            .or_insert_with(|| Value::Object(Map::new()));
        if let Some(meta) = meta.as_object_mut() {
            meta.insert(
                SERVER_INFO_KEY.to_string(),
                json!({"name": SERVER_NAME, "version": SERVER_VERSION}),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::StatelessRequest;

    fn request(method: &str, version: &str) -> Value {
        json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": {"_meta": {
            "io.modelcontextprotocol/protocolVersion": version,
            "io.modelcontextprotocol/clientCapabilities": {}
        }}})
    }

    #[test]
    fn only_a_request_that_names_its_version_is_stateless() {
        let progress = json!({"method": "tools/list", "params": {"_meta": {"progressToken": 1}}});
        assert!(StatelessRequest::read(&progress).is_none());
        assert!(StatelessRequest::read(&json!({"method": "server/discover"})).is_none());
        assert!(StatelessRequest::read(&request("initialize", "2026-07-28")).is_none());
        assert!(StatelessRequest::read(&request("tools/list", "2026-07-28")).is_some());
    }

    #[test]
    fn an_unserved_version_is_refused_with_the_served_ones() {
        let request = request("tools/list", "1900-01-01");
        let refusal = StatelessRequest::read(&request)
            .and_then(|stateless| stateless.refusal(&json!(7)))
            .expect("refusal");
        let refusal: Value = serde_json::from_str(&refusal).expect("JSON");
        assert_eq!(refusal["id"], 7);
        assert_eq!(refusal["error"]["code"], -32022);
        assert_eq!(refusal["error"]["data"]["requested"], "1900-01-01");
        assert_eq!(refusal["error"]["data"]["supported"][0], "2026-07-28");
    }

    #[test]
    fn a_result_keeps_its_own_meta_and_an_unknown_resource_changes_code() {
        let request = request("resources/read", "2026-07-28");
        let stateless = StatelessRequest::read(&request).expect("stateless");
        let completed = stateless
            .complete(json!({"id": 1, "result": {"contents": [], "_meta": {"ui": 1}}}).to_string());
        let completed: Value = serde_json::from_str(&completed).expect("JSON");
        assert_eq!(completed["result"]["resultType"], "complete");
        assert_eq!(completed["result"]["cacheScope"], "private");
        assert_eq!(completed["result"]["_meta"]["ui"], 1);

        let missing = stateless
            .complete(json!({"id": 1, "error": {"code": -32002, "message": "no"}}).to_string());
        let missing: Value = serde_json::from_str(&missing).expect("JSON");
        assert_eq!(missing["error"]["code"], -32602);
    }
}
