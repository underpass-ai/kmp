use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use kmp_proto_mapping::v1beta1::{EntryWords, StretchDirectory};

use super::sqlite_lexical_sidecar::SqliteLexicalSidecar;

type Stretch = Option<Arc<Vec<String>>>;
type Words = Option<Arc<EntryWords>>;

/// The stretches of one about as the lexical index holds them, read as the
/// ranker asks and kept for the later rankings and rounds of the same ask.
pub(super) struct SidecarStretches {
    sidecar: Arc<SqliteLexicalSidecar>,
    about: String,
    stretches: Mutex<BTreeMap<String, Stretch>>,
    words: Mutex<BTreeMap<(String, bool), Words>>,
    asked: AtomicBool,
}

impl SidecarStretches {
    pub(super) fn new(sidecar: Arc<SqliteLexicalSidecar>, about: &str) -> Self {
        Self {
            sidecar,
            about: about.to_string(),
            stretches: Mutex::default(),
            words: Mutex::default(),
            asked: AtomicBool::new(false),
        }
    }

    /// Whether the answer stands on any stretch read here.
    pub(super) fn was_asked(&self) -> bool {
        self.asked.load(Ordering::Relaxed)
    }
}

fn poisoned<T>(_: T) -> String {
    "lexical index: stretches memo poisoned".to_string()
}

impl StretchDirectory for SidecarStretches {
    fn stretch(&self, entry: &str) -> Result<Stretch, String> {
        self.asked.store(true, Ordering::Relaxed);
        let mut memo = self.stretches.lock().map_err(poisoned)?;
        if let Some(held) = memo.get(entry) {
            return Ok(held.clone());
        }
        let stretch = self.sidecar.stretch(&self.about, entry)?.map(Arc::new);
        memo.insert(entry.to_string(), stretch.clone());
        Ok(stretch)
    }

    fn words(&self, entry: &str, aliased: bool) -> Result<Words, String> {
        let mut memo = self.words.lock().map_err(poisoned)?;
        let key = (entry.to_string(), aliased);
        if let Some(held) = memo.get(&key) {
            return Ok(held.clone());
        }
        // An entry's own text stands for it; its detail when it has none.
        let mut row = self.sidecar.row(&self.about, &format!("entry:{entry}"))?;
        if row.is_none() {
            row = self.sidecar.row(&self.about, &format!("detail:{entry}"))?;
        }
        let words = row.map(|row| Arc::new(EntryWords::from_row(&row, aliased)));
        memo.insert(key, words.clone());
        Ok(words)
    }
}
