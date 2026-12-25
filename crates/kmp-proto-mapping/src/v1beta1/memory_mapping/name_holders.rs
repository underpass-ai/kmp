/// The most entries a name may be the subject of, or be said in, and still
/// be followed. A name more entries hold is a hub: it links everything.
pub const NAME_HUB: usize = 8;

/// Who holds a name in an about: how many entries say it, how many are about
/// it, and the few worth following.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NameHolders {
    /// Entries whose text says the name.
    pub mentions: usize,
    /// Entries the name is the subject of.
    pub subjects: usize,
    /// Entries that hold it either way.
    pub entries: usize,
    /// Ascending: its subjects when they are at most [`NAME_HUB`], and the
    /// entries that say it when those are.
    pub followed: Vec<String>,
}

impl NameHolders {
    /// Whether the name has entries of its own to go to.
    pub(super) fn is_a_subject(&self) -> bool {
        (1..=NAME_HUB).contains(&self.subjects)
    }

    /// Whether the name links anything: it has entries of its own, or a few
    /// say it.
    pub(super) fn links(&self) -> bool {
        self.is_a_subject() || (2..=NAME_HUB).contains(&self.mentions)
    }
}
