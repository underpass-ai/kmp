//! A question in another language reaches the same memories on a served kernel
//! as on a local store: with the table both read, and with `none` on both.
//!
//! The local side is the binary, because `KMP_LEXICAL_BRIDGE` is read from the
//! process environment. The served side is the `GrpcServer` that `kmp-server`
//! runs, with the table its own loader read.

#[path = "support/isolated_home.rs"]
mod isolated_home;

use std::ffi::OsStr;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Stdio};

use kmp_embedded::EmbeddedKernel;
use kmp_mcp::KernelMcpServer;
use kmp_transport_grpc::{GrpcServer, load_lexical_bridge};
use serde_json::{Value, json};

/// Holds one Spanish memory among English ones on other matters.
const ASKED: &str = "project:asked";
/// The citation of the Spanish one.
const SPANISH: &str = "entry:project:asked:observation:valvula";
/// Two abouts that hold one fact, in two languages and in no common word: a
/// relate proposes links between abouts and compares the English renderings.
const CLINIC: &str = "project:clinic";
const WARD: &str = "project:ward";

fn shipped_table() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../distribution/lexical-bridge/kmp-lexical-bridge.kmpb")
}

fn memory(about: &str, texts: &[(&str, &str, &str)]) -> Value {
    let entries: Vec<Value> = texts
        .iter()
        .zip(1..)
        .map(|((name, text, summary_en), sequence)| {
            let metadata = match *summary_en {
                "" => json!({}),
                rendering => json!({"summary_en": rendering}),
            };
            json!({
                "id": format!("{about}:observation:{name}"),
                "kind": "observation",
                "text": text,
                "metadata": metadata,
                "coordinates": [{
                    "dimension": "work", "scope_id": "work:main", "sequence": sequence,
                    "occurred_at": format!("2026-01-0{sequence}T10:00:00Z")
                }]
            })
        })
        .collect();
    json!({
        "about": about,
        "idempotency_key": format!("lexical-bridge-parity:{about}"),
        "memory": {
            "dimensions": [{"id": "work:main", "kind": "work"}],
            "entries": entries
        }
    })
}

fn memories() -> [Value; 3] {
    let (invoice, printer) = (
        "The invoice was paid on Monday.",
        "A new printer arrived upstairs.",
    );
    // Whole words that are their own stems: those are what a relate looks up.
    let begin = "The physician can begin.";
    [
        memory(
            ASKED,
            &[
                (
                    "valvula",
                    "El turno de noche cerró la válvula de la fábrica.",
                    "",
                ),
                ("invoice", invoice, invoice),
                ("printer", printer, printer),
            ],
        ),
        memory(
            CLINIC,
            &[(
                "medico",
                "El médico puede empezar.",
                "The doctor can start.",
            )],
        ),
        memory(WARD, &[("physician", begin, begin)]),
    ]
}

fn request(name: &str, arguments: &Value) -> String {
    json!({
        "jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": {"name": name, "arguments": arguments}
    })
    .to_string()
}

fn result_of(line: &str) -> Value {
    let response: Value = serde_json::from_str(line).expect("JSON-RPC response");
    assert_ne!(response["result"]["isError"], true, "{response}");
    response["result"]["structuredContent"].clone()
}

/// `kmp-mcp` over stdio on a store of its own, as an agent host runs it.
struct Local {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

impl Local {
    fn start(store: &Path, bridge: &OsStr) -> Self {
        let mut child = isolated_home::command(env!("CARGO_BIN_EXE_kmp-mcp"))
            .env("KMP_MCP_DATA_DIR", store)
            .env("KMP_VIEWER_ADDR", "off")
            .env("KMP_LEXICAL_BRIDGE", bridge)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("kmp-mcp starts");
        Self {
            stdin: child.stdin.take().expect("stdin"),
            stdout: BufReader::new(child.stdout.take().expect("stdout")),
            child,
        }
    }

    fn call(&mut self, name: &str, arguments: &Value) -> Value {
        writeln!(self.stdin, "{}", request(name, arguments)).expect("request");
        let mut line = String::new();
        self.stdout.read_line(&mut line).expect("response");
        result_of(&line)
    }
}

impl Drop for Local {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The served kernel over a store of its own, and an MCP client of it.
struct Served {
    client: KernelMcpServer,
    serving: tokio::task::JoinHandle<()>,
}

impl Served {
    async fn start(store: &Path, bridge: &OsStr) -> Self {
        let kernel = EmbeddedKernel::open(store).expect("kernel");
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("port");
        let address = listener.local_addr().expect("address").to_string();
        let store = kernel.store();
        let server = GrpcServer::new(
            kmp_config::AppConfig {
                service_name: "kmp".into(),
                grpc_bind: address.clone(),
                grpc_tls: kmp_config::GrpcTlsConfig::disabled(),
                graph_uri: String::new(),
                detail_uri: String::new(),
                snapshot_uri: String::new(),
                events_subject_prefix: "rehydration".into(),
            },
            store.clone(),
            store.clone(),
            store.clone(),
            store.clone(),
            kernel.quality_observer(),
        )
        .with_lexical_bridge(
            load_lexical_bridge(Some(bridge.to_os_string()), None).expect("the server's table"),
        );
        let serving = tokio::spawn(async move {
            let _kernel = kernel;
            server
                .serve_with_listener_shutdown(listener, std::future::pending())
                .await
                .expect("the server runs");
        });
        Self {
            client: KernelMcpServer::grpc(format!("http://{address}"))
                .with_remote_state_home(&isolated_home::data_home()),
            serving,
        }
    }

    async fn call(&self, name: &str, arguments: &Value) -> Value {
        let line = self
            .client
            .handle_json_line(&request(name, arguments))
            .await
            .expect("an MCP response");
        result_of(&line)
    }
}

impl Drop for Served {
    fn drop(&mut self) {
        self.serving.abort();
    }
}

/// What an ask stands on: its verdict, what it cites and the word pairs that
/// carried it across.
fn answer(ask: &Value) -> Value {
    json!({
        "status": ask["answer_status"],
        "answer": ask["answer"],
        "because": ask["because"],
        "confidence": ask["proof"]["confidence"],
        "evidence": ask["proof"]["evidence"],
    })
}

fn cited(ask: &Value) -> Vec<&str> {
    ask["because"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|citation| citation["ref"].as_str())
        .collect()
}

/// The same memory and the same reads on both sides; what `kmp_ask` and
/// `kmp_relate` proposed, equal on both, is returned once.
async fn on_both_sides(bridge: &OsStr) -> (Value, Value) {
    let (local_store, served_store) = (
        tempfile::tempdir().expect("store"),
        tempfile::tempdir().expect("store"),
    );
    let mut local = Local::start(local_store.path(), bridge);
    let served = Served::start(served_store.path(), bridge).await;
    for memory in memories() {
        local.call("kmp_ingest", &memory);
        served.call("kmp_ingest", &memory).await;
    }

    let question = json!({
        "about": ASKED,
        "question": "Who closed the factory valve at night?",
        "answer_policy": "best_effort"
    });
    let ask = local.call("kmp_ask", &question);
    let served_ask = served.call("kmp_ask", &question).await;
    assert_eq!(answer(&served_ask), answer(&ask), "bridge {bridge:?}");

    let about = json!({
        "about": CLINIC,
        "dimensions": {"scope": "abouts", "abouts": [CLINIC, WARD]}
    });
    let proposed = local.call("kmp_relate", &about)["proposed"].clone();
    let served_proposed = served.call("kmp_relate", &about).await["proposed"].clone();
    assert_eq!(served_proposed, proposed, "bridge {bridge:?}");
    (ask, proposed)
}

#[tokio::test]
async fn a_served_kernel_reaches_across_languages_exactly_as_a_local_store_does() {
    let (ask, proposed) = on_both_sides(shipped_table().as_os_str()).await;
    assert!(cited(&ask).contains(&SPANISH), "{ask}");
    assert!(proposed.to_string().contains('≈'), "{proposed}");

    let (ask, proposed) = on_both_sides(OsStr::new("none")).await;
    assert!(!cited(&ask).contains(&SPANISH), "{ask}");
    assert!(!proposed.to_string().contains('≈'), "{proposed}");
}
