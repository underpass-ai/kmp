use crate::{
    KnowledgeCutoff, RelationExplanation, TemporalAxis, TemporalCoordinate, TemporalSelection,
    compare_temporal_instants, temporal_instant_nanos,
};
use std::cmp::Ordering;

/// The same clock/interval admission for catalogue and incremental graph reads.
/// A ref cursor must first be resolved from canonical entry coordinates.
pub struct TemporalReadWindow<'a> {
    selection: &'a TemporalSelection,
    resolved_as_of: Option<&'a str>,
    boundary: Option<(i128, bool)>,
}

impl<'a> TemporalReadWindow<'a> {
    pub fn new(selection: &'a TemporalSelection, resolved_as_of: Option<&'a str>) -> Self {
        let boundary = match selection {
            TemporalSelection::Frontier => None,
            TemporalSelection::AsOf { .. } => resolved_as_of
                .and_then(temporal_instant_nanos)
                .map(|t| (t, true)),
            TemporalSelection::Within { interval, .. } => interval
                .end()
                .and_then(temporal_instant_nanos)
                .map(|t| (t, false)),
        };
        Self {
            selection,
            resolved_as_of,
            boundary,
        }
    }

    pub(crate) fn is_frontier(&self) -> bool {
        self.selection.is_frontier()
    }

    /// The latest instant at which a derived card may have been authored and
    /// still be shown by this read.
    ///
    /// A frontier read has no cut. A historical one does, and a historical
    /// read whose cut this kernel could not place gets the impossible instant
    /// rather than none: a card is never shown into a window nobody could
    /// resolve. An open-ended span reaches the frontier and is not a cut.
    pub fn card_cut_nanos(&self) -> Option<i128> {
        if self.is_frontier() {
            return None;
        }
        match self.boundary {
            Some((at, inclusive)) => Some(if inclusive { at } else { at - 1 }),
            None => match self.selection {
                TemporalSelection::Within { interval, .. } if interval.end().is_none() => None,
                _ => Some(i128::MIN),
            },
        }
        .into_iter()
        .chain(
            self.selection
                .knowledge_cutoff()
                .map(KnowledgeCutoff::nanos),
        )
        .min()
    }

    /// Whether a coordinate stands inside the selection and had become known
    /// by its cutoff, when it names one.
    pub fn admits_coordinate(&self, coordinate: &TemporalCoordinate) -> bool {
        self.selects_coordinate(coordinate) && self.knew_coordinate(coordinate, None)
    }

    /// Whether the coordinate had become known by the cutoff. An explicit
    /// clock never substitutes another: without an instant on it, neither of
    /// its own nor `inherited`, nothing says it was known.
    fn knew_coordinate(&self, coordinate: &TemporalCoordinate, inherited: Option<&str>) -> bool {
        self.selection.knowledge_cutoff().is_none_or(|cutoff| {
            temporal_clock_instant(coordinate, cutoff.axis())
                .map(|(instant, _)| instant)
                .or(inherited)
                .is_some_and(|instant| cutoff.admits(instant))
        })
    }

    /// Whether a coordinate stands inside the instant or span, whenever it
    /// became known.
    pub fn selects_coordinate(&self, coordinate: &TemporalCoordinate) -> bool {
        let axis = self.selection.axis().unwrap_or_default();
        match self.selection {
            TemporalSelection::Frontier => true,
            TemporalSelection::AsOf { .. } => {
                let Some(at) = self.resolved_as_of else {
                    return false;
                };
                if axis == TemporalAxis::Validity {
                    if coordinate.valid_from().is_none() && coordinate.valid_until().is_none() {
                        return false;
                    }
                    return coordinate.valid_from().is_none_or(|from| {
                        matches!(
                            compare_temporal_instants(from, at),
                            Some(Ordering::Less | Ordering::Equal)
                        )
                    }) && coordinate.valid_until().is_none_or(|until| {
                        compare_temporal_instants(at, until) == Some(Ordering::Less)
                    });
                }
                temporal_clock_instant(coordinate, axis)
                    .is_some_and(|(instant, _)| self.admits_instant(instant))
            }
            TemporalSelection::Within { interval, .. } => {
                if axis == TemporalAxis::Validity {
                    if coordinate.valid_from().is_none() && coordinate.valid_until().is_none() {
                        return false;
                    }
                    return interval.overlaps(coordinate.valid_from(), coordinate.valid_until());
                }
                temporal_clock_instant(coordinate, axis)
                    .is_some_and(|(instant, _)| self.admits_instant(instant))
            }
        }
    }

    /// The coordinates of one entry this window admits. A coordinate with
    /// no instant on the selected clock — a label catalogued without one —
    /// stands where its entry stands: it is read at the entry's earliest
    /// instant on that clock, so a label selector finds the entry it labels
    /// on every clock the entry is placed on. A coordinate dated on the
    /// clock keeps its own instant, and an entry with no instant on the clock
    /// gains none. Validity is an interval each coordinate states for itself
    /// and is never inherited.
    pub fn admitted_coordinates<'c>(
        &self,
        entry: &'c [TemporalCoordinate],
    ) -> Vec<&'c TemporalCoordinate> {
        let axis = self.selection.axis().unwrap_or_default();
        let known = self
            .selection
            .knowledge_cutoff()
            .and_then(|cutoff| entry_clock_instant(entry, cutoff.axis()));
        let entry = entry
            .iter()
            .filter(|coordinate| self.knew_coordinate(coordinate, known));
        if axis == TemporalAxis::Validity || self.is_frontier() {
            return entry
                .filter(|coordinate| self.selects_coordinate(coordinate))
                .collect();
        }
        let inherited = entry_clock_instant(entry.clone(), axis);
        entry
            .filter(
                |coordinate| match temporal_clock_instant(coordinate, axis) {
                    Some(_) => self.selects_coordinate(coordinate),
                    None => inherited.is_some_and(|instant| self.admits_instant(instant)),
                },
            )
            .collect()
    }

    /// Whether an instant on the selected (non-validity) clock is inside
    /// this window.
    fn admits_instant(&self, instant: &str) -> bool {
        match self.selection {
            TemporalSelection::Frontier => true,
            TemporalSelection::AsOf { .. } => self.resolved_as_of.is_some_and(|at| {
                matches!(
                    compare_temporal_instants(instant, at),
                    Some(Ordering::Less | Ordering::Equal)
                )
            }),
            TemporalSelection::Within { interval, .. } => interval.contains(instant),
        }
    }

    pub fn admits_relation_clock(&self, explanation: &RelationExplanation) -> bool {
        // A link declared after the cutoff was not known then; one that never
        // says when it was declared stands on the entries it joins.
        let known = self.selection.knowledge_cutoff().is_none_or(|cutoff| {
            relation_clock_nanos(explanation, cutoff.axis()).is_none_or(|at| at <= cutoff.nanos())
        });
        if !known {
            return false;
        }
        let Some((end, inclusive)) = self.boundary else {
            return true;
        };
        self.relation_instant(explanation)
            .is_none_or(|at| at < end || (inclusive && at == end))
    }

    pub fn relation_clock_known(&self, explanation: &RelationExplanation) -> bool {
        self.relation_instant(explanation).is_some()
    }

    fn relation_instant(&self, explanation: &RelationExplanation) -> Option<i128> {
        relation_clock_nanos(explanation, self.selection.axis().unwrap_or_default())
    }

    pub fn admits_dependency_relation(&self, explanation: &RelationExplanation) -> bool {
        if !self.admits_relation_clock(explanation) {
            return false;
        }
        if self.selection.axis() != Some(TemporalAxis::Validity) {
            return true;
        }
        let start = match self.selection {
            TemporalSelection::AsOf { .. } => self.resolved_as_of,
            TemporalSelection::Within { interval, .. } => interval.start(),
            TemporalSelection::Frontier => None,
        };
        match (explanation.valid_until(), start) {
            (Some(end), Some(start)) => {
                compare_temporal_instants(end, start) == Some(Ordering::Greater)
            }
            _ => true,
        }
    }
}

/// When a relation stands on one clock. Explicit clocks never fall back.
fn relation_clock_nanos(explanation: &RelationExplanation, axis: TemporalAxis) -> Option<i128> {
    match axis {
        TemporalAxis::Occurred => explanation.occurred_at(),
        TemporalAxis::Observed => explanation.observed_at(),
        TemporalAxis::Ingested => explanation.ingested_at(),
        TemporalAxis::Validity => explanation.valid_from(),
        TemporalAxis::Default => explanation
            .occurred_at()
            .or(explanation.valid_from())
            .or(explanation.observed_at())
            .or(explanation.ingested_at()),
    }
    .and_then(temporal_instant_nanos)
}

/// An entry's own position on a clock: the earliest instant any of its
/// coordinates holds there, `None` when none is dated on it.
pub fn entry_clock_instant<'c>(
    coordinates: impl IntoIterator<Item = &'c TemporalCoordinate>,
    axis: TemporalAxis,
) -> Option<&'c str> {
    coordinates
        .into_iter()
        .filter_map(|coordinate| temporal_clock_instant(coordinate, axis))
        .filter_map(|(instant, _)| Some((temporal_instant_nanos(instant)?, instant)))
        .min_by_key(|(nanos, _)| *nanos)
        .map(|(_, instant)| instant)
}

/// Explicit clocks never fall back. Default retains the existing precedence.
pub fn temporal_clock_instant(
    coordinate: &TemporalCoordinate,
    axis: TemporalAxis,
) -> Option<(&str, TemporalAxis)> {
    match axis {
        TemporalAxis::Occurred => coordinate.occurred_at().map(|at| (at, axis)),
        TemporalAxis::Observed => coordinate.observed_at().map(|at| (at, axis)),
        TemporalAxis::Ingested => coordinate.ingested_at().map(|at| (at, axis)),
        TemporalAxis::Validity => coordinate.valid_from().map(|at| (at, axis)),
        TemporalAxis::Default => coordinate
            .occurred_at()
            .map(|at| (at, TemporalAxis::Occurred))
            .or_else(|| {
                coordinate
                    .valid_from()
                    .map(|at| (at, TemporalAxis::Validity))
            })
            .or_else(|| {
                coordinate
                    .observed_at()
                    .map(|at| (at, TemporalAxis::Observed))
            })
            .or_else(|| {
                coordinate
                    .ingested_at()
                    .map(|at| (at, TemporalAxis::Ingested))
            }),
    }
}

#[cfg(test)]
mod knowledge_cutoff_tests {
    use super::*;
    use crate::{RelationSemanticClass, TemporalCursor};

    const TUESDAY: &str = "2026-12-22T12:00:00Z";
    const THURSDAY: &str = "2026-12-24T09:00:00Z";

    fn selection(axis: TemporalAxis) -> TemporalSelection {
        TemporalSelection::as_of(
            TemporalCursor::time(TUESDAY).expect("a time"),
            TemporalAxis::Validity,
        )
        .and_then(|selection| selection.known_by(KnowledgeCutoff::new(TUESDAY, axis)?))
        .expect("two clocks")
    }

    fn declared() -> RelationExplanation {
        RelationExplanation::new(RelationSemanticClass::Evidential)
    }

    /// Two decisions known all along, and a replacement between them that
    /// was declared later: by the cutoff nobody had said it.
    #[test]
    fn a_link_declared_after_the_cutoff_was_not_known_then() {
        let selection = selection(TemporalAxis::Ingested);
        let window = TemporalReadWindow::new(&selection, Some(TUESDAY));
        assert!(!window.admits_relation_clock(&declared().with_ingested_at(THURSDAY)));
        assert!(window.admits_relation_clock(&declared().with_ingested_at(TUESDAY)));
        assert!(
            window.admits_relation_clock(&declared()),
            "a link that never says when stands on the entries it joins"
        );
        assert!(
            window.admits_relation_clock(&declared().with_observed_at(THURSDAY)),
            "another clock does not decide"
        );
    }

    #[test]
    fn an_entry_without_the_cutoffs_clock_is_not_shown_to_have_been_known() {
        let in_force = |explanation: RelationExplanation| {
            TemporalCoordinate::from_relation_explanation(
                &explanation
                    .with_dimension("process")
                    .with_scope_id("process:db")
                    .with_valid_from("2026-12-22T00:00:00Z"),
            )
            .expect("valid")
            .expect("a coordinate")
        };
        let selection = selection(TemporalAxis::Observed);
        let window = TemporalReadWindow::new(&selection, Some(TUESDAY));
        assert!(window.admits_coordinate(&in_force(declared().with_observed_at(TUESDAY))));

        let later = in_force(declared().with_observed_at(THURSDAY));
        assert!(window.selects_coordinate(&later), "in force on Tuesday");
        assert!(!window.admits_coordinate(&later), "seen on Thursday");

        let silent = in_force(declared().with_ingested_at(TUESDAY));
        assert!(!window.admits_coordinate(&silent));
        assert!(window.admitted_coordinates(&[silent, later]).is_empty());
    }
}
