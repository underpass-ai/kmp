//! The word table between languages the served kernel answers with.
//!
//! The rule that picks the file is [`LexicalBridgeSource`], the one a local
//! store follows, so a question reaches the same memories on both sides. A
//! server has no per-user table: only the one `KMP_LEXICAL_BRIDGE` names and
//! the one in its own data directory.
//!
//! It is stricter than a local store about a named table. An operator who
//! named one is owed it: a server that started without it would answer with
//! less and only a log line would say so.

use std::ffi::OsString;
use std::path::Path;

use kmp_proto_mapping::v1beta1::{
    LEXICAL_BRIDGE_ENV, LEXICAL_BRIDGE_FILE, LexicalBridge, LexicalBridgeFault,
    LexicalBridgeOrigin, LexicalBridgeSource,
};

/// The table for this server: the one `named` (the value of
/// `KMP_LEXICAL_BRIDGE`) says, or the one in `data_dir`, or none. The log says
/// which. An error is a named table that gives no words.
pub fn load_lexical_bridge(
    named: Option<OsString>,
    data_dir: Option<&Path>,
) -> Result<LexicalBridge, String> {
    let source = match data_dir {
        Some(data_dir) => LexicalBridgeSource::choose(named, data_dir, None, Path::is_file),
        // Without a data directory there is only a named table to look for.
        None => match LexicalBridgeSource::choose(named, Path::new(""), None, Path::is_file) {
            LexicalBridgeSource::File(_, LexicalBridgeOrigin::Store) => {
                report_none("absent");
                return Ok(LexicalBridge::none());
            }
            chosen => chosen,
        },
    };
    let LexicalBridgeSource::File(path, origin) = &source else {
        report_none("disabled");
        return Ok(LexicalBridge::none());
    };
    match source.load(|path| std::fs::read(path)) {
        Ok(bridge) => {
            tracing::info!(
                event = "kmp_store_config",
                file = LEXICAL_BRIDGE_FILE,
                status = "loaded",
                path = %path.display(),
                words = bridge.len(),
                provenance = bridge.provenance(),
                "word table between languages"
            );
            Ok(bridge)
        }
        Err(fault) if *origin == LexicalBridgeOrigin::Named => Err(refusal(path, &fault)),
        Err(fault) if fault.is_absent() => {
            report_none("absent");
            Ok(LexicalBridge::none())
        }
        Err(fault) => {
            tracing::warn!(
                event = "kmp_store_config",
                file = LEXICAL_BRIDGE_FILE,
                status = "ignored",
                path = %path.display(),
                error = %fault,
                "word table between languages ignored; questions reach memories in their own words only"
            );
            Ok(LexicalBridge::none())
        }
    }
}

fn refusal(path: &Path, fault: &LexicalBridgeFault) -> String {
    let path = path.display();
    let wrong = match fault {
        LexicalBridgeFault::Unreadable(_) => "cannot be read",
        LexicalBridgeFault::Malformed(_) => "is not a table this kernel reads",
    };
    format!(
        "{LEXICAL_BRIDGE_ENV}=`{path}` {wrong}: {fault}; name a readable table, or `none` to run without one"
    )
}

fn report_none(status: &'static str) {
    tracing::info!(
        event = "kmp_store_config",
        file = LEXICAL_BRIDGE_FILE,
        status,
        "no word table between languages"
    );
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn fixture() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../kmp-testkit/judged/lexical-bridge.kmpb")
    }

    fn named(value: impl Into<OsString>) -> Option<OsString> {
        Some(value.into())
    }

    #[test]
    fn the_named_table_wins_then_the_data_directorys_then_none() {
        let data = tempfile::tempdir().expect("dir");
        let words = |bridge: Result<LexicalBridge, String>| bridge.expect("a server starts").len();

        assert_eq!(words(load_lexical_bridge(None, Some(data.path()))), 0);
        assert_eq!(words(load_lexical_bridge(None, None)), 0);
        assert!(words(load_lexical_bridge(named(fixture()), None)) > 0);

        std::fs::copy(fixture(), data.path().join(LEXICAL_BRIDGE_FILE)).expect("table");
        assert!(words(load_lexical_bridge(None, Some(data.path()))) > 0);
        assert!(words(load_lexical_bridge(named(" "), Some(data.path()))) > 0);
        assert_eq!(
            words(load_lexical_bridge(named("none"), Some(data.path()))),
            0,
            "none turns off a table that is there"
        );
    }

    #[test]
    fn a_named_table_that_gives_no_words_is_refused() {
        let data = tempfile::tempdir().expect("dir");
        std::fs::copy(fixture(), data.path().join(LEXICAL_BRIDGE_FILE)).expect("table");
        let absent = data.path().join("absent.kmpb");
        let broken = data.path().join("broken.kmpb");
        std::fs::write(&broken, b"not a table").expect("file");

        for (path, reason) in [(&absent, "cannot be read"), (&broken, "is not a table")] {
            let refused = load_lexical_bridge(named(path), Some(data.path()))
                .expect_err("the data directory's table does not stand in for a named one");
            assert!(refused.contains("KMP_LEXICAL_BRIDGE"), "{refused}");
            assert!(refused.contains(&path.display().to_string()), "{refused}");
            assert!(refused.contains(reason), "{refused}");
        }
    }

    #[test]
    fn a_broken_table_in_the_data_directory_does_not_stop_the_server() {
        let data = tempfile::tempdir().expect("dir");
        std::fs::write(data.path().join(LEXICAL_BRIDGE_FILE), b"not a table").expect("file");

        let bridge = load_lexical_bridge(None, Some(data.path())).expect("a server starts");

        assert!(bridge.is_silent());
    }
}
