//! The hosts whose runs of a branch could not start, the queue's own fault
//! (`a-run-whose-gate-never-started-blames-no-one`): kept in the branch's
//! live records while each stands, one per host, logged once as it begins
//! and once as it ends, with how long it stood and how many runs it
//! touched, as a cause of passes a host kept no proof of is
//! ([`crate::proof`]). Nothing a round, gate, landing or submission decides
//! reads them.

use crate::records::{Event, StartFailure};

/// What a run on `host` that could not start at `now`, failing at `step`
/// with `words`, says of the failures `standing`: the host's failure counts
/// one more run and takes the step and words, beginning there where the
/// host had none. The lines to log are returned: a `start-failed` line
/// where the failure begins or its step changes, and none otherwise.
pub fn note(
    standing: &mut Vec<StartFailure>,
    host: &str,
    step: &str,
    words: &str,
    now: &str,
) -> Vec<Event> {
    let line = Event::StartFailed {
        host: host.into(),
        step: step.into(),
        words: words.into(),
    };
    match standing.iter_mut().find(|f| f.host == host) {
        Some(f) => {
            let changed = f.step != step;
            f.runs += 1;
            f.step = step.into();
            f.words = words.into();
            if changed {
                vec![line]
            } else {
                Vec::new()
            }
        }
        None => {
            standing.push(StartFailure {
                host: host.into(),
                step: step.into(),
                words: words.into(),
                since: now.into(),
                runs: 1,
            });
            vec![line]
        }
    }
}

/// A run on `host` started at `now`, ending the host's failure among
/// `standing` with a `started-again` line; nothing where it has none.
pub fn end(standing: &mut Vec<StartFailure>, host: &str, now: &str) -> Vec<Event> {
    let mut events = Vec::new();
    standing.retain(|f| {
        if f.host != host {
            return true;
        }
        events.push(Event::StartedAgain {
            host: f.host.clone(),
            step: f.step.clone(),
            since: f.since.clone(),
            stood: crate::proof::stood(&f.since, now),
            runs: f.runs,
        });
        false
    });
    events
}

#[cfg(test)]
mod tests {
    use super::*;

    const EQUIP: &str = "toolchain: devenv print-dev-env exited 1: error: no such file";

    /// One line as a host's failure begins, however many runs it touches;
    /// another host's is its own, and the same host's new step its own
    /// line.
    #[test]
    fn a_hosts_failure_is_noted_once_and_again_where_its_step_changes() {
        let mut standing = Vec::new();
        let first = note(
            &mut standing,
            "build-1",
            "equip",
            EQUIP,
            "2026-12-05T10:00:00Z",
        );
        assert_eq!(
            first,
            [Event::StartFailed {
                host: "build-1".into(),
                step: "equip".into(),
                words: EQUIP.into(),
            }]
        );
        for at in ["2026-12-05T10:01:00Z", "2026-12-05T10:02:00Z"] {
            assert!(note(&mut standing, "build-1", "equip", "other words", at).is_empty());
        }
        assert_eq!(standing.len(), 1);
        assert_eq!(standing[0].runs, 3);
        assert_eq!(standing[0].words, "other words", "the last run's words");
        assert_eq!(standing[0].since, "2026-12-05T10:00:00Z");

        let other = note(
            &mut standing,
            "build-2",
            "equip",
            EQUIP,
            "2026-12-05T10:03:00Z",
        );
        assert_eq!(other.len(), 1);
        let step = note(
            &mut standing,
            "build-1",
            "executor",
            "refused",
            "2026-12-05T10:04:00Z",
        );
        assert_eq!(
            step,
            [Event::StartFailed {
                host: "build-1".into(),
                step: "executor".into(),
                words: "refused".into(),
            }]
        );
        assert_eq!(standing.len(), 2);
        assert_eq!(standing[0].runs, 4);
    }

    /// A run that starts on the host ends its failure with how long it
    /// stood and over how many runs, and leaves another host's.
    #[test]
    fn a_hosts_failure_ends_at_its_next_start() {
        let mut standing = Vec::new();
        for at in ["2026-12-05T10:00:00Z", "2026-12-05T10:10:00Z"] {
            note(&mut standing, "build-1", "equip", EQUIP, at);
        }
        note(
            &mut standing,
            "build-2",
            "equip",
            EQUIP,
            "2026-12-05T10:10:00Z",
        );
        let ended = end(&mut standing, "build-1", "2026-12-05T10:30:00Z");
        assert_eq!(
            ended,
            [Event::StartedAgain {
                host: "build-1".into(),
                step: "equip".into(),
                since: "2026-12-05T10:00:00Z".into(),
                stood: 1800,
                runs: 2,
            }]
        );
        assert_eq!(standing.len(), 1);
        assert_eq!(standing[0].host, "build-2");
        assert!(end(&mut standing, "build-1", "2026-12-05T10:31:00Z").is_empty());
    }
}
