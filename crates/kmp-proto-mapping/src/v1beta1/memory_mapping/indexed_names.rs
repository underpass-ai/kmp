use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

use super::name_directory::NameDirectory;
use super::name_walk::NameWalk;
use super::named_evidence::{CONSIDERED, KEPT};

/// What the name walk of an indexed ask stands on: the names of the whole
/// about, which candidates this read holds, and where it says which more it
/// needs.
///
/// The walk ranks entries by names alone, so it can bring in one no posting
/// reached and the read left out. It then asks for it here, and the answer
/// is only good once nothing was asked for.
///
/// A record, not part of what the ask stands on: two of them always compare
/// equal, and a clone shares what was recorded.
#[derive(Clone, Default)]
pub struct IndexedNames {
    directory: Option<Arc<dyn NameDirectory>>,
    read: Arc<BTreeSet<String>>,
    wanted: Arc<Mutex<BTreeSet<String>>>,
    failure: Arc<Mutex<Option<String>>>,
}

impl IndexedNames {
    /// The names `directory` holds, for a read of the candidates `read`.
    pub fn new(directory: Arc<dyn NameDirectory>, read: BTreeSet<String>) -> Self {
        Self {
            directory: Some(directory),
            read: Arc::new(read),
            ..Self::default()
        }
    }

    /// The candidates the names of `question` will most likely lead to, with
    /// `matched` standing for the entries its words match best: read from the
    /// start, they save the round that would ask for them. What the walk
    /// needs in the end is still what [`Self::wanted`] says.
    pub fn foreseen(
        directory: &dyn NameDirectory,
        question: &str,
        matched: &[String],
    ) -> Result<BTreeSet<String>, String> {
        Ok(NameWalk::new(directory)
            .entries(question, matched)?
            .into_iter()
            .take(CONSIDERED + KEPT)
            .map(|(entry, _)| entry)
            .collect())
    }

    pub(super) fn directory(&self) -> Option<&dyn NameDirectory> {
        self.directory.as_deref()
    }

    /// Whether the read holds a candidate; asks for it when it does not.
    pub(super) fn holds(&self, candidate: &str) -> bool {
        let held = self.read.contains(candidate);
        if !held && let Ok(mut wanted) = self.wanted.lock() {
            wanted.insert(candidate.to_string());
        }
        held
    }

    pub(super) fn fail(&self, error: String) {
        if let Ok(mut failure) = self.failure.lock() {
            *failure = Some(error);
        }
    }

    /// The candidates the walk needed and the read did not hold.
    pub fn wanted(&self) -> BTreeSet<String> {
        self.wanted
            .lock()
            .map(|wanted| wanted.clone())
            .unwrap_or_default()
    }

    /// Why the names could not be read, when they could not.
    pub fn failure(&self) -> Option<String> {
        self.failure.lock().ok().and_then(|failure| failure.clone())
    }
}

impl PartialEq for IndexedNames {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for IndexedNames {}

impl std::fmt::Debug for IndexedNames {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("IndexedNames")
    }
}
