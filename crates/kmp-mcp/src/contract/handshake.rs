use serde_json::{Value, json};

use super::protocol_version::ProtocolVersion;
use crate::serving::ToolError;

pub(crate) const SERVER_NAME: &str = "underpass-kmp-mcp";
pub(crate) const SERVER_VERSION: &str = env!("CARGO_PKG_VERSION");
pub(crate) const CHRONOLOOM_APP_URI: &str = "ui://kmp/chronoloom.html";
pub(crate) const MCP_APP_MIME: &str = "text/html;profile=mcp-app";

#[cfg(test)]
pub(crate) fn initialize_result(backend: &str, grpc_tls: &str) -> Value {
    initialize_result_with_apps(
        ProtocolVersion::November2025,
        backend,
        grpc_tls,
        false,
        false,
        None,
    )
}

/// `bridges_languages` says whether the backend's `kmp_ask` crosses languages
/// on its own, which decides which language rule the agent is handed.
/// `store` names the embedded store this session opened (#903).
pub(crate) fn initialize_result_with_apps(
    version: ProtocolVersion,
    backend: &str,
    grpc_tls: &str,
    apps: bool,
    bridges_languages: bool,
    store: Option<&crate::serving::store_disclosure::StoreDisclosure>,
) -> Value {
    let mut capabilities = json!({"tools": {}});
    if apps {
        capabilities["resources"] = json!({});
        capabilities["extensions"] = json!({
            "io.modelcontextprotocol/ui": {"mimeTypes": [MCP_APP_MIME]}
        });
    }
    json!({
        "protocolVersion": version.as_str(),
        "capabilities": capabilities,
        "serverInfo": {
            "name": SERVER_NAME,
            "version": SERVER_VERSION
        },
        "instructions": format!(
            "{}{}",
            crate::agent_policy::mcp_instructions(bridges_languages),
            store.map(|store| store.instruction()).unwrap_or_default()
        ),
        "metadata": {
            "backend": backend,
            "grpc_tls": grpc_tls
        }
    })
}

/// What `server/discover` answers: the handshake's capabilities and
/// instructions, and every revision served instead of the one negotiated.
pub(crate) fn discover_result(mut initialize: Value) -> Value {
    json!({
        "supportedVersions": ProtocolVersion::supported_names(),
        "capabilities": initialize["capabilities"].take(),
        "instructions": initialize["instructions"].take()
    })
}

pub(crate) fn resources_list_result() -> Value {
    json!({
        "resources": [{
            "uri": CHRONOLOOM_APP_URI,
            "name": "KMP ChronoLoom",
            "description": "Interactive polytemporal memory loom with proof-preserving navigation.",
            "mimeType": MCP_APP_MIME,
            "_meta": {"ui": {"prefersBorder": true}}
        }]
    })
}

pub(crate) fn resource_read_result(uri: &str) -> Result<Value, ToolError> {
    if uri != CHRONOLOOM_APP_URI {
        return Err(ToolError::not_found(format!(
            "unknown MCP resource `{uri}`"
        )));
    }
    Ok(json!({
        "contents": [{
            "uri": CHRONOLOOM_APP_URI,
            "mimeType": MCP_APP_MIME,
            "text": kmp_viewer::mcp_app_html(),
            "_meta": {
                "ui": {
                    "csp": {
                        "connectDomains": [],
                        "resourceDomains": [],
                        "frameDomains": [],
                        "baseUriDomains": []
                    },
                    "prefersBorder": true
                }
            }
        }]
    }))
}
