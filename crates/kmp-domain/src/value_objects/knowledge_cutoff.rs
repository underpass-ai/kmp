use crate::{DomainError, TemporalAxis, temporal_instant_nanos};

/// The latest instant at which a memory may have become known and still
/// count for a read.
///
/// A selection says when a fact stands; this says who could have said so by
/// then. Only two clocks answer that: `observed`, when the source was seen,
/// and `ingested`, when the kernel recorded it. When something happened or
/// was in force says nothing about when anyone knew.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnowledgeCutoff {
    instant: String,
    nanos: i128,
    axis: TemporalAxis,
}

impl KnowledgeCutoff {
    pub fn new(instant: impl Into<String>, axis: TemporalAxis) -> Result<Self, DomainError> {
        if !matches!(axis, TemporalAxis::Observed | TemporalAxis::Ingested) {
            return Err(DomainError::InvalidState(
                "known_by.axis is `ingested` (when KMP recorded it) or `observed` (when it was \
                 seen); no other clock says when a memory became known"
                    .to_string(),
            ));
        }
        let instant = instant.into();
        let nanos = temporal_instant_nanos(&instant).ok_or_else(|| {
            DomainError::InvalidState(format!("known_by.time `{instant}` is not an instant"))
        })?;
        Ok(Self {
            instant,
            nanos,
            axis,
        })
    }

    pub fn instant(&self) -> &str {
        &self.instant
    }

    pub fn axis(&self) -> TemporalAxis {
        self.axis
    }

    pub(crate) fn nanos(&self) -> i128 {
        self.nanos
    }

    /// Whether something that became known at `instant` was known by the
    /// cutoff. An instant nobody can read was not.
    pub fn admits(&self, instant: &str) -> bool {
        temporal_instant_nanos(instant).is_some_and(|at| at <= self.nanos)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_clocks_that_say_when_something_was_known_bound_knowledge() {
        for axis in [TemporalAxis::Observed, TemporalAxis::Ingested] {
            assert!(KnowledgeCutoff::new("2026-12-22T12:00:00Z", axis).is_ok());
        }
        for axis in [
            TemporalAxis::Default,
            TemporalAxis::Occurred,
            TemporalAxis::Validity,
        ] {
            assert!(KnowledgeCutoff::new("2026-12-22T12:00:00Z", axis).is_err());
        }
        assert!(KnowledgeCutoff::new("Tuesday", TemporalAxis::Ingested).is_err());
    }

    #[test]
    fn the_cutoff_itself_is_known_and_an_unreadable_instant_is_not() {
        let cutoff =
            KnowledgeCutoff::new("2026-12-22T12:00:00Z", TemporalAxis::Ingested).expect("a cutoff");
        assert!(cutoff.admits("2026-12-22T12:00:00Z"));
        assert!(!cutoff.admits("2026-12-22T12:00:00.000000001Z"));
        assert!(!cutoff.admits("later"));
    }
}
