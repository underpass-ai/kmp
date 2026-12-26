//! Where this installation's lexical-bridge table comes from.
//!
//! The rule — `KMP_LEXICAL_BRIDGE`, then the store's own file, then the
//! machine's — is [`LexicalBridgeSource`], shared with the gRPC server; this
//! adapter hands it the environment, the paths and the filesystem, and says
//! what came of it. A local table is an aid: one that cannot be read is
//! reported and ignored, never a reason to refuse the store.
//!
//! The machine's table exists because a store is selected per working
//! directory: a project `.kernel/` wins over the user default, so a per-store
//! table would have to be copied into every project that ever opens memory.
//! The shipped table is several megabytes and identical everywhere, so
//! `setup` installs one per machine and a store overrides it only when it
//! means to.

use std::path::{Path, PathBuf};

use kmp_proto_mapping::v1beta1::{
    LEXICAL_BRIDGE_DISABLED, LexicalBridge, LexicalBridgeFault, LexicalBridgeOrigin,
    LexicalBridgeSource,
};
pub(crate) use kmp_proto_mapping::v1beta1::{LEXICAL_BRIDGE_ENV, LEXICAL_BRIDGE_FILE};

/// The words that follow a path, or nothing when the path speaks itself.
fn qualifier(origin: LexicalBridgeOrigin) -> &'static str {
    match origin {
        LexicalBridgeOrigin::Named => " via KMP_LEXICAL_BRIDGE",
        LexicalBridgeOrigin::Store => "",
        LexicalBridgeOrigin::Machine => ", installed for this machine",
    }
}

/// The table for a store, or none.
///
/// Absent by default is the honest default: a store with no table bridges
/// nothing and `ask` behaves exactly as it did. A table that is present and
/// malformed is reported and ignored rather than allowed to refuse the
/// whole store — the table is an aid to retrieval, not a condition of it.
pub(crate) fn load_lexical_bridge(data_dir: &Path) -> LexicalBridge {
    load_from(&lexical_bridge_source(data_dir))
}

/// Read whichever table the rule chose, having already chosen.
fn load_from(source: &LexicalBridgeSource) -> LexicalBridge {
    source
        .load(|path| std::fs::read(path))
        .unwrap_or_else(|fault| {
            report_ignored(source, &fault);
            LexicalBridge::none()
        })
}

/// Say that a table was ignored, unless there was only no file to find.
fn report_ignored(source: &LexicalBridgeSource, fault: &LexicalBridgeFault) {
    let LexicalBridgeSource::File(path, origin) = source else {
        return;
    };
    match fault {
        LexicalBridgeFault::Malformed(reason) => {
            tracing::warn!(path = %path.display(), reason, "lexical bridge table ignored");
        }
        LexicalBridgeFault::Unreadable(error) if *origin == LexicalBridgeOrigin::Named => {
            tracing::warn!(
                path = %path.display(),
                error = %error,
                "lexical bridge table named by {LEXICAL_BRIDGE_ENV} could not be read"
            );
        }
        LexicalBridgeFault::Unreadable(_) => {}
    }
}

/// The table file this store would read, or `None` when an operator turned
/// the bridge off. The file may not exist.
pub(crate) fn lexical_bridge_path(data_dir: &Path) -> Option<PathBuf> {
    lexical_bridge_source(data_dir)
        .path()
        .map(Path::to_path_buf)
}

/// One line for `info` and `doctor`: which table this store would read, or
/// that there is none and what that means for `ask`.
pub(crate) fn describe_lexical_bridge(data_dir: &Path) -> String {
    describe_source(&lexical_bridge_source(data_dir))
}

/// Say what this installation reads, having already decided.
fn describe_source(source: &LexicalBridgeSource) -> String {
    let LexicalBridgeSource::File(path, origin) = source else {
        return format!(
            "lexical bridge: none, turned off by {LEXICAL_BRIDGE_ENV}={LEXICAL_BRIDGE_DISABLED}; \
             stored text and valid summary_en remain searchable"
        );
    };
    let named = qualifier(*origin);
    let path = path.display();
    match source.load(|path| std::fs::read(path)) {
        Ok(bridge) if !bridge.is_silent() => format!(
            "lexical bridge: {} words, {} ({path}{named})",
            bridge.len(),
            bridge.provenance(),
        ),
        Ok(_) => format!(
            "lexical bridge: an empty table at {path}{named}; stored text and valid summary_en remain searchable"
        ),
        Err(LexicalBridgeFault::Malformed(reason)) => format!(
            "lexical bridge: ignored, {reason} ({path}{named}); stored text and valid summary_en remain searchable"
        ),
        Err(LexicalBridgeFault::Unreadable(_)) if *origin == LexicalBridgeOrigin::Named => {
            format!(
                "lexical bridge: none; {path} named by {LEXICAL_BRIDGE_ENV} could not be read; \
                 stored text and valid summary_en remain searchable"
            )
        }
        Err(LexicalBridgeFault::Unreadable(_)) => format!(
            "lexical bridge: none; stored text and valid summary_en remain searchable; \
             optional word pairs can be added with `kmp-mcp setup` or a table at {path}"
        ),
    }
}

/// The nearest table this store would read, or that it reads none on purpose.
fn lexical_bridge_source(data_dir: &Path) -> LexicalBridgeSource {
    LexicalBridgeSource::choose(
        std::env::var_os(LEXICAL_BRIDGE_ENV),
        data_dir,
        machine_lexical_bridge_path().as_deref(),
        Path::is_file,
    )
}

/// The one table `setup` installs for every store on this machine.
pub(crate) fn machine_lexical_bridge_path() -> Option<PathBuf> {
    kmp_embedded::user_data_home().map(|home| home.join("kmp").join(LEXICAL_BRIDGE_FILE))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn beside(data_dir: &Path) -> LexicalBridgeSource {
        LexicalBridgeSource::File(
            data_dir.join(LEXICAL_BRIDGE_FILE),
            LexicalBridgeOrigin::Store,
        )
    }

    #[test]
    fn a_store_without_a_table_bridges_nothing() {
        let data_dir = tempfile::tempdir().expect("the fixture is valid");

        let bridge = load_from(&beside(data_dir.path()));

        assert!(bridge.is_silent());
    }

    #[test]
    fn a_malformed_table_is_ignored_rather_than_fatal() {
        let data_dir = tempfile::tempdir().expect("the fixture is valid");
        std::fs::write(data_dir.path().join(LEXICAL_BRIDGE_FILE), b"not a table")
            .expect("the fixture is valid");

        let bridge = load_from(&beside(data_dir.path()));

        assert!(bridge.is_silent());
    }

    #[test]
    fn the_judged_fixture_table_loads_from_beside_the_store() {
        let data_dir = tempfile::tempdir().expect("the fixture is valid");
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../kmp-testkit/judged/lexical-bridge.kmpb");
        std::fs::copy(&fixture, data_dir.path().join(LEXICAL_BRIDGE_FILE))
            .expect("the fixture is valid");

        let bridge = load_from(&beside(data_dir.path()));

        assert!(!bridge.is_silent());
        assert!(
            bridge
                .provenance()
                .contains("static-similarity-mrl-multilingual")
        );
        let valve = bridge
            .similarity("valvula", "valve")
            .expect("both words are in the fixture");
        assert!(valve > 0.45, "{valve}");
    }

    #[test]
    fn info_names_the_table_or_says_what_its_absence_means() {
        let data_dir = tempfile::tempdir().expect("the fixture is valid");

        let table = beside(data_dir.path());
        let absent = describe_source(&table);
        assert!(absent.starts_with("lexical bridge: none"), "{absent}");
        assert!(absent.contains("lexical-bridge.kmpb"));
        assert!(
            absent.contains("valid summary_en remain searchable"),
            "{absent}"
        );

        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../kmp-testkit/judged/lexical-bridge.kmpb");
        std::fs::copy(&fixture, data_dir.path().join(LEXICAL_BRIDGE_FILE))
            .expect("the fixture is valid");
        let present = describe_source(&table);
        assert!(present.contains(" words, "), "{present}");
        assert!(
            present.contains("static-similarity-mrl-multilingual"),
            "{present}"
        );

        std::fs::write(data_dir.path().join(LEXICAL_BRIDGE_FILE), b"garbage")
            .expect("the fixture is valid");
        let broken = describe_source(&table);
        assert!(broken.starts_with("lexical bridge: ignored"), "{broken}");
        assert!(
            broken.contains("valid summary_en remain searchable"),
            "{broken}"
        );
    }

    /// The sentinel is the difference between a machine that has no table and
    /// a machine that wants none. Both bridge nothing; only one of them is a
    /// problem, and `doctor` has to be able to say which.
    #[test]
    fn turning_the_bridge_off_bridges_nothing_and_says_it_was_meant() {
        assert!(load_from(&LexicalBridgeSource::Disabled).is_silent());

        let disabled = describe_source(&LexicalBridgeSource::Disabled);
        assert!(disabled.starts_with("lexical bridge: none"), "{disabled}");
        assert!(
            disabled.contains("turned off by KMP_LEXICAL_BRIDGE=none"),
            "{disabled}"
        );
        assert!(
            !disabled.contains("could not be read"),
            "a deliberate choice must not read as a failure: {disabled}"
        );
        assert!(
            disabled.contains("valid summary_en remain searchable"),
            "{disabled}"
        );
    }

    /// A table named and missing is still a failure to report. Only the
    /// sentinel is a choice.
    #[test]
    fn a_named_table_that_is_missing_still_reads_as_a_failure() {
        let missing = describe_source(&LexicalBridgeSource::File(
            PathBuf::from("/named/table.kmpb"),
            LexicalBridgeOrigin::Named,
        ));

        assert!(missing.contains("could not be read"), "{missing}");
    }
}
