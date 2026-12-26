//! What came of other computers since this one last asked: the repositories
//! that their events named, and whether who is connected changed
//! (`residents-learn-of-change-from-events-and-poll-once-a-minute-as-a-backstop@3d0e00e2473a`).

use std::collections::BTreeSet;
use std::sync::Mutex;
use std::time::Duration;

use tokio::sync::Notify;
use tokio::time::{timeout, Instant};

use crate::state::locked;

/// How long no event comes before what came is one burst.
const QUIET: Duration = Duration::from_millis(200);

/// How long a burst waits for its end at most, so that a computer that never
/// stops writing keeps nobody waiting.
const LONGEST: Duration = Duration::from_secs(2);

/// The news of every store of this process.
#[derive(Default)]
pub(crate) struct News {
    told: Mutex<Told>,
    came: Notify,
}

/// What one burst told.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Told {
    /// Each repository that an event named, in lower case.
    pub(crate) named: BTreeSet<String>,
    /// Who is connected to a store changed.
    pub(crate) connected: bool,
}

impl News {
    /// An event of another computer named `repository`.
    pub(crate) fn tell(&self, repository: &str) {
        let named = &mut locked(&self.told).named;
        named.insert(repository.to_ascii_lowercase());
        self.came.notify_one();
    }

    /// Who is connected to a store changed.
    pub(crate) fn connected(&self) {
        locked(&self.told).connected = true;
        self.came.notify_one();
    }

    /// What was told since the last call, once a burst of it ended. One
    /// waiter at a time.
    pub(crate) async fn next(&self) -> Told {
        while *locked(&self.told) == Told::default() {
            self.came.notified().await;
        }
        let ends = Instant::now() + LONGEST;
        while Instant::now() < ends && timeout(QUIET, self.came.notified()).await.is_ok() {}
        std::mem::take(&mut *locked(&self.told))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paused(test: impl std::future::Future<Output = ()>) {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .start_paused(true)
            .build();
        runtime.unwrap().block_on(test);
    }

    /// Hundreds of events that come together are one answer, soon after the
    /// last, and nothing is left of them.
    #[test]
    fn a_burst_of_events_is_one_answer() {
        paused(async {
            let news = News::default();
            let began = Instant::now();
            let writes = async {
                for n in 0..500 {
                    news.tell(if n % 2 == 0 { "o/r" } else { "O/Second" });
                    tokio::time::sleep(Duration::from_millis(1)).await;
                }
            };
            let (told, ()) = tokio::join!(news.next(), writes);
            assert_eq!(told.named, ["o/r", "o/second"].map(String::from).into());
            assert!(!told.connected);
            assert!(began.elapsed() < Duration::from_secs(1));
            let more = timeout(Duration::from_secs(60), news.next()).await;
            assert!(more.is_err(), "{more:?}");
        });
    }

    /// A computer that never stops writing keeps nobody waiting for its end.
    #[test]
    fn a_burst_that_does_not_end_is_answered_all_the_same() {
        paused(async {
            let news = News::default();
            let writes = async {
                loop {
                    news.tell("o/r");
                    tokio::time::sleep(QUIET / 4).await;
                }
            };
            let began = Instant::now();
            tokio::select! {
                told = news.next() => assert_eq!(told.named, ["o/r".to_string()].into()),
                () = writes => {}
            }
            assert!(began.elapsed() <= LONGEST + QUIET);
        });
    }
}
