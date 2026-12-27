use std::cmp::Ordering;

use kmp_domain::{compare_temporal_instants, temporal_instant_nanos};

use super::MemoryCoordinateData;
use crate::ApplicationError;

/// How far ahead of the kernel's clock an observation may sit: enough for two
/// machines whose clocks disagree, far too little for a wrong time zone.
const OBSERVATION_TOLERANCE_NANOS: i128 = 300 * 1_000_000_000;

/// Refuses the clocks of a coordinate that no read could make sense of.
///
/// A memory that ends before it begins holds at no instant: accepted, it was
/// never an answer again and nothing said why. A relation with the same
/// mistake was already refused. An observation from the future orders the
/// memory above everything a reader has seen, so a read forward from now
/// never finds it. The log deletes nothing, so both are refused before the
/// write.
pub(super) fn check_coordinate_clocks(
    coordinate: &MemoryCoordinateData,
    field: &str,
    now: &str,
) -> Result<(), ApplicationError> {
    if let (Some(from), Some(until)) = (&coordinate.valid_from, &coordinate.valid_until)
        && matches!(
            compare_temporal_instants(from, until),
            Some(Ordering::Equal | Ordering::Greater)
        )
    {
        return Err(ApplicationError::Validation(format!(
            "{field}.valid_until must be after {field}.valid_from"
        )));
    }
    if let Some(observed) = coordinate
        .observed_at
        .as_deref()
        .and_then(temporal_instant_nanos)
        && let Some(now) = temporal_instant_nanos(now)
        && observed > now + OBSERVATION_TOLERANCE_NANOS
    {
        return Err(ApplicationError::Validation(format!(
            "{field}.observed_at is ahead of this kernel's clock, so it has not been observed \
             yet; local wall-clock time written with a `Z` is the usual cause. Stamp the real \
             UTC time, and use occurred_at or valid_from for something still to come"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: &str = "2026-09-02T10:00:00Z";

    fn coordinate(
        observed_at: Option<&str>,
        valid_from: Option<&str>,
        valid_until: Option<&str>,
    ) -> MemoryCoordinateData {
        MemoryCoordinateData {
            dimension: "task".into(),
            scope_id: "review".into(),
            occurred_at: None,
            observed_at: observed_at.map(Into::into),
            ingested_at: None,
            valid_from: valid_from.map(Into::into),
            valid_until: valid_until.map(Into::into),
            sequence: None,
            rank: None,
            metadata: Default::default(),
        }
    }

    fn refusal(coordinate: &MemoryCoordinateData) -> Option<String> {
        check_coordinate_clocks(coordinate, "coordinates[]", NOW)
            .err()
            .map(|error| error.to_string())
    }

    #[test]
    fn a_validity_that_ends_before_it_begins_is_refused() {
        for (from, until) in [
            ("2026-03-10T00:00:00Z", "2026-03-01T00:00:00Z"),
            ("2026-03-10T00:00:00Z", "2026-03-10T01:00:00+01:00"),
        ] {
            let refused = refusal(&coordinate(None, Some(from), Some(until))).expect("refused");
            assert!(refused.contains("valid_until must be after"), "{refused}");
        }
        for (from, until) in [
            (Some("2026-03-01T00:00:00Z"), Some("2026-03-10T00:00:00Z")),
            (Some("2099-03-01T00:00:00Z"), None),
            (None, Some("2020-03-01T00:00:00Z")),
        ] {
            assert_eq!(refusal(&coordinate(None, from, until)), None);
        }
    }

    #[test]
    fn an_observation_still_to_come_is_refused_and_a_skewed_clock_is_not() {
        let refused = refusal(&coordinate(Some("2026-09-02T12:00:00Z"), None, None));
        assert!(refused.is_some_and(|refused| refused.contains("observed_at")));
        for observed in [
            "2026-09-02T10:04:00Z",
            "2026-09-02T12:00:00+02:00",
            "2020-01-01T00:00:00Z",
        ] {
            assert_eq!(refusal(&coordinate(Some(observed), None, None)), None);
        }
    }
}
