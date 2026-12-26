use std::sync::{Arc, Mutex};

use super::nearest_leads::LEAD_WINDOW;

/// The candidates the rankings of one indexed read chose their nearest leads
/// from: for each ranking nothing answered, the ids of its window.
///
/// The window is ordered again with what surrounds each memory, so the leads
/// shown are the whole about's only when the window is. Top-k over the
/// lexical index reads the best of the refused; [`Self::all_above`] says
/// whether one left unread could have stood in a window.
///
/// A record, not part of what the ask stands on: two of them always compare
/// equal, and a clone shares what was recorded.
#[derive(Clone, Default)]
pub struct LeadWindows {
    windows: Arc<Mutex<Vec<Vec<String>>>>,
}

impl LeadWindows {
    /// Records the window of one ranking.
    pub(super) fn record(&self, window: impl Iterator<Item = String>) {
        if let Ok(mut windows) = self.windows.lock() {
            windows.push(window.collect());
        }
    }

    /// Whether every window was full and held only candidates that are
    /// `above` what was left unread.
    pub(super) fn all_above(&self, above: impl Fn(&str) -> bool) -> bool {
        self.windows.lock().is_ok_and(|windows| {
            !windows.is_empty()
                && windows
                    .iter()
                    .all(|window| window.len() == LEAD_WINDOW && window.iter().all(|id| above(id)))
        })
    }
}

impl PartialEq for LeadWindows {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for LeadWindows {}

impl std::fmt::Debug for LeadWindows {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("LeadWindows")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_full_windows_above_the_unread_are_certain() {
        let windows = LeadWindows::default();
        assert!(!windows.all_above(|_| true), "nothing was refused");
        let ids = |many: usize| (0..many).map(|index| format!("entry:{index}"));
        let shared = windows.clone();
        shared.record(ids(LEAD_WINDOW));
        assert!(windows.all_above(|_| true));
        assert!(!windows.all_above(|id| id != "entry:3"));
        shared.record(ids(LEAD_WINDOW - 1));
        assert!(!windows.all_above(|_| true), "a place was left to take");
    }
}
