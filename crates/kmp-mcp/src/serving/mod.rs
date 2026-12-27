//! The serving bounded context: the MCP boundary itself. JSON-RPC framing,
//! the transport server and its dispatch, the backend port and its
//! adapters, the tool error vocabulary, and result envelopes.

mod about_label_keys;
pub(crate) mod adapters;
pub(crate) mod answer_wording;
pub(crate) mod backend_choice;
pub(crate) mod backend_name;
mod curate_dispatch;
mod default_actor;
pub(crate) mod doubt_outcome;
pub(crate) mod environment;
mod existing_entry_read;
pub(crate) mod frozen_recall;
pub(crate) mod frozen_recall_key;
pub(crate) mod grpc_tls_config;
pub(crate) mod grpc_tls_mode;
mod guide_dispatch;
#[cfg(test)]
pub(crate) use guide_dispatch::guide_error_codes;
mod guide_repair;
pub(crate) mod jev_model_check;
pub(crate) mod jev_provider;
pub(crate) mod json_rpc;
pub(crate) mod judgement_answer;
pub(crate) mod judgement_failure;
pub(crate) mod judgement_origin;
pub(crate) mod judgement_question;
pub(crate) mod judgement_request;
pub(crate) mod judgement_response;
pub(crate) mod judgement_site;
pub(crate) mod kernel_mcp_server;
pub(crate) mod lexical_index_mode;
pub(crate) mod lexical_totals;
pub(crate) mod mcp_session;
pub(crate) mod model_check;
pub(crate) mod noul_criteria;
pub(crate) mod noul_reading;
mod output_schema_projection;
mod panic_guard;
pub(crate) mod passage_projection;
pub(crate) mod ports;
pub(crate) mod projection_names;
mod read_continuations;
mod relabel_dispatch;
pub(crate) mod rerank_outcome;
mod rpc_dispatch;
pub(crate) mod semantic_retrieval_outcome;
mod stateless_request;
pub(crate) mod store_config_entry;
pub(crate) mod store_config_state;
pub mod store_disclosure;
pub(crate) mod telemetry;
pub mod tool_error;
pub(crate) mod tool_error_code;
mod tool_error_help;
pub(crate) mod tool_result;
pub(crate) mod unhonored_projection;
pub(crate) mod unhonored_refs;
mod unknown_about;
pub(crate) mod verdict;
pub(crate) mod verdict_key;
pub(crate) mod verdict_state_digest;
pub(crate) mod verdict_template;
mod view_dispatch;
mod view_open_guard;
mod view_path_search;
pub(crate) mod view_paths_request;
pub(crate) mod view_tools;
pub(crate) mod wake_focus_outcome;
mod wake_unrecorded;
mod write_commit;
mod write_dispatch;
mod write_expansions;
mod write_proposals;
mod write_refusal;
mod write_retry;
mod write_review_result;

pub use adapters::embedded_backend::EmbeddedKernelMcpBackend;
#[cfg(any(debug_assertions, feature = "eval-hooks"))]
pub use adapters::fixture_backend::FixtureKernelMcpBackend;
pub use adapters::grpc::GrpcKernelMcpBackend;
pub(crate) use adapters::lexical_bridge_file::LEXICAL_BRIDGE_ENV;
pub use adapters::retrying_embedded_backend::RetryingEmbeddedKernelMcpBackend;
pub use backend_choice::KernelMcpBackend;
pub use environment::{
    GRPC_ENDPOINT_ENV, GRPC_TLS_CA_PATH_ENV, GRPC_TLS_CERT_PATH_ENV, GRPC_TLS_DOMAIN_NAME_ENV,
    GRPC_TLS_KEY_PATH_ENV, GRPC_TLS_MODE_ENV, MCP_BACKEND_ENV,
};
pub use grpc_tls_config::KernelMcpGrpcTlsConfig;
pub(crate) use grpc_tls_config::endpoint_uri_for_tls_mode;
pub use grpc_tls_mode::KernelMcpGrpcTlsMode;
pub use kernel_mcp_server::KernelMcpServer;
pub use mcp_session::McpSession;
pub use output_schema_projection::OUTPUT_SCHEMAS_ENV;
pub use ports::kernel_tool_backend::KernelMcpToolBackend;
pub use ports::kernel_tool_future::KernelMcpToolFuture;
pub use tool_error::ToolError;
pub use tool_error_code::ToolErrorCode;
pub(crate) use tool_result::{app_data_success_result, tool_success_result};

mod call_telemetry;
