use std::collections::{BTreeMap, BTreeSet};

/// What a store answered to a [`super::MemoryWriteFactsRequest`]: the same
/// facts a write reads off the about's depth-1 neighbourhood, read point by
/// point instead of materializing it.
///
/// - `exists`: the about's anchor exists (without it the about is new).
/// - `dimensions`: every `memory_dimension` node the anchor holds
///   (`has_dimension`), with its `dimension_kind` when it has one. A
///   canonical label ref names that kind itself.
/// - `present_refs` / `absent_refs`: of the refs asked, those that stand one
///   hop from the anchor as existing nodes, and those that do not.
/// - `sequence_frontiers`: for each coordinate asked, the highest sequence
///   its `contains_entry` edges hold (0 when none does).
/// - `standing_labels`: for each entry asked that the store holds, the scopes
///   whose `contains_entry` edge reaches it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MemoryWriteFacts {
    pub exists: bool,
    pub dimensions: BTreeMap<String, Option<String>>,
    pub present_refs: BTreeSet<String>,
    pub absent_refs: BTreeSet<String>,
    pub sequence_frontiers: BTreeMap<(String, String), u32>,
    pub standing_labels: BTreeMap<String, BTreeSet<String>>,
}
