//! What is so of a branch on this computer alone: what it could not read or
//! move, the checkouts that it could not let go of, and the writes that its
//! protection refused. No event of the branch says any of it, and nothing
//! that is tested or landed is decided from it. The computer's own store
//! keeps it as five of its six events; [`HostFacts::says`] makes them of what
//! a decision changes, and [`HostFacts::read`] is the one reader of them.
//!
//! A problem is written once for each cause, and not at each try. Its cause
//! is the reason, what was asked, and the words. How many tries met it is
//! counted in memory alone.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use sluice_events::host::{v1, Event as HostEvent};
use sluice_seams::Rev;

use crate::machine::facts::ReadFact;
use crate::machine::{event_id, Change, Turn, PREVIEW};
use crate::proof::stood;
use crate::records::{
    BranchDoc, CopyBehind, Event, FailedRelease, LogLine, ProofMissing, RefusedWrite, StartFailure,
    LOG_SCHEMA,
};
use crate::refused::Of;
use crate::refused_writes::{command_of, ends, stands, STANDING};
use crate::release::NEVER_FAILED;
use crate::told::Words;
use v1::HostProblemFoundReason as Reason;

/// The file of a branch's records, as a read gives them, that holds this
/// computer's facts of it. No write puts it there.
pub const FACTS_FILE: &str = "host";

/// How many lines of a branch's log this computer keeps of its own facts.
const LINES: usize = 200;

/// The name of a session's place begins so, and then has its worktree.
const SESSION: &str = "session/";

/// What git gives a hook as the new value of a ref that is to point to
/// another ref, before that ref's name.
const TO_REF: &str = "ref:";

/// A problem that was found and not fixed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Problem {
    pub id: String,
    pub reason: String,
    pub asked_of: Option<String>,
    pub asked_for: Option<String>,
    pub step: Option<String>,
    pub words: String,
    /// Since when this kind of it stands, whatever its words were.
    pub since: String,
    /// Where the branch's copy and its last landing stood as it was found.
    pub local: Option<String>,
    pub landed: Option<String>,
    /// How many tries met it, since this process began.
    pub tries: u64,
}

/// How many different words of one problem are told apart. Words that change
/// at each try, as one with a time in them, would grow the facts without end.
const MOST_MET: usize = 50;

/// A kind of problem that goes on while its words change.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Standing {
    reason: String,
    asked_of: Option<String>,
    since: String,
    /// What was asked and answered since, each once, the newest [`MOST_MET`].
    met: Vec<(Option<String>, String)>,
}

/// What this computer alone knows of a branch.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostFacts {
    /// The computer, as its reader names it.
    #[serde(default)]
    pub host: String,
    pub problems: Vec<Problem>,
    standing: Vec<Standing>,
    /// The checkouts that it could not let go of.
    pub releases: Vec<FailedRelease>,
    /// The writes that its protection refused, by the ref and the command.
    pub writes: Vec<RefusedWrite>,
    /// The lines of the branch's log that these facts are, the newest
    /// [`LINES`].
    log: Vec<LogLine>,
}

fn word(reason: &Reason) -> &'static str {
    match reason {
        Reason::RemoteNotRead => "remote_not_read",
        Reason::PullRequestsNotRead => "pull_requests_not_read",
        Reason::PoolNotRead => "pool_not_read",
        Reason::LocalBranchNotUpdated => "local_branch_not_updated",
        Reason::ChecksNotListed => "checks_not_listed",
        Reason::PassesNotProven => "passes_not_proven",
    }
}

fn reason_of(of: Of) -> Reason {
    match of {
        Of::Remote => Reason::RemoteNotRead,
        Of::Intake => Reason::PullRequestsNotRead,
        Of::Pool => Reason::PoolNotRead,
    }
}

fn rev(text: &str) -> Rev {
    Rev::new(text)
}

/// A problem as it is found.
struct Found {
    reason: Reason,
    asked_of: Option<String>,
    asked_for: Option<String>,
    step: Option<String>,
    words: String,
    local: Option<Rev>,
    landed: Option<Rev>,
}

impl Found {
    fn new(reason: Reason, words: &str) -> Found {
        Found {
            reason,
            asked_of: None,
            asked_for: None,
            step: None,
            words: String::from(Words::of(words)),
            local: None,
            landed: None,
        }
    }

    /// Whether `p` is of the same thing, whatever its words. The passes that
    /// one computer has no proof of are apart by their words.
    fn same_thing(&self, p: &Problem) -> bool {
        p.reason == word(&self.reason)
            && p.asked_of == self.asked_of
            && p.asked_for == self.asked_for
            && (!matches!(self.reason, Reason::PassesNotProven) || p.words == self.words)
    }

    fn same_cause(&self, p: &Problem) -> bool {
        self.same_thing(p) && p.words == self.words && p.step == self.step
    }
}

/// The events of one change while they are made.
struct Says<'a> {
    turn: &'a Turn,
    branch: &'a str,
    /// How many this branch's write has already.
    before: usize,
    events: Vec<HostEvent>,
}

impl Says<'_> {
    fn id(&self, of: &str) -> String {
        let place = (self.before + self.events.len()).to_be_bytes();
        event_id(&[self.turn.id.as_bytes(), of.as_bytes(), &place])
    }

    fn found(&mut self, f: Found) {
        self.events
            .push(HostEvent::HostProblemFound(v1::HostProblemFound {
                asked_for: f.asked_for,
                asked_of: f.asked_of,
                at: self.turn.at.clone(),
                branch: self.branch.into(),
                error_message: f.words,
                event_id: self.id("host"),
                failed_step: f.step,
                landed_revision: f.landed.map(|r| r.0),
                local_revision: f.local.map(|r| r.0),
                problem_id: self.id("problem"),
                reason: f.reason,
                repository_path: String::new(),
            }));
    }

    fn fixed(&mut self, p: &Problem, tries: u64) {
        self.events
            .push(HostEvent::HostProblemFixed(v1::HostProblemFixed {
                at: self.turn.at.clone(),
                branch: self.branch.into(),
                event_id: self.id("host"),
                failed_count: tries.try_into().unwrap_or(i64::MAX),
                problem_id: p.id.clone(),
                repository_path: String::new(),
            }));
    }
}

impl HostFacts {
    /// The facts that `bytes`, the document of them, holds.
    pub fn parse(bytes: &[u8]) -> anyhow::Result<HostFacts> {
        Ok(serde_json::from_slice(bytes)?)
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        crate::records::to_document(self)
    }

    /// Puts the facts among `files`, a branch's records as they were read. A
    /// branch that has no records, and that this computer knows nothing of,
    /// stays one that nobody knows.
    pub fn lay_in(&self, files: &mut BTreeMap<String, Vec<u8>>) {
        let nothing = self.problems.is_empty()
            && self.releases.is_empty()
            && self.writes.is_empty()
            && self.log.is_empty();
        if !nothing || !files.is_empty() {
            files.insert(FACTS_FILE.into(), self.to_bytes());
        }
    }

    /// The facts as those of the computer `host`, with how many tries met
    /// each problem since this process began.
    pub fn of(mut self, host: &str, tries: &BTreeMap<String, u64>) -> HostFacts {
        self.host = host.into();
        for w in &mut self.writes {
            w.host = host.into();
        }
        for l in &mut self.log {
            match &mut l.event {
                Event::ReadRefused { host: h, .. }
                | Event::ReadAgain { host: h, .. }
                | Event::CopyBehind { host: h, .. }
                | Event::CopyLevelled { host: h, .. }
                | Event::ProtectedEnded { host: h, .. }
                | Event::ProofMissing { host: h, .. }
                | Event::ProofKept { host: h, .. }
                | Event::StartFailed { host: h, .. }
                | Event::StartedAgain { host: h, .. }
                | Event::Protected { host: Some(h), .. } => *h = host.into(),
                _ => {}
            }
        }
        for p in &mut self.problems {
            p.tries = tries.get(&p.id).copied().unwrap_or(0);
        }
        self
    }

    /// How many tries met each open problem.
    pub fn tries(&self) -> BTreeMap<String, u64> {
        let of = |p: &Problem| (p.id.clone(), p.tries);
        self.problems.iter().map(of).collect()
    }

    /// The open problems of `reason`.
    pub fn open(&self, reason: Of) -> impl Iterator<Item = &Problem> {
        let reason = word(&reason_of(reason));
        self.problems.iter().filter(move |p| p.reason == reason)
    }

    fn all(&self, reason: &Reason) -> Vec<Problem> {
        let of = |p: &&Problem| p.reason == word(reason);
        self.problems.iter().filter(of).cloned().collect()
    }

    /// One more try met `found`, its `tries`th where that is known. A cause
    /// that stands is counted; another of the same thing takes the place of
    /// the one that stood, in one commit.
    fn meets(&mut self, says: &mut Says<'_>, found: Found, tries: Option<u64>) {
        let stands = self.problems.iter_mut().find(|p| found.same_cause(p));
        if let Some(p) = stands {
            p.tries = tries.unwrap_or(p.tries + 1);
            return;
        }
        let before: Vec<Problem> = self.problems.to_vec();
        let before = before.into_iter().filter(|p| found.same_thing(p));
        let before: Vec<Problem> = before.collect();
        says.found(found);
        for p in &before {
            says.fixed(p, p.tries);
        }
    }

    /// The events of the computer's own store that `change` of `branch` is,
    /// decided in `turn`, each read into these facts; `made` is how many the
    /// same write has before them. None for a change of the branch itself.
    pub fn says(
        &mut self,
        turn: &Turn,
        branch: &str,
        change: &Change,
        made: usize,
    ) -> Vec<HostEvent> {
        self.host.clone_from(&turn.host);
        let mut says = Says {
            turn,
            branch,
            before: made,
            events: Vec::new(),
        };
        self.make(&mut says, change);
        let events = says.events;
        for event in &events {
            self.read(event);
        }
        events
    }

    fn make(&mut self, says: &mut Says<'_>, change: &Change) {
        match change {
            Change::ReadRefused(ReadFact {
                of,
                remote,
                asked,
                said,
                rounds,
                ..
            }) => {
                let found = Found {
                    asked_of: Some(remote.clone()),
                    asked_for: Some(asked.clone()),
                    ..Found::new(reason_of(*of), said)
                };
                self.meets(says, found, Some(*rounds));
            }
            Change::ReadAgain(read) => {
                for p in self.all(&reason_of(read.of)) {
                    // Each pool is a problem of its own.
                    if read.of != Of::Pool || p.asked_of.as_ref() == Some(&read.remote) {
                        says.fixed(&p, read.rounds);
                    }
                }
            }
            Change::CopyBehind {
                holds, lacks, why, ..
            } => {
                let found = Found {
                    local: holds.clone(),
                    landed: Some(lacks.clone()),
                    ..Found::new(Reason::LocalBranchNotUpdated, why)
                };
                self.meets(says, found, None);
            }
            Change::CopyLevelled { .. } => self.ends(says, &Reason::LocalBranchNotUpdated),
            Change::TasksUnread { failed, .. } => {
                let found = Found {
                    step: Some(failed.step.clone()),
                    ..Found::new(Reason::ChecksNotListed, &failed.words)
                };
                self.meets(says, found, None);
            }
            Change::TasksRead { .. } => self.ends(says, &Reason::ChecksNotListed),
            Change::ProofMissing { unkept, .. } => {
                let mut seen: Vec<&str> = Vec::new();
                for n in unkept {
                    if !seen.contains(&n.reason.as_str()) {
                        seen.push(&n.reason);
                        let found = Found::new(Reason::PassesNotProven, &n.reason);
                        self.meets(says, found, None);
                    }
                }
            }
            Change::ProofKept { .. } => self.ends(says, &Reason::PassesNotProven),
            Change::WriteRefused { cause, by } => {
                // The new value is a commit, or the ref to point to.
                let to = cause.to.as_ref().map(|to| to.0.as_str());
                let to_ref = to.and_then(|to| to.strip_prefix(TO_REF));
                let event = v1::RefWriteRefused {
                    at: says.turn.at.clone(),
                    branch: says.branch.into(),
                    command: command_of(&Words::of(by)),
                    event_id: says.id("host"),
                    from_revision: cause.from.0.clone(),
                    ref_: cause.reference.clone(),
                    repository_path: String::new(),
                    to_ref: to_ref.map(str::to_string),
                    to_revision: to.filter(|_| to_ref.is_none()).map(str::to_string),
                };
                says.events.push(HostEvent::RefWriteRefused(event));
            }
            Change::ReleaseFailed {
                place,
                failed,
                tries,
                stopped,
                ..
            } => {
                let event = v1::CheckoutReleaseFailed {
                    at: says.turn.at.clone(),
                    branch: says.branch.into(),
                    checkout_name: place.clone(),
                    error_message: String::from(Words::of(failed)),
                    event_id: says.id("host"),
                    failed_count: i64::from(*tries),
                    repository_path: String::new(),
                    will_retry: !stopped,
                };
                says.events.push(HostEvent::CheckoutReleaseFailed(event));
            }
            Change::PlaceReleased {
                place,
                gone,
                ran,
                failed,
                forced,
                by,
                ..
            } => {
                let forced = forced.as_deref().filter(|f| *f != NEVER_FAILED);
                let event = v1::CheckoutReleased {
                    at: says.turn.at.clone(),
                    branch: says.branch.into(),
                    checkout_name: place.clone(),
                    error_message: failed.as_deref().or(forced).map(|w| Words::of(w).into()),
                    event_id: says.id("host"),
                    folder_was_missing: *gone,
                    let_go_by: by.clone(),
                    release_command_ran: *ran,
                    repository_path: String::new(),
                };
                says.events.push(HostEvent::CheckoutReleased(event));
            }
            _ => {}
        }
    }

    /// Every problem of `reason` is fixed.
    fn ends(&self, says: &mut Says<'_>, reason: &Reason) {
        for p in self.all(reason) {
            says.fixed(&p, p.tries);
        }
    }

    /// The events that end each open problem that nothing tries any more:
    /// those for which `gone` holds
    /// (such as one of a remote or a pool that the branch has no more).
    pub fn untried(
        &mut self,
        turn: &Turn,
        branch: &str,
        gone: impl Fn(&Problem) -> bool,
    ) -> Vec<HostEvent> {
        let mut says = Says {
            turn,
            branch,
            before: 0,
            events: Vec::new(),
        };
        for p in self.problems.iter().filter(|p| gone(p)) {
            says.fixed(p, p.tries);
        }
        let events = says.events;
        events.iter().for_each(|event| self.read(event));
        events
    }

    /// Reads one event of the computer's own store into the facts of its
    /// branch, as every reader does.
    pub fn read(&mut self, event: &HostEvent) {
        match event {
            HostEvent::SubmitterRecorded(_) => {}
            HostEvent::CheckoutReleaseFailed(e) => self.release_failed(e),
            HostEvent::CheckoutReleased(e) => self.released(e),
            HostEvent::HostProblemFound(e) => self.problem_found(e),
            HostEvent::HostProblemFixed(e) => self.problem_fixed(e),
            HostEvent::RefWriteRefused(e) => self.write_refused(e),
        }
        let over = self.log.len().saturating_sub(LINES);
        self.log.drain(..over);
    }

    fn line(&mut self, at: &str, event: Event) {
        self.log.push(LogLine {
            schema: LOG_SCHEMA.into(),
            at: at.into(),
            event,
        });
    }

    fn release_failed(&mut self, e: &v1::CheckoutReleaseFailed) {
        let tries = u32::try_from(e.failed_count).unwrap_or(u32::MAX);
        // A preview's own record holds its failure.
        let preview = e.checkout_name.strip_prefix(PREVIEW);
        if preview.is_none() {
            self.releases.retain(|f| f.place != e.checkout_name);
            self.releases.push(FailedRelease {
                place: e.checkout_name.clone(),
                failed: e.error_message.clone(),
                tries,
                at: e.at.clone(),
                stopped: !e.will_retry,
                host: None,
            });
        }
        let place = preview.unwrap_or(&e.checkout_name).into();
        let failed = e.error_message.clone();
        let held = !e.will_retry;
        let event = Event::ReleaseFailed {
            place,
            failed,
            tries,
            held,
        };
        self.line(&e.at, event);
    }

    fn released(&mut self, e: &v1::CheckoutReleased) {
        self.releases.retain(|f| f.place != e.checkout_name);
        let place = e.checkout_name.clone();
        let worktree = place.strip_prefix(SESSION).map(str::to_string);
        // Let go by hand with nothing run: its failure was accepted.
        let accepted = e.let_go_by.is_some() && !e.release_command_ran;
        let accepted = accepted.then(|| e.error_message.clone());
        let event = match e.folder_was_missing {
            true => Event::Gone {
                place,
                worktree,
                ran: e.release_command_ran,
                failed: e.error_message.clone(),
            },
            false => Event::Released {
                place,
                worktree,
                accepted: accepted.map(|why| why.unwrap_or_else(|| NEVER_FAILED.into())),
            },
        };
        self.line(&e.at, event);
    }

    fn problem_found(&mut self, e: &v1::HostProblemFound) {
        let reason = word(&e.reason);
        let met = (e.asked_for.clone(), e.error_message.clone());
        let at = self
            .standing
            .iter()
            .position(|s| s.reason == reason && s.asked_of == e.asked_of);
        let at = at.unwrap_or_else(|| {
            self.standing.push(Standing {
                reason: reason.into(),
                asked_of: e.asked_of.clone(),
                since: e.at.clone(),
                met: Vec::new(),
            });
            self.standing.len() - 1
        });
        let standing = &mut self.standing[at];
        let new = !standing.met.contains(&met);
        // Each reason for a pass with no proof stands by itself.
        let since = match e.reason {
            Reason::PassesNotProven => e.at.clone(),
            _ => standing.since.clone(),
        };
        if new {
            standing.met.push(met);
            let past = standing.met.len().saturating_sub(MOST_MET);
            standing.met.drain(..past);
        }
        self.problems.push(Problem {
            id: e.problem_id.clone(),
            reason: reason.into(),
            asked_of: e.asked_of.clone(),
            asked_for: e.asked_for.clone(),
            step: e.failed_step.clone(),
            words: e.error_message.clone(),
            since,
            local: e.local_revision.clone(),
            landed: e.landed_revision.clone(),
            tries: 1,
        });
        if !new {
            return;
        }
        let host = self.host.clone();
        let why = e.error_message.clone();
        let event = match e.reason {
            Reason::RemoteNotRead | Reason::PullRequestsNotRead | Reason::PoolNotRead => {
                Event::ReadRefused {
                    host,
                    remote: e.asked_of.clone().unwrap_or_default(),
                    asked: e.asked_for.clone().unwrap_or_default(),
                    said: why,
                    intake: matches!(e.reason, Reason::PullRequestsNotRead),
                    pool: matches!(e.reason, Reason::PoolNotRead),
                }
            }
            Reason::LocalBranchNotUpdated => Event::CopyBehind {
                host,
                at: e.local_revision.as_deref().map(rev),
                lacks: rev(e.landed_revision.as_deref().unwrap_or_default()),
                why,
            },
            Reason::ChecksNotListed => Event::StartFailed {
                host,
                system: None,
                step: e.failed_step.clone().unwrap_or_default(),
                words: why,
            },
            // The end of the run that kept no proof says it already.
            Reason::PassesNotProven => return,
        };
        self.line(&e.at, event);
    }

    fn problem_fixed(&mut self, e: &v1::HostProblemFixed) {
        let at = self.problems.iter().position(|p| p.id == e.problem_id);
        let Some(p) = at.map(|at| self.problems.remove(at)) else {
            return;
        };
        let same = |reason: &str, of: &Option<String>| reason == p.reason && *of == p.asked_of;
        let goes_on = self.problems.iter().any(|o| same(&o.reason, &o.asked_of));
        if !goes_on {
            self.standing.retain(|s| !same(&s.reason, &s.asked_of));
        }
        if p.reason == word(&Reason::PassesNotProven) {
            for s in self.standing.iter_mut().filter(|s| s.reason == p.reason) {
                s.met.retain(|(_, words)| *words != p.words);
            }
            // The end of the run that kept its proof says it already.
            return;
        }
        if goes_on {
            return;
        }
        let host = self.host.clone();
        let count = u64::try_from(e.failed_count).unwrap_or_default();
        let (since, stood) = (p.since.clone(), stood(&p.since, &e.at));
        let is = |reason| p.reason == word(&reason);
        let event = if is(Reason::LocalBranchNotUpdated) {
            Event::CopyLevelled {
                host,
                at: rev(p.landed.as_deref().unwrap_or_default()),
            }
        } else if is(Reason::ChecksNotListed) {
            let standing = StartFailure {
                runs: count,
                ..unlisted(&p, &host)
            };
            crate::start_failures::started_again(&standing, &e.at)
        } else {
            Event::ReadAgain {
                host,
                remote: p.asked_of.clone().unwrap_or_default(),
                since,
                stood,
                rounds: count,
                intake: is(Reason::PullRequestsNotRead),
                pool: is(Reason::PoolNotRead),
            }
        };
        self.line(&e.at, event);
    }

    /// One more refused write. Each command stands for a day after its last,
    /// and the one refused longest ago goes where too many do.
    fn write_refused(&mut self, e: &v1::RefWriteRefused) {
        let mut ended: Vec<RefusedWrite> = Vec::new();
        self.writes.retain(|w| {
            let stays = stands(w, &e.at);
            if !stays {
                ended.push(w.clone());
            }
            stays
        });
        ended.sort_by_key(ends);
        for w in ended {
            let at = ends(&w).map(|t| t.to_rfc3339_opts(chrono::SecondsFormat::Secs, true));
            self.write_ended(&at.unwrap_or_else(|| e.at.clone()), w);
        }
        let to = e.to_revision.as_deref().map(rev);
        let to = to.or_else(|| {
            let to = e.to_ref.as_ref()?;
            Some(Rev::new(format!("{TO_REF}{to}")))
        });
        let write = RefusedWrite {
            host: self.host.clone(),
            reference: e.ref_.clone(),
            command: e.command.clone(),
            times: 1,
            first: e.at.clone(),
            last: e.at.clone(),
            from: rev(&e.from_revision),
            to: to.clone(),
        };
        let same = |w: &&mut RefusedWrite| w.reference == e.ref_ && w.command == e.command;
        if let Some(w) = self.writes.iter_mut().find(same) {
            *w = RefusedWrite {
                times: w.times + 1,
                first: w.first.clone(),
                ..write
            };
            return;
        }
        self.writes.push(write);
        let event = Event::Protected {
            reference: e.ref_.clone(),
            from: rev(&e.from_revision),
            to,
            by: e.command.clone(),
            host: Some(self.host.clone()),
        };
        self.line(&e.at, event);
        if self.writes.len() > STANDING {
            let oldest = (0..self.writes.len()).min_by_key(|i| self.writes[*i].last_at());
            if let Some(oldest) = oldest {
                let w = self.writes.remove(oldest);
                self.write_ended(&e.at, w);
            }
        }
    }

    fn write_ended(&mut self, at: &str, w: RefusedWrite) {
        let event = Event::ProtectedEnded {
            host: w.host,
            reference: w.reference,
            command: w.command,
            times: w.times,
            first: w.first,
            last: w.last,
        };
        self.line(at, event);
    }

    /// Lays the facts over `doc`, the branch's own document, which holds none
    /// of them.
    pub fn lay_over(&self, doc: &mut BranchDoc) {
        doc.failed_releases.clone_from(&self.releases);
        if doc.lead.is_some() {
            // Named where other hosts hold checkouts of the branch.
            for f in &mut doc.failed_releases {
                f.host = Some(self.host.clone());
            }
        }
        doc.refused_writes.clone_from(&self.writes);
        let behind = self.all(&Reason::LocalBranchNotUpdated);
        let behind = behind.into_iter().map(|p| {
            let copy = CopyBehind {
                at: p.local.as_deref().map(rev),
                lacks: rev(p.landed.as_deref().unwrap_or_default()),
                why: p.words,
                since: p.since,
            };
            (self.host.clone(), copy)
        });
        doc.copies = behind.collect();
        let unproven = self.all(&Reason::PassesNotProven).into_iter();
        doc.proof_missing = unproven
            .map(|p| ProofMissing {
                host: self.host.clone(),
                why: p.words,
                since: p.since,
                runs: p.tries,
            })
            .collect();
        doc.start_failures
            .retain(|f| !crate::start_failures::is_unread(f, &self.host));
        for p in self.all(&Reason::ChecksNotListed) {
            // A run of the host that could not start says it already.
            let of_host = |f: &StartFailure| f.host == self.host && f.system.is_none() && !f.asked;
            if !doc.start_failures.iter().any(of_host) {
                doc.start_failures.push(unlisted(&p, &self.host));
            }
        }
    }

    /// `log`, the lines of the branch's own events, with those of the facts,
    /// in the order that they happened.
    pub fn with_lines(&self, log: Vec<LogLine>) -> Vec<LogLine> {
        let mut own = self.log.iter().cloned().peekable();
        let mut all = Vec::with_capacity(log.len() + self.log.len());
        for line in log {
            while let Some(first) = own.next_if(|o| before(&o.at, &line.at)) {
                all.push(first);
            }
            all.push(line);
        }
        all.extend(own);
        all
    }
}

/// Whether the time `a` is before `b`; not where either does not read.
fn before(a: &str, b: &str) -> bool {
    let time = |t: &str| chrono::DateTime::parse_from_rfc3339(t).ok();
    matches!((time(a), time(b)), (Some(a), Some(b)) if a < b)
}

/// A host whose program that lists the checks does not start, as the branch's
/// starts that failed say it.
fn unlisted(p: &Problem, host: &str) -> StartFailure {
    StartFailure {
        host: host.into(),
        system: None,
        asked: false,
        step: p.step.clone().unwrap_or_default(),
        words: p.words.clone(),
        since: p.since.clone(),
        runs: p.tries,
        wait: None,
        next_at: None,
        first: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::refused::Refusal;
    use crate::release::Releasing;
    use sluice_seams::ReadRefused;

    const AT: &str = "2026-12-26T09:00:00Z";

    fn turn() -> Turn {
        Turn {
            at: AT.into(),
            id: "a turn".into(),
            host: "studio".into(),
            client: String::new(),
            repository: "acme/shop".into(),
            outputs: String::new(),
        }
    }

    fn says(facts: &mut HostFacts, change: &Change) -> Vec<HostEvent> {
        facts.says(&turn(), "main", change, 0)
    }

    fn unread(pool: &str, said: &str) -> ReadRefused {
        ReadRefused {
            remote: pool.into(),
            asked: format!("pool {pool}'s jobs"),
            said: said.into(),
            note: None,
        }
    }

    /// A problem whose words change at each try keeps the newest of them alone.
    #[test]
    fn the_words_of_one_problem_have_a_bound() {
        let mut facts = HostFacts::default();
        let r = Refusal::refused(None, &unread("forge", "502"), AT);
        let (_, request) = r.unwritten(Of::Pool).remove(0);
        let crate::machine::Request::ReadRefused(read) = request else {
            panic!("{request:?}");
        };
        let mut says = says(&mut facts, &Change::ReadRefused(read));
        let Some(HostEvent::HostProblemFound(mut found)) = says.pop() else {
            panic!("no problem was found");
        };
        for n in 0..2 * MOST_MET {
            found.error_message = format!("502 after {n} ms");
            facts.read(&HostEvent::HostProblemFound(found.clone()));
        }
        let met = &facts.standing[0].met;
        assert_eq!(met.len(), MOST_MET);
        assert_eq!(met.last().unwrap().1, found.error_message);
    }

    /// Each pool is a problem of its own, by its own name, and the read of one
    /// ends nothing of another.
    #[test]
    fn each_pool_is_a_problem_of_its_own() {
        let mut facts = HostFacts::default();
        let mut made = 0;
        let mut tell = |r: &Refusal| {
            for (_, request) in r.unwritten(Of::Pool) {
                let change = match request {
                    crate::machine::Request::ReadRefused(read) => Change::ReadRefused(read),
                    crate::machine::Request::ReadAgain(read) => Change::ReadAgain(read),
                    other => panic!("{other:?}"),
                };
                made += facts.says(&turn(), "main", &change, made).len();
            }
            let of = |p: &Problem| p.asked_of.clone().unwrap_or_default();
            facts.problems.iter().map(of).collect::<Vec<_>>()
        };
        let r = Refusal::refused(None, &unread("forge", "502"), AT);
        let r = Refusal::refused(Some(r), &unread("cloud", "401"), AT);
        let r = Refusal::refused(Some(r), &unread("cloud", "401"), AT);
        assert_eq!(tell(&r), ["forge", "cloud"]);
        let r = r.written().unwrap().read_again_of("cloud", AT);
        assert_eq!(tell(&r), ["forge"]);
        let r = r.written().expect("the other pool's stands");
        assert_eq!(r.causes.len(), 1);
        assert_eq!(r.causes[0].remote, "forge");
        let r = r.read_again_of("forge", AT);
        assert!(tell(&r).is_empty());
        assert_eq!(r.written(), None);
    }

    /// A ref that a write would have made point to another is no revision.
    #[test]
    fn a_write_of_a_ref_to_a_ref_names_that_ref() {
        let write = |to: &str| Change::WriteRefused {
            cause: RefusedWrite {
                host: "studio".into(),
                reference: "refs/heads/main".into(),
                command: String::new(),
                times: 1,
                first: AT.into(),
                last: AT.into(),
                from: rev("9b2d7c1e0f3a4b5c6d7e8f901a2b3c4d5e6f7a8b"),
                to: Some(rev(to)),
            },
            by: "git symbolic-ref refs/heads/main refs/heads/x".into(),
        };
        let mut facts = HostFacts::default();
        let events = says(&mut facts, &write("ref:refs/heads/x"));
        let [HostEvent::RefWriteRefused(e)] = &events[..] else {
            panic!("{events:?}");
        };
        assert_eq!(e.to_ref.as_deref(), Some("refs/heads/x"));
        assert_eq!(e.to_revision, None);
        let commit = "4e1f0a2c9d8b7a6f5e4d3c2b1a0f9e8d7c6b5a4f";
        let events = says(&mut facts, &write(commit));
        let [HostEvent::RefWriteRefused(e)] = &events[..] else {
            panic!("{events:?}");
        };
        assert_eq!(e.to_revision.as_deref(), Some(commit));
        assert_eq!(e.to_ref, None);
    }

    /// The end of a checkout says whether a release command ran and who let it
    /// go, and holds no secret of what failed.
    #[test]
    fn a_checkouts_end_says_what_ran_and_who_let_it_go() {
        let end = |how: &Releasing, by: Option<&str>| {
            let (ran, forced) = match how {
                Releasing::Accepted(why) => (false, why.clone()),
                how => (*how == Releasing::Released, None),
            };
            let change = Change::PlaceReleased {
                gone: false,
                place: "sluice/try/main/3".into(),
                worktree: None,
                ran,
                failed: None,
                forced,
                by: by.map(Into::into),
            };
            let events = says(&mut HostFacts::default(), &change);
            let [HostEvent::CheckoutReleased(e)] = &events[..] else {
                panic!("{events:?}");
            };
            e.clone()
        };
        assert!(end(&Releasing::Released, None).release_command_ran);
        let none = end(&Releasing::NothingRun, None);
        assert_eq!((none.release_command_ran, none.let_go_by), (false, None));
        let token = "ghp_0123456789abcdefghijABCDEFGHIJ012345";
        let failed = format!("push with {token} failed");
        let accepted = end(&Releasing::Accepted(Some(failed)), Some("operator"));
        assert_eq!(accepted.let_go_by.as_deref(), Some("operator"));
        assert!(!accepted.error_message.unwrap().contains(token));
    }
}
