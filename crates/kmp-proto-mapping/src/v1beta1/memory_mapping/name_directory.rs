use super::entry_mentions::EntryMentions;
use super::name_holders::NameHolders;

/// The names an about's entries hold, both ways: the port the name walk
/// reads through, whether the names come from the candidates an ask read or
/// from the lexical index. Entries are named by candidate id (`entry:<ref>`).
/// Two directories of one about answer alike.
pub trait NameDirectory: Send + Sync {
    /// Who holds a folded name; an unknown one has no holders.
    fn holders(&self, name: &str) -> Result<NameHolders, String>;

    /// The names one entry holds; none for an entry it does not know.
    fn mentions(&self, entry: &str) -> Result<EntryMentions, String>;
}
