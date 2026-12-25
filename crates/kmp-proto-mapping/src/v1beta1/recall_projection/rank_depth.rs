//! How deep into an ask's ranking a page reads (P14, `kmp2` lazy pages).

use kmp_application::MemoryAnswerPolicy;

/// How many of the best eligible candidates make an ask's head (P14): the
/// window novelty reorders and every rescue walks from.
pub const RANK_HEAD_WINDOW: usize = 64;

/// How many times wider the head of a `best_effort` ask is: its caller reads
/// what its budget holds, and the head is what a page orders by the room each
/// memory takes.
const BEST_EFFORT_WIDER: usize = 2;

/// The head an ask under `policy` ranks with, in a store whose head is
/// `window` ([`RANK_HEAD_WINDOW`] by default).
pub fn ask_head_window(policy: MemoryAnswerPolicy, window: usize) -> usize {
    match policy {
        MemoryAnswerPolicy::BestEffort => window.saturating_mul(BEST_EFFORT_WIDER),
        MemoryAnswerPolicy::EvidenceOrUnknown | MemoryAnswerPolicy::ShowConflicts => window,
    }
}

/// How many tail items a continuation reads beyond the offset it resumes
/// at: more than a page can carry, so a page never ends for want of them.
pub const RANK_DEPTH_CHUNK: usize = 64;

/// The tail depth the page `cursor` asks for: none on a first page (the
/// head alone), and the resumed offset plus `chunk` (a store's
/// `continuation_chunk`, [`RANK_DEPTH_CHUNK`] by default) on a `kmp2`
/// continuation. The offset counts every item before it, so the depth
/// always covers the page. Anything else is read as a first page; the
/// projection then refuses the cursor.
pub fn ask_rank_depth(cursor: Option<&str>, chunk: usize) -> usize {
    cursor
        .and_then(|cursor| cursor.strip_prefix("kmp2:"))
        .and_then(|rest| rest.split(':').next())
        .and_then(|offset| offset.parse::<usize>().ok())
        .map_or(0, |offset| offset.saturating_add(chunk))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_best_effort_ranks_with_a_wider_head() {
        let head = |policy| ask_head_window(policy, RANK_HEAD_WINDOW);
        assert_eq!(head(MemoryAnswerPolicy::BestEffort), 128);
        assert_eq!(head(MemoryAnswerPolicy::EvidenceOrUnknown), 64);
        assert_eq!(head(MemoryAnswerPolicy::ShowConflicts), 64);
    }

    #[test]
    fn a_continuation_reads_past_its_offset() {
        assert_eq!(ask_rank_depth(None, RANK_DEPTH_CHUNK), 0);
        assert_eq!(
            ask_rank_depth(Some("kmp2:10:0000000000000000:ab"), RANK_DEPTH_CHUNK),
            74
        );
        assert_eq!(ask_rank_depth(Some("kmp2:10:0000000000000000:ab"), 8), 18);
        assert_eq!(ask_rank_depth(Some("kmp1:10:ab"), RANK_DEPTH_CHUNK), 0);
    }
}
