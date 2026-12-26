//! The log of a branch: its events, each named for the one thing that
//! happened (`each-thing-that-happens-on-a-branch-is-one-event@3c31686ac9bd`),
//! and which of them count.
//!
//! An event is written before the store has its order, so it can come after
//! an event that its writer had not seen. Each copy of the store then reads
//! the same events in the same order, and passes over the same ones: a
//! decision of a host that does not lead any more, a second claim of a run, a
//! second end of a claim, a landing whose work had left before it began.
//! What is passed over changes nothing.
//!
//! [`read`] is the one reader of an event, [`write`] says what a decision
//! changes as events, and [`Named`] is what the reader keeps of the ids
//! beside the branch's records.

pub mod calls;
pub mod causes;
pub mod held;
pub mod read;
pub mod results;
pub mod write;

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use sluice_events::Event;
use sluice_seams::{Rev, SettingsRefusal};

use super::RunRef;
use crate::line::Line;

/// The host that decides for the branch.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lead {
    /// Its copy of the store. A computer that starts again has the same.
    pub client: String,
    /// Its term, higher than each before it.
    pub term: u64,
}

/// A submission that waits, by what the events name it with.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Waiting {
    /// Its id.
    pub id: String,
    /// The launch that it belongs to; none for work without one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub launch: Option<String>,
    /// The number of the launch's lease that it was submitted under.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lease: Option<u64>,
    /// It never enters the queue: the log holds newer work than it, under a
    /// higher lease of its launch or of a newer launch of its branch.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub late: bool,
    /// Its group went out, or is to go out, whole.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub broken: bool,
    /// Who asked to take it out of the queue first, and by which event.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked_out: Option<AskedOut>,
    /// The submission that replaces it: newer work of its branch, or work of
    /// a higher lease of its launch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replaced_by: Option<u64>,
    /// Its group, where it is one of several that come together.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    /// Its caller lets it land on an approval alone. This sluice reads none, so
    /// it waits.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub manual: bool,
    /// What it is to land after and that this branch never had.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unknown: Vec<String>,
    /// The requests to change its order that have no answer, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reorder: Vec<Reorder>,
}

/// A request to change what a submission lands after, or its priority.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reorder {
    /// The submissions that it lands after, where that changes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<Vec<u64>>,
    /// Its priority, where that changes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub priority: Option<i64>,
    /// What it names and that this branch never had.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unknown: Vec<String>,
}

/// Submissions that come together, while some of them are not here yet.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Group {
    /// How many it has.
    pub size: usize,
    /// Those that are here.
    pub here: Vec<u64>,
}

/// A problem of the branch itself, which stands.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Problem {
    /// Its id.
    pub id: String,
    /// It is of the branch's own settings, and not of a file that a check
    /// reads.
    pub settings: bool,
    /// The check or the key that it names.
    pub check: String,
    /// The words of it.
    pub why: String,
}

/// A person's word that the branch may go on without the landing that it
/// lost.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Accepts {
    /// What the branch holds.
    pub revision: String,
    /// The landing that it lost.
    pub lacked: String,
}

/// A request to take a submission out of the queue.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AskedOut {
    /// The request's event.
    pub event: String,
    /// Who asked.
    pub by: String,
}

/// Submissions whose combination no host could take, which are combined again
/// once one connects that can, or after a wait that grows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Again {
    pub submissions: Vec<u64>,
    /// The systems of the runs that no host took.
    pub systems: BTreeSet<Option<String>>,
    /// How many times in a row it was so, and when it last was.
    pub times: u32,
    pub at: String,
}

impl Again {
    /// Whether they still wait at `now`, while the connected hosts can take
    /// runs of the systems `can`.
    pub fn waits(&self, now: &str, can: &BTreeSet<Option<String>>) -> bool {
        waits(self.times, &self.at, now) && !self.systems.is_subset(can)
    }
}

/// Whether the wait after the time `times` that something went wrong in a row,
/// which was at `last`, goes on at `now`: five seconds at first, twice as long
/// each time, ten minutes at most. A round has one time for all that it decides,
/// which can be a little before `last`: it goes on then too. A clock that went
/// back further ends it.
pub(super) fn waits(times: u32, last: &str, now: &str) -> bool {
    let wait = (5_u64 << times.saturating_sub(1).min(7)).min(600);
    !super::checks::is_over(last, wait as f64, now)
}

/// Whether the wait after the last of `tries` goes on at `now`; the first
/// `free` of them have none.
pub(super) fn still_waits(tries: &sluice_seams::Tries, free: u32, now: &str) -> bool {
    tries.times > free && waits(tries.times - free, &tries.last, now)
}

/// The highest lease of a launch that work was submitted under.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Highest {
    /// Its number.
    pub lease: u64,
    /// The last submission under it, which can have left the queue.
    pub submission: u64,
}

/// The newest launch of one drive that work of a source branch came from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Newest {
    /// The launch.
    pub launch: String,
    /// The drive that launched it.
    pub drive: String,
    /// The number of its first event in Flume's log of that drive.
    pub number: u64,
    /// Its last submission, which can have left the queue.
    pub submission: u64,
}

/// The drive that launched some work, and the number of the launch's first
/// event in Flume's log of that drive.
pub type Launched<'a> = (&'a str, u64);

impl Waiting {
    /// The lead is to take it out of the queue: somebody asked for that, newer
    /// work of its branch came or was there, its group is broken, or it is to
    /// land after one that the branch never had.
    pub fn owed(&self) -> bool {
        self.asked_out.is_some()
            || self.replaced_by.is_some()
            || self.late
            || self.broken
            || !self.unknown.is_empty()
    }
}

/// The claim of a run that counts: its first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Claimed {
    /// The claim's event, which each later event of the run names.
    pub event: String,
    /// The copy of the store that wrote it.
    pub client: String,
}

/// A run of a combination, by its place among the combination's runs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Planned {
    /// The combination.
    pub combination: String,
    /// The run's place among its runs, from 0.
    pub run: usize,
    /// Its claim.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub claim: Option<Claimed>,
    /// What the combination changes could not be read, so every check runs.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub every_check: bool,
    /// The step that its start failed at, where whoever had it refused the
    /// settings, until the lead has read them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failed_step: Option<String>,
}

/// What the events name by ids of their own, for what still waits.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Named {
    /// The host that leads.
    pub lead: Option<Lead>,
    /// Each submission that waits, by its number.
    pub waiting: BTreeMap<u64, Waiting>,
    /// Each run of a combination that stands, by its id.
    pub runs: BTreeMap<String, Planned>,
    /// The results that came before the end of a run, by the run.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub parts: BTreeMap<String, Vec<serde_json::Value>>,
    /// How many runs each of those combinations has planned.
    pub planned: BTreeMap<String, usize>,
    /// The landing that began and has no end.
    pub landing: Option<String>,
    /// The revision that the last landing landed on, while the branch is at
    /// what that landed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
    /// The groups that are not whole yet, by their ids.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub groups: BTreeMap<String, Group>,
    /// The problems of the branch that stand, in the order that they were
    /// found.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub problems: Vec<Problem>,
    /// What was found wrong in the settings of a combination that has not
    /// failed for it yet, by the combination.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub settings: BTreeMap<String, Vec<SettingsRefusal>>,
    /// The submissions whose combination no host could take.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub again: Vec<Again>,
    /// The highest lease of each launch, whether its work still waits or left.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub leases: BTreeMap<String, Highest>,
    /// The newest launch of each source branch, whether its work still waits or
    /// left.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub launches: BTreeMap<String, Vec<Newest>>,
    /// The groups that went out before they were whole. They stay out.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub broken: BTreeSet<String>,
    /// The last event of each of these, which later ones name as their cause.
    #[serde(skip_serializing_if = "causes::Causes::is_empty")]
    pub causes: causes::Causes,
    /// The person's word that has no answer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accepts: Option<Accepts>,
    /// The revision that the branch was at as it was deleted, until one of its
    /// name is made.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deleted_at: Option<Rev>,
}

impl Named {
    /// Nothing was named yet.
    pub fn is_empty(&self) -> bool {
        *self == Named::default()
    }

    /// The number of the submission `id`, while it waits.
    pub fn number(&self, id: &str) -> Option<u64> {
        let found = self.waiting.iter().find(|(_, w)| w.id == id);
        found.map(|(number, _)| *number)
    }

    /// The id of `run`.
    pub fn run_id(&self, run: &RunRef) -> Option<&str> {
        let same = |p: &Planned| p.combination == run.owner && p.run == run.run;
        let found = self.runs.iter().find(|(_, p)| same(p));
        found.map(|(id, _)| id.as_str())
    }

    /// Whether a decision of the copy `client` in `term` counts.
    pub fn leads(&self, client: &str, term: u64) -> bool {
        let lead = self.lead.as_ref();
        lead.is_some_and(|lead| lead.client == client && lead.term == term)
    }

    /// The submissions that the lead owes an answer, in order.
    pub fn owed(&self) -> Vec<u64> {
        let owed = self.waiting.iter().filter(|(_, w)| w.owed());
        owed.map(|(number, _)| *number).collect()
    }

    /// The submissions that no combination holds and that do not land: those
    /// of the groups that are not whole, and those that wait for an approval.
    pub fn kept_out(&self) -> BTreeSet<u64> {
        let manual = self.waiting.iter().filter(|(_, w)| w.manual);
        let mut all = self.incomplete();
        all.extend(manual.map(|(number, _)| *number));
        all
    }

    /// The submissions of the groups that are not whole.
    pub fn incomplete(&self) -> BTreeSet<u64> {
        let here = self.groups.values().flat_map(|g| &g.here);
        here.copied().collect()
    }

    /// No host could take a run of `submissions` at `at`.
    fn untaken(&mut self, submissions: Vec<u64>, systems: BTreeSet<Option<String>>, at: &str) {
        let before = self.again.iter().position(|a| a.submissions == submissions);
        let times = before.map_or(0, |at| self.again.remove(at).times) + 1;
        let at = at.into();
        self.again.push(Again {
            submissions,
            systems,
            times,
            at,
        });
    }

    /// The newest launch of the source branch `work`, where that is newer than
    /// `launch`. Two launches are compared only where one drive launched both.
    pub fn newer(&self, work: &str, launch: &str, of: Option<Launched<'_>>) -> Option<&Newest> {
        let (drive, number) = of?;
        let mut newest = self.launches.get(work)?.iter();
        newest.find(|n| n.drive == drive && n.launch != launch && n.number > number)
    }

    /// The submission `came` is of a launch: the highest lease of it, and the
    /// newest launch of the source branch `work`, stand also once their work
    /// left the queue. The submission that makes it late, where one does.
    fn of_launch(&mut self, came: &Came<'_>, work: &str) -> Option<u64> {
        let launch = came.launch?;
        let submission = came.number;
        if let Some(lease) = came.lease {
            let highest = self.leases.get(launch);
            if let Some(higher) = highest.filter(|h| h.lease > lease) {
                return Some(higher.submission);
            }
            let highest = Highest { lease, submission };
            self.leases.insert(launch.into(), highest);
        }
        if let Some(newer) = self.newer(work, launch, came.launched) {
            return Some(newer.submission);
        }
        if let Some((drive, number)) = came.launched {
            let of = self.launches.entry(work.into()).or_default();
            of.retain(|n| n.drive != drive);
            of.push(Newest {
                launch: launch.into(),
                drive: drive.into(),
                number,
                submission,
            });
        }
        None
    }

    /// The submission `number` left the queue. A group that one leaves before
    /// it is whole goes out whole, and stays out.
    fn left(&mut self, number: u64) {
        let of = self.groups.iter().find(|(_, g)| g.here.contains(&number));
        let Some(id) = of.map(|(id, _)| id.clone()) else {
            return;
        };
        let here = self.groups.remove(&id).unwrap_or_default().here;
        for n in here {
            if let Some(waiting) = self.waiting.get_mut(&n) {
                waiting.broken = true;
            }
        }
        self.broken.insert(id);
    }

    /// The first request to take the submission `number` out is the one that
    /// is answered.
    pub(super) fn asked_out(&mut self, number: u64, event: &str, by: &str) {
        if let Some(waiting) = self.waiting.get_mut(&number) {
            waiting.asked_out.get_or_insert_with(|| AskedOut {
                event: event.into(),
                by: by.into(),
            });
        }
    }
}

/// A submission as it comes, by what the events name it with.
pub(super) struct Came<'a> {
    pub number: u64,
    pub id: &'a str,
    pub launch: Option<&'a str>,
    pub lease: Option<u64>,
    /// Where its launch began, where it says that.
    pub launched: Option<Launched<'a>>,
    /// Its group and how many that has, where it is one of several.
    pub group: Option<(&'a str, usize)>,
    /// What it is to land after and that this branch never had.
    pub unknown: Vec<String>,
}

/// `came` waits in `line` from here on, which holds it as submitted, and
/// takes the place of the earlier work of its branch. One of a group does so
/// once the group is whole. One that comes late, or after its group went out,
/// takes no place.
pub(super) fn came(line: &mut Line, came: Came<'_>) {
    let work = line.subs.get_mut(&came.number).map(|s| {
        s.uid = Some(came.id.into());
        s.from.worktree.clone()
    });
    let work = work.unwrap_or_default();
    let named = &mut line.doc.named;
    let newer = named.of_launch(&came, &work);
    let waiting = Waiting {
        id: came.id.into(),
        launch: came.launch.map(str::to_string),
        lease: came.lease,
        late: newer.is_some(),
        broken: came.group.is_some_and(|(id, _)| named.broken.contains(id)),
        asked_out: None,
        replaced_by: newer,
        group: came.group.map(|(id, _)| id.into()),
        manual: false,
        unknown: came.unknown,
        reorder: Vec::new(),
    };
    let (alone, owed) = (came.group.is_none(), waiting.owed());
    let broken = waiting.broken;
    named.waiting.insert(came.number, waiting);
    let mut here = vec![came.number];
    if let Some((id, size)) = came.group.filter(|_| !broken) {
        let group = named.groups.entry(id.into()).or_default();
        group.size = size;
        group.here.push(came.number);
        // One that is to go out before the group is whole takes it out whole.
        let waiting = &named.waiting;
        let goes = |n: &u64| waiting.get(n).is_none_or(Waiting::owed);
        if group.here.len() < size || group.here.iter().any(goes) {
            return;
        }
        here = named.groups.remove(id).unwrap_or_default().here;
    } else if owed && (broken || alone && newer.is_some()) {
        return;
    }
    for number in here {
        for n in earlier(line, number) {
            if let Some(before) = line.doc.named.waiting.get_mut(&n) {
                before.replaced_by = Some(number);
            }
        }
    }
}

/// The submissions that wait in `line` from the same branch as `number` and
/// came before it, and those of its launch under a lower lease, from whatever
/// branch. A take of the base leaves one that is under test.
pub(crate) fn earlier(line: &Line, number: u64) -> Vec<u64> {
    let waiting = &line.doc.named.waiting;
    let Some((new, own)) = line.subs.get(&number).zip(waiting.get(&number)) else {
        return Vec::new();
    };
    let tested = |n: u64| {
        let mut all = line.doc.candidates.iter();
        new.takes.is_some() && all.any(|c| c.submissions.contains(&n))
    };
    let same = |(n, w): &(&u64, &Waiting)| {
        let of = line.subs.get(n);
        let work = of.is_some_and(|s| s.from.worktree == new.from.worktree);
        let lower = own.launch.is_some() && own.launch == w.launch && own.lease > w.lease;
        let together = own.group.is_some() && own.group == w.group;
        **n < number && (work || lower) && !together && !tested(**n)
    };
    waiting.iter().filter(same).map(|(n, _)| *n).collect()
}

/// The numbers of the submissions of one repository, which the store counts
/// over all its branches in the order of the log.
#[derive(Clone, Debug, Default)]
pub struct Numbers {
    first: Option<u64>,
    by_id: BTreeMap<String, u64>,
}

impl Numbers {
    /// The number that the submission `id` has; none for one that is new.
    pub fn known(&self, id: &str) -> Option<u64> {
        self.by_id.get(id).copied()
    }

    /// The id of the submission `number`.
    pub fn id(&self, number: u64) -> Option<String> {
        let found = self.by_id.iter().find(|(_, n)| **n == number);
        found.map(|(id, _)| id.clone())
    }

    /// The number that the next submission gets.
    pub fn next(&self) -> u64 {
        self.first.unwrap_or(1) + self.by_id.len() as u64
    }

    /// Counts `event`. The first event that starts the numbers counts, and
    /// only before any submission.
    pub fn read(&mut self, event: &Event) {
        match event {
            Event::SubmissionNumberingStarted(e)
                if self.first.is_none() && self.by_id.is_empty() =>
            {
                self.first = u64::try_from(e.first_submission_number).ok();
            }
            Event::WorkSubmitted(e) if !self.by_id.contains_key(&e.submission_id) => {
                self.by_id.insert(e.submission_id.clone(), self.next());
            }
            _ => {}
        }
    }
}

/// Reads `events`, which this computer's copy `client` of the store wrote,
/// into `line`, whose new submissions are counted from `first` on: what the
/// store makes of them where no other computer's event comes first.
pub fn read_own(
    line: &mut Line,
    events: &[Event],
    client: &str,
    files: &dyn super::Files,
    first: Option<u64>,
) {
    let mut ids = line.ids();
    let next = ids.values().max().map_or(1, |last| last + 1);
    let mut next = first.unwrap_or(next);
    for event in events {
        let place = read::Place {
            client,
            number: &|id| ids.get(id).copied(),
            next,
            files,
        };
        read::read(line, event, place);
        if let Event::WorkSubmitted(e) = event {
            if !ids.contains_key(&e.submission_id) {
                ids.insert(e.submission_id.clone(), next);
                next += 1;
            }
        }
    }
}

/// The id of `event` of a branch; none for one of another sort.
pub fn id_of(event: &Event) -> Option<&str> {
    macro_rules! each {
        ($($name:ident),*) => {
            match event {
                $(Event::$name(e) => Some(&e.event_id),)*
                _ => None,
            }
        };
    }
    each!(
        AgentRunFinished,
        BranchArchived,
        BranchCreated,
        BranchDeleted,
        BranchGatesChanged,
        BranchMoved,
        BranchProblemFixed,
        BranchProblemFound,
        CheckRequestDelayed,
        CheckRequested,
        CheckResultsRecorded,
        ChecksSkipped,
        CombinationDiscarded,
        CombinationFailed,
        CombinationFormed,
        ExternalCallFinished,
        ExternalCallStarted,
        LandingCancelled,
        LandingCompleted,
        LandingMissing,
        LandingPushRejected,
        LandingStarted,
        LeadAcquired,
        MergeConflictFound,
        MissingLandingAcceptRequested,
        MissingLandingAccepted,
        MissingLandingRestored,
        ReorderRefused,
        ReorderRequested,
        RequiredChecksRemoved,
        RunClaimed,
        RunDeclined,
        RunFinished,
        RunLost,
        RunPlanned,
        RunResultSigned,
        RunStarted,
        SettingsErrorFound,
        SubmissionAlreadyLanded,
        SubmissionNumberingStarted,
        SubmissionRejected,
        SubmissionReordered,
        SubmissionWithdrawn,
        WithdrawalRequested,
        WorkSubmitted
    )
}

/// The combinations whose runs `events` say something of, as `line` names
/// them.
pub(super) fn combinations_of(line: &Line, events: &[Event]) -> BTreeSet<String> {
    let run = |event: &Event| match event {
        Event::RunClaimed(e) => Some(e.run_id.clone()),
        Event::RunFinished(e) => Some(e.run_id.clone()),
        Event::RunLost(e) => Some(e.run_id.clone()),
        _ => None,
    };
    let runs = events.iter().filter_map(run);
    let named = &line.doc.named;
    runs.filter_map(|id| named.runs.get(&id).map(|p| p.combination.clone()))
        .collect()
}
