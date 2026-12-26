// The server future nests the gRPC, NATS, Valkey and Neo4j adapters; with
// neo4rs 0.9 its layout query runs past rustc's default depth of 128.
#![recursion_limit = "256"]

mod nats_tls;
mod projection_nats_runtime;
mod telemetry_salt_location;

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::{Arc, Once};

use kmp_adapter_nats::{NatsContextEventStore, NatsProjectionConsumer, connect_nats_client};
use kmp_adapter_neo4j::Neo4jProjectionReader;
use kmp_adapter_valkey::{ValkeyContextEventStore, ValkeyNodeDetailStore, ValkeySnapshotStore};
use kmp_config::{AppConfig, ProjectionRuntimeConfig};
use kmp_domain::ContextEventStore;
use kmp_observability::quality_observers::{
    CompositeQualityObserver, OTelQualityObserver, TracingQualityObserver,
};
use kmp_observability::{init_observability, shutdown_observability};
use kmp_proto_mapping::v1beta1::{LEXICAL_BRIDGE_ENV, LexicalBridge};
use kmp_transport_grpc::{GrpcServer, load_lexical_bridge};

use crate::nats_tls::adapter_nats_tls_config;
use crate::projection_nats_runtime::connect_projection_runtime;

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            // On stderr too: a failure before observability is initialized
            // has no subscriber to log it.
            eprintln!("kmp-server: {error}");
            tracing::error!(%error, "kmp-server failed");
            ExitCode::FAILURE
        }
    }
}

/// The value of a word switch, lowercased; `default` when unset or blank;
/// an error naming the accepted words otherwise.
fn one_of(
    name: &str,
    value: Option<String>,
    accepted: &[&str],
    default: &str,
) -> Result<String, Box<dyn std::error::Error + Send + Sync>> {
    let value = value.unwrap_or_default().trim().to_ascii_lowercase();
    if value.is_empty() {
        return Ok(default.to_string());
    }
    if accepted.contains(&value.as_str()) {
        return Ok(value);
    }
    Err(format!(
        "{name}=`{value}` is not a value kmp-server accepts; it accepts {}",
        accepted.join(", ")
    )
    .into())
}

async fn run() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    install_rustls_crypto_provider();
    let config = AppConfig::try_from_env()?;
    let projection_runtime_config = ProjectionRuntimeConfig::try_from_env()?;
    // Strict like every KMP switch: an unknown value is refused, never read
    // as the default (a typo used to select Valkey, or compact logs).
    let switch = |name: &str| std::env::var(name).ok();
    let event_store_backend = one_of(
        "KMP_EVENT_STORE_BACKEND",
        switch("KMP_EVENT_STORE_BACKEND"),
        &["valkey", "nats"],
        "valkey",
    )?;
    one_of(
        "KMP_LOG_FORMAT",
        switch("KMP_LOG_FORMAT"),
        &["compact", "json", "pretty"],
        "compact",
    )?;
    let otel_guard = init_observability(&config.service_name);

    // The server's own files, from its data directory.
    let data_dir = std::env::var_os("KMP_DATA_DIR")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from);
    // Before any connection: a named table that gives no words stops here.
    let lexical_bridge =
        load_lexical_bridge(std::env::var_os(LEXICAL_BRIDGE_ENV), data_dir.as_deref())?;

    let meter = opentelemetry::global::meter("kmp");
    let quality_observer: Arc<dyn kmp_domain::QualityMetricsObserver> =
        Arc::new(CompositeQualityObserver::new(vec![
            Box::new(OTelQualityObserver::new(&meter)),
            Box::new(TracingQualityObserver),
        ]));

    let graph_reader = Neo4jProjectionReader::new(config.graph_uri.clone())?;
    let detail_reader = ValkeyNodeDetailStore::new(config.detail_uri.clone())?;
    let snapshot_store = ValkeySnapshotStore::new(config.snapshot_uri.clone())?;

    match event_store_backend.as_str() {
        "nats" => {
            let nats_tls = adapter_nats_tls_config(&projection_runtime_config.nats_tls);
            let nats_client =
                connect_nats_client(&projection_runtime_config.nats_url, &nats_tls).await?;
            let event_store =
                NatsContextEventStore::new(nats_client, &config.events_subject_prefix).await?;
            run_server(ServerContext {
                config,
                graph_reader,
                detail_reader,
                snapshot_store,
                event_store,
                quality_observer: quality_observer.clone(),
                projection_config: projection_runtime_config,
                data_dir,
                lexical_bridge,
            })
            .await?;
        }
        _ => {
            let event_store = ValkeyContextEventStore::new(config.snapshot_uri.clone())?;
            run_server(ServerContext {
                config,
                graph_reader,
                detail_reader,
                snapshot_store,
                event_store,
                quality_observer: quality_observer.clone(),
                projection_config: projection_runtime_config,
                data_dir,
                lexical_bridge,
            })
            .await?;
        }
    }

    shutdown_observability(otel_guard);
    Ok(())
}

struct ServerContext<E, G, D> {
    config: AppConfig,
    graph_reader: G,
    detail_reader: D,
    snapshot_store: ValkeySnapshotStore,
    event_store: E,
    quality_observer: Arc<dyn kmp_domain::QualityMetricsObserver>,
    projection_config: ProjectionRuntimeConfig,
    data_dir: Option<PathBuf>,
    lexical_bridge: LexicalBridge,
}

async fn run_server<E, G, D>(
    ctx: ServerContext<E, G, D>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>>
where
    E: ContextEventStore + Send + Sync + 'static + std::fmt::Debug,
    G: kmp_domain::GraphNeighborhoodReader
        + kmp_domain::MemoryAboutIndexReader
        + kmp_domain::NodeRelationshipReader
        + kmp_domain::ProjectionWriter
        + Send
        + Sync
        + Clone
        + 'static,
    D: kmp_domain::NodeDetailReader + kmp_domain::ProjectionWriter + Send + Sync + Clone + 'static,
{
    let grpc_server = GrpcServer::new(
        ctx.config.clone(),
        ctx.graph_reader.clone(),
        ctx.detail_reader.clone(),
        ctx.snapshot_store,
        ctx.event_store,
        ctx.quality_observer,
    )
    // The served store is remote; its fingerprint salt stays on this server,
    // in its own data directory unless the operator names a file.
    .with_telemetry_salt_path(
        telemetry_salt_location::TelemetrySaltLocation::resolve(|key| std::env::var(key).ok())
            .map(telemetry_salt_location::TelemetrySaltLocation::prepare),
    )
    // The store's lazy-page sizes, from its data directory, as MCP reads them.
    .with_store_config_dir(ctx.data_dir.as_deref())
    // The word table between languages, so an ask reaches what a local one does.
    .with_lexical_bridge(ctx.lexical_bridge);
    let events_consumer = NatsProjectionConsumer::new(ctx.config.events_subject_prefix.clone());
    let projection_runtime = connect_projection_runtime(
        &ctx.projection_config,
        &ctx.config.events_subject_prefix,
        ctx.graph_reader,
        ctx.detail_reader,
    )
    .await?;

    tracing::info!(grpc = %grpc_server.describe(), "server ready");
    tracing::info!(events = %events_consumer.describe(), "events ready");
    tracing::info!(projection = %projection_runtime.describe(), "projection ready");
    tracing::info!(
        role = %grpc_server.bootstrap_request().role,
        "query bootstrap"
    );

    match grpc_server.warmup_bundle().await {
        Ok(_) => tracing::info!("warmup bundle loaded"),
        Err(error) => tracing::warn!(%error, "warmup bundle skipped (node may not exist yet)"),
    }

    tokio::try_join!(async { grpc_server.run().await }, async {
        projection_runtime
            .run()
            .await
            .map_err(|error| Box::new(error) as Box<dyn std::error::Error + Send + Sync>)
    })?;

    Ok(())
}

fn install_rustls_crypto_provider() {
    static INIT: Once = Once::new();
    INIT.call_once(|| {
        let _ = tokio_rustls::rustls::crypto::aws_lc_rs::default_provider().install_default();
    });
}

#[cfg(test)]
mod switch_tests {
    use super::one_of;

    #[test]
    fn a_word_switch_reads_its_words_in_any_case_and_refuses_the_rest() {
        let accepted = &["valkey", "nats"];
        let read = |value: Option<&str>| {
            one_of(
                "KMP_EVENT_STORE_BACKEND",
                value.map(str::to_string),
                accepted,
                "valkey",
            )
        };
        assert_eq!(read(None).expect("unset"), "valkey");
        assert_eq!(read(Some("  ")).expect("blank"), "valkey");
        assert_eq!(read(Some("NATS")).expect("any case"), "nats");
        let refused = read(Some("natz"))
            .expect_err("a typo is refused")
            .to_string();
        assert!(
            refused.contains("KMP_EVENT_STORE_BACKEND=`natz`"),
            "{refused}"
        );
        assert!(refused.contains("valkey, nats"), "{refused}");
    }
}
