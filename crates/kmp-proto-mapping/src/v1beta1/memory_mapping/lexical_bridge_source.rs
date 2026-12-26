//! Which lexical-bridge table an installation reads: one rule for the local
//! engine and the gRPC server, so both reach the same memories.
//!
//! Three places are consulted, nearest first:
//!
//! 1. `KMP_LEXICAL_BRIDGE`, when an operator names a file;
//! 2. `lexical-bridge.kmpb` in the data directory;
//! 3. the machine's table, where the caller has one.
//!
//! That same variable set to `none` says the opposite: run without a table on
//! purpose. "No table nearby" and "no table wanted" are different answers, and
//! only the operator can tell them apart.
//!
//! This crate opens nothing: the environment value, the existence check and
//! the reader are handed in by the adapter that owns them.

use std::ffi::{OsStr, OsString};
use std::io;
use std::path::{Path, PathBuf};

use super::lexical_bridge::LexicalBridge;
use super::lexical_bridge_fault::LexicalBridgeFault;
use super::lexical_bridge_origin::LexicalBridgeOrigin;

/// The variable that names a table, or [`LEXICAL_BRIDGE_DISABLED`].
pub const LEXICAL_BRIDGE_ENV: &str = "KMP_LEXICAL_BRIDGE";
/// The table's file name in a data directory.
pub const LEXICAL_BRIDGE_FILE: &str = "lexical-bridge.kmpb";
/// The one value of [`LEXICAL_BRIDGE_ENV`] that names no table rather than a
/// file: this installation means to run without one.
pub const LEXICAL_BRIDGE_DISABLED: &str = "none";

/// A table to open, or nothing at all because an operator said so.
///
/// Running without a table is a state a machine can be in deliberately, and
/// it is not the same state as a table that could not be read.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LexicalBridgeSource {
    /// `KMP_LEXICAL_BRIDGE=none`: no table, on purpose.
    Disabled,
    /// A file to read, and the rule that chose it. The file may not exist.
    File(PathBuf, LexicalBridgeOrigin),
}

impl LexicalBridgeSource {
    /// The rule itself, with the environment and the filesystem handed in.
    ///
    /// The nearest table that exists wins outright: a data directory that
    /// carries its own table means to, and a malformed one there is a mistake
    /// to report rather than a reason to quietly reach past it for the
    /// machine's copy. When nothing exists, the data directory's path is the
    /// answer, because that is where a table for this store alone would go.
    pub fn choose(
        named: Option<OsString>,
        data_dir: &Path,
        machine: Option<&Path>,
        exists: impl Fn(&Path) -> bool,
    ) -> Self {
        if let Some(named) = named.filter(|value| !is_blank(value)) {
            return if names_no_table(&named) {
                Self::Disabled
            } else {
                Self::File(PathBuf::from(named), LexicalBridgeOrigin::Named)
            };
        }
        let beside_store = data_dir.join(LEXICAL_BRIDGE_FILE);
        match machine {
            Some(shared) if !exists(&beside_store) && exists(shared) => {
                Self::File(shared.to_path_buf(), LexicalBridgeOrigin::Machine)
            }
            _ => Self::File(beside_store, LexicalBridgeOrigin::Store),
        }
    }

    /// The chosen file, or `None` when an operator turned the bridge off.
    pub fn path(&self) -> Option<&Path> {
        match self {
            Self::Disabled => None,
            Self::File(path, _) => Some(path),
        }
    }

    /// The chosen table through `read`; the silent one when it is turned off.
    /// What a fault costs is the caller's to decide.
    pub fn load(
        &self,
        read: impl FnOnce(&Path) -> io::Result<Vec<u8>>,
    ) -> Result<LexicalBridge, LexicalBridgeFault> {
        match self {
            Self::Disabled => Ok(LexicalBridge::none()),
            Self::File(path, _) => {
                let bytes = read(path).map_err(LexicalBridgeFault::Unreadable)?;
                LexicalBridge::from_owned_bytes(bytes).map_err(LexicalBridgeFault::Malformed)
            }
        }
    }
}

/// Set but empty or blank is unset, as for every KMP switch.
fn is_blank(value: &OsStr) -> bool {
    value.to_str().is_some_and(|value| value.trim().is_empty())
}

/// Whether the operator wrote the sentinel rather than a path. Case does not
/// decide it: `NONE` from a shell script means what `none` means.
fn names_no_table(value: &OsStr) -> bool {
    value
        .to_str()
        .is_some_and(|value| value.eq_ignore_ascii_case(LEXICAL_BRIDGE_DISABLED))
}

#[cfg(test)]
mod tests {
    use super::*;

    const STORE: &str = "/stores/one";
    const BESIDE: &str = "/stores/one/lexical-bridge.kmpb";
    const MACHINE: &str = "/home/data/kmp/lexical-bridge.kmpb";

    fn choose(named: Option<&str>, existing: &[&str]) -> LexicalBridgeSource {
        LexicalBridgeSource::choose(
            named.map(OsString::from),
            Path::new(STORE),
            Some(Path::new(MACHINE)),
            |candidate| existing.iter().any(|path| Path::new(path) == candidate),
        )
    }

    fn file(path: &str, origin: LexicalBridgeOrigin) -> LexicalBridgeSource {
        LexicalBridgeSource::File(PathBuf::from(path), origin)
    }

    #[test]
    fn a_store_with_no_table_anywhere_names_its_own_path() {
        assert_eq!(choose(None, &[]), file(BESIDE, LexicalBridgeOrigin::Store));
        // A caller with no machine table, as the server is.
        assert_eq!(
            LexicalBridgeSource::choose(None, Path::new(STORE), None, |_| false),
            file(BESIDE, LexicalBridgeOrigin::Store)
        );
    }

    #[test]
    fn a_table_beside_the_store_wins_over_the_machines_copy() {
        assert_eq!(
            choose(None, &[BESIDE, MACHINE]),
            file(BESIDE, LexicalBridgeOrigin::Store)
        );
    }

    /// The reason the machine path exists: a project store is selected per
    /// working directory, and the shipped table is too large to copy into
    /// every one of them.
    #[test]
    fn a_store_with_no_table_of_its_own_reads_the_machines() {
        assert_eq!(
            choose(None, &[MACHINE]),
            file(MACHINE, LexicalBridgeOrigin::Machine)
        );
    }

    #[test]
    fn a_named_table_is_used_even_when_it_is_not_there_to_be_read() {
        assert_eq!(
            choose(Some("/named/table.kmpb"), &[BESIDE, MACHINE]),
            file("/named/table.kmpb", LexicalBridgeOrigin::Named)
        );
    }

    #[test]
    fn only_the_sentinel_names_no_table_and_case_does_not_decide_it() {
        for spelling in ["none", "None", "NONE"] {
            let source = choose(Some(spelling), &[BESIDE, MACHINE]);
            assert_eq!(source, LexicalBridgeSource::Disabled, "{spelling}");
            assert_eq!(source.path(), None);
        }
        for path in ["none.kmpb", "/tables/none", "nothing"] {
            assert_eq!(
                choose(Some(path), &[BESIDE]),
                file(path, LexicalBridgeOrigin::Named)
            );
        }
        for unset in ["", "  "] {
            assert_eq!(
                choose(Some(unset), &[BESIDE]),
                file(BESIDE, LexicalBridgeOrigin::Store)
            );
        }
    }

    #[test]
    fn a_load_tells_off_absent_unreadable_and_malformed_apart() {
        let source = file(BESIDE, LexicalBridgeOrigin::Store);
        let refuse = |kind: io::ErrorKind| {
            source
                .load(|_| Err(io::Error::from(kind)))
                .expect_err("no table")
        };
        assert!(refuse(io::ErrorKind::NotFound).is_absent());
        assert!(!refuse(io::ErrorKind::PermissionDenied).is_absent());

        let malformed = source
            .load(|_| Ok(b"not a table".to_vec()))
            .expect_err("no table");
        assert!(!malformed.is_absent());
        assert!(malformed.to_string().contains("bad magic"), "{malformed}");

        let off = LexicalBridgeSource::Disabled
            .load(|_| panic!("nothing is read when the bridge is off"))
            .expect("off is not a fault");
        assert!(off.is_silent());
    }
}
