//! The hosts and pools whose runs of a branch could not start, the queue's
//! own fault (`a-run-whose-gate-never-started-blames-no-one`): kept in the
//! branch's live records while each stands, one for each host or pool and
//! system, logged once as it begins and once as it ends, with how long it
//! stood and how many runs it touched, as a cause of passes a host kept no
//! proof of is ([`crate::proof`]). A round reads one thing of them, how
//! long the host or pool waits before it tries the branch there again
//! ([`waits`]); no gate, landing or submission decides by them.

use chrono::{DateTime, SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use sluice_seams::{Rev, StartFailed};

use crate::machine::checks::still_waits;
use crate::records::{BranchDoc, Event, StartFailure};

/// How long a host or pool waits after its first start that failed, in
/// seconds. Each further failure in a row waits twice as long.
const FIRST_WAIT: u64 = 60;

/// The longest wait, in seconds.
const LONGEST_WAIT: u64 = 1800;

/// The name a pool is kept under, `pool/<pool>`, as its claims begin. No
/// host's name begins so.
pub fn pool_name(pool: &str) -> String {
    format!("pool/{pool}")
}

/// The pool a claim names, as [`pool_name`] gives it; `None` for a host's.
pub fn pool_of(claim: &str) -> Option<String> {
    let pool = claim.strip_prefix("pool/")?;
    Some(pool_name(pool.split('/').next().unwrap_or_default()))
}

/// A run that could not start, as [`note`] is told of it.
#[derive(Clone, Copy, Debug)]
pub struct Unstarted<'a> {
    /// The host, or `pool/<pool>`.
    pub host: &'a str,
    pub system: Option<&'a str>,
    /// Whether the run was asked for, and is no combination's.
    pub asked: bool,
    pub step: &'a str,
    pub words: &'a str,
    /// When it was claimed; `None` on a branch that keeps no claims.
    pub claimed: Option<&'a str>,
    /// The first combination in the queue as it failed.
    pub first: Option<&'a Rev>,
}

/// What `run`, which could not start at `now`, says of the failures
/// `standing`: that of its host, system and kind counts one more run and
/// takes the step and words, beginning there where none stood, and the
/// host or pool waits before it tries the branch on that system again,
/// twice as long after each further failure in a row. A run that was on its
/// way as the wait began leaves the wait as it is. The lines to log are
/// returned: a `start-failed` line where the failure begins or its step
/// changes, and none otherwise.
pub fn note(standing: &mut Vec<StartFailure>, run: &Unstarted<'_>, now: &str) -> Vec<Event> {
    noted(standing, run, true, now)
}

/// [`note`], of a reading a round could not make, for want of the same
/// start: no run was tried, so no wait begins, and each round reads again.
pub fn note_unread(standing: &mut Vec<StartFailure>, run: &Unstarted<'_>, now: &str) -> Vec<Event> {
    noted(standing, run, false, now)
}

fn noted(
    standing: &mut Vec<StartFailure>,
    run: &Unstarted<'_>,
    tried: bool,
    now: &str,
) -> Vec<Event> {
    let line = Event::StartFailed {
        host: run.host.into(),
        system: run.system.map(str::to_string),
        step: run.step.into(),
        words: run.words.into(),
    };
    let same = |f: &&mut StartFailure| {
        f.host == run.host && f.system.as_deref() == run.system && f.asked == run.asked
    };
    let Some(f) = standing.iter_mut().find(same) else {
        let mut begun = StartFailure {
            host: run.host.into(),
            system: run.system.map(str::to_string),
            asked: run.asked,
            step: run.step.into(),
            words: run.words.into(),
            since: now.into(),
            runs: 1,
            wait: None,
            next_at: None,
            first: None,
        };
        if tried {
            lengthen(&mut begun, run.first, now);
        }
        standing.push(begun);
        return vec![line];
    };
    let changed = f.step != run.step;
    f.runs += 1;
    f.step = run.step.into();
    f.words = run.words.into();
    if tried && !on_its_way(f, run, now) {
        lengthen(f, run.first, now);
    }
    match changed {
        true => vec![line],
        false => Vec::new(),
    }
}

/// Whether `run` was on its way as the wait of `f` began: a pool's job was
/// where it was claimed at or before then. A host tries a run as it starts it,
/// however long it held the claim, so its run was where it failed at `now`
/// while that wait stands, and so was one with no claim to say when it was
/// taken.
fn on_its_way(f: &StartFailure, run: &Unstarted<'_>, now: &str) -> bool {
    let Some(claimed) = run.claimed.filter(|_| pool_of(run.host).is_some()) else {
        return stands(f, run.first, now).is_some();
    };
    let next = f.next_at.as_deref().and_then(time);
    let (Some(next), Some(wait), Some(claimed)) = (next, f.wait, time(claimed)) else {
        return false;
    };
    claimed <= next - chrono::Duration::seconds(wait as i64)
}

/// The wait of `f` begun at `now`, twice its last, with `first` the first
/// combination in the queue.
fn lengthen(f: &mut StartFailure, first: Option<&Rev>, now: &str) {
    let wait = match f.wait {
        Some(last) => last.saturating_mul(2).clamp(FIRST_WAIT, LONGEST_WAIT),
        None => FIRST_WAIT,
    };
    f.wait = Some(wait);
    f.next_at = time(now).map(|at| {
        (at + chrono::Duration::seconds(wait as i64)).to_rfc3339_opts(SecondsFormat::Secs, true)
    });
    f.first = first.cloned();
}

fn time(at: &str) -> Option<DateTime<Utc>> {
    let at = DateTime::parse_from_rfc3339(at).ok()?;
    Some(at.with_timezone(&Utc))
}

/// When the host or pool of `f` tries again, while its wait stands at
/// `now`: `None` once that time has come, once `first`, the first
/// combination in the queue, is no longer the one the wait began at, and
/// for a time that cannot be read.
fn stands<'f>(f: &'f StartFailure, first: Option<&Rev>, now: &str) -> Option<&'f str> {
    let next = f.next_at.as_deref()?;
    let wait = f.wait?;
    let since = time(next)? - chrono::Duration::seconds(wait as i64);
    let waits = still_waits(&since.to_rfc3339(), wait as f64, now);
    (waits && f.first.as_ref() == first).then_some(next)
}

/// When `host`, a host or `pool/<pool>`, may next take a run of the branch
/// for `system`, while it waits after a start that failed; `None` where it
/// does not wait. A combination's run waits for a combination's failure
/// alone, since no merge waits for an asked check. An asked run waits for
/// either kind, but for a combination's whose step is `setup` now: each
/// tree names its own setup, so that failure says nothing of the asked
/// run's (`a-pool-names-the-setup-of-its-machines@6ba3a963658c`, point 12).
/// The one reader of the wait
/// (`a-run-whose-gate-never-started-blames-no-one`).
pub fn waits<'f>(
    standing: &'f [StartFailure],
    host: &str,
    system: Option<&str>,
    asked: bool,
    first: Option<&Rev>,
    now: &str,
) -> Option<&'f str> {
    standing
        .iter()
        .filter(|f| f.host == host && f.system.as_deref() == system)
        .filter(|f| match asked {
            true => f.asked || f.step != StartFailed::SETUP,
            false => !f.asked,
        })
        .filter_map(|f| stands(f, first, now))
        .max_by_key(|next| time(next))
}

/// A run on `host` for `system` started at `now`, ending its failures among
/// `standing`, each with a `started-again` line; nothing where it has none.
/// A host's end on every system, and a pool's on that system alone, since
/// each of its systems is another machine.
pub fn end(
    standing: &mut Vec<StartFailure>,
    host: &str,
    system: Option<&str>,
    now: &str,
) -> Vec<Event> {
    let every = !host.starts_with("pool/");
    let mut events = Vec::new();
    standing.retain(|f| {
        if f.host != host || !(every || f.system.as_deref() == system) {
            return true;
        }
        events.push(started_again(f, now));
        false
    });
    events
}

/// The host `host` made a reading at `now` that [`note_unread`] kept it
/// failing at: that failure ends, with a `started-again` line, where no run
/// that could not start began a wait of it.
pub fn end_unread(standing: &mut Vec<StartFailure>, host: &str, now: &str) -> Vec<Event> {
    let (ended, kept) = std::mem::take(standing)
        .into_iter()
        .partition(|f| is_unread(f, host));
    *standing = kept;
    let ended: Vec<StartFailure> = ended;
    ended.iter().map(|f| started_again(f, now)).collect()
}

/// Whether a failure stands that [`note_unread`] kept of `host`, and that
/// no run that could not start began a wait of.
pub fn unread(standing: &[StartFailure], host: &str) -> bool {
    standing.iter().any(|f| is_unread(f, host))
}

/// The failure of `host` on `system`, of runs `asked` for or not, ends at
/// `now`.
pub fn end_one(
    standing: &mut Vec<StartFailure>,
    (host, system, asked): (&str, Option<&str>, bool),
    now: &str,
) -> Vec<Event> {
    let same =
        |f: &StartFailure| f.host == host && f.system.as_deref() == system && f.asked == asked;
    let Some(at) = standing.iter().position(same) else {
        return Vec::new();
    };
    vec![started_again(&standing.remove(at), now)]
}

pub(crate) fn is_unread(f: &StartFailure, host: &str) -> bool {
    f.host == host && f.system.is_none() && !f.asked && f.wait.is_none()
}

/// The line that says the failure `f` is over at `now`.
pub(crate) fn started_again(f: &StartFailure, now: &str) -> Event {
    Event::StartedAgain {
        host: f.host.clone(),
        system: f.system.clone(),
        step: f.step.clone(),
        since: f.since.clone(),
        stood: crate::proof::stood(&f.since, now),
        runs: f.runs,
    }
}

/// A failure as a reader is shown it: what stands, and when the host or
/// pool tries again while it waits.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartFailureView {
    /// The host's name, or `pool/<pool>`.
    pub host: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system: Option<String>,
    /// The runs were an asked check's, and hold up no submission.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub asked: bool,
    pub step: String,
    pub words: String,
    pub since: String,
    pub runs: u64,
    /// When it tries again, while its wait stands.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_at: Option<String>,
}

/// The failures that stand in `doc`, as a reader is shown them at `now`.
pub fn views(doc: &BranchDoc, now: &str) -> Vec<StartFailureView> {
    let first = doc.first_combination();
    doc.start_failures
        .iter()
        .map(|f| StartFailureView {
            host: f.host.clone(),
            system: f.system.clone(),
            asked: f.asked,
            step: f.step.clone(),
            words: f.words.clone(),
            since: f.since.clone(),
            runs: f.runs,
            next_at: stands(f, first, now).map(str::to_string),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const EQUIP: &str = "toolchain: devenv print-dev-env exited 1: error: no such file";

    /// A run of `host` that could not enter its toolchain, on a branch that
    /// keeps no claims.
    fn equip(host: &str) -> Unstarted<'_> {
        Unstarted {
            host,
            system: None,
            asked: false,
            step: "equip",
            words: EQUIP,
            claimed: None,
            first: None,
        }
    }

    /// `minutes` and `seconds` after 10:00.
    fn at(minutes: i64, seconds: i64) -> String {
        let from = time("2026-12-05T10:00:00Z").unwrap();
        (from + chrono::Duration::minutes(minutes) + chrono::Duration::seconds(seconds))
            .to_rfc3339_opts(SecondsFormat::Secs, true)
    }

    /// One line as a host's failure begins, however many runs it touches;
    /// another host's is its own, and the same host's new step its own
    /// line.
    #[test]
    fn a_hosts_failure_is_noted_once_and_again_where_its_step_changes() {
        let mut standing = Vec::new();
        let first = note(&mut standing, &equip("build-1"), &at(0, 0));
        assert_eq!(
            first,
            [Event::StartFailed {
                host: "build-1".into(),
                system: None,
                step: "equip".into(),
                words: EQUIP.into(),
            }]
        );
        for minute in [1, 2] {
            let other = Unstarted {
                words: "other words",
                ..equip("build-1")
            };
            assert!(note(&mut standing, &other, &at(minute, 0)).is_empty());
        }
        assert_eq!(standing.len(), 1);
        assert_eq!(standing[0].runs, 3);
        assert_eq!(standing[0].words, "other words", "the last run's words");
        assert_eq!(standing[0].since, "2026-12-05T10:00:00Z");

        let other = note(&mut standing, &equip("build-2"), &at(3, 0));
        assert_eq!(other.len(), 1);
        let refused = Unstarted {
            step: "executor",
            words: "refused",
            ..equip("build-1")
        };
        let step = note(&mut standing, &refused, &at(4, 0));
        assert_eq!(
            step,
            [Event::StartFailed {
                host: "build-1".into(),
                system: None,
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
        for minute in [0, 10] {
            note(&mut standing, &equip("build-1"), &at(minute, 0));
        }
        note(&mut standing, &equip("build-2"), &at(10, 0));
        let ended = end(&mut standing, "build-1", None, &at(30, 0));
        assert_eq!(
            ended,
            [Event::StartedAgain {
                host: "build-1".into(),
                system: None,
                step: "equip".into(),
                since: "2026-12-05T10:00:00Z".into(),
                stood: 1800,
                runs: 2,
            }]
        );
        assert_eq!(standing.len(), 1);
        assert_eq!(standing[0].host, "build-2");
        assert!(end(&mut standing, "build-1", None, &at(31, 0)).is_empty());
    }

    /// The waits double from one minute to thirty over failures in a row,
    /// each of a run claimed once the last wait was over, and a run claimed
    /// before a wait began counts and leaves it as it is.
    #[test]
    fn each_further_failure_in_a_row_waits_twice_as_long() {
        let first = Rev::new("c1");
        let base = Unstarted {
            system: Some("linux-x64"),
            first: Some(&first),
            ..equip("pool/forge")
        };
        let mut standing = Vec::new();
        let mut now = time(&at(0, 0)).unwrap();
        let mut said = 0;
        let mut waited = Vec::new();
        for _ in 0..7 {
            let claimed = now.to_rfc3339_opts(SecondsFormat::Secs, true);
            now += chrono::Duration::seconds(5);
            let failed = now.to_rfc3339_opts(SecondsFormat::Secs, true);
            let one = Unstarted {
                claimed: Some(&claimed),
                ..base
            };
            said += note(&mut standing, &one, &failed).len();
            let f = &standing[0];
            let next = time(f.next_at.as_deref().unwrap()).unwrap();
            assert_eq!((next - now).num_seconds(), f.wait.unwrap() as i64);
            assert_eq!(f.first.as_ref(), Some(&first));
            waited.push(f.wait.unwrap());
            now = next;
        }
        assert_eq!(waited, [60, 120, 240, 480, 960, 1800, 1800]);
        assert_eq!((standing.len(), standing[0].runs, said), (1, 7, 1));

        // Two jobs that were on their way as the first of them failed.
        let mut standing = Vec::new();
        let claimed = at(0, 0);
        let one = Unstarted {
            claimed: Some(&claimed),
            ..base
        };
        note(&mut standing, &one, &at(0, 20));
        note(&mut standing, &one, &at(0, 50));
        assert_eq!(standing[0].runs, 2);
        assert_eq!(standing[0].wait, Some(60));
        assert_eq!(standing[0].next_at.as_deref(), Some(at(1, 20).as_str()));

        // With no claim, a failure while the wait stands is such a run's,
        // and one after a change of the first combination is not.
        let mut standing = Vec::new();
        note(&mut standing, &base, &at(0, 0));
        note(&mut standing, &base, &at(0, 30));
        assert_eq!(standing[0].next_at.as_deref(), Some(at(1, 0).as_str()));
        let moved = Rev::new("c2");
        let behind = Unstarted {
            first: Some(&moved),
            ..base
        };
        note(&mut standing, &behind, &at(0, 40));
        assert_eq!((standing[0].wait, standing[0].runs), (Some(120), 3));
        assert_eq!(standing[0].next_at.as_deref(), Some(at(2, 40).as_str()));
    }

    /// A host that claimed two runs before it waited tries the second once the
    /// wait is over: one more failure in a row, which waits twice as long.
    #[test]
    fn a_run_that_a_host_starts_after_its_wait_is_no_run_on_its_way() {
        let mut standing = Vec::new();
        let claimed = at(0, 0);
        let one = Unstarted {
            claimed: Some(&claimed),
            ..equip("build-1")
        };
        note(&mut standing, &one, &at(0, 1));
        note(&mut standing, &one, &at(0, 2));
        assert_eq!((standing[0].runs, standing[0].wait), (2, Some(60)));
        note(&mut standing, &one, &at(1, 1));
        assert_eq!((standing[0].runs, standing[0].wait), (3, Some(120)));
    }

    /// A pool's failure on one system stands while a run of it on another
    /// starts, and a host's ends on every system.
    #[test]
    fn a_pools_failure_ends_on_its_own_system_alone() {
        let on = |host, system| Unstarted {
            system: Some(system),
            ..equip(host)
        };
        let both = |host: &'static str| {
            let mut standing = Vec::new();
            for system in ["linux-x64", "linux-arm64"] {
                note(&mut standing, &on(host, system), &at(0, 0));
            }
            assert_eq!(standing.len(), 2);
            standing
        };
        let mut standing = both("pool/forge");
        let ended = end(&mut standing, "pool/forge", Some("linux-arm64"), &at(1, 0));
        assert_eq!(
            ended,
            [Event::StartedAgain {
                host: "pool/forge".into(),
                system: Some("linux-arm64".into()),
                step: "equip".into(),
                since: at(0, 0),
                stood: 60,
                runs: 1,
            }]
        );
        assert_eq!(standing.len(), 1);
        assert_eq!(standing[0].system.as_deref(), Some("linux-x64"));

        let mut standing = both("build-1");
        let ended = end(&mut standing, "build-1", Some("linux-arm64"), &at(1, 0));
        assert_eq!((ended.len(), standing.len()), (2, 0));
    }

    /// A wait holds its own host and system until its time, and no longer
    /// once the first combination changes; an asked run's holds asked runs
    /// alone.
    #[test]
    fn a_wait_holds_its_own_host_and_system_until_its_time() {
        let (one, two) = (Rev::new("c1"), Rev::new("c2"));
        let mut standing = Vec::new();
        let run = Unstarted {
            system: Some("linux-x64"),
            first: Some(&one),
            ..equip("pool/forge")
        };
        note(&mut standing, &run, &at(0, 0));
        let next = at(1, 0);
        let x64 = Some("linux-x64");
        let read = |standing: &[StartFailure], host, system, asked, first, now: &str| {
            waits(standing, host, system, asked, first, now).map(str::to_string)
        };
        let now = at(0, 59);
        for asked in [false, true] {
            let held = read(&standing, "pool/forge", x64, asked, Some(&one), &now);
            assert_eq!(held.as_deref(), Some(next.as_str()), "asked: {asked}");
        }
        let back = "2020-01-01T00:00:00Z".to_string();
        for (host, system, first, now) in [
            ("pool/github", x64, Some(&one), &now),
            ("build-1", x64, Some(&one), &now),
            ("pool/forge", Some("linux-arm64"), Some(&one), &now),
            ("pool/forge", None, Some(&one), &now),
            ("pool/forge", x64, Some(&two), &now),
            ("pool/forge", x64, None, &now),
            ("pool/forge", x64, Some(&one), &next),
            ("pool/forge", x64, Some(&one), &at(5, 0)),
            ("pool/forge", x64, Some(&one), &back),
        ] {
            let held = read(&standing, host, system, false, first, now);
            assert_eq!(held, None, "{host} {system:?} {first:?} {now}");
        }

        let asked = Unstarted { asked: true, ..run };
        let mut standing = Vec::new();
        note(&mut standing, &asked, &at(0, 0));
        let of = |asked| read(&standing, "pool/forge", x64, asked, Some(&one), &now);
        assert_eq!(of(true).as_deref(), Some(next.as_str()));
        assert_eq!(of(false), None, "no combination waits for an asked check");

        // A time that cannot be read holds nothing.
        standing[0].next_at = Some("soon".into());
        assert_eq!(
            read(&standing, "pool/forge", x64, true, Some(&one), &now),
            None
        );
    }

    /// run-outcome's "The setup of the queue's own tree": a combination's
    /// failure at `setup` holds combinations alone, for as long as that is
    /// its step, and an asked run's own holds asked runs.
    #[test]
    fn a_combinations_failure_at_setup_holds_no_asked_run() {
        let setup = Unstarted {
            step: StartFailed::SETUP,
            ..equip("pool/forge")
        };
        let held = |standing: &[StartFailure], asked| {
            waits(
                standing,
                "pool/forge",
                setup.system,
                asked,
                None,
                &at(0, 59),
            )
            .is_some()
        };
        let mut standing = Vec::new();
        note(&mut standing, &setup, &at(0, 0));
        assert!(held(&standing, false));
        assert!(!held(&standing, true), "its tree names its own setup");
        note(&mut standing, &equip("pool/forge"), &at(0, 1));
        assert!(held(&standing, true), "its step is equip now");

        let mut standing = Vec::new();
        let asked = Unstarted {
            asked: true,
            ..setup
        };
        note(&mut standing, &asked, &at(0, 0));
        assert!(held(&standing, true) && !held(&standing, false));
    }
}
