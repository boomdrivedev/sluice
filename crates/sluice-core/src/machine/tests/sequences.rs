//! The sequences that several hosts can bring about on one branch, in the
//! function alone. Each host decides on the log as it has it and on its own
//! events that wait, and each event counts by its place in the one order.

use std::collections::{BTreeMap, BTreeSet};

use sluice_events::{v8, Event};
use sluice_seams::{
    Brought, CheckFigures, Contested, Enforced, Outcome as Outcomes, Rev, RunReport, Source,
    TaskResult,
};
use weir_decide::{Act, Decide, End as Ends, Message};

use super::super::forming::{Arrange, Chain, Gate, Open};
use super::super::landing::{BranchRead, Came, Land, Pushed};
use super::super::log::{held, read, Numbers};
use super::super::queue::Withdraw;
use super::super::report::Report;
use super::super::runs::{By, Claim, Claimer, End, Hold, How, Judge, Spare};
use super::super::{
    forming, BranchKey, Job, Machine, Outcome, Own, Pushing, Refusal, Request, RunRef, Turn,
};
use super::super::{StoreRefused, Tries};
use super::{asked, submit};
use crate::line::Line;
use crate::ops::Requester;
use crate::policy::{Policy, Rules};
use crate::records::{CandidateState, LandingIntent, ResultLine, RunState, State};
use crate::verdict;

const POLICY: &str = r#"
[tests]
runner = "fake"

[systems]
linux-x64 = { os = "linux", arch = "x86_64" }
linux-arm64 = { os = "linux", arch = "aarch64" }
macos-arm64 = { os = "macos", arch = "aarch64" }

[branches.main]
require = ["CHECKS"]
parallel = 4
"#;

/// The gate that requires `checks`.
fn rules(checks: &str) -> Rules {
    let policy = Policy::parse(&POLICY.replace("CHECKS", checks)).unwrap();
    policy.rules_for("main").unwrap().unwrap().clone()
}

/// A commit, by what it is of.
fn commit(of: &str) -> Rev {
    let id = super::super::event_id(&[of.as_bytes()]).replace('-', "");
    Rev::new(format!("{id}00000000"))
}

/// A process of a computer.
struct Host {
    name: &'static str,
    /// The term that it took the lead in.
    term: Option<u64>,
    /// Its events that have no place in the order.
    waiting: Vec<Event>,
    /// The lead ref names its term.
    moved: bool,
    /// What it knows of the pushes of the open landing.
    push: Pushing,
    /// Its own push that has no answer.
    out: Option<Act<Job>>,
    /// Its pushes in a row with no known end.
    unanswered: Option<Tries>,
    /// The store refused these events of it, and the ends of these runs.
    refused: Vec<StoreRefused>,
    ends_refused: BTreeSet<String>,
    /// It stopped, and says nothing any more.
    stopped: bool,
    /// The commits that it alone has.
    holds: BTreeSet<Rev>,
}

/// Several hosts, the one order of their events, and the remote.
struct World {
    log: Vec<(Event, &'static str)>,
    hosts: Vec<Host>,
    /// Where the branch is on the remote.
    tip: Rev,
    /// Each commit that the branch has been at.
    been: Vec<Rev>,
    /// The host and the term that the lead ref names.
    lead: Option<(&'static str, u64)>,
    /// How often the lead ref changed: each push gives it a new value.
    values: u64,
    turns: u64,
    /// The last of the next submissions that come together has no place yet.
    keeps_back: bool,
    kept_back: Option<Event>,
    /// The next event that each of these picks is refused by the store.
    refuses: Vec<fn(&Event) -> bool>,
    /// The checks that the gate requires.
    require: &'static str,
    /// The branch is on this computer alone, with no remote and no cloud:
    /// each event has its place as it is written.
    alone: bool,
    /// The first landing adds a check to the gate.
    adds: bool,
    /// The first landing leaves the gate one check on one system.
    drops: bool,
    /// Pushes with no answer that did not reach the remote yet, with the term
    /// that each was made in.
    strays: Vec<((&'static str, u64), LandingIntent)>,
    /// The files that the events name, on the computers that keep them.
    files: Brought,
    /// The lead stops once the order holds this many events.
    stop: Option<usize>,
    /// What happens just before the first event of a kind gets its place.
    before: Vec<Before>,
    /// The order only grows, so what it gave so far is kept.
    folds: bool,
    folded: std::cell::RefCell<Option<(usize, Line, Numbers)>>,
}

/// What somebody does just before an event that `is` picks gets its place.
type Before = (fn(&Event) -> bool, Box<dyn FnOnce(&mut World)>);

const A: usize = 0;
const B: usize = 1;

impl World {
    fn new(hosts: &[&'static str]) -> World {
        let host = |name: &&'static str| Host {
            name,
            term: None,
            waiting: Vec::new(),
            moved: false,
            push: Pushing::Unread,
            out: None,
            unanswered: None,
            refused: Vec::new(),
            ends_refused: BTreeSet::new(),
            stopped: false,
            holds: BTreeSet::new(),
        };
        World {
            log: Vec::new(),
            hosts: hosts.iter().map(host).collect(),
            tip: commit("b0"),
            been: vec![commit("b0")],
            lead: None,
            values: 0,
            turns: 0,
            keeps_back: false,
            kept_back: None,
            refuses: Vec::new(),
            require: "a:test",
            alone: false,
            adds: false,
            drops: false,
            strays: Vec::new(),
            files: Brought::default(),
            stop: None,
            before: Vec::new(),
            folds: false,
            folded: std::cell::RefCell::default(),
        }
    }

    /// The time, a second for each turn.
    fn now(&self) -> String {
        let (minutes, seconds) = (self.turns / 60, self.turns % 60);
        let (hours, minutes) = (minutes / 60, minutes % 60);
        format!("2026-12-25T{hours:02}:{minutes:02}:{seconds:02}Z")
    }

    /// The branch as `events` give it, and whether each of them counted.
    fn read<'e>(&self, events: impl Iterator<Item = (&'e Event, &'e str)>) -> (Line, Vec<bool>) {
        let mut line = Line::load("main", sluice_seams::Snapshot::default()).unwrap();
        let counted = self.read_on(&mut line, &mut Numbers::default(), events);
        (line, counted)
    }

    /// The branch as the order gives it, with the numbers of its submissions.
    fn ordered(&self) -> (Line, Numbers) {
        let kept = self.folded.take().filter(|_| self.folds);
        let (from, mut line, mut numbers) = kept.unwrap_or_else(|| {
            let line = Line::load("main", sluice_seams::Snapshot::default()).unwrap();
            (0, line, Numbers::default())
        });
        let new = self.log[from..].iter().map(|(e, c)| (e, *c));
        self.read_on(&mut line, &mut numbers, new);
        let kept = (self.log.len(), line.clone(), numbers.clone());
        *self.folded.borrow_mut() = Some(kept);
        (line, numbers)
    }

    /// Reads `events` into `line`, and says whether each of them counted.
    fn read_on<'e>(
        &self,
        line: &mut Line,
        numbers: &mut Numbers,
        events: impl Iterator<Item = (&'e Event, &'e str)>,
    ) -> Vec<bool> {
        let mut counted = Vec::new();
        for (event, client) in events {
            let place = read::Place {
                client,
                number: &|id| numbers.known(id),
                next: numbers.next(),
                files: &self.files,
            };
            counted.push(read::read(line, event, place));
            numbers.read(event);
        }
        counted
    }

    /// The numbers of the submissions in the order.
    fn numbers(&self) -> Numbers {
        self.ordered().1
    }

    /// The branch as the order gives it.
    fn line(&self) -> Line {
        self.ordered().0
    }

    /// Whether the last event of the order counted.
    fn last_counted(&self) -> bool {
        let (_, counted) = self.read(self.log.iter().map(|(e, c)| (e, *c)));
        *counted.last().unwrap()
    }

    /// The branch as `host` has it, with its own events that wait.
    fn seen(&self, host: usize) -> Line {
        let own = &self.hosts[host];
        let (mut line, mut numbers) = self.ordered();
        let waits = own.waiting.iter().map(|e| (e, own.name));
        self.read_on(&mut line, &mut numbers, waits);
        line
    }

    /// What the function answers `host`: its events wait, and its acts are
    /// given back.
    fn hear(&mut self, host: usize, message: &Message<Machine>) -> Result<Vec<Act<Job>>, Refusal> {
        self.turns += 1;
        let own = &self.hosts[host];
        if own.stopped {
            return Ok(Vec::new());
        }
        let mut line = self.seen(host);
        line.own = Own {
            on_remote: !self.alone,
            term: own.term,
            moved: own.moved,
            push: own.push,
            unanswered: own.unanswered.clone(),
            refused: own.refused.clone(),
            ends_refused: own.ends_refused.clone(),
            unplaceable: BTreeSet::new(),
            unpushing: BTreeMap::new(),
            unhanded: BTreeSet::new(),
            unmerged: BTreeMap::new(),
            uncarried: BTreeMap::new(),
            list_read: None,
            list_left_to_lead: None,
            unfit: None,
            waiting: own.waiting.clone(),
        };
        let branch = super::super::Branch {
            line,
            turn: Turn {
                at: self.now(),
                id: super::super::event_id(&[b"turn", &self.turns.to_be_bytes()]),
                host: own.name.into(),
                client: own.name.into(),
                repository: "o/r".into(),
                outputs: "outputs".into(),
            },
            passed_over: Vec::new(),
        };
        let name = match self.alone {
            true => BranchKey::with_no_remote("o/r", own.name, "main"),
            false => BranchKey::with_remote("o/r", "main"),
        };
        let decision = Machine.decide(&name, &branch, message)?;
        for decided in decision.events() {
            let brought = decided.brought.clone();
            self.files.folder = brought.folder;
            self.files.small.extend(brought.small);
            self.files.outputs.extend(brought.outputs);
        }
        let events: Vec<Event> = decision.events().map(|e| e.event.clone()).collect();
        for event in &events {
            event
                .clone()
                .input()
                .unwrap_or_else(|e| panic!("{event:?}: {e}"));
            if let Event::LeadAcquired(e) = event {
                let own = &mut self.hosts[host];
                own.term = u64::try_from(e.lead_term).ok();
                (own.moved, own.push) = (self.alone, Pushing::Unread);
            }
            // Nothing of a landing that begins now was pushed.
            if let Event::LandingStarted(e) = event {
                let own = &mut self.hosts[host];
                own.push = Pushing::Free;
                own.holds.insert(Rev::new(&e.to_revision));
            }
        }
        self.hosts[host].waiting.extend(events);
        if self.alone {
            self.order(host);
        }
        let acts: Vec<Act<Job>> = decision.acts().cloned().collect();
        let push = acts.iter().find(|act| matches!(act.job(), Job::Push(_)));
        if let Some(push) = push {
            let own = &mut self.hosts[host];
            assert!(own.out.is_none(), "one push at a time");
            (own.push, own.out) = (Pushing::Out, Some(push.clone()));
        }
        Ok(acts)
    }

    fn ask(&mut self, host: usize, request: Request) -> Result<Vec<Act<Job>>, Refusal> {
        self.hear(host, &asked(request))
    }

    /// The events of `host` that wait get their places.
    fn order(&mut self, host: usize) {
        let name = self.hosts[host].name;
        let after = self.seen(host);
        let mut waiting = std::mem::take(&mut self.hosts[host].waiting);
        let of_group = |e: &Event| matches!(e, Event::WorkSubmitted(e) if e.group_size > 1);
        if self.keeps_back && waiting.last().is_some_and(of_group) {
            (self.keeps_back, self.kept_back) = (false, waiting.pop());
        }
        let all = waiting.clone();
        for event in waiting {
            if self.hosts[host].stopped {
                return;
            }
            while let Some(n) = self.before.iter().position(|(is, _)| is(&event)) {
                let (_, happens) = self.before.remove(n);
                happens(self);
            }
            if let Some(n) = self.refuses.iter().position(|is| is(&event)) {
                self.refuses.remove(n);
                // What rests on it goes with it.
                let now = self.now();
                let line = self.line();
                let around = held::Around {
                    before: &line,
                    after: &after,
                    said: &all,
                };
                let own = &mut self.hosts[host];
                let mut told = Own {
                    refused: std::mem::take(&mut own.refused),
                    ends_refused: std::mem::take(&mut own.ends_refused),
                    ..Own::default()
                };
                held::refuse(&mut told, around, &event, "it is too large", &now);
                (own.refused, own.ends_refused) = (told.refused, told.ends_refused);
                return;
            }
            let line = self.line();
            let around = held::Around {
                before: &line,
                after: &after,
                said: &all,
            };
            let refused = &mut self.hosts[host].refused;
            refused.retain(|refused| !around.is(refused, &event));
            self.log.push((event, name));
            if self.stop == Some(self.log.len()) {
                self.stops();
            }
        }
    }

    /// What was kept back gets its place.
    fn lets_go(&mut self, host: usize) {
        let kept = self.kept_back.take();
        self.hosts[host].waiting.extend(kept);
        self.order(host);
    }

    /// The process that leads stops, with all that it did not say yet.
    fn stops(&mut self) {
        let leads = |h: &Host| h.term.is_some() && !h.stopped;
        let lead = self.line().doc.named.lead;
        let is = |h: &Host| lead.as_ref().is_some_and(|l| h.name == l.client);
        let of = self.hosts.iter_mut();
        if let Some(own) = of.into_iter().find(|h| leads(h) && is(h)) {
            own.stopped = true;
            own.waiting.clear();
        }
    }

    /// `host` asks, and its events get their places at once.
    fn make(&mut self, host: usize, request: Request) {
        match self.ask(host, request) {
            // The store refused an event of it, and it waits.
            Ok(_) | Err(Refusal::Refused(_)) => {}
            Err(why) => panic!("{why}"),
        }
        self.order(host);
    }

    fn submit(&mut self, host: usize, work: &str, n: u64) {
        let mut request = submit(work, n);
        request.read.tip = Some(self.tip.clone());
        request.read.recorded = self.seen(host).doc.base;
        request.heads[0].submitted.head = commit(&format!("{work}-{n}"));
        self.ask(host, Request::Submit(request)).unwrap();
    }

    fn withdraw(&mut self, host: usize, submission: u64) {
        let withdraw = Withdraw {
            submission,
            by: Requester::Operator,
            finished: None,
        };
        self.ask(host, Request::Withdraw(withdraw)).unwrap();
    }

    /// `host` takes the lead: its take gets its place, the lead ref is moved
    /// to it, and only then does it read the branch and answer what is open.
    fn take_lead(&mut self, host: usize) {
        self.take_term(host);
        self.order(host);
        self.goes_on(host);
    }

    fn take_term(&mut self, host: usize) {
        let above = self.lead.map_or(0, |(_, term)| term);
        self.ask(host, Request::TakeLead { above }).unwrap();
    }

    fn goes_on(&mut self, host: usize) {
        let own = &self.hosts[host];
        if !self.alone {
            self.lead = Some((own.name, own.term.unwrap()));
            self.values += 1;
        }
        self.hosts[host].moved = true;
        let landing = self.line().doc.landing;
        if let Some(landing) = landing {
            let came = self.found(host, &landing);
            self.pushed(host, &landing, came);
        }
        self.read_branch(host);
        self.make(host, Request::Answer);
    }

    /// `host` reads the branch on the remote.
    fn read_branch(&mut self, host: usize) {
        let landed = self.seen(host).doc.landed;
        let read = BranchRead {
            tip: self.tip.clone(),
            holds_last: landed.is_none_or(|landed| self.been.contains(&landed)),
        };
        self.make(host, Request::BranchRead(read));
    }

    /// Somebody pushes to the branch.
    fn push_by_hand(&mut self, of: &str) {
        self.tip = commit(of);
        self.been.push(self.tip.clone());
    }

    /// What the branch says to `host` of `landing`.
    fn found(&self, host: usize, landing: &LandingIntent) -> Came {
        if self.been.contains(&landing.to) {
            Came::Holds { changed: None }
        } else if self.tip != landing.from {
            Came::Elsewhere(Some(self.tip.clone()))
        } else if self.hosts[host].holds.contains(&landing.to) {
            Came::Ready
        } else {
            Came::Lost
        }
    }

    /// The push of `landing` by `host` reaches the remote, which moves the
    /// branch and the lead ref together, or neither.
    fn push(&mut self, host: usize, landing: &LandingIntent) -> Came {
        if self.hosts[host].out.is_none() {
            // Whoever leads no more asks for none; one that it began before
            // arrives all the same.
            let _ = self.ask(host, Request::Push);
        }
        let own = &self.hosts[host];
        if !self.alone && self.lead != own.term.map(|term| (own.name, term)) {
            return Came::LeadLost;
        }
        if self.tip == landing.from {
            self.values += 1;
            self.tip = landing.to.clone();
            self.been.push(self.tip.clone());
        }
        self.found(host, landing)
    }

    /// The pushes that had no answer reach the remote at last. Each moves the
    /// branch only while the lead ref names the term that it was made in.
    fn strays_arrive(&mut self) {
        for (of, landing) in std::mem::take(&mut self.strays) {
            if self.lead == Some(of) && self.tip == landing.from {
                self.values += 1;
                self.tip = landing.to.clone();
                self.been.push(self.tip.clone());
            }
        }
    }

    /// The push of `host` ended, or the branch was read, and it `came` to
    /// this.
    fn pushed(&mut self, host: usize, landing: &LandingIntent, came: Came) {
        let pushed = Pushed {
            from: landing.from.clone(),
            to: landing.to.clone(),
            came,
        };
        let own = &mut self.hosts[host];
        if !matches!(pushed.came, Came::LeadLost) {
            own.push = Pushing::Free;
        }
        let Some(act) = own.out.take() else {
            self.make(host, Request::Pushed(pushed));
            return;
        };
        let end = Ends::Done(Outcome::Pushed(pushed.came));
        self.hear(host, &Message::Ended { act, end }).unwrap();
        self.order(host);
    }

    /// The checks that the gate requires by now.
    fn requires(&self) -> &'static str {
        match self.drops && self.been.len() > 1 {
            true => "a:test",
            false => self.require,
        }
    }

    fn gate(&self, host: usize) -> Gate {
        let line = self.seen(host);
        Gate {
            at: line.doc.base.unwrap(),
            rules: rules(self.requires()),
            home: None,
            before: line.doc.named.before.map(|_| rules("a:test")),
        }
    }

    fn arrange(&self, host: usize) -> Arrange {
        Arrange {
            gate: self.gate(host),
            awaiting: BTreeSet::new(),
            takes_wait: false,
            unfit: BTreeSet::new(),
            lacking: BTreeSet::new(),
            taken: BTreeSet::new(),
        }
    }

    fn chain(&self, host: usize) -> Chain {
        forming::chain(&self.seen(host), &self.arrange(host), &self.now())
    }

    /// The lead forms each combination and plans its runs.
    fn form(&mut self, host: usize) {
        loop {
            let acts = match self.ask(host, Request::Arrange(self.arrange(host))) {
                Err(Refusal::Refused(_)) => return,
                acts => acts.unwrap(),
            };
            let Some(act) = acts.into_iter().next() else {
                break;
            };
            let Job::Merge(merge) = act.job().clone() else {
                panic!("{act:?}");
            };
            let made = commit(&format!("{}+{}", merge.onto(), merge.head));
            let end = Ends::Done(Outcome::Merged(made));
            self.hear(host, &Message::Ended { act, end }).unwrap();
        }
        self.open(host);
        self.order(host);
    }

    /// `host` plans the runs of what is formed.
    fn open(&mut self, host: usize) {
        let open = Open {
            gate: self.gate(host),
            chain: self.chain(host).ids,
            waits: BTreeSet::new(),
            taken: BTreeMap::new(),
        };
        self.ask(host, Request::Open(open)).unwrap();
    }

    /// The combination of the submissions `of`, as `host` has it.
    fn combination(&self, host: usize, of: &[u64]) -> String {
        let line = self.seen(host);
        let found = line.doc.candidates.iter().find(|c| c.submissions == of);
        found
            .unwrap_or_else(|| panic!("{of:?} in {:?}", line.doc.candidates))
            .id
            .clone()
    }

    /// The last run of the combination of `of`.
    fn last_run(&self, host: usize, of: &[u64]) -> RunRef {
        let owner = self.combination(host, of);
        let line = self.seen(host);
        // A part that was skipped has its place after the run that it is of.
        let runs = &line.candidate(&owner).unwrap().runs;
        let run = runs.iter().rposition(|r| !r.state.done());
        let run = run.unwrap_or(runs.len() - 1);
        RunRef { owner, run }
    }

    fn claim(&mut self, host: usize, of: &[u64]) -> Result<Vec<Act<Job>>, Refusal> {
        let run = self.last_run(host, of);
        let name = self.hosts[host].name;
        let line = self.seen(host);
        let system = &line.candidate(&run.owner).unwrap().runs[run.run].system;
        let by = By::Host(Claimer {
            name: name.into(),
            signer: None,
            systems: system.clone().map(|s| vec![s]),
            home: None,
            listed: false,
        });
        let _place = format!("place-{name}");
        let rules = rules(self.requires());
        self.ask(
            host,
            Request::Claim(Claim {
                rules,
                run,
                by,
                every_check: false,
            }),
        )
    }

    /// `host` says how the last run of `of`, which `holder` holds, ended.
    fn end(&mut self, host: usize, of: &[u64], holder: &str, how: How) {
        let run = self.last_run(host, of);
        let end = End {
            run,
            hold: Hold::Held(holder.into()),
            rules: rules(self.requires()),
            left: true,
            how,
        };
        self.ask(host, Request::End(Box::new(end))).unwrap();
    }

    /// The report of a run of `of` whose one check came to `outcome`.
    fn report(&self, host: usize, of: &[u64], outcome: Outcomes) -> How {
        let executor = Enforced {
            kind: "open".into(),
            confined: false,
            processors: None,
            memory: None,
            network: None,
            docker: false,
            grant: None,
        };
        let task = TaskResult {
            task: "a:test".into(),
            hash: "0a".repeat(32),
            outcome,
            source: Source::Ran { host: "one".into() },
            took_ms: Some(5),
            attempts: None,
            tests: None,
            figures: CheckFigures::default(),
        };
        let line = self.seen(host);
        let revision = &line
            .candidate(&self.combination(host, of))
            .unwrap()
            .revision;
        let at = "2026-12-25T12:00:01Z";
        let result = ResultLine::of(at, &task, &executor, "main", revision, None, None);
        How::Reported(Box::new(Report {
            report: RunReport {
                tasks: vec![task],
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
            results: vec![result],
            signed: Vec::new(),
            list: verdict::List::Off,
            kept: None,
            files_pushed: None,
        }))
    }

    /// `host` runs the checks of `of`, which come to `outcome`.
    fn test(&mut self, host: usize, of: &[u64], outcome: Outcomes) {
        self.claim(host, of).unwrap();
        self.order(host);
        let how = self.report(host, of, outcome);
        self.end(host, of, self.hosts[host].name, how);
        self.order(host);
    }

    fn judge(&mut self, host: usize, of: &[u64]) -> Result<Vec<Act<Job>>, Refusal> {
        let judge = Judge {
            gate: self.gate(host),
            combination: self.combination(host, of),
            may_plan_none: false,
            tree: None,
        };
        self.ask(host, Request::Judge(judge))
    }

    /// The submissions whose work the remote holds.
    fn on_the_remote(&self) -> BTreeSet<u64> {
        let numbers = self.numbers();
        let started = self.log.iter().filter_map(|(e, _)| match e {
            Event::LandingStarted(e) => Some(e),
            _ => None,
        });
        let there = started.filter(|e| self.been.contains(&Rev::new(&e.to_revision)));
        let all = there.flat_map(|e| &e.commits);
        all.filter_map(|c| numbers.known(&c.submission_id))
            .collect()
    }

    /// Why each submission left the queue without landing, by the events that
    /// count.
    fn reasons(&self) -> BTreeMap<u64, String> {
        let numbers = self.numbers();
        let (_, counted) = self.read(self.log.iter().map(|(e, c)| (e, *c)));
        let counted = self.log.iter().zip(counted).filter(|(_, counts)| *counts);
        let mut failed = BTreeMap::new();
        let mut reasons = BTreeMap::new();
        for ((event, _), _) in counted {
            let (of, why) = match event {
                Event::CombinationFailed(e) => {
                    let why = format!("{:?} of {:?}", e.reason, e.failed_checks);
                    failed.insert(&e.combination_id, why);
                    continue;
                }
                Event::SubmissionRejected(e) => {
                    (&e.submission_id, failed[&e.combination_id].clone())
                }
                Event::SubmissionWithdrawn(e) => (&e.submission_id, format!("{:?}", e.reason)),
                _ => continue,
            };
            reasons.insert(numbers.known(of).unwrap(), why);
        }
        reasons
    }

    /// The lead decides that the combinations which passed land.
    fn land(&mut self, host: usize) -> Result<Vec<Act<Job>>, Refusal> {
        let line = self.seen(host);
        let chain = self.chain(host).ids;
        let passed = chain.iter().filter_map(|id| line.candidate(id));
        let passed = passed.take_while(|c| c.state == CandidateState::Passed);
        let commits = passed.map(|c| {
            let of = format!("land-{}-{}", c.newest(), c.revision);
            (c.newest(), commit(&of))
        });
        let land = Land {
            gate: self.gate(host),
            chain: chain.clone(),
            commits: commits.collect(),
        };
        self.ask(host, Request::Land(land))
    }

    /// The landing that `host` may push: one whose start has its place, and
    /// counts, in the host's own term.
    fn begun(&self, host: usize) -> Option<LandingIntent> {
        let own = &self.hosts[host];
        let line = self.line();
        let leads = line.doc.named.leads(own.name, own.term?);
        line.doc.landing.filter(|_| leads)
    }

    fn state(&self, submission: u64) -> State {
        self.line().subs[&submission].state
    }

    /// How often the order says that `submission` landed.
    fn landings(&self, submission: u64) -> usize {
        let (_, counted) = self.read(self.log.iter().map(|(e, c)| (e, *c)));
        let id = |e: &v8::WorkSubmitted| e.submission_id.clone();
        let made = self.log.iter().filter_map(|(e, _)| match e {
            Event::WorkSubmitted(e) => Some(id(e)),
            _ => None,
        });
        let submission = made.into_iter().nth(submission as usize - 1).unwrap();
        let mut landings = BTreeMap::new();
        let mut landed = 0;
        for ((event, _), _) in self.log.iter().zip(counted).filter(|(_, counts)| *counts) {
            match event {
                Event::LandingStarted(e) => {
                    let holds = e.commits.iter().any(|c| c.submission_id == submission);
                    landings.insert(e.landing_id.clone(), holds);
                }
                Event::LandingCompleted(e) if landings[&e.landing_id] => landed += 1,
                _ => {}
            }
        }
        landed
    }
}

/// `a` leads, and the work of `works` passed, each combination by `a`.
fn passed(hosts: &[&'static str], works: &[&str]) -> World {
    let mut w = World::new(hosts);
    w.take_lead(A);
    for (n, work) in works.iter().enumerate() {
        w.submit(A, work, n as u64 + 1);
    }
    w.order(A);
    w.form(A);
    let all: Vec<u64> = (1..=works.len() as u64).collect();
    for n in 1..=works.len() {
        w.test(A, &all[..n], Outcomes::Pass);
    }
    w
}

/// The push of a host that lost the lead changes nothing, and what it says of
/// it counts for nothing. The new lead ends the landing and lands the work
/// itself.
#[test]
fn a_late_push_after_a_change_of_lead_moves_nothing() {
    let mut w = passed(&["a", "b"], &["x"]);
    w.land(A).unwrap();
    w.order(A);
    let landing = w.begun(A).unwrap();
    w.take_lead(B);
    assert!(w.line().doc.landing.is_none(), "the new lead ended it");
    let came = w.push(A, &landing);
    assert!(matches!(came, Came::LeadLost), "{came:?}");
    assert_eq!(w.tip, landing.from);
    // The function answers nothing to it, on what the host sees by now.
    let late = Pushed {
        from: landing.from.clone(),
        to: landing.to.clone(),
        came,
    };
    assert_eq!(
        w.ask(A, Request::Pushed(late)).unwrap_err(),
        Refusal::NotLead
    );
    w.land(B).unwrap();
    w.order(B);
    let again = w.begun(B).unwrap();
    let came = w.push(B, &again);
    w.pushed(B, &again, came);
    assert_eq!((w.state(1), w.landings(1)), (State::Landed, 1));
}

/// A push that reached the branch before the lead changed is a landing: the
/// new lead reads it there, and lands nothing twice.
#[test]
fn a_push_before_the_change_of_lead_is_read_as_landed() {
    let mut w = passed(&["a", "b"], &["x"]);
    w.land(A).unwrap();
    w.order(A);
    let landing = w.begun(A).unwrap();
    w.push(A, &landing);
    w.take_lead(B);
    assert_eq!((w.state(1), w.landings(1)), (State::Landed, 1));
    // What the old lead says of it afterwards counts for nothing.
    let completed = w.log.iter().rev().find_map(|(e, _)| match e {
        Event::LandingCompleted(e) => Some(e.clone()),
        _ => None,
    });
    let old = v8::LandingCompleted {
        lead_term: 1,
        ..completed.unwrap()
    };
    w.log.push((Event::LandingCompleted(old), "a"));
    assert!(!w.last_counted());
    assert_eq!(w.landings(1), 1);
}

/// A request that has its place just before a landing's start goes first: the
/// start does not count, nothing is pushed, and the lead answers.
#[test]
fn a_withdrawal_ordered_just_before_a_landing_starts_goes_first() {
    let mut w = passed(&["a", "b"], &["x"]);
    w.land(A).unwrap();
    w.withdraw(B, 1);
    w.order(B);
    w.order(A);
    assert!(!w.last_counted(), "the landing began after the request");
    assert!(w.begun(A).is_none(), "nothing is pushed");
    w.make(A, Request::Answer);
    assert_eq!(w.state(1), State::Withdrawn);
    assert_eq!(w.tip, commit("b0"));
}

/// Of two hosts that take one term, the first in the order leads. What the
/// other decides in it counts for nothing.
#[test]
fn of_two_hosts_that_take_one_term_the_first_in_the_order_leads() {
    let mut w = World::new(&["a", "b"]);
    w.take_term(A);
    w.take_term(B);
    assert_eq!(w.hosts[A].term, w.hosts[B].term);
    // Neither decides before its take has its place.
    let refused = w.ask(B, Request::Answer);
    assert_eq!(refused.unwrap_err(), Refusal::Unordered);
    w.order(B);
    w.order(A);
    assert!(!w.last_counted());
    let lead = w.line().doc.named.lead.unwrap();
    assert_eq!((lead.client.as_str(), lead.term), ("b", 1));
    assert_eq!(w.ask(A, Request::Answer).unwrap_err(), Refusal::NotLead);
    // The one that lost takes the next term, and then leads.
    w.lead = Some(("b", 1));
    w.take_lead(A);
    assert_eq!(w.hosts[A].term, Some(2));
    assert_eq!(w.ask(B, Request::Answer).unwrap_err(), Refusal::NotLead);
}

/// A lead that slept while another took the lead wakes with decisions that
/// have no place yet. None of them counts, whatever they say.
#[test]
fn an_old_lead_that_wakes_decides_nothing() {
    let mut w = passed(&["a", "b"], &["x", "y"]);
    // It decides on what it has, and sleeps before the order has it.
    w.land(A).unwrap();
    w.take_lead(B);
    w.order(A);
    assert!(!w.last_counted());
    assert!(w.begun(A).is_none(), "it pushes nothing");
    assert_eq!(w.ask(A, Request::Answer).unwrap_err(), Refusal::NotLead);
    w.land(B).unwrap();
    w.order(B);
    let landing = w.begun(B).unwrap();
    let came = w.push(B, &landing);
    w.pushed(B, &landing, came);
    assert_eq!((w.landings(1), w.landings(2)), (1, 1));
    // The same computer started again leads only by a term of its own.
    w.hosts[B].term = None;
    assert_eq!(w.ask(B, Request::Answer).unwrap_err(), Refusal::NotLead);
    w.take_lead(B);
    assert_eq!(w.hosts[B].term, Some(3));
}

/// A lead that stops after it said that a combination failed leaves the
/// submission without its answer. The next lead gives it, once.
#[test]
fn a_stop_between_a_failure_and_its_rejection_is_made_good() {
    let mut w = World::new(&["a", "b"]);
    w.take_lead(A);
    w.submit(A, "x", 1);
    w.submit(A, "y", 2);
    w.order(A);
    w.form(A);
    w.test(A, &[1], Outcomes::Fail);
    w.judge(A, &[1]).unwrap();
    w.order(A);
    assert!(!w.state(1).is_out(), "nobody was sent back yet");
    w.take_lead(B);
    assert_eq!(w.state(1), State::Failed);
    let rejected = |w: &World| {
        let all = w.log.iter();
        all.filter(|(e, _)| matches!(e, Event::SubmissionRejected(_)))
            .count()
    };
    assert_eq!(rejected(&w), 1);
    w.make(B, Request::Answer);
    assert_eq!(rejected(&w), 1);
    // What was behind it is formed without it.
    w.form(B);
    w.test(B, &[2], Outcomes::Pass);
    assert_eq!(w.state(2), State::Passed);
}

/// Three runs in a row that gave no report end the retries: the combination
/// failed, and no fourth run is planned.
#[test]
fn three_lost_runs_in_a_row_plan_no_fourth() {
    let mut w = World::new(&["a"]);
    w.take_lead(A);
    w.submit(A, "x", 1);
    w.order(A);
    w.form(A);
    for lost in 1..=3 {
        w.claim(A, &[1]).unwrap();
        w.order(A);
        let how = How::Stopped {
            system: None,
            kept: None,
        };
        w.end(A, &[1], "a", how);
        // The lead judges only an end that has its place.
        assert_eq!(w.judge(A, &[1]).unwrap_err(), Refusal::Unordered);
        w.order(A);
        assert!(!w.state(1).is_out(), "after {lost}");
        w.judge(A, &[1]).unwrap();
        w.order(A);
    }
    let failed = w.log.iter().find_map(|(e, _)| match e {
        Event::CombinationFailed(e) => Some(e.clone()),
        _ => None,
    });
    let failed = failed.expect("the combination failed");
    assert!(matches!(
        failed.reason,
        v8::CombinationFailedReason::NoResult
    ));
    assert_eq!(failed.failed_checks, ["a:test"]);
    w.make(A, Request::Answer);
    assert_eq!(w.state(1), State::Failed);
    let planned = w.log.iter();
    let planned = planned.filter(|(e, _)| matches!(e, Event::RunPlanned(_)));
    assert_eq!(planned.count(), 3);
}

/// A run that never started counts toward nothing, and is planned again. Each
/// time its host waits longer before it takes it.
#[test]
fn a_run_that_did_not_start_ends_no_retries() {
    let mut w = World::new(&["a"]);
    w.take_lead(A);
    w.submit(A, "x", 1);
    w.order(A);
    w.form(A);
    for _ in 0..5 {
        w.turns += 60 * 60;
        w.claim(A, &[1]).unwrap();
        w.order(A);
        w.end(A, &[1], "a", How::Unmade(Vec::new()));
        w.order(A);
        w.judge(A, &[1]).unwrap();
        w.order(A);
    }
    assert!(!w.state(1).is_out());
    let run = w.last_run(A, &[1]);
    let soon = w.claim(A, &[1]).unwrap_err();
    assert_eq!(soon, Refusal::NotOpen(run), "it waits first");
    w.turns += 60 * 60;
    w.test(A, &[1], Outcomes::Pass);
    assert_eq!(w.state(1), State::Passed);
}

/// A landing that the remote refused is held with its words, blames nobody,
/// and lands once the remote takes it. A withdrawal cancels it.
#[test]
fn a_refused_push_holds_the_landing_and_blames_nobody() {
    let refused = || {
        let mut w = passed(&["a"], &["x", "y"]);
        w.land(A).unwrap();
        w.order(A);
        let landing = w.begun(A).unwrap();
        w.pushed(
            A,
            &landing,
            Came::Refused(crate::told::Words::of("the branch is protected")),
        );
        assert_eq!((w.state(1), w.state(2)), (State::Refused, State::Refused));
        (w, landing)
    };
    let (mut w, landing) = refused();
    assert_eq!(w.begun(A).map(|l| l.to), Some(landing.to.clone()));
    let came = w.push(A, &landing);
    w.pushed(A, &landing, came);
    assert_eq!((w.landings(1), w.landings(2)), (1, 1));

    let (mut w, _) = refused();
    w.withdraw(A, 1);
    w.order(A);
    assert!(w.line().doc.landing.is_none(), "the landing is cancelled");
    assert_eq!(w.state(1), State::Withdrawn);
    assert!(!w.state(2).is_out(), "the other waits again");
}

/// Newer work of a branch whose older work lands waits for the landing's
/// end. Landed, the older stays landed; cancelled, it is replaced.
#[test]
fn newer_work_during_a_landing_is_answered_as_the_landing_ends() {
    for lands in [true, false] {
        let mut w = passed(&["a", "b"], &["x"]);
        w.land(A).unwrap();
        w.order(A);
        w.ask(A, Request::Push).unwrap();
        w.submit(B, "x", 2);
        w.order(B);
        w.make(A, Request::Answer);
        assert_eq!(w.state(1), State::Landing, "it is not answered yet");
        let landing = w.begun(A).unwrap();
        if !lands {
            // Somebody else pushed to the branch first.
            w.push_by_hand("theirs");
        }
        let came = w.push(A, &landing);
        w.pushed(A, &landing, came);
        let first = if lands {
            State::Landed
        } else {
            State::Withdrawn
        };
        assert_eq!(w.state(1), first);
        assert!(!w.state(2).is_out(), "the newer work waits");
        w.form(A);
        w.test(A, &[2], Outcomes::Pass);
        assert_eq!(w.state(2), State::Passed);
    }
}

/// A lead can stop between any two events of one decision. The next lead goes
/// on from each such place, and the work lands once.
#[test]
fn a_stop_inside_a_decision_is_gone_on_from() {
    let mut whole = passed(&["a", "b"], &["x"]);
    whole.land(A).unwrap();
    whole.order(A);
    let landing = whole.begun(A).unwrap();
    let came = whole.push(A, &landing);
    whole.pushed(A, &landing, came);
    let submitted = |(e, _): &(Event, &str)| matches!(e, Event::WorkSubmitted(_));
    let from = whole.log.iter().position(submitted).unwrap() + 1;
    for stop in from..=whole.log.len() {
        let mut w = World::new(&["a", "b"]);
        w.lead = Some(("a", 1));
        w.turns = 100;
        w.log = whole.log[..stop].to_vec();
        let last = w.log.last().unwrap().0.clone();
        w.take_lead(B);
        if !w.state(1).is_out() {
            w.form(B);
            let run = w.last_run(B, &[1]);
            let line = w.line();
            let r = &line.candidate(&run.owner).unwrap().runs[run.run];
            // A run that the stopped host claimed is lost, and tried again.
            if r.state == RunState::Claimed {
                let why = "a shows no sign of life".into();
                w.end(B, &[1], "a", How::Lapsed { system: None, why });
                w.order(B);
                w.judge(B, &[1]).unwrap();
                w.order(B);
            }
            if w.state(1) != State::Passed {
                w.test(B, &[1], Outcomes::Pass);
            }
            w.land(B).unwrap();
            w.order(B);
            let landing = w.begun(B).unwrap();
            let came = w.push(B, &landing);
            w.pushed(B, &landing, came);
        }
        let came_to = (w.state(1), w.landings(1));
        assert_eq!(came_to, (State::Landed, 1), "after {last:?}");
    }
}

/// A lead decides nothing before the branch's lead ref names its term: until
/// then a push of the lead before it can still move the branch.
#[test]
fn a_lead_waits_until_its_lead_ref_is_moved() {
    let mut w = passed(&["a", "b"], &["x"]);
    w.take_term(B);
    w.order(B);
    assert_eq!(w.ask(B, Request::Answer).unwrap_err(), Refusal::NotMoved);
    w.goes_on(B);
    w.land(B).unwrap();
}

/// A request that has its place just before a conflict goes first, and the
/// submission is not sent back for the conflict.
#[test]
fn a_request_just_before_a_conflict_goes_first() {
    for leaves in [1, 2] {
        let mut w = passed(&["a", "b"], &["x"]);
        w.submit(A, "y", 2);
        w.order(A);
        let acts = w.ask(A, Request::Arrange(w.arrange(A))).unwrap();
        let from = w.line().subs[&1].from.clone();
        let end = Ends::Done(Outcome::Conflict {
            paths: vec!["src/lib.rs".into()],
            with: vec![Contested { id: 1, from }],
        });
        let act = acts.into_iter().next().unwrap();
        w.hear(A, &Message::Ended { act, end }).unwrap();
        w.withdraw(B, leaves);
        w.order(B);
        w.order(A);
        assert!(!w.last_counted(), "the request for {leaves} came first");
        w.make(A, Request::Answer);
        assert_eq!(w.state(leaves), State::Withdrawn);
        assert!(!w.state(3 - leaves).is_out());
    }
}

/// Work that its caller lets land on an approval alone waits, and what does not
/// depend on it lands. A landing or a combination that holds it does not
/// count, whoever writes it.
#[test]
fn work_that_waits_for_an_approval_never_lands() {
    let mut w = World::new(&["a"]);
    w.take_lead(A);
    w.submit(A, "x", 1);
    w.submit(A, "y", 2);
    w.order(A);
    let manual = |w: &mut World, is| {
        let mut all = w.log.iter_mut().filter_map(|(e, _)| match e {
            Event::WorkSubmitted(e) => Some(e),
            _ => None,
        });
        all.next().unwrap().promotion_policy = is;
    };
    manual(&mut w, v8::WorkSubmittedPromotionPolicy::Manual);
    w.form(A);
    w.test(A, &[2], Outcomes::Pass);
    w.land(A).unwrap();
    w.order(A);
    let landing = w.begun(A).unwrap();
    let came = w.push(A, &landing);
    w.pushed(A, &landing, came);
    assert_eq!((w.state(1), w.state(2)), (State::Queued, State::Landed));

    // A sluice that does not know of it forms and lands it.
    let mut w = passed(&["a"], &["x"]);
    w.land(A).unwrap();
    w.order(A);
    assert!(w.begun(A).is_some());
    manual(&mut w, v8::WorkSubmittedPromotionPolicy::Manual);
    assert!(w.line().doc.candidates.is_empty());
    assert!(w.begun(A).is_none());
}

/// Each event names the event or the request that made sluice write it, and
/// none where neither did.
#[test]
fn each_event_names_what_made_it() {
    let mut w = passed(&["a"], &["x"]);
    w.land(A).unwrap();
    w.order(A);
    let landing = w.begun(A).unwrap();
    let came = w.push(A, &landing);
    w.pushed(A, &landing, came);
    w.submit(A, "y", 2);
    w.withdraw(A, 2);
    w.order(A);
    let ids: Vec<(serde_json::Value, &str)> = w
        .log
        .iter()
        .map(|(e, _)| {
            (
                serde_json::to_value(e.clone().input().unwrap().args()).unwrap(),
                e.name(),
            )
        })
        .collect();
    let named = ids.iter().map(|(args, name)| {
        let of = ids.iter().find(|(o, _)| o["event_id"] == args["cause"]);
        let cause = match (&args["cause"], of) {
            (serde_json::Value::Null, _) => "none",
            (_, Some((_, cause))) => cause.trim_start_matches("v8."),
            _ => "a request",
        };
        (name.trim_start_matches("v8."), cause)
    });
    let named: Vec<(&str, &str)> = named.collect();
    let expected = [
        ("LeadAcquired", "none"),
        ("BranchMoved", "none"),
        ("WorkSubmitted", "a request"),
        ("CombinationFormed", "WorkSubmitted"),
        ("RunPlanned", "CombinationFormed"),
        ("RunClaimed", "RunPlanned"),
        ("RunFinished", "RunClaimed"),
        ("LandingStarted", "RunFinished"),
        ("LandingCompleted", "LandingStarted"),
        ("WorkSubmitted", "a request"),
        ("WithdrawalRequested", "a request"),
        ("SubmissionWithdrawn", "WithdrawalRequested"),
    ];
    assert_eq!(named, expected);
}

/// Newer work that another computer submitted, and that conflicts with the
/// work it replaces, is sent back once: the earlier work leaves first.
#[test]
fn newer_work_that_conflicts_with_what_it_replaces_is_sent_back() {
    let mut w = World::new(&["a", "b"]);
    w.take_lead(A);
    w.submit(B, "x", 1);
    w.order(B);
    w.submit(B, "x", 2);
    w.order(B);
    for _ in 0..3 {
        let acts = w.ask(A, Request::Arrange(w.arrange(A))).unwrap();
        let Some(act) = acts.into_iter().next() else {
            break;
        };
        let Job::Merge(merge) = act.job().clone() else {
            panic!("{act:?}");
        };
        let end = match merge.submission {
            2 => Outcome::Conflict {
                paths: vec!["a".into()],
                with: Vec::new(),
            },
            _ => Outcome::Merged(commit("x-1")),
        };
        let end = Ends::Done(end);
        w.hear(A, &Message::Ended { act, end }).unwrap();
        w.order(A);
    }
    assert_eq!(w.state(1), State::Withdrawn);
    assert_eq!(w.state(2), State::Conflict);
    let conflicts = |(e, _): &&(Event, _)| matches!(e, Event::MergeConflictFound(_));
    assert_eq!(w.log.iter().filter(conflicts).count(), 1);
}

/// Work of a lower lease never replaces that of a higher one.
#[test]
fn a_lower_lease_replaces_nothing() {
    let mut w = World::new(&["a"]);
    w.take_lead(A);
    for (n, lease) in [(1, 7), (2, 6)] {
        let mut request = submit("x", n);
        request.read.tip = Some(commit("b0"));
        request.read.recorded = Some(commit("b0"));
        request.heads[0].submitted.head = commit(&format!("x-{n}"));
        request.heads[0].launch = Some("launch-1".into());
        request.heads[0].lease = Some(lease);
        w.make(A, Request::Submit(request));
    }
    assert!(!w.state(1).is_out());
    assert_eq!(w.state(2), State::Withdrawn);
}

/// The first end of a claim counts. A report that has its place just before
/// the lead says that the host went silent stands, and the loss does not;
/// the other way round, the loss does.
#[test]
fn a_runs_end_just_before_its_loss_is_the_one_that_counts() {
    for reported_first in [true, false] {
        let mut w = World::new(&["a", "b"]);
        w.take_lead(A);
        w.submit(A, "x", 1);
        w.order(A);
        w.form(A);
        w.claim(B, &[1]).unwrap();
        w.order(B);
        let how = w.report(B, &[1], Outcomes::Pass);
        w.end(B, &[1], "b", how);
        let lapsed = How::Lapsed {
            system: None,
            why: "b shows no sign of life".into(),
        };
        w.end(A, &[1], "b", lapsed);
        assert_eq!(w.judge(A, &[1]).unwrap_err(), Refusal::Unordered);
        let (first, second) = if reported_first { (B, A) } else { (A, B) };
        w.order(first);
        assert!(w.last_counted());
        w.order(second);
        assert!(!w.last_counted());
        w.judge(A, &[1]).unwrap();
        w.order(A);
        let runs = w.line().doc.candidates[0].runs.len();
        match reported_first {
            true => assert_eq!((w.state(1), runs), (State::Passed, 1)),
            false => assert_eq!((w.state(1), runs), (State::Testing, 2)),
        }
    }
}

/// Of two hosts that claim one run, the first in the order has it, and the
/// other's end of it counts for nothing.
#[test]
fn the_first_claim_of_a_run_counts() {
    let mut w = World::new(&["a", "b"]);
    w.take_lead(A);
    w.submit(A, "x", 1);
    w.order(A);
    w.form(A);
    w.claim(A, &[1]).unwrap();
    w.claim(B, &[1]).unwrap();
    let how = w.report(A, &[1], Outcomes::Fail);
    w.end(A, &[1], "a", how);
    w.order(B);
    w.order(A);
    assert!(!w.last_counted());
    let how = w.report(B, &[1], Outcomes::Pass);
    w.end(B, &[1], "b", how);
    w.order(B);
    assert_eq!(w.state(1), State::Passed);
}

/// One computer with no cloud, from the submit to the landing: each event has
/// its place as it is written. What passed on the first landing lands behind
/// it with no new run.
#[test]
fn one_computer_with_no_cloud_lands_its_work() {
    let mut w = World::new(&["a"]);
    w.alone = true;
    w.take_lead(A);
    w.submit(A, "x", 1);
    w.submit(A, "y", 2);
    w.order(A);
    assert_eq!(w.line().subs.len(), 2);
    // The same submission again changes nothing.
    let again = w.log.iter().find_map(|(e, _)| match e {
        Event::WorkSubmitted(_) => Some(e.clone()),
        _ => None,
    });
    w.log.push((again.unwrap(), "a"));
    assert!(!w.last_counted());
    w.form(A);
    w.test(A, &[1], Outcomes::Pass);
    w.land(A).unwrap();
    w.order(A);
    let landing = w.begun(A).unwrap();
    assert_eq!(landing.ids, [1]);
    // The checks of the second end while the first lands.
    w.test(A, &[1, 2], Outcomes::Pass);
    let came = w.push(A, &landing);
    w.pushed(A, &landing, came);
    assert_eq!((w.state(1), w.state(2)), (State::Landed, State::Passed));
    let planned = |w: &World| {
        let all = w.log.iter();
        all.filter(|(e, _)| matches!(e, Event::RunPlanned(_)))
            .count()
    };
    assert_eq!(planned(&w), 2);
    w.land(A).unwrap();
    w.order(A);
    let landing = w.begun(A).unwrap();
    let came = w.push(A, &landing);
    w.pushed(A, &landing, came);
    assert_eq!((w.landings(1), w.landings(2)), (1, 1));
    assert_eq!(planned(&w), 2, "no new run");
    assert_eq!(w.tip, landing.to);
}

/// A run whose results are not all there has not passed.
#[test]
fn a_run_with_a_part_of_its_results_missing_has_not_passed() {
    let mut w = World::new(&["a"]);
    w.take_lead(A);
    w.submit(A, "x", 1);
    w.order(A);
    w.form(A);
    w.claim(A, &[1]).unwrap();
    w.order(A);
    let how = w.report(A, &[1], Outcomes::Pass);
    w.end(A, &[1], "a", how);
    for event in &mut w.hosts[A].waiting {
        if let Event::RunFinished(e) = event {
            e.check_result_count += 1;
        }
    }
    w.order(A);
    assert_eq!(w.state(1), State::Testing);
}

/// Where the gate names a tag, the run is planned with the tag, and a check
/// of it that failed fails the combination.
#[test]
fn a_failure_of_a_check_under_a_tag_lands_nothing() {
    let mut w = World {
        require: "#fast",
        ..World::new(&["a"])
    };
    w.take_lead(A);
    w.submit(A, "x", 1);
    w.order(A);
    w.form(A);
    w.test(A, &[1], Outcomes::Fail);
    let result = w.log.iter().find_map(|(event, _)| match event {
        Event::RunFinished(e) => e.check_results.iter().find(|c| c.check == "a:test"),
        _ => None,
    });
    assert!(result.is_some_and(|c| c.cache_key.is_some()));
    w.judge(A, &[1]).unwrap();
    w.order(A);
    w.make(A, Request::Answer);
    assert_eq!(w.state(1), State::Failed);
}

/// The branch moves by a push that no queue made. The lead says so once, and
/// what it formed before is formed again there.
#[test]
fn a_branch_that_somebody_moved_goes_on_from_there() {
    let mut w = passed(&["a"], &["x"]);
    w.push_by_hand("theirs");
    w.read_branch(A);
    w.read_branch(A);
    let moved = w.log.iter();
    let moved = moved.filter(|(e, _)| matches!(e, Event::BranchMoved(_)));
    assert_eq!(moved.count(), 2, "where it began, and the push");
    assert_eq!(w.line().doc.base, Some(commit("theirs")));
    w.form(A);
    w.test(A, &[1], Outcomes::Pass);
    w.land(A).unwrap();
    w.order(A);
    let landing = w.begun(A).unwrap();
    let came = w.push(A, &landing);
    w.pushed(A, &landing, came);
    assert_eq!((w.state(1), w.landings(1)), (State::Landed, 1));
}

/// A check that a run was planned with, and of which its end says nothing,
/// has not passed, whatever the end counts.
#[test]
fn a_planned_check_that_an_end_leaves_out_has_not_passed() {
    let mut w = World::new(&["a"]);
    w.take_lead(A);
    w.submit(A, "x", 1);
    w.order(A);
    w.form(A);
    for (event, _) in &mut w.log {
        if let Event::RunPlanned(e) = event {
            e.checks.push("b:test".into());
        }
    }
    w.test(A, &[1], Outcomes::Pass);
    let ends = w.log.iter_mut().filter_map(|(event, _)| match event {
        Event::RunFinished(e) => Some(e),
        _ => None,
    });
    for e in ends {
        e.check_results.retain(|c| c.check == "a:test");
        e.check_result_count = 1;
        e.counts_toward_retry_limit = false;
    }
    // It counts toward the bound, whatever it says of that.
    assert!(w.line().doc.candidates[0].runs[0].counted);
    assert_eq!(w.state(1), State::Testing);
}

/// A landing covers the branch for the checks that its combination ran. A
/// check that the gate asks for from then on has no verdict there, so the
/// next combination runs every check.
#[test]
fn a_check_that_a_landing_did_not_run_is_not_covered() {
    for asks_more in [false, true] {
        let mut w = passed(&["a"], &["x"]);
        w.land(A).unwrap();
        w.order(A);
        let landing = w.begun(A).unwrap();
        let came = w.push(A, &landing);
        w.pushed(A, &landing, came);
        if asks_more {
            w.require = "a:test\", \"b:test";
        }
        w.submit(A, "y", 2);
        w.order(A);
        w.form(A);
        let spare = Spare {
            gate: w.gate(A),
            run: w.last_run(A, &[2]),
            checks: Some(vec!["a:test".into()]),
        };
        w.make(A, Request::Spare(spare));
        let skipped = w.log.iter();
        let skipped = skipped.filter(|(e, _)| matches!(e, Event::ChecksSkipped(_)));
        assert_eq!(skipped.count(), usize::from(!asks_more));
    }
}

/// The same refusal again writes nothing.
#[test]
fn a_refusal_in_the_same_words_is_written_once() {
    let mut w = passed(&["a"], &["x"]);
    w.land(A).unwrap();
    w.order(A);
    let landing = w.begun(A).unwrap();
    for words in ["it is protected", "it is protected", "it is locked"] {
        w.pushed(A, &landing, Came::Refused(crate::told::Words::of(words)));
    }
    let refused = w.log.iter();
    let refused = refused.filter(|(e, _)| matches!(e, Event::LandingPushRejected(_)));
    assert_eq!(refused.count(), 2);
}

mod after_merge;
mod features;
mod stops;
