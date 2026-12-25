use std::sync::Arc;

use super::entry_words::EntryWords;

/// The most entries a label may hold and still say which belong together.
pub const MAX_STRETCH: usize = 64;

/// The stretches of an about: the entries that stand one after another under
/// the narrowest label that holds them, such as a session of a conversation,
/// a run or a work item. Entries are named by ref.
///
/// A label of one entry, of more than [`MAX_STRETCH`], or of every entry the
/// about holds says nothing about which belong together, and is no stretch.
/// The port the ranker reads through, whether from the candidates an ask read
/// or from the lexical index; two directories of one about answer alike.
pub trait StretchDirectory: Send + Sync {
    /// The entries of the stretch `entry` stands in, in order.
    fn stretch(&self, entry: &str) -> Result<Option<Arc<Vec<String>>>, String>;

    /// The words of an entry, with the alias terms it spells when `aliased`;
    /// none for one that is no candidate.
    fn words(&self, entry: &str, aliased: bool) -> Result<Option<Arc<EntryWords>>, String>;
}
