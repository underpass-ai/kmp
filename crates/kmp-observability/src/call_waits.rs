//! What one call waited on that is not its own work: the judge's answer, the
//! store's write lock and the disk.

use std::future::Future;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crate::call_wait::CallWait;

tokio::task_local! {
    static WAITS: Arc<CallWaits>;
}

/// The time one call spent in each [`CallWait`], as wall-clock time: waits of
/// one kind that overlap are counted once, so no kind outlasts the call.
///
/// The call's waits are ambient: [`CallWaits::scope`] opens them, and code
/// that waits says so with [`CallWaits::begin`] without being handed
/// anything. Outside a scope, and in a task spawned from one, nothing is
/// measured. Work moved to a blocking thread keeps them with
/// [`CallWaits::carried`].
#[derive(Debug, Default)]
pub struct CallWaits {
    clocks: [Mutex<WaitClock>; CallWait::COUNT],
}

/// One kind's clock: how many waits are open, since when, and what the
/// closed ones took.
#[derive(Debug, Default)]
struct WaitClock {
    open: usize,
    since: Option<Instant>,
    closed: Option<Duration>,
}

impl CallWaits {
    /// Runs one call with its own waits.
    pub async fn scope<F: Future>(call: F) -> F::Output {
        WAITS.scope(Arc::new(Self::default()), call).await
    }

    /// `work`, keeping this call's waits on the thread that runs it.
    pub fn carried<T>(work: impl FnOnce() -> T) -> impl FnOnce() -> T {
        let waits = Self::current();
        move || match waits {
            Some(waits) => WAITS.sync_scope(waits, work),
            None => work(),
        }
    }

    /// Opens a wait of this call, closed when the guard drops.
    #[must_use = "the wait lasts as long as its guard"]
    pub fn begin(wait: CallWait) -> CallWaitGuard {
        let waits = Self::current();
        if let Some(waits) = &waits {
            let mut clock = waits.clock(wait);
            if clock.open == 0 {
                clock.since = Some(Instant::now());
            }
            clock.open += 1;
        }
        CallWaitGuard { waits, wait }
    }

    /// How long this call has waited on `wait`, or `None` when it never did.
    pub fn spent(wait: CallWait) -> Option<Duration> {
        let waits = Self::current()?;
        let clock = waits.clock(wait);
        let running = clock.since.map(|since| since.elapsed());
        match (clock.closed, running) {
            (None, None) => None,
            (closed, running) => Some(closed.unwrap_or_default() + running.unwrap_or_default()),
        }
    }

    fn current() -> Option<Arc<Self>> {
        WAITS.try_with(Arc::clone).ok()
    }

    fn clock(&self, wait: CallWait) -> MutexGuard<'_, WaitClock> {
        self.clocks[wait as usize]
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

/// An open wait of a call.
#[derive(Debug)]
pub struct CallWaitGuard {
    waits: Option<Arc<CallWaits>>,
    wait: CallWait,
}

impl Drop for CallWaitGuard {
    fn drop(&mut self) {
        let Some(waits) = &self.waits else {
            return;
        };
        let mut clock = waits.clock(self.wait);
        clock.open -= 1;
        if clock.open == 0
            && let Some(since) = clock.since.take()
        {
            clock.closed = Some(clock.closed.unwrap_or_default() + since.elapsed());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEP: Duration = Duration::from_millis(20);

    #[tokio::test]
    async fn a_kind_never_waited_on_is_absent_and_the_others_keep_apart() {
        CallWaits::scope(async {
            {
                let _judged = CallWaits::begin(CallWait::Judgement);
                tokio::time::sleep(STEP).await;
            }
            assert!(CallWaits::spent(CallWait::Judgement).expect("judged") >= STEP);
            assert_eq!(CallWaits::spent(CallWait::StoreLock), None);
            assert_eq!(CallWaits::spent(CallWait::StoreCommit), None);
        })
        .await;
    }

    #[tokio::test]
    async fn overlapping_waits_of_a_kind_count_once() {
        let started = Instant::now();
        let spent = CallWaits::scope(async {
            let wait = || async {
                let _judged = CallWaits::begin(CallWait::Judgement);
                tokio::time::sleep(STEP).await;
            };
            tokio::join!(wait(), wait(), wait());
            wait().await;
            CallWaits::spent(CallWait::Judgement).expect("judged")
        })
        .await;
        assert!(spent >= STEP * 2, "{spent:?}");
        assert!(spent <= started.elapsed(), "{spent:?}");
    }

    #[tokio::test]
    async fn a_blocking_thread_reports_to_the_call_that_sent_it() {
        CallWaits::scope(async {
            let work = CallWaits::carried(|| {
                let _commit = CallWaits::begin(CallWait::StoreCommit);
                std::thread::sleep(STEP);
            });
            tokio::task::spawn_blocking(work).await.expect("worker");
            assert!(CallWaits::spent(CallWait::StoreCommit).expect("committed") >= STEP);
        })
        .await;
    }

    #[tokio::test]
    async fn calls_never_share_waits_and_outside_a_call_nothing_is_measured() {
        drop(CallWaits::begin(CallWait::Judgement));
        assert_eq!(CallWaits::spent(CallWait::Judgement), None);
        assert_eq!(CallWaits::carried(|| 7)(), 7);
        let quiet = CallWaits::scope(async {
            tokio::time::sleep(STEP).await;
            CallWaits::spent(CallWait::Judgement)
        });
        let busy = CallWaits::scope(async {
            let _judged = CallWaits::begin(CallWait::Judgement);
            tokio::time::sleep(STEP).await;
            CallWaits::spent(CallWait::Judgement)
        });
        let (quiet, busy) = tokio::join!(quiet, busy);
        assert_eq!(quiet, None);
        assert!(busy.is_some(), "an open wait is already told");
    }
}
