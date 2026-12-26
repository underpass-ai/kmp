use std::sync::{Arc, Mutex};

use super::stretch_directory::StretchDirectory;

/// The stretches of the whole about, for an ask answered from the lexical
/// index: a memory's neighbours may be candidates the read left out.
///
/// A way to read, not part of what the ask stands on: two of them always
/// compare equal, and a clone shares what was recorded.
#[derive(Clone, Default)]
pub struct IndexedStretches {
    directory: Option<Arc<dyn StretchDirectory>>,
    failure: Arc<Mutex<Option<String>>>,
}

impl IndexedStretches {
    pub fn new(directory: Arc<dyn StretchDirectory>) -> Self {
        Self {
            directory: Some(directory),
            ..Self::default()
        }
    }

    pub(super) fn directory(&self) -> Option<&dyn StretchDirectory> {
        self.directory.as_deref()
    }

    pub(super) fn fail(&self, error: String) {
        if let Ok(mut failure) = self.failure.lock() {
            *failure = Some(error);
        }
    }

    /// Why the stretches could not be read, when they could not.
    pub fn failure(&self) -> Option<String> {
        self.failure.lock().ok().and_then(|failure| failure.clone())
    }
}

impl PartialEq for IndexedStretches {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for IndexedStretches {}

impl std::fmt::Debug for IndexedStretches {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("IndexedStretches")
    }
}
