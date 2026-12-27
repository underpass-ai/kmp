//! The engine `setup` and `update` download, from the release asset to a
//! proved executable, on whatever platform runs this test. The release is a
//! loopback server laid out as GitHub lays out its downloads; everything
//! after the socket is what a user's machine runs.

#[path = "support/isolated_home.rs"]
mod isolated_home;

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::process::Stdio;

use kmp_mcp::lifecycle::domain::engine_target::EngineTarget;
use kmp_mcp::lifecycle::ports::engine_store::EngineStore;
use kmp_mcp::lifecycle::ports::release_repository::ReleaseRepository;
use kmp_mcp::lifecycle::{
    EngineInstallDir, FilesystemEngineStore, GithubReleaseRepository, PluginRoot, ReleaseVersion,
};
use sha2::{Digest, Sha256};

const ENGINE: &str = env!("CARGO_BIN_EXE_kmp-mcp");

/// A release that publishes `engine` beside `checksum`, for this platform.
fn release(engine: Vec<u8>, checksum: &str) -> GithubReleaseRepository {
    let version = ReleaseVersion::current();
    let asset = EngineTarget::for_platform(std::env::consts::OS, std::env::consts::ARCH)
        .expect("tests run where releases publish an engine")
        .asset_name(&version);
    let path = format!("/{}/{asset}", version.tag());
    // `sha256sum` marks a file read in binary mode with `*`, which is what
    // it does on the Windows release runner.
    let published = format!("{checksum} *{asset}\n").into_bytes();
    let files = HashMap::from([(format!("{path}.sha256"), published), (path, engine)]);
    let listener = TcpListener::bind("127.0.0.1:0").expect("loopback release");
    let address = listener.local_addr().expect("release address");
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { return };
            let mut lines = BufReader::new(stream.try_clone().expect("request")).lines();
            let request = lines.next().expect("request line").expect("request line");
            // Read the request to its end: closing over unread bytes resets
            // the connection on Windows.
            for line in lines.by_ref() {
                if line.expect("header").is_empty() {
                    break;
                }
            }
            let wanted = request.split_whitespace().nth(1).expect("path");
            let (status, body) = match files.get(wanted) {
                Some(body) => ("200 OK", body.as_slice()),
                None => ("404 Not Found", &b""[..]),
            };
            let _ = write!(
                stream,
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(body);
        }
    });
    GithubReleaseRepository::with_downloads(format!("http://{address}")).expect("repository")
}

fn engine_bytes() -> Vec<u8> {
    std::fs::read(ENGINE).expect("engine under test")
}

fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

#[test]
fn the_published_engine_is_downloaded_verified_installed_and_proved() {
    let version = ReleaseVersion::current();
    let bytes = engine_bytes();
    let root = tempfile::tempdir().expect("install root");
    let destination = EngineInstallDir::new(root.path().join("bin")).expect("destination");

    let artifact = release(bytes.clone(), &sha256(&bytes))
        .engine(&version)
        .expect("a release with this platform's engine");
    let store = FilesystemEngineStore;
    store
        .stage_and_prove(&artifact, &version)
        .expect("staged engine answers");
    let installed = store.install(&artifact, &destination).expect("installed");
    store
        .prove(&installed, &version)
        .expect("installed engine answers");

    let expected = if cfg!(windows) {
        "kmp-mcp.exe"
    } else {
        "kmp-mcp"
    };
    assert_eq!(installed.as_path(), root.path().join("bin").join(expected));
}

#[test]
fn an_engine_that_does_not_match_its_checksum_is_refused() {
    let mut tampered = engine_bytes();
    let published = sha256(&tampered);
    tampered.push(0);

    let error = release(tampered, &published)
        .engine(&ReleaseVersion::current())
        .expect_err("a tampered engine");

    assert!(error.to_string().contains("checksum mismatch"), "{error}");
}

/// An update usually replaces an engine a host session is running, and on
/// Windows that file can be renamed but neither deleted nor written over.
/// Two updates in one session leave two such files behind; neither may stop
/// an update or make this plugin tree differ from the other host's.
#[test]
fn an_engine_in_use_is_replaced_every_time_and_leaves_the_plugin_tree_equal() {
    let version = ReleaseVersion::current();
    let bytes = engine_bytes();
    let artifact = release(bytes.clone(), &sha256(&bytes))
        .engine(&version)
        .expect("engine");
    let root = tempfile::tempdir().expect("plugin root");
    std::fs::write(root.path().join("README.md"), "plugin\n").expect("plugin file");
    let plugin = PluginRoot::new(root.path()).expect("plugin");
    let destination = EngineInstallDir::new(plugin.engine_dir()).expect("destination");
    let store = FilesystemEngineStore;
    let without_engine = store.digest_tree(&plugin).expect("digest");

    let mut sessions = Vec::new();
    for _ in 0..3 {
        let installed = store
            .install(&artifact, &destination)
            .expect("the engine in use is replaced");
        store
            .prove(&installed, &version)
            .expect("replacement answers");
        let mut session = isolated_home::command(installed.as_path())
            .env("KMP_MCP_BACKEND", "fixture")
            .env("KMP_VIEWER_ADDR", "off")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("session");
        assert!(session.try_wait().expect("session state").is_none());
        sessions.push(session);
    }
    assert_eq!(store.digest_tree(&plugin).expect("digest"), without_engine);

    for mut session in sessions {
        session.kill().expect("session ends");
        session.wait().expect("session ended");
    }
    store
        .install(&artifact, &destination)
        .expect("install with no session left");
    let left = std::fs::read_dir(destination.as_path())
        .expect("engine directory")
        .map(|entry| entry.expect("entry").path())
        .collect::<Vec<_>>();
    assert_eq!(left, [destination.executable()], "nothing is left behind");
}
