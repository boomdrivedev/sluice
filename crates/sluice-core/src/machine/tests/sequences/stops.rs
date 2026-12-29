//! One check takes each sequence, stops the lead after each single event of
//! it, and lets another host lead: the branch reaches the same end. Whoever
//! leads decides each step from the branch alone, as a round does, and knows
//! nothing of what the host before it did.

use std::time::Duration;

use sluice_seams::SignedRun;

use super::super::super::forming::{lacking, OpenLacking};
use super::super::super::landing::FoundLanded;
use super::super::super::lead::{reread, Barred, Cloud, Lead, Next, Reread, Sight};
use super::super::super::log::still_waits;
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
    /// Its results are more than one event holds.
    Many,
    /// Its results are signed in two statements.
    Signs,
    /// Another host has it, and its report is on its way while the lead says
    /// that the host went silent.
    Silent,
}

/// What becomes of a run of these submissions, which this many runs came
/// before in its row.
type Fates = fn(&[u64], usize) -> Fate;

fn all_pass(_: &[u64], _: usize) -> Fate {
    Fate::Passes
}

/// Who asks from outside: it never leads.
const ASKS: usize = 2;

/// The hosts that can lead.
const LEADS: [usize; 3] = [A, B, 3];

/// How long a lead may be away.
const LEASE: Duration = Duration::from_secs(20);

/// How the remote takes what a host pushes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Remote {
    Takes,
    /// It is not reached, or it refuses the host's credential.
    Unreached,
    /// It answers a push that changes nothing, and refuses the lead ref.
    RefusesRef,
}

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
    /// When each of those answers did not come.
    unanswered: Vec<String>,
    /// A push that moved nothing is only late: it arrives before the next lead
    /// ref moves where this says so, and else after it.
    stray: Option<bool>,
    /// A host that stopped had pushed what it began.
    late: bool,
    /// How the remote takes what each host pushes.
    remote: [Remote; 4],
    /// What each host can not push to.
    barred: [Barred; 4],
    /// Since when each host is not there, and since when it says that it can
    /// not push.
    unseen: [Option<Duration>; 4],
    says: [Option<Duration>; 4],
}

impl Rounds {
    fn new(late: bool, stop: Option<usize>) -> Rounds {
        let mut w = World::new(&["a", "b", "asks", "c"]);
        w.stop = stop;
        w.folds = true;
        Rounds {
            w,
            fates: all_pass,
            held: false,
            refuses: false,
            unknown: Vec::new(),
            unanswered: Vec::new(),
            stray: None,
            late,
            remote: [Remote::Takes; 4],
            barred: Default::default(),
            unseen: [None; 4],
            says: [None; 4],
        }
    }

    /// One computer alone, whose processes follow each other.
    fn alone(&mut self) {
        self.w.alone = true;
        for host in &mut self.w.hosts {
            host.name = "a";
        }
    }

    fn now(&self) -> Duration {
        Duration::from_secs(self.w.turns)
    }

    /// A host that can lead, and does not.
    fn other(&self) -> Option<usize> {
        let line = self.w.line();
        let leads = |h: &Host| h.term.is_some_and(|t| line.doc.named.leads(h.name, t));
        let is = |n: &usize| !self.w.hosts[*n].stopped && !leads(&self.w.hosts[*n]);
        LEADS.into_iter().find(is)
    }

    /// Asks `host` for something. What it may not decide now, it refuses, and
    /// a later round asks again.
    fn tell(&mut self, host: usize, request: Request) {
        match self.w.ask(host, request) {
            Ok(_) | Err(Refusal::NotLead | Refusal::NotMoved | Refusal::Unordered) => {}
            Err(Refusal::ReadAgain | Refusal::Refused(_)) => {}
            Err(why) => panic!("{why}"),
        }
        self.w.order(host);
    }

    /// `host` stopped, or it waits since the store refused an event of it.
    fn quiet(&self, host: usize) -> bool {
        let own = &self.w.hosts[host];
        let mut refused = own.refused.iter();
        own.stopped || refused.any(|r| still_waits(&r.tries, 0, &self.w.now()))
    }

    /// What `host` sees of the lead.
    fn sight(&self, host: usize) -> Sight {
        let line = self.w.line();
        let named = &line.doc.named;
        let leads = |h: &Host| h.term.is_some_and(|term| named.leads(h.name, term));
        let since = |at: Option<Duration>| at.map(|at| self.now().saturating_sub(at));
        let lead = match self.w.hosts.iter().position(leads) {
            _ if named.lead.is_none() => Lead::Nobody,
            Some(lead) if lead == host => Lead::This,
            Some(lead) => Lead::Other {
                unseen: since(self.unseen[lead]),
                barred: since(self.says[lead]),
                unfit: None,
            },
            None => Lead::Nobody,
        };
        Sight {
            cloud: match self.w.alone {
                true => Cloud::None,
                false => Cloud::Here,
            },
            lead,
            refused: self.barred[host].of_ref("o/r", "main", LEASE, self.now()),
            lease: LEASE,
        }
    }

    /// The host that leads, once its lead ref is moved and the branch read;
    /// none while nobody can.
    fn lead(&mut self) -> Option<usize> {
        for host in 0..self.w.hosts.len() {
            let (stopped, now) = (self.w.hosts[host].stopped, self.now());
            let unseen = &mut self.unseen[host];
            *unseen = unseen.or(Some(now)).filter(|_| stopped);
            let barred = !self.barred[host].repositories().is_empty();
            let says = &mut self.says[host];
            *says = says.or(Some(now)).filter(|_| barred);
        }
        for host in LEADS {
            if self.w.hosts[host].stopped {
                continue;
            }
            match self.sight(host).next() {
                Next::Leads => {}
                Next::Takes => {
                    if !self.barred[host].may_ask("o/r", LEASE, self.now()) {
                        continue;
                    }
                    // A push that changes nothing.
                    if self.remote[host] == Remote::Unreached {
                        self.barred[host].unreached("o/r", self.now());
                        continue;
                    }
                    self.barred[host].answered("o/r");
                    self.w.take_term(host);
                    self.w.order(host);
                }
                Next::Waits | Next::LedBy(_) => continue,
            }
            let own = &self.w.hosts[host];
            // A computer alone has no lead ref, and reads the branch all the
            // same.
            let read = !self.w.alone || own.push != Pushing::Unread;
            if own.stopped || own.moved && read {
                return Some(host);
            }
            // The lead ref is moved, with a growing wait after a refusal.
            let waits = self.barred[host].of_ref("o/r", "main", LEASE, self.now());
            if waits == Some(super::super::super::lead::Waited::NotYet) {
                continue;
            }
            if self.remote[host] != Remote::Takes {
                self.barred[host].refused("o/r", "main", self.now());
                continue;
            }
            // An old push that arrives between its read of the ref and its
            // move changes the value that the move expects.
            let (read, own) = (self.w.values, &self.w.hosts[host]);
            let own = (own.name, own.term.unwrap_or_default());
            if self.stray == Some(true) {
                self.w.strays_arrive();
            }
            if read != self.w.values {
                match reread(own, self.w.lead) {
                    Reread::Stops => continue,
                    Reread::Moves | Reread::GoesOn => {}
                }
            }
            self.barred[host].moved("o/r", "main");
            self.w.goes_on(host);
            self.w.strays_arrive();
            return Some(host);
        }
        None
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
        if self.remote[lead] == Remote::RefusesRef {
            self.barred[lead].refused("o/r", "main", self.now());
            let why = Came::LeadRefused("no".into());
            self.w.pushed(lead, &landing, why);
            return;
        }
        if self.refuses {
            let why = crate::told::Words::of("the branch is protected");
            self.w.pushed(lead, &landing, Came::Refused(why));
            return;
        }
        let away = self.remote[lead] == Remote::Unreached;
        if away {
            self.barred[lead].unreached("o/r", self.now());
        }
        if let Some(moved) = self.unknown.pop().or(away.then_some(false)) {
            if moved {
                self.w.push(lead, &landing);
            } else if self.stray.is_some() {
                let own = &self.w.hosts[lead];
                let of = (own.name, own.term.unwrap());
                self.w.strays.push((of, landing));
            }
            let now = self.w.now();
            let own = &mut self.w.hosts[lead];
            own.out = None;
            own.unanswered = Some(Tries::again(own.unanswered.take(), &now));
            self.unanswered.push(now);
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
        self.w.hosts[lead].unanswered = None;
        let came = self.w.push(lead, &landing);
        self.w.pushed(lead, &landing, came);
    }

    /// One round of the lead, in the order of rule 12.
    fn round(&mut self) {
        self.w.turns += 1;
        // What a host said before arrives.
        self.w.order(3);
        let Some(lead) = self.lead() else {
            return;
        };
        if self.quiet(lead) {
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
        if self.quiet(lead) {
            return;
        }
        // Only then it forms or lands.
        self.w.form(lead);
        self.runs(lead);
        if self.quiet(lead) {
            return;
        }
        if self.w.line().doc.landing.is_none() {
            match self.w.land(lead) {
                Ok(_) | Err(Refusal::ReadAgain | Refusal::Unordered | Refusal::Refused(_)) => {}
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

    /// The lead says that each run of a host that stopped is lost. One that
    /// starts again says it of its own.
    fn lost(&mut self, lead: usize) {
        let line = self.w.seen(lead);
        let own = self.w.hosts[lead].name;
        let gone = |name: &str| {
            let mut of = self.w.hosts.iter().filter(|h| h.name == name);
            name == own || of.all(|h| h.stopped)
        };
        let held = line.runs().filter_map(|(owner, run, r)| {
            let holder = r.holder().filter(|h| r.state.held() && gone(h))?;
            let run = RunRef {
                owner: owner.to_string(),
                run,
            };
            Some((run, holder.to_string()))
        });
        for (run, holder) in held.collect::<Vec<_>>() {
            let why = format!("{holder} shows no sign of life");
            let how = match holder == own {
                true => How::Stopped {
                    system: None,
                    kept: None,
                },
                false => How::Lapsed { system: None, why },
            };
            self.end(lead, run, &holder, how);
        }
    }

    fn end(&mut self, host: usize, run: RunRef, holder: &str, how: How) {
        let end = End {
            run,
            hold: Hold::Held(holder.into()),
            rules: rules(self.w.requires()),
            left: true,
            how,
        };
        self.tell(host, Request::End(Box::new(end)));
    }

    /// `host` takes each open run and ends it.
    fn runs(&mut self, lead: usize) {
        loop {
            let host = lead;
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
            let other = Some(3).filter(|n| *n != host && !self.w.hosts[*n].stopped);
            let silent = other.filter(|_| fate == Fate::Silent);
            let host = silent.unwrap_or(host);
            let name = self.w.hosts[host].name;
            let systems = r.system.iter().cloned().collect();
            let claim = Claim {
                rules: rules(self.w.requires()),
                run: run.clone(),
                by: By::Host(Claimer {
                    name: name.into(),
                    signer: None,
                    systems: Some(systems),
                    home: None,
                    listed: false,
                }),
                every_check: false,
            };
            self.tell(host, Request::Claim(claim));
            if self.w.hosts[host].stopped {
                return;
            }
            let how = match fate {
                Fate::Passes | Fate::Silent => reported(&checks, &revision, Outcomes::Pass),
                Fate::Fails => reported(&checks, &revision, Outcomes::Fail),
                Fate::LeavesOut => reported(&checks[..checks.len() - 1], &revision, Outcomes::Pass),
                Fate::Many => {
                    let more = (0..450).map(|n| format!("more:{n}"));
                    let all: Vec<String> = checks.iter().cloned().chain(more).collect();
                    reported(&all, &revision, Outcomes::Pass)
                }
                Fate::Signs => signed(reported(&checks, &revision, Outcomes::Pass)),
                Fate::Refused => How::ResultRefused,
                Fate::Stops => How::Stopped {
                    system: None,
                    kept: None,
                },
            };
            if silent.is_some() {
                // Its report has its place just before the lead's word.
                let end = End {
                    run: run.clone(),
                    hold: Hold::Held(name.into()),
                    rules: rules(self.w.requires()),
                    left: true,
                    how,
                };
                self.w.ask(host, Request::End(Box::new(end))).unwrap();
                let is = |e: &Event| matches!(e, Event::RunLost(_));
                self.w.before.push((is, Box::new(|w| w.order(3))));
                let why = format!("{name} shows no sign of life");
                self.end(lead, run, name, How::Lapsed { system: None, why });
            } else {
                self.end(host, run, name, how);
            }
            if self.w.hosts[lead].stopped {
                return;
            }
        }
    }

    /// Rounds go on until `is` holds.
    fn until(&mut self, what: &str, is: impl Fn(&World) -> bool) {
        for _ in 0..200 {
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

    /// Work at `head`, whatever its number.
    fn submit_head(&mut self, work: &str, n: u64, head: &str) {
        let mut request = submit(work, n);
        request.read.tip = Some(self.w.tip.clone());
        request.read.recorded = self.w.seen(ASKS).doc.base;
        request.heads[0].submitted.head = commit(head);
        self.tell(ASKS, Request::Submit(request));
    }

    /// Works of a launch of one drive that began with this event, together.
    fn submit_of(&mut self, works: &[&str], n: u64, launch: &str, began: u64) {
        self.submit_from("home", works, n, launch, began);
    }

    fn submit_from(&mut self, drive: &str, works: &[&str], n: u64, launch: &str, began: u64) {
        self.submit_with(drive, works, n, launch, Some(began));
    }

    /// `works` of `launch`, whose first event has the number `began` in the
    /// log of `drive`, where the ask names it.
    fn submit_with(
        &mut self,
        drive: &str,
        works: &[&str],
        n: u64,
        launch: &str,
        began: Option<u64>,
    ) {
        let mut request = submit(works[0], n);
        request.drive = Some(drive.into());
        request.read.tip = Some(self.w.tip.clone());
        request.read.recorded = self.w.seen(ASKS).doc.base;
        for (work, n) in works[1..].iter().zip(n + 1..) {
            request.heads.extend(submit(work, n).heads);
        }
        for (work, head) in works.iter().zip(&mut request.heads) {
            head.submitted.head = commit(&format!("{work}-{launch}"));
            head.launch = Some(launch.into());
            head.launch_event = began;
        }
        self.tell(ASKS, Request::Submit(request));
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

/// `how` with its results signed in two statements.
fn signed(how: How) -> How {
    let How::Reported(mut report) = how else {
        panic!("only a report is signed");
    };
    let statement = |n: u8| SignedRun {
        signer: "one".into(),
        payload_type: "application/vnd.in-toto+json".into(),
        payload: format!("cGFydA{n}="),
        signatures: vec![(None, format!("c2ln{n}Q=="))],
        material: None,
    };
    report.signed = vec![statement(1), statement(2)];
    How::Reported(report)
}

/// The report of a run whose `checks` each came to `outcome`.
pub(super) fn reported(checks: &[String], revision: &Rev, outcome: Outcomes) -> How {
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
        makes_files: Vec::new(),
        lacking: Vec::new(),
        unkept: Vec::new(),
        unkept_replays: Vec::new(),
        proved: false,
        results,
        signed: Vec::new(),
        list: verdict::List::Off,
        kept: None,
        files_pushed: None,
    }))
}

/// A sequence: what happens on the branch, and the ends that its submissions
/// can come to, in order. More than one is right where the stop decides
/// whether a push went out before a request; the first is the one with no
/// stop.
struct Sequence {
    happens: fn(&mut Rounds),
    ends: &'static [&'static [State]],
}

/// A gate whose one check runs on three systems, a run for each.
pub(super) const THREE_SYSTEMS: &str =
    "a:test\"]\nsystems = [\"linux-x64\", \"linux-arm64\", \"macos-arm64";

const LANDED: &[State] = &[State::Landed];
const FAILED: &[State] = &[State::Failed];
const LEFT: &[State] = &[State::Withdrawn];
const EITHER: &[State] = &[State::Landed, State::Withdrawn];
const RATHER_LEFT: &[State] = &[State::Withdrawn, State::Landed];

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
        let next = r.other();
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
        if let (Some(lead), Some(next)) = (r.lead(), r.other()) {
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

    a_push_with_no_answer_that_arrives_before_the_lead_ref_moves: |r| {
        (r.unknown, r.stray) = (vec![false], Some(true));
        r.submit("x", 1);
        r.until_out();
        r.withdraw(1);
        r.submit("y", 2);
    } => &[EITHER, LANDED];

    a_push_with_no_answer_that_arrives_after_the_lead_ref_moved: |r| {
        (r.unknown, r.stray) = (vec![false], Some(false));
        r.submit("x", 1);
        r.until_out();
        r.withdraw(1);
        r.submit("y", 2);
    } => &[RATHER_LEFT, LANDED];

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

    older_work_that_arrives_while_a_newer_launch_waits: |r| {
        r.submit_of(&["x"], 1, "newer", 9);
        r.submit_of(&["x"], 2, "older", 3);
    } => &[LANDED, LEFT];

    older_work_that_arrives_after_a_newer_launch_landed: |r| {
        r.submit_of(&["x"], 1, "newer", 9);
        r.until("landed", |w| w.state(1).is_out());
        r.submit_of(&["x"], 2, "older", 3);
        r.submit_of(&["x"], 3, "newest", 12);
    } => &[LANDED, LEFT, LANDED];

    work_of_two_drives_is_compared_by_its_arrival: |r| {
        r.submit_from("home", &["x"], 1, "one", 9);
        r.until("landed", |w| w.state(1).is_out());
        r.submit_from("work", &["x"], 2, "two", 3);
        r.until("landed", |w| w.state(2).is_out());
        r.submit_from("home", &["x"], 3, "zero", 5);
    } => &[LANDED, LANDED, LEFT];

    work_of_a_launch_with_no_number_is_compared_by_its_arrival: |r| {
        r.submit_of(&["x"], 1, "newer", 9);
        r.until("landed", |w| w.state(1).is_out());
        r.submit_with("home", &["x"], 2, "unnumbered", None);
        r.until("landed", |w| w.state(2).is_out());
        r.submit_of(&["x"], 3, "older", 3);
    } => &[LANDED, LANDED, LEFT];

    a_group_with_older_work_leaves_whole: |r| {
        r.submit_of(&["x"], 1, "newer", 9);
        r.submit_of(&["y", "x"], 2, "older", 3);
    } => &[LANDED, LEFT, LEFT];

    a_group_whose_older_work_comes_first_leaves_whole: |r| {
        r.submit_of(&["x"], 1, "newer", 9);
        r.submit_of(&["x", "y"], 2, "older", 3);
    } => &[LANDED, LEFT, LEFT];

    a_member_held_back_until_the_older_work_of_its_group_left: |r| {
        r.submit_of(&["x"], 1, "newer", 9);
        r.w.keeps_back = true;
        r.submit_of(&["x", "y"], 2, "older", 3);
        r.until("gone", |w| w.state(2).is_out());
        r.w.lets_go(ASKS);
    } => &[LANDED, LEFT, LEFT];

    a_member_of_a_group_whose_other_landed_already: |r| {
        r.w.keeps_back = true;
        r.submit_of(&["x", "y"], 1, "one", 3);
        for _ in 0..3 {
            r.round();
            if let Some(lead) = r.lead() {
                let found = FoundLanded {
                    at: commit("b0"),
                    landed: vec![(1, commit("b0"))],
                };
                r.tell(lead, Request::FoundLanded(found));
            }
        }
        r.w.lets_go(ASKS);
    } => &[LANDED, LANDED];

    a_group_that_a_newer_launch_takes_one_of: |r| {
        r.submit_of(&["y", "x"], 1, "older", 3);
        r.submit_of(&["x"], 3, "newer", 9);
    } => &[LANDED, RATHER_LEFT, LANDED];

    a_member_that_arrives_after_its_group_went_out: |r| {
        let request = |w: &World| {
            let mut request = submit("x", 1);
            request.read.tip = Some(w.tip.clone());
            request.read.recorded = w.seen(ASKS).doc.base;
            request.heads.extend(submit("y", 2).heads);
            for (n, head) in request.heads.iter_mut().enumerate() {
                head.submitted.head = commit(&format!("member-{n}"));
            }
            request
        };
        let request = request(&r.w);
        r.w.ask(ASKS, Request::Submit(request)).unwrap();
        r.w.keeps_back = true;
        r.w.order(ASKS);
        withdraw(&mut r.w, 1);
        r.until("gone", |w| w.state(1).is_out());
        r.w.lets_go(ASKS);
    } => &[LEFT, LEFT];

    three_pushes_in_a_row_with_no_known_end: |r| {
        r.unknown = vec![false; 5];
        r.submit("x", 1);
        r.submit("y", 2);
        r.finish();
        // One host alone gives the count, which goes with its process.
        if r.w.hosts.iter().all(|h| !h.stopped) {
            let at = |t: &String| t[14..16].parse::<u64>().unwrap() * 60 + t[17..19].parse::<u64>().unwrap();
            let ends: Vec<u64> = r.unanswered.iter().map(at).collect();
            let gaps: Vec<u64> = ends.windows(2).map(|w| w[1] - w[0]).collect();
            assert_eq!(gaps.len(), 4);
            assert!(gaps[1] >= 5 && gaps[2] >= 10 && gaps[3] >= 20, "{gaps:?}");
        }
    } => &[LANDED, LANDED];

    events_of_the_lead_that_the_store_refuses: |r| {
        r.fates = |of, _| match of.contains(&2) {
            true => Fate::Fails,
            false => Fate::Passes,
        };
        r.w.refuses = vec![
            |e| matches!(e, Event::CombinationFormed(_)),
            |e| matches!(e, Event::RunPlanned(_)),
            |e| matches!(e, Event::CombinationFailed(_)),
            |e| matches!(e, Event::SubmissionRejected(_)),
            |e| matches!(e, Event::SubmissionRejected(_)),
            |e| matches!(e, Event::LandingStarted(_)),
            |e| matches!(e, Event::LandingCompleted(_)),
        ];
        r.submit("x", 1);
        r.submit("y", 2);
        r.submit("z", 3);
        r.finish();
        assert!(r.w.refuses.is_empty(), "the store refused each of them");
    } => &[LANDED, FAILED, LANDED];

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

    work_ahead_of_a_rejection_that_is_leaving: |r| {
        r.fates = |of, _| match of.contains(&2) {
            true => Fate::Fails,
            false => Fate::Passes,
        };
        let is = |e: &Event| matches!(e, Event::SubmissionRejected(_));
        r.w.before.push((is, Box::new(|w| withdraw(w, 1))));
        r.submit("x", 1);
        r.submit("y", 2);
        r.submit("z", 3);
    } => &[EITHER, FAILED, LANDED];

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
        r.w.adds = true;
    } => &[LANDED, LANDED];

    a_landing_that_asks_for_fewer_checks: |r| {
        r.w.require = THREE_SYSTEMS;
        r.w.drops = true;
        r.submit("x", 1);
        r.until_out();
        r.submit("y", 2);
    } => &[LANDED, LANDED];

    the_branch_moves_under_a_landing: |r| {
        r.submit("x", 1);
        r.until_out();
        r.w.push_by_hand("theirs");
        r.submit("y", 2);
    } => &[LANDED, LANDED];

    three_runs_of_one_combination_lost_in_one_crash: |r| {
        r.w.require = THREE_SYSTEMS;
        r.fates = |_, row| match row {
            0 => Fate::Stops,
            _ => Fate::Passes,
        };
        r.submit("x", 1);
    } => &[LANDED];

    a_runs_end_just_before_its_loss: |r| {
        r.fates = |_, row| match row {
            0 => Fate::Silent,
            _ => Fate::Passes,
        };
        r.submit("x", 1);
    } => &[LANDED];

    one_computer_with_no_cloud: |r| {
        r.alone();
        r.submit("x", 1);
        r.submit("y", 2);
    } => &[LANDED, LANDED];

    a_lead_with_the_cloud_but_not_the_remote: |r| {
        r.submit("x", 1);
        r.until("passed", |w| w.state(1) == State::Passed || w.state(1).is_out());
        r.remote[A] = Remote::Unreached;
        r.submit("y", 2);
    } => &[LANDED, LANDED];

    a_lead_whose_credential_the_remote_refuses: |r| {
        r.remote[A] = Remote::Unreached;
        r.submit("x", 1);
    } => &[LANDED];

    a_lead_ref_whose_move_the_remote_refuses: |r| {
        r.remote[A] = Remote::RefusesRef;
        r.submit("x", 1);
    } => &[LANDED];

    a_lead_ref_that_the_remote_moves_for_nobody_for_a_while: |r| {
        r.submit("x", 1);
        r.until("passed", |w| w.state(1) == State::Passed || w.state(1).is_out());
        r.remote = [Remote::RefusesRef; 4];
        for _ in 0..60 {
            r.round();
        }
        let took = |e: &(Event, &str)| matches!(e.0, Event::LeadAcquired(_));
        let terms = r.w.log.iter().filter(|e| took(e)).count();
        assert!(terms <= 8, "the hosts took {terms} terms from each other");
        r.remote = [Remote::Takes; 4];
    } => &[LANDED];

    a_run_whose_results_fill_several_events: |r| {
        r.fates = |_, _| Fate::Many;
        r.submit("x", 1);
    } => &[LANDED];

    results_that_are_signed_in_two_statements: |r| {
        r.fates = |_, _| Fate::Signs;
        r.submit("x", 1);
    } => &[LANDED];

    the_same_ask_again_while_its_withdrawal_is_unanswered: |r| {
        r.submit("x", 1);
        r.until_out();
        let waits = !r.w.state(1).is_out();
        r.withdraw(1);
        r.submit_head("x", 2, "x-1");
        if waits {
            assert_eq!(r.w.line().subs.len(), 2, "it is a submission of its own");
            // Again, now that nothing asks the new one out, it writes nothing.
            r.submit_head("x", 3, "x-1");
            assert_eq!(r.w.line().subs.len(), 2);
        }
    } => &[EITHER, LANDED];
}

/// While a push is out, the lead goes on with the queue: the work behind the
/// landing is formed on it and tested, and lands with no further run.
#[test]
fn the_queue_goes_on_beside_a_push() {
    let mut r = Rounds::new(false, None);
    r.submit("x", 1);
    r.until_out();
    r.submit("y", 2);
    r.until("tested", |w| w.state(2) == State::Passed);
    assert_eq!(r.w.state(1), State::Landing);
    r.held = false;
    r.finish();
    assert_eq!(states(&r.w), [(1, State::Landed), (2, State::Landed)]);
    let count = |is: fn(&Event) -> bool| r.w.log.iter().filter(|(e, _)| is(e)).count();
    assert_eq!(count(|e| matches!(e, Event::RunPlanned(_))), 2);
    assert_eq!(count(|e| matches!(e, Event::CombinationDiscarded(_))), 0);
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

/// Each landing through the queue holds a counted pass of each check that the
/// gate asked for where it began: in the runs of its last combination.
fn each_landing_has_every_check(w: &World) {
    let mut required = vec!["a:test"];
    let mut passed: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    let mut runs = BTreeMap::new();
    for (event, _) in &w.log {
        match event {
            Event::RunPlanned(e) => {
                runs.insert(&*e.run_id, e.combination_id.as_deref().unwrap());
            }
            Event::CheckResultsRecorded(e) => {
                let of = passed.entry(runs[&*e.run_id]).or_default();
                let all = e.check_results.iter();
                let pass = all.filter(|c| format!("{:?}", c.outcome_for_gate) == "Passed");
                of.extend(pass.map(|c| &*c.check));
            }
            Event::RunFinished(e) => {
                let of = passed.entry(runs[&*e.run_id]).or_default();
                let all = e.check_results.iter();
                let pass = all.filter(|c| format!("{:?}", c.outcome_for_gate) == "Passed");
                of.extend(pass.map(|c| &*c.check));
            }
            Event::LandingStarted(e) => {
                let last = e.commits.last().unwrap();
                let of = &passed[last.combination_id.as_deref().unwrap()];
                let lacks: Vec<_> = required.iter().filter(|c| !of.contains(*c)).collect();
                assert!(lacks.is_empty(), "a landing lacks {lacks:?}: {of:?}");
            }
            // What the first landing adds is asked of the next.
            Event::LandingCompleted(_) if w.adds => required.push("b:test"),
            _ => {}
        }
    }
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
        let landed = ends.iter().filter(|(_, s)| *s == State::Landed);
        let landed: BTreeSet<u64> = landed.map(|(n, _)| *n).collect();
        assert_eq!(landed, w.on_the_remote(), "what landed, and what is there");
        each_landing_has_every_check(w);
        w.reasons()
    };
    let whole = played(sequence, false, None);
    let why = check(&whole);
    let first: Vec<State> = sequence.ends.iter().map(|may| may[0]).collect();
    let ends: Vec<State> = states(&whole).into_iter().map(|(_, s)| s).collect();
    assert_eq!(ends, first);
    let check = |w: &World| {
        let same = |(n, why): (&u64, &String), of: &BTreeMap<u64, String>| {
            of.get(n).is_none_or(|other| other == why)
        };
        let reasons = check(w);
        assert!(reasons.iter().all(|r| same(r, &why)), "{reasons:?} {why:?}");
    };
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

/// With no cloud, each computer has a store of its own. Two that both read an
/// empty lead ref each take the first term, and the remote takes one move of
/// the ref. The other then finds its own term under another computer's name:
/// it stops, decides nothing, and says who leads.
#[test]
fn of_two_computers_that_read_an_empty_lead_ref_one_leads() {
    let mut stores = [World::new(&["a"]), World::new(&["b"])];
    for w in &mut stores {
        w.take_term(A);
        w.order(A);
    }
    let [a, b] = &mut stores;
    a.goes_on(A);
    let own = ("b", b.hosts[A].term.unwrap());
    assert_eq!(own.1, a.hosts[A].term.unwrap());
    assert_eq!(reread(own, a.lead), Reread::Stops);
    assert_eq!(b.ask(A, Request::Answer).unwrap_err(), Refusal::NotMoved);
    let sight = Sight {
        cloud: Cloud::None,
        lead: Lead::Computer(a.lead.unwrap().0.into()),
        refused: None,
        lease: LEASE,
    };
    assert_eq!(sight.next(), Next::LedBy("a".into()));
}
