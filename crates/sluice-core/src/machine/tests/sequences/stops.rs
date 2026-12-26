//! One check takes each sequence, stops the lead after each single event of
//! it, and lets another host lead: the branch reaches the same end. Whoever
//! leads decides each step from the branch alone, as a round does, and knows
//! nothing of what the host before it did.

use super::super::super::forming::{lacking, OpenLacking};
use super::*;

/// What becomes of a run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fate {
    Passes,
    Fails,
    /// Its process stops before it reports.
    Stops,
    /// It reports, and says nothing of its last check.
    LeavesOut,
    /// The store does not take its result.
    Refused,
}

/// What becomes of a run of these submissions, which this many runs came
/// before in its row.
type Fates = fn(&[u64], usize) -> Fate;

fn all_pass(_: &[u64], _: usize) -> Fate {
    Fate::Passes
}

/// Who asks from outside: it never leads.
const ASKS: usize = 2;

/// A branch that its hosts bring to its end by rounds.
struct Rounds {
    w: World,
    fates: Fates,
    /// A push of the lead gets no answer until this is over.
    held: bool,
    /// The remote refuses each push of the branch, for a rule of its own.
    refuses: bool,
    /// The next answers of a push are not known, though it moved the branch
    /// where this says so.
    unknown: Vec<bool>,
    /// A host that stopped had pushed what it began.
    late: bool,
}

impl Rounds {
    fn new(late: bool, stop: Option<usize>) -> Rounds {
        let mut w = World::new(&["a", "b", "asks"]);
        w.stop = stop;
        w.folds = true;
        Rounds {
            w,
            fates: all_pass,
            held: false,
            refuses: false,
            unknown: Vec::new(),
            late,
        }
    }

    /// Asks `host` for something. What it may not decide now, it refuses, and
    /// a later round asks again.
    fn tell(&mut self, host: usize, request: Request) {
        match self.w.ask(host, request) {
            Ok(_) | Err(Refusal::NotLead | Refusal::NotMoved | Refusal::Unordered) => {}
            Err(Refusal::ReadAgain) => {}
            Err(why) => panic!("{why}"),
        }
        self.w.order(host);
    }

    /// The host that leads, once its lead ref is moved and the branch read.
    /// Where the lead stopped, the next host takes a term.
    fn lead(&mut self) -> usize {
        let line = self.w.line();
        let leads = |h: &Host| {
            let of = h.term.filter(|_| !h.stopped);
            of.is_some_and(|term| line.doc.named.leads(h.name, term))
        };
        let found = self.w.hosts.iter().position(leads);
        let lead = found.unwrap_or_else(|| {
            let next = self.w.hosts.iter().position(|h| !h.stopped).unwrap();
            assert_ne!(next, ASKS, "two hosts can lead");
            self.w.take_term(next);
            self.w.order(next);
            next
        });
        let own = &self.w.hosts[lead];
        if !own.moved && !own.stopped {
            self.w.goes_on(lead);
        }
        lead
    }

    /// What the remote makes of the push that the lead has out.
    fn deliver(&mut self, lead: usize) {
        let Some(act) = self.w.hosts[lead].out.clone() else {
            return;
        };
        if self.held {
            return;
        }
        let Job::Push(push) = act.job().clone() else {
            panic!("{act:?}");
        };
        let landing = LandingIntent {
            ids: Vec::new(),
            from: push.from,
            to: push.to,
            commits: Vec::new(),
            beside: false,
            covering: None,
            refused: None,
        };
        if self.refuses {
            let why = "the branch is protected".into();
            self.w.pushed(lead, &landing, Came::Refused(why));
            return;
        }
        if let Some(moved) = self.unknown.pop() {
            if moved {
                self.w.push(lead, &landing);
            }
            self.w.hosts[lead].out = None;
            let after = std::time::Duration::from_secs(900);
            let end = Ends::TimedOut {
                after,
                late: None,
                still_running: false,
            };
            self.w.hear(lead, &Message::Ended { act, end }).unwrap();
            self.w.order(lead);
            return;
        }
        let came = self.w.push(lead, &landing);
        self.w.pushed(lead, &landing, came);
    }

    /// One round of the lead, in the order of rule 12.
    fn round(&mut self) {
        let lead = self.lead();
        if self.w.hosts[lead].stopped {
            return;
        }
        // The open landing first. Its push runs beside the rest.
        self.tell(lead, Request::Push);
        self.deliver(lead);
        // An answer that is not known gave the lead a new term.
        if !self.w.hosts[lead].moved {
            return;
        }
        self.tell(lead, Request::Answer);
        let line = self.w.seen(lead);
        if line.doc.landing.is_none() {
            self.w.read_branch(lead);
        }
        // Each run that somebody holds who stopped is lost.
        self.lost(lead);
        // What each combination lacks.
        let tested = |c: &&crate::records::Candidate| c.state.under_test() && !c.runs.is_empty();
        let line = self.w.seen(lead);
        let tested: Vec<String> = line
            .doc
            .candidates
            .iter()
            .filter(tested)
            .map(|c| c.id.clone())
            .collect();
        for combination in tested {
            let judge = Judge {
                gate: self.w.gate(lead),
                combination,
                may_plan_none: false,
                tree: None,
            };
            self.tell(lead, Request::Judge(judge));
        }
        self.tell(lead, Request::Answer);
        for combination in lacking(&self.w.seen(lead), &self.w.gate(lead)) {
            let open = OpenLacking {
                gate: self.w.gate(lead),
                combination,
                dropped: Some(Vec::new()),
            };
            self.tell(lead, Request::OpenLacking(open));
        }
        if self.w.hosts[lead].stopped {
            return;
        }
        // Only then it forms or lands.
        self.w.form(lead);
        self.runs(lead);
        if self.w.hosts[lead].stopped {
            return;
        }
        if self.w.line().doc.landing.is_none() {
            match self.w.land(lead) {
                Ok(_) | Err(Refusal::ReadAgain | Refusal::Unordered) => {}
                Err(why) => panic!("{why}"),
            }
            self.w.order(lead);
        }
        if self.w.hosts[lead].stopped && self.late {
            let line = self.w.line();
            if let Some(landing) = line.doc.landing {
                self.w.push(lead, &landing);
            }
        }
    }

    /// The lead says that each run of a host that stopped is lost.
    fn lost(&mut self, lead: usize) {
        let line = self.w.seen(lead);
        let stopped = |name: &str| {
            let mut of = self.w.hosts.iter().filter(|h| h.name == name);
            of.all(|h| h.stopped)
        };
        let held = line.runs().filter_map(|(owner, run, r)| {
            let holder = r.holder().filter(|h| r.state.held() && stopped(h))?;
            let run = RunRef {
                owner: owner.to_string(),
                run,
            };
            Some((run, holder.to_string()))
        });
        for (run, holder) in held.collect::<Vec<_>>() {
            let why = format!("{holder} shows no sign of life");
            self.end(lead, run, &holder, How::Lapsed { system: None, why });
        }
    }

    fn end(&mut self, host: usize, run: RunRef, holder: &str, how: How) {
        let end = End {
            run,
            hold: Hold::Held(holder.into()),
            rules: rules(self.w.require),
            left: true,
            how,
        };
        self.tell(host, Request::End(Box::new(end)));
    }

    /// `host` takes each open run and ends it.
    fn runs(&mut self, host: usize) {
        loop {
            let line = self.w.seen(host);
            let mut all = line.runs();
            let open = all.find(|(_, _, r)| r.state == RunState::Open && r.claim.is_none());
            let Some((owner, run, r)) = open else {
                return;
            };
            let of = line.candidate(owner).unwrap().submissions.clone();
            let row =
                std::iter::successors(Some(r), |r| line.candidate(owner)?.runs.get(r.follows?));
            let fate = (self.fates)(&of, row.count() - 1);
            let (checks, revision) = (
                r.checks.clone(),
                line.candidate(owner).unwrap().revision.clone(),
            );
            let run = RunRef {
                owner: owner.to_string(),
                run,
            };
            let name = self.w.hosts[host].name;
            let systems = r.system.iter().cloned().collect();
            let claim = Claim {
                rules: rules(self.w.require),
                run: run.clone(),
                by: By::Host(Claimer {
                    name: name.into(),
                    signer: None,
                    systems: Some(systems),
                    home: None,
                    listed: false,
                }),
                place: format!("place-{name}"),
            };
            self.tell(host, Request::Claim(claim));
            if self.w.hosts[host].stopped {
                return;
            }
            let how = match fate {
                Fate::Passes => reported(&checks, &revision, Outcomes::Pass),
                Fate::Fails => reported(&checks, &revision, Outcomes::Fail),
                Fate::LeavesOut => reported(&checks[..checks.len() - 1], &revision, Outcomes::Pass),
                Fate::Refused => How::ResultRefused,
                Fate::Stops => How::Stopped {
                    system: None,
                    kept: None,
                },
            };
            self.end(host, run, name, how);
            if self.w.hosts[host].stopped {
                return;
            }
        }
    }

    /// Rounds go on until `is` holds.
    fn until(&mut self, what: &str, is: impl Fn(&World) -> bool) {
        for _ in 0..40 {
            if is(&self.w) {
                return;
            }
            self.round();
        }
        let line = self.w.line();
        let log: Vec<&str> = self.w.log.iter().map(|(e, _)| e.name()).collect();
        panic!(
            "never {what}: {:?}\n{:?}\n{log:?}",
            states(&self.w),
            line.doc.landing
        );
    }

    /// Rounds go on until nothing waits.
    fn finish(&mut self) {
        self.until("done", |w| w.line().subs.values().all(|s| s.state.is_out()));
        let landing = self.w.line().doc.landing;
        assert!(landing.is_none(), "{landing:?}");
    }

    /// The lead has a push out, or the work left the queue without one.
    fn until_out(&mut self) {
        self.held = true;
        self.until("pushed", |w| {
            let done = w.line().subs.values().all(|s| s.state.is_out());
            done || w.hosts.iter().any(|h| h.out.is_some() && !h.stopped)
        });
    }

    fn submit(&mut self, work: &str, n: u64) {
        self.w.submit(ASKS, work, n);
        self.w.order(ASKS);
    }

    fn submit_under(&mut self, work: &str, n: u64, lease: u64) {
        let mut request = submit(work, n);
        request.read.tip = Some(self.w.tip.clone());
        request.read.recorded = self.w.seen(ASKS).doc.base;
        request.heads[0].submitted.head = commit(&format!("{work}-{n}"));
        request.heads[0].launch = Some("launch-1".into());
        request.heads[0].lease = Some(lease);
        self.tell(ASKS, Request::Submit(request));
    }

    fn withdraw(&mut self, submission: u64) {
        withdraw(&mut self.w, submission);
    }
}

/// Somebody asks for `submission` to leave, where it still waits.
fn withdraw(w: &mut World, submission: u64) {
    let line = w.seen(ASKS);
    if line
        .subs
        .get(&submission)
        .is_some_and(|s| !s.state.is_out())
    {
        w.withdraw(ASKS, submission);
        w.order(ASKS);
    }
}

fn states(w: &World) -> Vec<(u64, State)> {
    let line = w.line();
    line.subs.values().map(|s| (s.id, s.state)).collect()
}

/// The report of a run whose `checks` each came to `outcome`.
fn reported(checks: &[String], revision: &Rev, outcome: Outcomes) -> How {
    let executor = Enforced {
        kind: "open".into(),
        confined: false,
        processors: None,
        memory: None,
        network: None,
        docker: false,
        grant: None,
    };
    let task = |check: &String| TaskResult {
        task: check.clone(),
        hash: "0a".repeat(32),
        outcome,
        source: Source::Ran { host: "one".into() },
        took_ms: Some(5),
        attempts: None,
        tests: None,
        figures: CheckFigures::default(),
    };
    let tasks: Vec<TaskResult> = checks.iter().map(task).collect();
    let at = "2026-12-25T12:00:01Z";
    let line = |t| ResultLine::of(at, t, &executor, "main", revision, None, None);
    let results = tasks.iter().map(line).collect();
    How::Reported(Box::new(Report {
        report: RunReport {
            tasks,
            executor,
            missing: Vec::new(),
            not_run: Vec::new(),
            dependencies: Vec::new(),
            failed_by: Vec::new(),
            timed_out: false,
            detail: None,
            kept_out: Vec::new(),
            never_cached: Vec::new(),
            refusals_unread: None,
            refused: None,
        },
        system: None,
        home: None,
        proven: None,
        refused: Vec::new(),
        lacking: Vec::new(),
        unkept: Vec::new(),
        unkept_replays: Vec::new(),
        proved: false,
        results,
        signed: Vec::new(),
        list: verdict::List::Off,
        kept: None,
    }))
}

/// A sequence: what happens on the branch, and the ends that its submissions
/// can come to, in order. More than one is right where the stop decides
/// whether a push went out before a request.
struct Sequence {
    happens: fn(&mut Rounds),
    ends: &'static [&'static [State]],
}

const LANDED: &[State] = &[State::Landed];
const FAILED: &[State] = &[State::Failed];
const LEFT: &[State] = &[State::Withdrawn];
const EITHER: &[State] = &[State::Landed, State::Withdrawn];

fn is_start(e: &Event) -> bool {
    matches!(e, Event::LandingStarted(_))
}

/// One test for each sequence, so that they run side by side.
macro_rules! sequences {
    ($($name:ident: $happens:expr => $ends:expr;)*) => {
        $(
            #[test]
            fn $name() {
                stopped_after_each_event(&Sequence {
                    happens: $happens,
                    ends: $ends,
                });
            }
        )*
    };
}

sequences! {
    a_straight_landing_of_three: |r| {
        r.submit("x", 1);
        r.submit("y", 2);
        r.submit("z", 3);
    } => &[LANDED, LANDED, LANDED];

    a_late_push_after_a_change_of_lead: |r| {
        r.submit("x", 1);
        r.until_out();
        // Another host takes the lead while the push is on its way.
        let from = r.w.hosts.iter().position(|h| h.out.is_some());
        let next =
            r.w.hosts
                .iter()
                .take(ASKS)
                .position(|h| !h.stopped && h.out.is_none());
        if let (Some(from), Some(next)) = (from, next) {
            r.w.take_lead(next);
            r.held = false;
            r.deliver(from);
        }
    } => &[LANDED];

    a_withdrawal_just_before_a_landing_starts: |r| {
        r.w.before.push((is_start, Box::new(|w| withdraw(w, 1))));
        r.submit("x", 1);
        r.submit("y", 2);
    } => &[LEFT, LANDED];

    two_hosts_that_take_one_term: |r| {
        r.w.take_term(A);
        r.w.take_term(B);
        r.w.order(B);
        r.w.order(A);
        r.w.hosts[A].term = None;
        r.submit("x", 1);
    } => &[LANDED];

    an_old_lead_that_wakes: |r| {
        r.submit("x", 1);
        r.until("passed", |w| {
            w.state(1) == State::Passed || w.state(1).is_out()
        });
        let lead = r.lead();
        let next =
            r.w.hosts
                .iter()
                .take(ASKS)
                .position(|h| !h.stopped && h.term.is_none());
        if let Some(next) = next {
            let _ = r.w.land(lead);
            r.w.take_lead(next);
            r.w.order(lead);
        }
    } => &[LANDED];

    a_failure_and_its_rejection: |r| {
        r.fates = |of, _| match of.contains(&2) {
            true => Fate::Fails,
            false => Fate::Passes,
        };
        r.submit("x", 1);
        r.submit("y", 2);
        r.submit("z", 3);
    } => &[LANDED, FAILED, LANDED];

    three_lost_runs: |r| {
        r.fates = |of, _| match of.contains(&1) {
            true => Fate::Stops,
            false => Fate::Passes,
        };
        r.submit("x", 1);
        r.submit("y", 2);
    } => &[FAILED, LANDED];

    a_refused_push: |r| {
        r.refuses = true;
        r.submit("x", 1);
        for _ in 0..6 {
            r.round();
        }
        r.refuses = false;
    } => &[LANDED];

    a_withdrawal_while_a_retry_of_a_refused_push_is_out: |r| {
        r.refuses = true;
        r.submit("x", 1);
        for _ in 0..4 {
            r.round();
        }
        r.refuses = false;
        r.until_out();
        r.withdraw(1);
        r.round();
    } => &[EITHER];

    a_push_whose_answer_is_not_known_and_that_moved_nothing: |r| {
        r.unknown = vec![false];
        r.submit("x", 1);
        r.submit("y", 2);
    } => &[LANDED, LANDED];

    a_push_whose_answer_is_not_known_and_that_landed: |r| {
        r.unknown = vec![true];
        r.submit("x", 1);
        r.until_out();
        r.withdraw(1);
        r.submit("y", 2);
    } => &[EITHER, LANDED];

    newer_work_during_a_landing: |r| {
        r.submit("x", 1);
        r.until_out();
        r.submit("x", 2);
        r.round();
    } => &[EITHER, LANDED];

    an_older_lease_that_arrives_after_the_newer_one_left: |r| {
        r.submit_under("x", 1, 7);
        r.until("landed", |w| w.state(1).is_out());
        r.submit_under("x", 2, 6);
    } => &[LANDED, LEFT];

    a_failure_beside_work_that_is_leaving: |r| {
        r.fates = |of, _| match of.contains(&2) {
            true => Fate::Fails,
            false => Fate::Passes,
        };
        let is = |e: &Event| matches!(e, Event::CombinationFailed(_));
        r.w.before.push((is, Box::new(|w| withdraw(w, 2))));
        r.submit("x", 1);
        r.submit("y", 2);
        r.submit("z", 3);
    } => &[LANDED, LEFT, LANDED];

    a_request_just_before_a_rejection: |r| {
        r.fates = |of, _| match of.contains(&1) {
            true => Fate::Fails,
            false => Fate::Passes,
        };
        let is = |e: &Event| matches!(e, Event::SubmissionRejected(_));
        r.w.before.push((is, Box::new(|w| withdraw(w, 1))));
        r.submit("x", 1);
        r.submit("y", 2);
    } => &[LEFT, LANDED];

    a_run_that_leaves_out_a_planned_check: |r| {
        r.w.require = "a:test\", \"b:test";
        r.fates = |_, row| match row {
            0 => Fate::LeavesOut,
            _ => Fate::Passes,
        };
        r.submit("x", 1);
    } => &[LANDED];

    runs_that_always_leave_out_a_planned_check: |r| {
        r.w.require = "a:test\", \"b:test";
        r.fates = |_, _| Fate::LeavesOut;
        r.submit("x", 1);
    } => &[FAILED];

    a_result_that_the_store_refuses: |r| {
        r.fates = |of, _| match of.contains(&1) {
            true => Fate::Refused,
            false => Fate::Passes,
        };
        r.submit("x", 1);
        r.submit("y", 2);
    } => &[FAILED, LANDED];

    a_landing_that_adds_a_required_check: |r| {
        r.submit("x", 1);
        r.submit("y", 2);
        r.until("landed", |w| w.state(1).is_out());
        r.w.require = "a:test\", \"b:test";
    } => &[LANDED, LANDED];

    the_branch_moves_under_a_landing: |r| {
        r.submit("x", 1);
        r.until_out();
        r.w.push_by_hand("theirs");
        r.submit("y", 2);
    } => &[LANDED, LANDED];
}

/// Plays `sequence` to its end, with the lead stopped once the order holds
/// `stop` events.
fn played(sequence: &Sequence, late: bool, stop: Option<usize>) -> World {
    let mut rounds = Rounds::new(late, stop);
    (sequence.happens)(&mut rounds);
    (rounds.held, rounds.refuses) = (false, false);
    rounds.finish();
    rounds.w
}

fn stopped_after_each_event(sequence: &Sequence) {
    let check = |w: &World| {
        let ends = states(w);
        let mut each = ends.iter().zip(sequence.ends);
        let right = ends.len() == sequence.ends.len() && each.all(|((_, s), may)| may.contains(s));
        let landed = |s: &State| usize::from(*s == State::Landed);
        let once = ends.iter().all(|(n, s)| w.landings(*n) == landed(s));
        let holds = w.line().doc.landed.is_none_or(|l| w.been.contains(&l));
        assert!(right && once && holds, "{ends:?}");
    };
    let whole = played(sequence, false, None);
    check(&whole);
    let mut faults = Vec::new();
    for stop in 1..=whole.log.len() {
        for late in [false, true] {
            let stopped = std::panic::catch_unwind(|| check(&played(sequence, late, Some(stop))));
            if stopped.is_err() {
                let after = whole.log[stop - 1].0.name();
                faults.push(format!("after event {stop}, {after}, late: {late}"));
            }
        }
    }
    assert!(faults.is_empty(), "stopped {}", faults.join("\nstopped "));
}
