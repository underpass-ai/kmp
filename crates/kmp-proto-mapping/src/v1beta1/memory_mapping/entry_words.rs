use super::lexical_row::LexicalRow;
use super::term_counts::TermCounts;

/// The words an entry's own text is searched by, counted.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EntryWords(TermCounts);

impl EntryWords {
    pub(super) fn new(counts: TermCounts) -> Self {
        Self(counts)
    }

    /// The words the lexical index holds for an entry: the counts the ranker
    /// reads from its text, `aliased` as the anchored gate reads them.
    pub fn from_row(row: &LexicalRow, aliased: bool) -> Self {
        Self(row.content_counts(aliased))
    }

    pub(super) fn counts(&self) -> &TermCounts {
        &self.0
    }
}
