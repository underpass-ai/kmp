use kmp_proto::v1beta1::MemoryEvidence;

/// How many of the best eligible candidates make an ask's head (P14): the
/// window novelty reorders, repeated claims move to the end of, and every
/// rescue walks from. It is the diversification window.
pub(super) const HEAD_WINDOW: usize = crate::v1beta1::recall_projection::RANK_HEAD_WINDOW;

/// One ranking of an ask's candidates (P14, `kmp2` lazy pages).
///
/// `evidence[..head]` is the head: the best [`HEAD_WINDOW`] eligible
/// candidates, diversified and with repeated claims at its end, followed by
/// every rescue walked from them (restatements, lifecycle heads, expansions,
/// the reach graph, associations, the bridge). What follows is the tail: the
/// other eligible candidates in rank order. The head does not depend on the
/// tail, and any prefix of the tail is the tail of a deeper reading, so a
/// reading carried to any depth is a prefix of the exhaustive one.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct RankedEvidence {
    pub(super) evidence: Vec<MemoryEvidence>,
    pub(super) head: usize,
    /// The ids that lead `evidence`, in the order relevance alone gave them,
    /// when an open reading ordered them by room as well
    /// ([`super::open_reading::OpenReading`]); empty when nothing did.
    pub(super) by_relevance: Vec<String>,
}

impl RankedEvidence {
    /// A ranking with no tail: all of it is head.
    pub(super) fn whole(evidence: Vec<MemoryEvidence>) -> Self {
        let head = evidence.len();
        Self {
            evidence,
            head,
            by_relevance: Vec::new(),
        }
    }

    /// The same ranking before room ordered it: what another channel is fused
    /// with, since fusion reads places and room is weighed on what it gives.
    pub(super) fn into_relevance_order(mut self) -> Self {
        let places = std::mem::take(&mut self.by_relevance)
            .into_iter()
            .enumerate()
            .map(|(place, id)| (id, place))
            .collect::<std::collections::BTreeMap<_, _>>();
        let ordered = places.len().min(self.evidence.len());
        self.evidence[..ordered]
            .sort_by_key(|item| places.get(&item.id).copied().unwrap_or(usize::MAX));
        self
    }

    /// The same ranking carried to `depth` tail items at most, and whether
    /// the tail held more.
    pub(super) fn carried_to(mut self, depth: Option<usize>) -> (Self, bool) {
        let Some(depth) = depth else {
            return (self, false);
        };
        let end = self.head.saturating_add(depth);
        let more = self.evidence.len() > end;
        self.evidence.truncate(end);
        (self, more)
    }

    /// Keeps the items `keep` accepts, the head still the head.
    pub(super) fn retain(self, mut keep: impl FnMut(&MemoryEvidence) -> bool) -> Self {
        let mut head = 0;
        let mut evidence = Vec::with_capacity(self.evidence.len());
        for (index, item) in self.evidence.into_iter().enumerate() {
            if keep(&item) {
                head += usize::from(index < self.head);
                evidence.push(item);
            }
        }
        Self {
            evidence,
            head,
            by_relevance: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str) -> MemoryEvidence {
        MemoryEvidence {
            id: id.to_string(),
            ..MemoryEvidence::default()
        }
    }

    #[test]
    fn a_deeper_reading_extends_a_shallower_one() {
        let ranked = RankedEvidence {
            evidence: ["h1", "h2", "t1", "t2", "t3"].map(item).to_vec(),
            head: 2,
            ..RankedEvidence::default()
        };
        let (shallow, more) = ranked.clone().carried_to(Some(1));
        assert!(more);
        assert_eq!(shallow.evidence.len(), 3);
        let (deep, more) = ranked.clone().carried_to(Some(3));
        assert!(!more);
        assert_eq!(&deep.evidence[..3], &shallow.evidence[..]);
        let kept = ranked.retain(|item| item.id != "h1");
        assert_eq!(kept.head, 1);
        assert_eq!(kept.evidence.len(), 4);
    }

    #[test]
    fn relevance_order_comes_back_and_what_follows_the_ranked_stays() {
        let ranked = RankedEvidence {
            evidence: ["a", "c", "b", "rescue", "tail"].map(item).to_vec(),
            head: 4,
            by_relevance: ["a", "b", "c"].map(String::from).to_vec(),
        };
        let ids = |ranked: &RankedEvidence| {
            ranked
                .evidence
                .iter()
                .map(|item| item.id.clone())
                .collect::<Vec<_>>()
        };
        let restored = ranked.into_relevance_order();
        assert_eq!(ids(&restored), ["a", "b", "c", "rescue", "tail"]);
        assert_eq!(restored.head, 4);
        // Nothing was ordered by room: nothing moves.
        assert_eq!(
            ids(&restored.clone().into_relevance_order()),
            ids(&restored)
        );
    }
}
