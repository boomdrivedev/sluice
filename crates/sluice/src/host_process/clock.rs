//! The host process's clock: the core's `Clock` seam read from tokio's
//! clock, so a test that pauses tokio's clock and moves it moves every time
//! the core reads in the host process too.

use sluice_core::Clock;
use tokio::time::Instant;

/// The wall time at one instant of tokio's clock, and tokio's clock after
/// it.
#[derive(Clone, Copy, Debug)]
pub struct TokioClock {
    wall: chrono::DateTime<chrono::Utc>,
    at: Instant,
}

impl TokioClock {
    /// A clock that reads the wall time now, and moves as tokio's clock
    /// moves.
    pub fn new() -> TokioClock {
        TokioClock {
            wall: chrono::Utc::now(),
            at: Instant::now(),
        }
    }
}

impl Default for TokioClock {
    fn default() -> TokioClock {
        TokioClock::new()
    }
}

impl Clock for TokioClock {
    /// The wall time at `at`, moved by as much as tokio's clock moved since,
    /// or back by as much as it reads before it: one clock made for the
    /// process and read under another runtime's paused clock, as the unit
    /// tests run, moves with that runtime's clock too.
    fn now(&self) -> chrono::DateTime<chrono::Utc> {
        let now = Instant::now();
        let moved = |d| chrono::TimeDelta::from_std(d).unwrap_or_default();
        match now.checked_duration_since(self.at) {
            Some(after) => self.wall + moved(after),
            None => self.wall - moved(self.at.duration_since(now)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// On a paused clock, the core's time moves only as a test moves
    /// tokio's clock.
    #[test]
    fn the_cores_time_moves_with_tokios_clock() {
        weir_resident::kit::run(crate::kit_setup(), |_kit| async move {
            let clock = TokioClock::new();
            let first = clock.now();
            assert_eq!(clock.now(), first);
            tokio::time::advance(Duration::from_secs(59)).await;
            assert_eq!(clock.now() - first, chrono::TimeDelta::seconds(59));
        });
    }
}
