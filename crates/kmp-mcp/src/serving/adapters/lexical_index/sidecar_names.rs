use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use kmp_proto_mapping::v1beta1::{EntryMentions, NameDirectory, NameHolders};

use super::sqlite_lexical_sidecar::SqliteLexicalSidecar;

/// The names of one about as the lexical index holds them, read as the name
/// walk asks and kept for the later rounds of the same ask.
pub(super) struct SidecarNames {
    sidecar: Arc<SqliteLexicalSidecar>,
    about: String,
    holders: Mutex<BTreeMap<String, NameHolders>>,
    mentions: Mutex<BTreeMap<String, EntryMentions>>,
    asked: AtomicBool,
}

impl SidecarNames {
    pub(super) fn new(sidecar: Arc<SqliteLexicalSidecar>, about: &str) -> Self {
        Self {
            sidecar,
            about: about.to_string(),
            holders: Mutex::default(),
            mentions: Mutex::default(),
            asked: AtomicBool::new(false),
        }
    }

    /// Whether the answer stands on any name read here.
    pub(super) fn was_asked(&self) -> bool {
        self.asked.load(Ordering::Relaxed)
    }

    fn kept<T: Clone>(
        &self,
        memo: &Mutex<BTreeMap<String, T>>,
        key: &str,
        read: impl FnOnce() -> Result<T, String>,
    ) -> Result<T, String> {
        self.asked.store(true, Ordering::Relaxed);
        let mut memo = memo
            .lock()
            .map_err(|_| "lexical index: names memo poisoned".to_string())?;
        if let Some(held) = memo.get(key) {
            return Ok(held.clone());
        }
        let value = read()?;
        memo.insert(key.to_string(), value.clone());
        Ok(value)
    }
}

impl NameDirectory for SidecarNames {
    fn holders(&self, name: &str) -> Result<NameHolders, String> {
        self.kept(&self.holders, name, || {
            self.sidecar.name_holders(&self.about, name)
        })
    }

    fn mentions(&self, entry: &str) -> Result<EntryMentions, String> {
        self.kept(&self.mentions, entry, || {
            self.sidecar.entry_mentions(&self.about, entry)
        })
    }
}
