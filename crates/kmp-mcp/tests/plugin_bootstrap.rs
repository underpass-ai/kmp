#![cfg(unix)]

#[path = "support/isolated_home.rs"]
mod isolated_home;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use serde_json::Value;
use sha2::{Digest, Sha256};

/// Held by every test here. Each writes scripts and starts them; a process
/// another test forks meanwhile inherits the open script, and starting it
/// then fails with "Text file busy".
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

fn one_at_a_time() -> MutexGuard<'static, ()> {
    ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

struct PluginBootstrapHarness {
    root: tempfile::TempDir,
    repository: PathBuf,
}

impl PluginBootstrapHarness {
    fn new() -> Self {
        let repository = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(Path::parent)
            .expect("workspace root")
            .to_path_buf();
        Self {
            root: tempfile::tempdir().expect("isolated bootstrap root"),
            repository,
        }
    }

    fn execute(&self) {
        self.clean_setup();
        self.update_rejects_stale_path_engine();
        self.lifecycle_target_handoff();
    }

    fn clean_setup(&self) {
        let tools = self.root.path().join("tools");
        let install = self.root.path().join("install");
        let home = self.root.path().join("home");
        let plugin = self.root.path().join("plugin");
        fs::create_dir_all(&tools).expect("tool directory");
        fs::create_dir_all(&home).expect("home directory");
        fs::create_dir_all(plugin.join("scripts")).expect("plugin scripts");
        fs::create_dir_all(plugin.join(".codex-plugin")).expect("plugin manifest directory");
        fs::copy(
            self.repository
                .join("plugins/kmp/.codex-plugin/plugin.json"),
            plugin.join(".codex-plugin/plugin.json"),
        )
        .expect("plugin manifest");
        let bootstrap = plugin.join("scripts/kmp-install-binary.sh");
        fs::copy(
            self.repository
                .join("plugins/kmp/scripts/kmp-install-binary.sh"),
            &bootstrap,
        )
        .expect("bootstrap adapter");
        let mut bootstrap_permissions = fs::metadata(&bootstrap)
            .expect("bootstrap metadata")
            .permissions();
        bootstrap_permissions.set_mode(0o755);
        fs::set_permissions(&bootstrap, bootstrap_permissions).expect("bootstrap executable");
        self.write_executable(
            &tools.join("curl"),
            r#"#!/bin/sh
set -eu
url=
output=
while [ "$#" -gt 0 ]; do
  case "$1" in
    -o) output=$2; shift 2 ;;
    https://*) url=$1; shift ;;
    *) shift ;;
  esac
done
printf '%s\n' "$url" >> "$KMP_TEST_CURL_LOG"
case "$url" in
  *.sha256) cp "$KMP_TEST_SHA" "$output" ;;
  *) cp "$KMP_TEST_ASSET" "$output" ;;
esac
"#,
        );
        self.write_executable(
            &tools.join("claude"),
            r#"#!/bin/sh
if [ "$*" = "plugin list --json" ]; then
  printf '[]\n'
  exit 0
fi
exit 1
"#,
        );

        let engine = PathBuf::from(env!("CARGO_BIN_EXE_kmp-mcp"));
        let checksum = format!("{:x}", Sha256::digest(fs::read(&engine).expect("engine")));
        let checksum_path = self.root.path().join("engine.sha256");
        fs::write(&checksum_path, format!("{checksum}  kmp-mcp\n")).expect("checksum");
        let curl_log = self.root.path().join("curl.log");
        let path = format!("{}:/usr/bin:/bin", tools.display());
        let output = isolated_home::command(&bootstrap)
            .args(["setup", "--claude", "--dry-run"])
            .env("HOME", &home)
            .env("PATH", path)
            .env("KMP_INSTALL_DIR", &install)
            .env("KMP_TEST_ASSET", &engine)
            .env("KMP_TEST_SHA", &checksum_path)
            .env("KMP_TEST_CURL_LOG", &curl_log)
            .env("CLAUDE_CONFIG_DIR", self.root.path().join("claude"))
            .env("CODEX_HOME", self.root.path().join("codex"))
            .env("XDG_DATA_HOME", self.root.path().join("xdg-data"))
            .env("XDG_CONFIG_HOME", self.root.path().join("xdg-config"))
            .env("XDG_CACHE_HOME", self.root.path().join("xdg-cache"))
            .env("KMP_MCP_DATA_DIR", self.root.path().join("memory"))
            .output()
            .expect("bootstrap starts");
        assert!(
            output.status.success(),
            "stdout={}\nstderr={}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );

        let receipt: Value = serde_json::from_slice(&output.stdout).expect("lifecycle receipt");
        assert_eq!(receipt["action"], "setup");
        assert_eq!(receipt["status"], "planned");
        assert_eq!(receipt["version"], env!("CARGO_PKG_VERSION"));
        assert_eq!(
            fs::read(install.join("kmp-mcp")).expect("installed engine"),
            fs::read(engine).expect("source engine")
        );
        assert!(
            !self.root.path().join("memory").exists(),
            "software bootstrap must not select or create memory"
        );

        let requests = fs::read_to_string(curl_log).expect("download log");
        let expected_asset = format!(
            "/releases/download/v{0}/kmp-mcp-v{0}-{1}",
            env!("CARGO_PKG_VERSION"),
            Self::target()
        );
        assert_eq!(requests.lines().count(), 2);
        assert!(requests.lines().all(|url| url.contains(&expected_asset)));
    }

    fn update_rejects_stale_path_engine(&self) {
        let case = self.root.path().join("stale-update");
        let tools = case.join("tools");
        let install = case.join("install");
        let plugin = case.join("plugin");
        fs::create_dir_all(&tools).expect("stale tool directory");
        fs::create_dir_all(plugin.join("scripts")).expect("stale plugin scripts");
        fs::create_dir_all(plugin.join(".codex-plugin")).expect("stale manifest directory");
        fs::copy(
            self.repository
                .join("plugins/kmp/.codex-plugin/plugin.json"),
            plugin.join(".codex-plugin/plugin.json"),
        )
        .expect("stale plugin manifest");
        for script in ["kmp-install-binary.sh", "kmp-update.sh"] {
            let target = plugin.join("scripts").join(script);
            fs::copy(
                self.repository.join("plugins/kmp/scripts").join(script),
                &target,
            )
            .expect("bootstrap script");
            let mut permissions = fs::metadata(&target)
                .expect("script metadata")
                .permissions();
            permissions.set_mode(0o755);
            fs::set_permissions(target, permissions).expect("script executable");
        }
        self.write_executable(
            &tools.join("kmp-mcp"),
            "#!/bin/sh\nprintf 'kmp-mcp 0.4.2\\n'\n",
        );
        self.write_executable(
            &tools.join("curl"),
            r#"#!/bin/sh
set -eu
url=
output=
while [ "$#" -gt 0 ]; do
  case "$1" in
    -o) output=$2; shift 2 ;;
    https://*) url=$1; shift ;;
    *) shift ;;
  esac
done
printf '%s\n' "$url" >> "$KMP_TEST_CURL_LOG"
case "$url" in
  *.sha256) cp "$KMP_TEST_SHA" "$output" ;;
  *) cp "$KMP_TEST_ASSET" "$output" ;;
esac
"#,
        );
        self.write_executable(
            &tools.join("claude"),
            &format!(
                r#"#!/bin/sh
if [ "$*" = "plugin list --json" ]; then
  printf '%s\n' '[{{"id":"kmp@underpass","version":"0.4.2","enabled":true,"installPath":"{}"}}]'
  exit 0
fi
exit 1
"#,
                case.join("claude-plugin").display()
            ),
        );

        let engine = PathBuf::from(env!("CARGO_BIN_EXE_kmp-mcp"));
        let checksum = format!("{:x}", Sha256::digest(fs::read(&engine).expect("engine")));
        let checksum_path = case.join("engine.sha256");
        fs::write(&checksum_path, format!("{checksum}  kmp-mcp\n")).expect("checksum");
        let curl_log = case.join("curl.log");
        let output = isolated_home::command(plugin.join("scripts/kmp-update.sh"))
            .args([
                "--claude",
                "--dry-run",
                "--version",
                env!("CARGO_PKG_VERSION"),
            ])
            .env("HOME", case.join("home"))
            .env("PATH", format!("{}:/usr/bin:/bin", tools.display()))
            .env("KMP_INSTALL_DIR", &install)
            .env("KMP_TEST_ASSET", &engine)
            .env("KMP_TEST_SHA", &checksum_path)
            .env("KMP_TEST_CURL_LOG", &curl_log)
            .env("CLAUDE_CONFIG_DIR", case.join("claude"))
            .env("CODEX_HOME", case.join("codex"))
            .env("XDG_DATA_HOME", case.join("xdg-data"))
            .env("XDG_CONFIG_HOME", case.join("xdg-config"))
            .env("XDG_CACHE_HOME", case.join("xdg-cache"))
            .env("KMP_MCP_DATA_DIR", case.join("memory"))
            .output()
            .expect("stale update starts");
        assert!(
            output.status.success(),
            "stdout={}\nstderr={}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );

        let receipt: Value = serde_json::from_slice(&output.stdout).expect("update receipt");
        assert_eq!(receipt["action"], "update");
        assert_eq!(receipt["status"], "planned");
        assert_eq!(receipt["version"], env!("CARGO_PKG_VERSION"));
        assert_eq!(receipt["hosts"][0]["previous_version"], "0.4.2");
        assert_eq!(
            fs::read(install.join("kmp-mcp")).expect("replacement engine"),
            fs::read(engine).expect("current engine")
        );
        assert_eq!(
            fs::read_to_string(curl_log)
                .expect("stale update requests")
                .lines()
                .count(),
            2,
            "a stale PATH engine must force a verified current download"
        );
        assert!(
            !case.join("memory").exists(),
            "software update must not select or create memory"
        );
    }

    fn lifecycle_target_handoff(&self) {
        let engine = self.root.path().join("recording-engine");
        self.write_executable(
            &engine,
            &format!(
                "#!/bin/sh\nif [ \"$1\" = --version ]; then\n  printf 'kmp-mcp {}\\n'\nelse\n  printf '%s\\n' \"$@\"\nfi\n",
                env!("CARGO_PKG_VERSION")
            ),
        );
        let checksum = format!(
            "{:x}",
            Sha256::digest(fs::read(&engine).expect("recording engine"))
        );
        let checksum_path = self.root.path().join("recording-engine.sha256");
        fs::write(&checksum_path, format!("{checksum}  kmp-mcp\n")).expect("recording checksum");
        let install = self.root.path().join("recording install");
        let install_string = install.to_str().expect("test install path");
        let missing_engine = self.root.path().join("missing-engine");

        // Exercise both handoff sites. Only the native lifecycle decides an
        // unpinned update's destination; the bootstrap still fetches the
        // checksummed engine belonging to this plugin's release.
        for bootstrap in [false, true] {
            for (input, expected) in [
                (
                    vec!["setup"],
                    vec!["setup", "--version", env!("CARGO_PKG_VERSION")],
                ),
                (vec!["update"], vec!["update"]),
                (
                    vec!["update", "--version", "9.9.9"],
                    vec!["update", "--version", "9.9.9"],
                ),
            ] {
                let output = isolated_home::command(
                    self.root
                        .path()
                        .join("plugin/scripts/kmp-install-binary.sh"),
                )
                .args(&input)
                .env(
                    "PATH",
                    format!("{}:/usr/bin:/bin", self.root.path().join("tools").display()),
                )
                .env(
                    "KMP_MCP_BIN",
                    if bootstrap { &missing_engine } else { &engine },
                )
                .env("KMP_INSTALL_DIR", &install)
                .env("KMP_TEST_ASSET", &engine)
                .env("KMP_TEST_SHA", &checksum_path)
                .env(
                    "KMP_TEST_CURL_LOG",
                    self.root.path().join("handoff-curl.log"),
                )
                .output()
                .expect("lifecycle handoff starts");
                assert!(
                    output.status.success(),
                    "{}",
                    String::from_utf8_lossy(&output.stderr)
                );
                let output = String::from_utf8(output.stdout).expect("recorded arguments");
                let mut expected = expected;
                if bootstrap {
                    expected.splice(1..1, ["--engine-dir", install_string]);
                }
                assert_eq!(
                    output.lines().collect::<Vec<_>>(),
                    expected,
                    "bootstrap={bootstrap}, input={input:?}"
                );
            }
        }
    }

    fn target() -> &'static str {
        match (std::env::consts::OS, std::env::consts::ARCH) {
            ("linux", "x86_64") => "x86_64-unknown-linux-gnu",
            ("linux", "aarch64") => "aarch64-unknown-linux-gnu",
            ("macos", "aarch64") => "aarch64-apple-darwin",
            ("macos", "x86_64") => "x86_64-apple-darwin",
            platform => panic!("unsupported bootstrap test platform: {platform:?}"),
        }
    }

    fn write_executable(&self, path: &Path, body: &str) {
        fs::write(path, body).expect("write executable fixture");
        let mut permissions = fs::metadata(path).expect("fixture metadata").permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(path, permissions).expect("fixture executable");
    }
}

#[test]
fn clean_source_marketplace_install_bootstraps_a_verified_rust_engine() {
    let _turn = one_at_a_time();
    PluginBootstrapHarness::new().execute();
}

/// Claude Code on Windows runs this script in Git Bash, whose `uname` names
/// the Windows build it runs on. It takes the Windows engine, and moves one
/// already there aside instead of writing over a file that may be running.
#[test]
fn git_bash_bootstraps_the_windows_engine_beside_the_one_it_replaces() {
    let _turn = one_at_a_time();
    let root = tempfile::tempdir().expect("isolated bootstrap root");
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let install = root.path().join("install");
    let tools = root.path().join("tools");
    fs::create_dir_all(&install).expect("install directory");
    fs::create_dir_all(&tools).expect("tool directory");
    let executable = |path: &Path, body: &str| {
        fs::write(path, body).expect("script");
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("executable");
    };
    executable(
        &tools.join("uname"),
        "#!/bin/sh\n[ \"$1\" = -s ] && echo MINGW64_NT-10.0-20348 || echo x86_64\n",
    );
    let engine = "#!/bin/sh\necho \"$0 $1\"\n";
    let curl_log = root.path().join("curl.log");
    executable(
        &tools.join("curl"),
        &format!(
            "#!/bin/sh\nfor last; do :; done\necho \"$*\" >> '{0}'\ncase \"$*\" in\n  *.sha256*) echo '{1} *kmp-mcp.exe' > \"$last\" ;;\n  *) printf '{2}' > \"$last\" ;;\nesac\n",
            curl_log.display(),
            format_args!("{:x}", Sha256::digest(engine)),
            engine.replace('\n', "\\n"),
        ),
    );
    fs::write(install.join("kmp-mcp.exe"), "the engine in use").expect("installed engine");

    let output =
        isolated_home::command(repository.join("plugins/kmp/scripts/kmp-install-binary.sh"))
            .args(["setup", "--claude"])
            .env("HOME", root.path().join("home"))
            .env("KMP_MCP_BIN", root.path().join("none"))
            .env("PATH", format!("{}:/usr/bin:/bin", tools.display()))
            .env("KMP_INSTALL_DIR", &install)
            .output()
            .expect("bootstrap runs");

    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        format!("{} setup\n", install.join("kmp-mcp.exe").display())
    );
    let requests = fs::read_to_string(&curl_log).expect("download log");
    let asset = format!(
        "kmp-mcp-v{}-x86_64-pc-windows-msvc.exe",
        env!("CARGO_PKG_VERSION")
    );
    assert_eq!(requests.lines().count(), 2);
    assert!(
        requests.lines().all(|line| line.contains(&asset)),
        "{requests}"
    );
    let aside = fs::read_dir(&install)
        .expect("install directory")
        .map(|entry| entry.expect("entry"))
        .find(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .starts_with(".kmp-previous-engine-")
        })
        .expect("the replaced engine stepped aside");
    assert_eq!(
        fs::read_to_string(aside.path()).expect("replaced engine"),
        "the engine in use"
    );
}

/// N7: a stale plugin's bootstrap never installs its older release over a
/// newer shared engine; it runs that engine for its own release instead.
#[test]
fn a_stale_plugin_never_downgrades_a_newer_shared_engine() {
    let _turn = one_at_a_time();
    let root = tempfile::tempdir().expect("isolated bootstrap root");
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let plugin = root.path().join("plugin");
    let install = root.path().join("install");
    let tools = root.path().join("tools");
    for directory in [
        plugin.join("scripts"),
        plugin.join(".codex-plugin"),
        install.clone(),
        tools.clone(),
    ] {
        fs::create_dir_all(directory).expect("directory");
    }
    fs::write(
        plugin.join(".codex-plugin/plugin.json"),
        r#"{"name":"kmp","version":"0.0.1"}"#,
    )
    .expect("stale manifest");
    let bootstrap = plugin.join("scripts/kmp-install-binary.sh");
    fs::copy(
        repository.join("plugins/kmp/scripts/kmp-install-binary.sh"),
        &bootstrap,
    )
    .expect("bootstrap adapter");
    let executable = |path: &Path, body: &str| {
        fs::write(path, body).expect("script");
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("executable");
    };
    let ran = root.path().join("ran.log");
    let curl_log = root.path().join("curl.log");
    let engine = format!(
        "#!/bin/sh\nif [ \"$1\" = --version ]; then echo 'kmp-mcp 999.0.0 (store format 4 (sqlite))'; exit 0; fi\necho \"$*\" >> {}\n",
        ran.display()
    );
    executable(&install.join("kmp-mcp"), &engine);
    executable(
        &tools.join("curl"),
        &format!("#!/bin/sh\necho \"$*\" >> {}\nexit 1\n", curl_log.display()),
    );

    let output = isolated_home::command(&bootstrap)
        .args(["setup", "--claude", "--dry-run"])
        .env("HOME", root.path().join("home"))
        .env_remove("KMP_MCP_BIN")
        .env("PATH", format!("{}:/usr/bin:/bin", tools.display()))
        .env("KMP_INSTALL_DIR", &install)
        .output()
        .expect("bootstrap runs");

    assert!(output.status.success(), "{output:?}");
    assert!(!curl_log.exists(), "nothing is downloaded");
    assert_eq!(
        fs::read_to_string(install.join("kmp-mcp")).expect("engine"),
        engine
    );
    assert_eq!(
        fs::read_to_string(&ran).expect("the newer engine ran"),
        "setup --claude --dry-run\n",
        "it sets up its own release, not the stale plugin's"
    );
}
