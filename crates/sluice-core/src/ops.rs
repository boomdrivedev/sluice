//! What a driver asks of sluice: submit, forecast, amend, withdraw and
//! read a state (`a-driver-acts-on-the-queue-only-through-sluices-commands`).
//! None of these forms a candidate it keeps, runs a check or moves a
//! branch (`a-session-submits-a-head-and-never-moves-a-branch`).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use anyhow::{anyhow, bail, Context, Result};
use serde::{Deserialize, Serialize};
use sluice_seams::{
    Contested, Formed, Holder, HostCopy, Named, Rev, Session, SettingsRefusal, Snapshot, Spelling,
    Submitter,
};
use tracing::debug;

use crate::deliveries::{confirmed_line, store_name, DriveStore, StoreReader};
use crate::line::Line;
use crate::machine::checks::placed_checks;
use crate::machine::facts::Protected;
use crate::machine::landing::{self, Ready};
use crate::machine::log::earlier;
use crate::machine::log::held;
use crate::machine::reading::{ReadAt, READINGS};
use crate::machine::{queue, Change, Refusal, Request};
use crate::order::{self, Entry};
use crate::overview::{after_landed, BranchView};
use crate::records::WayBack;
use crate::records::{CandidateState, Event, RunState, State, Submission};
use crate::refused_writes::GuardedBy;
use crate::settings::{branch_lacks, mended_by, unread_keys, GateEntry, SettingsRead};
use crate::step::passes_through;
use crate::takes::OpenTake;
use crate::told;
use crate::turns::{not_its_own, Turned};
use crate::untrusted::Untrusted;
use crate::{Found, Sluice};

/// What a submit names as a head it submits: a session's place, or a
/// branch sluice lands on, named.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SubmitHead {
    /// A session's place, as its driver names it: the head it holds.
    Worktree(String),
    /// A branch sluice lands on, named from anywhere in the repository:
    /// the branch as its policy holds it, its work and its head, submitted
    /// from no worktree and no session
    /// (`a-submission-by-name-is-the-branchs-own-work`).
    Branch(String),
}

impl SubmitHead {
    /// The place or the branch, as the submit named it: what a refusal of
    /// it is answered with.
    pub fn name(&self) -> &str {
        match self {
            SubmitHead::Worktree(name) | SubmitHead::Branch(name) => name,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubmitRequest {
    /// The session's place, or the branch named.
    pub head: SubmitHead,
    pub branch: String,
    pub after: Vec<u64>,
    pub priority: i64,
    /// The submitter's words for what lands; with none, a worktree's last
    /// commit titles it.
    pub subject: Option<String>,
    /// The `TRACEPARENT` of the context the submit was started under,
    /// which its submission keeps
    /// (`a-round-links-to-each-submissions-trace-context`).
    pub trace: Option<String>,
    /// The drive the submission's work belongs to, as the submit names it,
    /// which its submission keeps; `None` where it names none
    /// (`a-submissions-drive-is-the-one-its-caller-names`).
    pub drive: Option<String>,
}

/// Several heads submitted to one branch as one act
/// (`several-heads-submitted-as-one-act-are-taken-all-or-none`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupRequest {
    pub branch: String,
    /// The places, or the branches named, in the order their heads land.
    pub heads: Vec<SubmitHead>,
    /// Every submission of the act lands after these, alike.
    pub after: Vec<u64>,
    pub priority: i64,
    /// Each head's subject, in the heads' order, or none, where each
    /// worktree's last commit titles its own.
    pub subjects: Vec<String>,
    /// The `TRACEPARENT` of the context the submit was started under,
    /// which each submission of the act keeps alike.
    pub trace: Option<String>,
    /// The drive the act's work belongs to, as the submit names it, which
    /// each submission of the act keeps alike; `None` where it names none
    /// (`a-submissions-drive-is-the-one-its-caller-names`).
    pub drive: Option<String>,
    /// The launch that the act's one head is submitted for, where its caller
    /// names it.
    pub launch: Option<Launched>,
    /// The commit that each head must be, in the heads' order, whole or
    /// shortened; empty where the caller names none. Where a head is another,
    /// the act is refused whole ([`SubmitRefusal::OtherHead`]).
    pub expects: Vec<String>,
}

/// What a submit is made for, by the numbers of the one who asks for it. The
/// same submission asked again is the submission that it made at first,
/// whatever became of that one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Launched {
    /// The launch; none for work without one.
    pub launch: Option<String>,
    /// The place that the work is in.
    pub place: String,
    /// The number of the launch's lease that it is submitted under.
    pub lease: Option<u64>,
    /// The number of the launch's first event in its drive's log.
    pub launch_event: Option<u64>,
    /// The caller's own number of this submission.
    pub submission: u64,
}

impl Launched {
    /// The submission's id. The launch's event says how new the launch is and
    /// is no part of it.
    fn id(&self) -> String {
        let of = serde_json::json!([self.launch, self.place, self.lease, self.submission]);
        crate::machine::event_id(&[b"submission", of.to_string().as_bytes()])
    }
}

impl GroupRequest {
    /// Each head's place or branch, as the act named it, in its order.
    pub fn names(&self) -> Vec<String> {
        self.heads.iter().map(|h| h.name().to_string()).collect()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Accepted {
    pub id: u64,
    /// The id by which its events name it; none where its records have none.
    pub submission_id: Option<String>,
    /// The commit that it holds. Of a submit that its caller numbers, it is
    /// another than the one asked with where the number was used before.
    pub head: Rev,
    /// Submissions queued ahead of it on the branch, in the order a round
    /// takes them.
    pub ahead: Vec<u64>,
    /// The earlier submission from the same place it withdrew
    /// (`a-new-submission-from-a-place-withdraws-its-earlier-entry`).
    pub withdrew: Vec<u64>,
    /// What the submitter should know of a submission taken: that the
    /// runner could not be asked which required checks it keeps out of
    /// CI, and why.
    pub warnings: Vec<String>,
    /// The worktree's head, this host's copy of a branch sluice lands on,
    /// where it differs from the remote's revision submitted.
    pub copy: Option<CopyDiffers>,
    /// The head was submitted already: this is its place's live entry,
    /// given back, and the submit wrote nothing
    /// (`a-submit-at-its-live-entrys-head-gives-that-entry-back`).
    pub already_submitted: bool,
}

/// The head a session submits, and how the worktree's head differs from it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubmittedHead {
    pub head: Rev,
    /// The head is the remote's revision of a branch sluice lands on, or a
    /// branch named: the submit pushes nothing to it
    /// (`a-submit-pushes-nothing-to-a-branch-sluice-lands-on`).
    pub from_remote: bool,
    pub copy: Option<CopyDiffers>,
}

/// A worktree on a branch sluice lands on, kept on a remote, whose head,
/// this host's copy of the branch, differs from the remote's revision of it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CopyDiffers {
    pub branch: String,
    /// The worktree's head: this host's copy.
    pub copy: Rev,
    /// The remote the branch's policy names.
    pub remote: String,
    /// The remote's revision of the branch, which is submitted.
    pub at: Rev,
    pub how: CopyHow,
}

/// How a host's copy stands to the remote's revision.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CopyHow {
    /// The remote's revision holds the copy.
    Behind,
    /// The copy holds the remote's revision.
    Ahead,
    /// Neither holds the other.
    Apart,
}

impl CopyHow {
    /// How the copy stands to the remote's revision, as a submit says it.
    pub fn words(self) -> &'static str {
        match self {
            CopyHow::Behind => "behind",
            CopyHow::Ahead => "ahead of",
            CopyHow::Apart => "apart from",
        }
    }
}

/// The most characters of the name of a branch that takes submissions, the
/// bound of its events. A name is never cut.
pub const BRANCH_NAME: usize = 255;

/// Where what a submitted branch holds on the remote was read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BranchHeld {
    /// The pull request open from it, by its number.
    Request(u64),
    /// The remote's branch itself, at `at`, no pull request being open from
    /// it.
    Branch {
        remote: String,
        branch: String,
        at: Rev,
    },
}

/// A head that is not the commit that its submit names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OtherHead {
    /// The commit as the submit names it, whole or shortened.
    pub given: String,
    /// What that is: another commit than `head`, [`Named::NotUnique`] where
    /// more than one commit begins with it, and else [`Named::Nothing`].
    pub expected: Named,
    /// The commit that the submit would take.
    pub head: Rev,
    /// The branch submitted by its name; none from a worktree.
    pub by_name: Option<String>,
    /// The submission that the submit's caller numbered so before, which
    /// holds `head`; none where the submit would make a new one.
    pub submission: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SubmitRefusal {
    /// The place holds more than its commits
    /// (`a-head-is-submitted-only-from-a-place-that-holds-only-its-commits`).
    Dirty(Vec<String>),
    /// Its own work changes these workflows, and this computer's access to the
    /// repository may not ([`crate::workflows::BARRED`]).
    Workflows(Vec<String>),
    /// The branch's gate asks for approvals and nothing reads them, so the
    /// submission would wait for ever: these words name the branch, the
    /// policy's line and the way out.
    NeverApproved(String),
    /// The place is on no branch.
    Detached,
    NoBranch,
    /// The branch's name has more than [`BRANCH_NAME`] characters, so the
    /// store holds no event of it.
    LongName,
    /// A name that the submit gives can stand in no event, and these words say
    /// which and why. It is never changed, so the submit is refused.
    Unfit(String),
    /// No `[branches]` table at the branch's revision names it.
    NotManaged,
    /// The branch moved during each of the readings that the submit was made
    /// from, so its settings were read at no revision that it held for long
    /// enough.
    KeptMoving,
    /// `after` names submissions the branch does not hold.
    UnknownAfter(Vec<u64>),
    /// The branch named as the head to forecast or to submit has no
    /// revision.
    NoHead(String),
    /// The branch named as the head to submit is the branch it would be
    /// submitted to.
    ToItself,
    /// The branch named as the head to submit is no branch sluice lands
    /// on: no `[branches]` table at its revision names it. A branch of a
    /// worktree's own is submitted from that worktree.
    NotLandedOn,
    /// A group names this place already, as the place given.
    NamedTwice(String),
    /// The submit names the commit that it is for, and the one that it would
    /// take is another, or the id that it names gives no one commit.
    OtherHead(OtherHead),
    /// The head does not hold what its branch holds on the remote, whose
    /// commits a push would take off the branch: where that was read, how
    /// many commits it lacks, and the first ten, each by its id and its
    /// message's first line.
    LacksHead {
        held: BranchHeld,
        missing: usize,
        first: Vec<(Rev, String)>,
    },
    /// The branch's gate requires checks the runner, in the submitting
    /// worktree, keeps out of CI, so the branch cannot pass
    /// (`a-submit-is-refused-while-its-gate-requires-a-check-the-runner-never-runs`).
    KeptOut(Vec<KeptOut>),
    /// The tree of the head fails the settings check, for more than the
    /// branch's own revision fails it for
    /// (`a-candidate-whose-tree-gives-no-readable-gate-fails-the-settings-check`).
    Settings {
        refusals: Vec<SettingsRefusal>,
        /// The head lacks the branch's revision, so the tree may fail for
        /// what has landed since.
        behind: bool,
    },
    /// The head's work is a branch that follows the branch submitted to and
    /// holds a take of it under test: the branch's own submission to its base is
    /// taken once the take is decided
    /// (`a-branchs-submission-to-its-base-and-a-take-into-it-never-run-at-once@f166d61f3617`).
    TakeOpen {
        /// The branch whose work the head is.
        branch: String,
        /// The branch submitted to, which it follows.
        base: String,
        /// Its takes of `base` under test, in its order of submission.
        takes: Vec<OpenTake>,
    },
    /// The head is the base that the branch submitted to follows, and that
    /// base holds all of the branch's work: a take of it has no use.
    Over {
        /// The branch submitted to.
        branch: String,
        /// The base it follows, which was submitted.
        base: String,
    },
    /// A host whose store does not sync with this one's leads the branch, so
    /// two queues would land on it
    /// (`one-lead-advances-a-branch-at-a-time@49c042012573`).
    Led(Holder),
}

/// A check the branch's gate requires that the runner keeps out of CI in
/// the submitting worktree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptOut {
    /// The task, as the runner names it.
    pub task: String,
    /// The required entry that names it: the task, or a tag it carries.
    pub entry: String,
    /// The line of `.config/sluice.toml`, at the branch's revision, the
    /// entry is written on.
    pub line: usize,
}

/// Who asks to change a submission: the session that submitted it, its
/// planner or the operator.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Requester {
    /// The session that submitted, by its agent's name.
    Session(String),
    Planner,
    Operator,
}

impl Requester {
    pub(crate) fn word(&self) -> String {
        match self {
            // Who asked refuses nothing, so a name that the store can not
            // hold is told in the form that it can.
            Requester::Session(a) => told::name(a),
            Requester::Planner => "planner".into(),
            Requester::Operator => "operator".into(),
        }
    }

    pub(crate) fn may_change(&self, sub: &Submission) -> bool {
        match self {
            Requester::Session(a) => told::name(a) == sub.from.agent,
            Requester::Planner | Requester::Operator => true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AmendRefusal {
    /// On none of the branches read: the branches that could not be read,
    /// none when every branch was.
    NoSuchSubmission(Vec<Unread>),
    /// On more than one branch: it names none of them alone, and nothing
    /// is changed (`a-number-two-branches-hold-names-neither-alone`).
    Several(Several),
    /// A session may not change another's order.
    NotYours,
    /// Under test or judged: its order is fixed.
    UnderTest,
    /// Landed, withdrawn, blamed or conflicting.
    NotQueued(State),
    UnknownAfter(Vec<u64>),
}

/// What a lookup by number found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Lookup {
    Found(Submission),
    /// On none of the branches read: the branches that could not be read,
    /// none when every branch was.
    Unfound(Vec<Unread>),
    /// On more than one branch, so it names none of them alone.
    Several(Several),
}

/// How a withdrawal went: done now, done before, or only asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Withdrew {
    Now,
    /// It is asked for, and the submission stands: until the branch's lead
    /// takes it out it can still land.
    Asked {
        /// The branch that holds it.
        branch: String,
        /// The state that the submission has.
        state: State,
        /// The host that answers, where another one leads the branch.
        lead: Option<String>,
    },
    /// Withdrawn already: it left the queue by withdrawal, so asking again
    /// changes nothing and writes nothing.
    Already,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WithdrawRefusal {
    /// As [`AmendRefusal::NoSuchSubmission`].
    NoSuchSubmission(Vec<Unread>),
    /// As [`AmendRefusal::Several`].
    Several(Several),
    NotYours,
    /// Landed or landing.
    Final(State),
}

/// What a head would meet if submitted now
/// (`a-forecast-forms-what-a-submit-would-and-changes-nothing`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Forecast {
    Clear,
    Conflict {
        paths: Vec<String>,
        with: Vec<Contested>,
    },
}

/// A forecast with what it was formed from, so a reader can tell whether
/// any of it has moved since and forecast again only then.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Forecasted {
    pub head: Rev,
    /// The branch's revision the head was formed on.
    pub onto: Rev,
    /// The submissions formed ahead of the head, in order.
    pub ahead: Vec<u64>,
    pub forecast: Forecast,
    /// Each submission left out of what the forecast formed, since this
    /// host lacks its head after the forecast's ask, by number
    /// (`a-submission-reaches-its-outcome-with-its-submitters-host-off`).
    pub left_out: Vec<LeftOut>,
}

/// A submission a forecast left out: its number, and the host it was
/// submitted on, which holds its head, where its records name one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeftOut {
    pub id: u64,
    pub host: Option<String>,
}

/// A branch's queue as a forecast forms on it, read from its records or
/// from a reader's read of them: one forming path for both.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Queue {
    /// The branch's revision the forecast forms on.
    tip: Rev,
    /// The submissions not out of the queue, by number.
    subs: BTreeMap<u64, Queued>,
    /// The combinations formed on the branch.
    combinations: Vec<Combination>,
    /// The landed submissions a queued one's `after` names.
    landed: BTreeSet<u64>,
}

/// A submission in the queue, as a forecast orders and forms it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Queued {
    head: Rev,
    from: Submitter,
    state: State,
    priority: i64,
    after: Vec<u64>,
    /// The drive its submit named, where its head's approvals are read.
    drive: Option<String>,
}

/// A combination formed on the branch, as a forecast takes it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Combination {
    on: Rev,
    submissions: Vec<u64>,
    revision: Rev,
    state: CandidateState,
}

impl Queued {
    fn of(s: &Submission) -> Queued {
        Queued {
            head: s.head.clone(),
            from: s.from.clone(),
            state: s.state,
            priority: s.priority,
            after: s.after.clone(),
            drive: s.drive.clone(),
        }
    }
}

impl Queue {
    /// The queue the records hold, formed on `tip`, the branch's revision
    /// as its caller just read it.
    pub(crate) fn from_line(line: &Line, tip: Rev) -> Queue {
        Queue {
            tip,
            subs: line
                .subs
                .values()
                .filter(|s| !s.state.is_out())
                .map(|s| (s.id, Queued::of(s)))
                .collect(),
            combinations: line
                .doc
                .candidates
                .iter()
                .map(|c| Combination {
                    on: c.on.clone(),
                    submissions: c.submissions.clone(),
                    revision: c.revision.clone(),
                    state: c.state,
                })
                .collect(),
            landed: after_landed(line).into_iter().collect(),
        }
    }

    /// The queue a reader's read of the branch found, formed on the
    /// revision that read found; `None` where it names none, or names a
    /// combination with no revision it was formed on, as a document from
    /// before them does.
    pub(crate) fn from_view(view: &BranchView) -> Option<Queue> {
        let combinations = view
            .candidates
            .iter()
            .map(|c| {
                Some(Combination {
                    on: c.on.clone()?,
                    submissions: c.submissions.clone(),
                    revision: c.revision.clone(),
                    state: c.state,
                })
            })
            .collect::<Option<Vec<_>>>()?;
        Some(Queue {
            tip: view.revision.clone()?,
            subs: view
                .submissions
                .iter()
                .filter(|s| !s.state.is_out())
                .map(|s| (s.id, Queued::of(s)))
                .collect(),
            combinations,
            landed: view.after_landed.iter().copied().collect(),
        })
    }

    fn sub(&self, id: u64) -> Result<&Queued> {
        self.subs
            .get(&id)
            .ok_or_else(|| anyhow::anyhow!("no submission {id} in the queue"))
    }
}

/// A branch's queue as read from its records.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Status {
    pub branch: String,
    pub at: Option<Rev>,
    /// The branch itself is gone: the host holds no revision of it, read
    /// with no fetch where the records have seen one. Its records stay, and
    /// are read as any branch's.
    pub gone: bool,
    /// The branch has records: its read found some, or, where it found none
    /// of a branch the host holds no revision of, the records list it, as
    /// the overview does.
    pub recorded: bool,
    pub testing: usize,
    pub window: usize,
    pub parallel: Option<usize>,
    /// The submissions in the branch's live records.
    pub submissions: Vec<Submission>,
    /// The branch's chain on `at`, in the order a round takes it, what is
    /// landing first ([`Line::order`]).
    pub chain: Vec<u64>,
    /// How many have moved to its finished records, which
    /// [`Sluice::history`] reads.
    pub finished: usize,
    /// Each submission moved to its finished records by its name, as the
    /// finished index keeps it, for a row that names one.
    pub named: BTreeMap<u64, String>,
    /// What the policy at `at` says that sluice reads differently than
    /// it is written, and for whom a landing of the base that the branch
    /// follows waits, where the branch does not accept this host.
    pub warnings: Vec<String>,
    /// The remote the branch's state could not be read from just now, so
    /// what is shown is what was last fetched from it.
    pub stale: Option<String>,
    /// A decision of the branch that waits for the store's order, of which
    /// nothing is shown yet.
    pub waits: Option<sluice_seams::Waits>,
    /// The events of this host that the store refused, each of which waits
    /// until it is tried again.
    pub store_refused: Vec<sluice_seams::StoreRefused>,
    /// This host's last pushes of the branch's landing, none of which had an
    /// answer.
    pub pushes_unanswered: Option<sluice_seams::Tries>,
    /// The branch's checkouts whose release failed, still tried or held.
    pub failed_releases: Vec<crate::records::FailedRelease>,
    /// The branch was last read at a revision lacking its last landing, and
    /// nothing is formed or landed on it
    /// (`a-round-forms-nothing-on-a-revision-that-lacks-the-last-landing`).
    pub held: Option<crate::records::BranchHold>,
    /// The decision `a-key-the-tree-does-not-bear-out-holds-the-branch`:
    /// the branch held on a check whose key names a file the tree does not
    /// hold, and the entries it holds.
    pub key_held: Option<crate::records::KeyHold>,
    /// The checks the branch's own policy requires that no task of its own
    /// tree gives, and the submissions that wait on them
    /// (`a-branch-already-naming-a-check-nothing-gives-blames-no-one`).
    pub gate_held: Option<crate::records::GateHold>,
    /// Each host or pool whose runs of the branch could not start, the
    /// queue's own fault, for each system, with the step that failed, its
    /// words and when it tries again
    /// (`a-run-whose-gate-never-started-blames-no-one`).
    pub start_failures: Vec<crate::start_failures::StartFailureView>,
    /// This host's copy of the branch, while a round could not level it to
    /// the landing (`a-remote-branchs-host-ref-is-a-copy-sluice-levels-and-never-reads`).
    pub copy: Option<crate::records::CopyBehind>,
    /// This host's refusal of the branch's remote, while it stands
    /// (`a-refused-remote-read-is-logged-once-per-cause-and-host`).
    pub refused: Option<Refused>,
    /// This host's refusal of the branch's intake, its pull requests on the
    /// forge, while it stands: what its latest pass could not ask, since
    /// when and for how many passes.
    pub intake_refused: Option<Refused>,
    /// Every host's causes of writes the protection refused that stand now,
    /// newest last refusal first
    /// (`a-refused-write-is-logged-once-per-cause-and-counted-in-the-live-records`).
    pub refused_writes: Vec<crate::records::RefusedWrite>,
    /// Whether the branch is kept on a remote, so the refused writes were
    /// to sluice's copy of it, for the words after them. Read only while
    /// any stand, and `false` while none do.
    pub on_remote: bool,
    /// Where its queue is kept.
    pub home: Option<crate::overview::HomeView>,
    /// The branch's landing the forge refused, held: its submissions and
    /// the forge's refusal
    /// (`a-landing-the-forge-refused-is-held-with-its-words-for-its-submitters`).
    pub landing_refused: Option<(Vec<u64>, crate::records::LandingRefused)>,
    /// Each submission to a manual branch whose head no approval the gate
    /// counts names, out of `chain`, in order of submission; each queued
    /// submission where the approvals could not be read (design.md D6).
    pub awaiting_approval: Vec<AwaitingApproval>,
    /// The words of a read of the approvals that failed.
    pub approvals_unread: Option<String>,
    /// The repository's list of quarantined tests, where the branch's
    /// policy has a `[quarantine]` table; `None` where it has none.
    pub quarantine: Option<QuarantineView>,
    /// The base the branch follows, each landing there taken into it; `None`
    /// for a branch that follows none, and one that is gone
    /// (`sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`).
    pub follows: Option<String>,
    /// Each live submission from another host whose head this host lacks
    /// and which no combination holds, by number, with the host it was
    /// submitted on: it waits for that host to push its head
    /// (`a-submission-reaches-its-outcome-with-its-submitters-host-off`).
    /// Read from this host's clone, and never written.
    pub waits_for_head: BTreeMap<u64, String>,
    /// What the branch lacks to trust this computer, while a submission
    /// waits and no computer that the branch trusts leads it.
    pub untrusted: Option<Untrusted>,
    /// Where the branch's list of checks after a merge stands and what of it
    /// failed; `None` for a branch whose policy has no list
    /// (`the-policy-names-the-checks-that-run-after-each-merge@a2f57776ffc8`).
    pub after_merge: Option<crate::after_merge::AfterMerge>,
}

/// The repository's list of quarantined tests, as a branch's status shows
/// it (`a-flaky-test-is-quarantined-by-the-gate-and-keeps-running@5fbb3f7f0039`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct QuarantineView {
    /// Each test on the list, with its task and its state.
    pub tests: Vec<sluice_seams::QuarantineRow>,
    /// Each found flaky that waits for an approval of its quarantine under
    /// the list's manual gate.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub waits: Vec<QuarantineWait>,
    /// Whether the list has a gate: the repository's default branch's
    /// policy has a `[quarantine]` table. Without one, each test found flaky
    /// waits.
    pub gate: bool,
    /// The repository's default branch, whose table is the list's gate.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_branch: Option<String>,
    /// Why the list could not be read.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unread: Option<String>,
}

/// A submission that waits for an approval of its head
/// (`a-manual-branchs-submission-waits-outside-the-chain-until-an-approval-names-its-head@c7c5a90c0d75`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct AwaitingApproval {
    pub submission: u64,
    /// Its full head, the artifact an approval names.
    pub artifact: Rev,
    /// The branch's approvers; empty where any member of the drive may
    /// approve.
    pub approvers: Vec<String>,
    /// How many approvals of its head the branch's gate asks for
    /// (`a-manual-gate-asks-for-a-number-of-approvals-one-unless-set@882eb460356b`).
    pub approvals: usize,
    /// The approvers the gate counted for its head so far, distinct and
    /// sorted; empty where the approvals could not be read.
    pub approved_by: Vec<String>,
}

/// A test on the repository's list, found flaky, that waits for an approval
/// of its quarantine under the list's manual gate: its task and test, its
/// entry, the artifact an approval names, and who may approve it, the
/// gate's approvers, or any member of the drive where they are empty
/// (`a-flaky-test-is-quarantined-by-the-gate-and-keeps-running@5fbb3f7f0039`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct QuarantineWait {
    pub task: String,
    pub test: String,
    pub entry: String,
    pub approvers: Vec<String>,
}

/// What this host's rounds of a branch could not read of its remote, as the
/// host keeps it: the ref and git's words its latest refused round met,
/// since when and for how many rounds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Refused {
    pub remote: String,
    pub asked: String,
    pub said: String,
    pub since: String,
    pub rounds: u64,
}

impl Status {
    /// How many submissions are still in a chain, as the overview counts
    /// a branch's `depth`.
    pub fn depth(&self) -> usize {
        crate::overview::in_queue(&self.submissions).count()
    }

    /// No such branch, and no records of one: nothing sluice lands on and
    /// nothing a status reads. A branch gone whose records stay is known
    /// by them.
    pub fn is_unknown(&self) -> bool {
        self.at.is_none() && !self.recorded
    }

    /// The submissions ahead of submission `id` in the queue, in the order
    /// a round takes them ([`order::ahead_of`]).
    pub fn ahead_of(&self, id: u64) -> Vec<u64> {
        order::ahead_of(id, &self.chain, |i| {
            self.submissions.iter().find(|s| s.id == i)
        })
    }
}

impl Sluice<'_> {
    /// The head `session` submits. From a worktree that has checked out a
    /// branch sluice lands on, kept on a remote, it is the remote's
    /// revision of that branch, never the worktree's head, which is this
    /// host's copy; where the two differ, it says how
    /// (`a-submit-pushes-nothing-to-a-branch-sluice-lands-on`). From any
    /// other worktree, the session's head. It reads, and writes nothing.
    pub fn submitted_head(&self, session: &Session) -> Result<SubmittedHead> {
        let own = SubmittedHead {
            head: session.head.clone(),
            from_remote: false,
            copy: None,
        };
        let branch = &session.from.worktree;
        // A name that is no branch, as a pull request's `pull/<n>`, reads
        // none.
        let Some(at) = self.seams.branch.fetch(branch)? else {
            return Ok(own);
        };
        let Some(rules) = self.rules_in_force(branch, &at)? else {
            return Ok(own);
        };
        if self.seams.branch.copy(branch)? == HostCopy::Itself {
            return Ok(own);
        }
        let copy = (session.head != at)
            .then(|| -> Result<CopyDiffers> {
                let how = if self.seams.branch.contains(&at, &session.head)? {
                    CopyHow::Behind
                } else if self.seams.branch.contains(&session.head, &at)? {
                    CopyHow::Ahead
                } else {
                    CopyHow::Apart
                };
                Ok(CopyDiffers {
                    branch: branch.clone(),
                    copy: session.head.clone(),
                    remote: rules.remote.clone().unwrap_or_default(),
                    at: at.clone(),
                    how,
                })
            })
            .transpose()?;
        Ok(SubmittedHead {
            head: at,
            from_remote: true,
            copy,
        })
    }

    /// Admit a head to a branch's queue, and nothing more: a group of one.
    pub fn submit(&self, req: &SubmitRequest) -> Result<Result<Accepted, SubmitRefusal>> {
        self.submit_launched(req, None, None)
    }

    /// [`Sluice::submit`] for `launch`, and of the commit `expects` alone,
    /// where its caller names them.
    pub fn submit_launched(
        &self,
        req: &SubmitRequest,
        launch: Option<Launched>,
        expects: Option<String>,
    ) -> Result<Result<Accepted, SubmitRefusal>> {
        let group = GroupRequest {
            branch: req.branch.clone(),
            heads: vec![req.head.clone()],
            after: req.after.clone(),
            priority: req.priority,
            subjects: req.subject.iter().cloned().collect(),
            trace: req.trace.clone(),
            drive: req.drive.clone(),
            launch,
            expects: expects.into_iter().collect(),
        };
        Ok(match self.submit_group(&group)? {
            Ok(mut accepted) => Ok(accepted.remove(0)),
            Err(mut refused) => Err(refused.remove(0).1),
        })
    }

    /// Admit several heads to a branch's queue as one act, in the order
    /// given, or none of them
    /// (`several-heads-submitted-as-one-act-are-taken-all-or-none`). Every
    /// head is read before anything is written, and every refusal is
    /// answered with the place or the branch it refuses; then the
    /// submissions are written in one write of the branch's records, so no
    /// reader sees some of them and not the rest. Each lands after the one
    /// before by its order of submission, never as another's `after`.
    pub fn submit_group(
        &self,
        req: &GroupRequest,
    ) -> Result<Result<Vec<Accepted>, Vec<(String, SubmitRefusal)>>> {
        if req.heads.is_empty() {
            bail!("a group submit to {} names no worktree", req.branch);
        }
        if !req.subjects.is_empty() && req.subjects.len() != req.heads.len() {
            bail!(
                "a group submit to {} gives {} subjects for {} worktrees",
                req.branch,
                req.subjects.len(),
                req.heads.len()
            );
        }
        if !req.expects.is_empty() && req.expects.len() != req.heads.len() {
            bail!(
                "a submit to {} gives {} commits for {} heads",
                req.branch,
                req.expects.len(),
                req.heads.len()
            );
        }
        if req.branch.chars().count() > BRANCH_NAME {
            let heads = req.heads.iter();
            let refused = heads.map(|h| (h.name().to_string(), SubmitRefusal::LongName));
            return Ok(Err(refused.collect()));
        }
        let mut names = vec![
            ("the branch", Some(&req.branch)),
            ("the drive", req.drive.as_ref()),
        ];
        if let Some(launch) = &req.launch {
            names.push(("the launch", launch.launch.as_ref()));
        }
        for (field, name) in names {
            if let Err(why) = name.map_or(Ok(()), |name| told::asked(field, name)) {
                let refused = req.heads.iter();
                let refused =
                    refused.map(|h| (h.name().to_string(), SubmitRefusal::Unfit(why.clone())));
                return Ok(Err(refused.collect()));
            }
        }
        if req.launch.is_some() && req.heads.len() != 1 {
            bail!("a submit for a launch to {} names one head", req.branch);
        }
        // Asked before the head is read: its place can be gone since.
        if let Some(launch) = &req.launch {
            if let Some(id) = self.seams.state.number_of(&req.branch, &launch.id())? {
                return self.again(req, id);
            }
        }
        // Where the branch moves while the act is read, it is read again.
        for reading in 1..=READINGS {
            if let Some(answer) = self.submit_read(req, reading)? {
                return Ok(answer);
            }
        }
        Ok(Err(kept_moving(req)))
    }

    /// The first line of the message of `head`, which titles a worktree's
    /// submission that was given no title. A branch that sluice lands on keeps
    /// its name: its last commit is one landing of all that it holds.
    /// None where the line is empty or can not be read, so that no title
    /// refuses a submit.
    fn last_line(&self, head: &Rev) -> Option<String> {
        let message = self.seams.branch.message(head);
        let message = message.inspect_err(|e| {
            debug!("the message of {head} could not be read for a title: {e:#}");
        });
        let line = message.ok()?.lines().next()?.trim().to_owned();
        Some(line).filter(|line| !line.is_empty())
    }

    /// The submission `id`, which has the id that `req`'s caller numbers it by
    /// already: given back, or refused where it holds another commit than the
    /// one that `req` names.
    #[allow(clippy::type_complexity)]
    fn again(
        &self,
        req: &GroupRequest,
        id: u64,
    ) -> Result<Result<Vec<Accepted>, Vec<(String, SubmitRefusal)>>> {
        let before = self.accepted_before(&req.branch, id)?;
        let refused = self.other_heads(req, std::slice::from_ref(&before.head), Some(id))?;
        Ok(match refused.is_empty() {
            true => Ok(vec![before]),
            false => Err(refused),
        })
    }

    /// Each head of `req` whose commit, its own of `at`, is another than the
    /// one that `req` names for it, with why. `at` is what the submissions
    /// record, as this reading found it, never an earlier look; `submission`
    /// is the one that holds it already.
    fn other_heads(
        &self,
        req: &GroupRequest,
        at: &[Rev],
        submission: Option<u64>,
    ) -> Result<Vec<(String, SubmitRefusal)>> {
        let mut refused = Vec::new();
        for ((head, given), at) in req.heads.iter().zip(&req.expects).zip(at) {
            if let Some(mut other) = self.other_head(head, given, at)? {
                other.submission = submission;
                refused.push((head.name().to_string(), SubmitRefusal::OtherHead(other)));
            }
        }
        Ok(refused)
    }

    /// Why a submit of `head` that is for the commit `given`, whole or
    /// shortened, does not take `at`; `None` where `at` is that commit. Writes
    /// nothing, and asks no remote.
    pub fn other_head(
        &self,
        head: &SubmitHead,
        given: &str,
        at: &Rev,
    ) -> Result<Option<OtherHead>> {
        let id = given.to_ascii_lowercase();
        let expected = match id.len() < at.as_str().len() {
            true => self.seams.branch.shortened(&id)?,
            false => Named::Commit(Rev::new(id)),
        };
        Ok((expected != Named::Commit(at.clone())).then(|| OtherHead {
            given: given.to_string(),
            expected,
            head: at.clone(),
            by_name: match head {
                SubmitHead::Branch(branch) => Some(branch.clone()),
                SubmitHead::Worktree(_) => None,
            },
            submission: None,
        }))
    }

    /// The submission `id` of `branch`, live or finished, which an earlier
    /// delivery of the same submit made.
    fn accepted_before(&self, branch: &str, id: u64) -> Result<Accepted> {
        let line = self.read_line(branch)?;
        let head = match line.subs.get(&id) {
            Some(live) => Some(live.head.clone()),
            None => self.finished_sub(branch, id)?.map(|s| s.head),
        };
        let head = head.with_context(|| {
            format!("this launch's submission is #{id} already, and {branch} does not hold it")
        })?;
        let chain = line
            .order(line.doc.base.as_ref(), true, &BTreeSet::new())
            .chain;
        Ok(Accepted {
            id,
            submission_id: line.id_of(id),
            head,
            ahead: order::ahead_of(id, &chain, |i| line.subs.get(&i)),
            withdrew: Vec::new(),
            warnings: Vec::new(),
            copy: None,
            already_submitted: true,
        })
    }

    /// [`Sluice::submit_group`] of one reading of its heads and of the
    /// branch, the `reading`th; `None` where the branch moved from it.
    #[allow(clippy::type_complexity)]
    fn submit_read(
        &self,
        req: &GroupRequest,
        reading: usize,
    ) -> Result<Option<Result<Vec<Accepted>, Vec<(String, SubmitRefusal)>>>> {
        // Each head read, by the name it was given, with the head a branch
        // named submits, read with it.
        let mut submit = queue::Submit {
            read: ReadAt {
                tip: None,
                recorded: None,
                reading,
            },
            managed: false,
            heads: Vec::new(),
            unread: Vec::new(),
            after: req.after.clone(),
            priority: req.priority,
            trace: req.trace.clone(),
            drive: req.drive.clone(),
            starts: false,
            by_id: req.launch.as_ref().map(|_| queue::ById { there: None }),
        };
        let mut named = Vec::new();
        for (k, head) in req.heads.iter().enumerate() {
            let name = head.name();
            let (mut session, submitted) = match head {
                SubmitHead::Worktree(worktree) => (self.seams.driver.session(worktree)?, None),
                SubmitHead::Branch(branch) => match self.named_session(branch, &req.branch)? {
                    Ok((session, submitted)) => (session, Some(submitted)),
                    Err(r) => {
                        submit.unread.push((name.to_string(), r));
                        continue;
                    }
                },
            };
            let unrelated = || {
                let tip = self.seams.branch.held(&req.branch).ok()??;
                let base = self.seams.branch.merge_base(&session.head, &tip);
                base.ok()?.is_none().then(|| {
                    format!(
                        "its head {} shares no commit with {}, so git can not merge it: run git \
                         fetch --unshallow where its clone is shallow, or else make the work again \
                         on a branch cut from it",
                        session.head.short(),
                        req.branch
                    )
                })
            };
            let fit = told::asked("the branch submitted", &session.from.worktree);
            if let Some(why) = fit.err().or_else(unrelated) {
                let refused = SubmitRefusal::Unfit(why);
                submit.unread.push((name.to_string(), refused));
                continue;
            }
            if !session.from.agent.is_empty() {
                session.from.agent = told::name(&session.from.agent);
            }
            // A pull request's branch is shown alone.
            if let Some(opened) = &mut session.from.head {
                *opened = told::name(opened);
            }
            named.push(submitted.is_some());
            submit.heads.push(queue::Head {
                name: name.to_string(),
                submitted: submitted.unwrap_or_else(|| SubmittedHead {
                    head: session.head.clone(),
                    from_remote: false,
                    copy: None,
                }),
                session,
                subject: req.subjects.get(k).cloned(),
                // Given once nothing refuses the act.
                number: 0,
                id: match &req.launch {
                    Some(launch) => launch.id(),
                    None => crate::turns::new_id(&self.peer.name, &req.branch),
                },
                launch: req.launch.as_ref().and_then(|l| l.launch.clone()),
                lease: req.launch.as_ref().and_then(|l| l.lease),
                launch_event: req.launch.as_ref().and_then(|l| l.launch_event),
                span: crate::life::span_of(req.trace.as_deref()),
                takes: Vec::new(),
                over: false,
            });
        }
        submit.read.tip = self.seams.branch.fetch(&req.branch)?;
        if let Some(why) = self.misspelled(&req.branch)? {
            let heads = req.heads.iter();
            let refused = heads.map(|h| (h.name().to_string(), why.clone()));
            return Ok(Some(Err(refused.collect())));
        }
        submit.managed = match &submit.read.tip {
            Some(tip) => self.rules_in_force(&req.branch, tip)?.is_some(),
            None => false,
        };
        // What the branch's records and what was read so far refuse is
        // answered before anything that costs more is read. A branch that
        // sluice does not land on has no records to read.
        let line = match submit.managed {
            true => self.read_line(&req.branch)?,
            false => Line::load(&req.branch, Snapshot::default())?,
        };
        submit.read.recorded = line.doc.base.clone();
        // Moved between the two reads, so neither says how the other stood.
        if submit.managed && self.seams.branch.held(&req.branch)? != submit.read.tip {
            return match submit.read.moved(&req.branch) {
                Refusal::ReadAgain => Ok(None),
                _ => Ok(Some(Err(kept_moving(req)))),
            };
        }
        let refused = queue::refused(&line, &submit);
        if !refused.is_empty() {
            return Ok(Some(Err(refused)));
        }
        self.read_takes(&req.branch, &mut submit.heads)?;
        self.read_over(&line, &mut submit)?;
        let refused = queue::refused(&line, &submit);
        if !refused.is_empty() {
            return Ok(Some(Err(refused)));
        }
        let Some(tip) = submit.read.tip.clone() else {
            bail!("{} has no revision", req.branch);
        };
        if let Err(why) = self.check_approvals(&req.branch, &tip)? {
            let heads = submit.heads.iter();
            let refused = heads.map(|h| (h.name.clone(), why.clone()));
            return Ok(Some(Err(refused.collect())));
        }
        // From a worktree on a branch sluice lands on, the remote's revision
        // of it; a branch named, as it was read.
        for (head, named) in submit.heads.iter_mut().zip(&named) {
            if !named {
                head.submitted = self.submitted_head(&head.session)?;
                if head.subject.is_none() && !head.submitted.from_remote {
                    head.subject = self.last_line(&head.submitted.head);
                }
            }
        }
        // What is compared is what the submissions record, at each reading
        // again: a commit can come between two.
        let at: Vec<Rev> = submit
            .heads
            .iter()
            .map(|h| h.submitted.head.clone())
            .collect();
        let refused = self.other_heads(req, &at, None)?;
        if !refused.is_empty() {
            return Ok(Some(Err(refused)));
        }
        // Each head's own settings are read, and each place's runner is
        // asked which tasks its tree has; a tree that fails is refused, and
        // the act with it.
        let mut refused = Vec::new();
        for head in &submit.heads {
            // The takes of a branch's base are nobody's own work.
            if queue::takes_in(&line, &head.session.from).is_some() {
                continue;
            }
            if let Err(r) = self.check_workflows(&head.submitted.head, &req.branch, &tip)? {
                refused.push((head.name.clone(), r));
            }
        }
        if !refused.is_empty() {
            return Ok(Some(Err(refused)));
        }
        let mut warnings = Vec::new();
        for head in &submit.heads {
            match self.check_settings(&head.session, &head.submitted.head, &req.branch, &tip)? {
                Ok(w) => warnings.push(w),
                Err(r) => refused.push((head.name.clone(), r)),
            }
        }
        if !refused.is_empty() {
            return Ok(Some(Err(refused)));
        }
        let no_push = self.names_no_push(&req.branch);
        warnings.iter_mut().for_each(|w| w.extend(no_push.clone()));
        // Each place's runner is asked which of the gate's required checks
        // it keeps out of CI; a place that keeps one out is refused, and
        // the act with it. A branch named has no worktree to ask, so is
        // taken with nothing asked.
        for (head, warned) in submit.heads.iter().zip(&mut warnings) {
            match self.check_kept_out(&head.session, &req.branch, &tip)? {
                Ok(w) => warned.extend(w),
                Err(r) => refused.push((head.name.clone(), r)),
            }
        }
        if !refused.is_empty() {
            return Ok(Some(Err(refused)));
        }
        // A submit asked again at the heads its places' live entries hold
        // is the first submit delivered twice: those entries are given
        // back, and nothing is written
        // (`a-submit-at-its-live-entrys-head-gives-that-entry-back`).
        let line = self.read_line(&req.branch)?;
        // Said once for the act, asked again or not, and refuses nothing:
        // another computer may lead the branch later.
        let untrusted = untrusted_words(&req.branch, self.untrusted_on(&line));
        if let Some(id) = submit.by_id.and_then(|by_id| by_id.there) {
            return Ok(Some(self.again(req, id)?));
        }
        if let Some(ids) = queue::given_back(&line, &submit) {
            return Ok(Some(Ok(given(&line, &submit, &ids, untrusted))));
        }
        if let Some(holder) = self.led_elsewhere(&line)? {
            let heads = submit.heads.iter();
            let refused = heads.map(|h| (h.name.clone(), SubmitRefusal::Led(holder.clone())));
            return Ok(Some(Err(refused.collect())));
        }
        // Each head stays in this host's clone, and is pushed before any is
        // submitted only where another machine forms their combinations
        // (`a-head-and-a-candidate-are-fetchable-by-every-host-that-can-act-on-them`).
        if self.another_forms(&line, &tip)? {
            for head in &submit.heads {
                let at = &head.submitted.head;
                if let Err(e) = self.push_head(&req.branch, at) {
                    let r = self.refused_workflows(e, at, &tip)?;
                    return Ok(Some(Err(vec![(head.name.clone(), r)])));
                }
            }
        }
        if let Some(first) = warnings.first_mut() {
            first.extend(untrusted.clone());
        }
        let turned = self.turn(&req.branch, |_| {
            // Read in the turn, so a turn made again since the branch moved
            // finds each take written meanwhile. The following branch's own
            // round writes its take, which moves nothing of this branch, so
            // one can still come between this read and the write. Its next
            // round reads this queue, and the take waits.
            self.read_takes(&req.branch, &mut submit.heads)?;
            // The store's order gives the numbers, so these are what they are
            // where no other submission of the repository comes first.
            submit.starts = self.number(&req.branch, &mut submit.heads)?;
            // The same submission asked twice at once is written once.
            if let Some(by_id) = &mut submit.by_id {
                let id = &submit.heads[0].id;
                by_id.there = self.seams.state.number_of(&req.branch, id)?;
            }
            Ok(Request::Submit(submit.clone()))
        })?;
        let Turned { changes, line } = match turned {
            Ok(turned) => turned,
            Err(Refusal::Submit(refused)) => return Ok(Some(Err(refused))),
            Err(Refusal::ReadAgain) => return Ok(None),
            Err(Refusal::KeptMoving(_)) => return Ok(Some(Err(kept_moving(req)))),
            Err(other) => return not_its_own(&req.branch, &other),
        };
        // Taken by another submit of the same heads, since the read above.
        if changes.is_empty() {
            if let Some(id) = submit.by_id.and_then(|by_id| by_id.there) {
                return Ok(Some(self.again(req, id)?));
            }
            return match queue::given_back(&line, &submit) {
                Some(ids) => Ok(Some(Ok(given(&line, &submit, &ids, untrusted)))),
                None => bail!("{}'s submit was decided with no change", req.branch),
            };
        }
        // Once the submit's write stands, each blame or conflict it
        // withdrew is confirmed for its reader, who acted on it.
        for change in &changes {
            let Change::Withdrawn { submission, .. } = change else {
                continue;
            };
            let s = line.sub(*submission)?;
            let outcome = match s.sent_back.as_ref().map(|back| back.name) {
                Some(WayBack::Blamed) => "failed",
                Some(WayBack::Conflicting) => "conflict",
                _ => continue,
            };
            self.confirm_resubmitted(
                &req.branch,
                &ActedOn {
                    id: *submission,
                    key: format!("{submission}:{outcome}"),
                    reader: s.from.worktree.clone(),
                    drive: crate::deliveries::drive_of(s).to_owned(),
                },
            );
        }
        let Turned { changes, line } = self.numbered(&req.branch, Turned { changes, line })?;
        let accepted = taken(&line, &submit, &changes)
            .into_iter()
            .zip(warnings)
            .map(|(a, warnings)| Accepted { warnings, ..a })
            .collect();
        // Work on a branch whose records are on its remote may be taken by
        // no instance now running: the first pool that starts jobs is asked to advance the
        // branch, once for the act. A wake that is lost delays it and loses
        // nothing (`a-submission-reaches-its-outcome-with-its-submitters-host-off`).
        if let Some(policy) = self.policy_at(&tip)? {
            let rules = policy.rules_for(&req.branch)?.cloned();
            let pool = policy.pools.iter().find(|p| p.starts_jobs());
            if let (Some(rules), Some(pool)) = (rules, pool) {
                if rules.signed {
                    if let Err(e) =
                        self.seams
                            .tests
                            .wake(&pool.kind, &req.branch, rules.remote.as_deref())
                    {
                        tracing::warn!(
                            sluice.branch = %req.branch,
                            "waking the pool {} failed: {e:#}",
                            pool.name
                        );
                    }
                }
            }
        }
        Ok(Some(Ok(accepted)))
    }

    /// Read which takes of `base` the work of each of `heads` holds under test
    /// ([`Sluice::takes_under_test`]).
    fn read_takes(&self, base: &str, heads: &mut [queue::Head]) -> Result<()> {
        for head in heads {
            head.takes = self.takes_under_test(&head.session.from.worktree, base)?;
        }
        Ok(())
    }

    /// Read which heads of `submit` are takes, asked for by name, of the base
    /// that the branch of `line` follows, where the branch is over for it
    /// ([`Sluice::over`]). A submit that has its own id is looked up where one
    /// is, since the same one delivered again is given back.
    fn read_over(&self, line: &Line, submit: &mut queue::Submit) -> Result<()> {
        let Some(tip) = &submit.read.tip else {
            return Ok(());
        };
        let Some(base) = self.follows_by(&line.branch, &line.doc)? else {
            return Ok(());
        };
        for head in &mut submit.heads {
            head.over = queue::takes_in(line, &head.session.from).is_some()
                && self.over(line, tip, &base, &head.submitted.head)?;
        }
        if let (Some(by_id), Some(head)) = (&mut submit.by_id, submit.heads.iter().find(|h| h.over))
        {
            by_id.there = self.seams.state.number_of(&line.branch, &head.id)?;
        }
        Ok(())
    }

    /// A submit that is written, by the numbers that the store's order gave its
    /// submissions: another branch's can have come first and taken the ones
    /// that it was decided with.
    fn numbered(&self, branch: &str, turned: Turned) -> Result<Turned> {
        let Turned { mut changes, line } = turned;
        let mut moved = false;
        for change in &mut changes {
            let Change::Submitted(new) = change else {
                continue;
            };
            let Some(number) = self.seams.state.number_of(branch, &new.id)? else {
                let id = &new.id;
                bail!("{branch}: the submission {id} is written, and has no number yet");
            };
            moved |= number != new.submission;
            new.submission = number;
        }
        let line = match moved {
            true => self.read_line(branch)?,
            false => line,
        };
        Ok(Turned { changes, line })
    }

    /// Give each of `heads` the next numbers of `branch`'s count, in order,
    /// and say whether that count starts with them.
    fn number(&self, branch: &str, heads: &mut [queue::Head]) -> Result<bool> {
        let next = self.seams.state.next_number(branch)?;
        for (head, number) in heads.iter_mut().zip(next.number..) {
            head.number = number;
        }
        Ok(next.starts)
    }

    /// The session of `branch`, named as the head to submit to `target`,
    /// and the head it submits: who the driver says submits it, the branch
    /// as its work and its head, with no worktree and no session
    /// (`a-submission-by-name-is-the-branchs-own-work`), and the branch as
    /// one read of the branch seam gives it, the remote's revision where
    /// its policy names a remote. It asks the driver for no place's
    /// session, so reads nothing of the folder it runs in, and says nothing
    /// of the host's copy of the branch, which no worktree submits. Refused
    /// where `branch` is `target`, has no revision, or is no branch sluice
    /// lands on. Writes nothing.
    pub fn named_session(
        &self,
        branch: &str,
        target: &str,
    ) -> Result<std::result::Result<(Session, SubmittedHead), SubmitRefusal>> {
        if branch == target {
            return Ok(Err(SubmitRefusal::ToItself));
        }
        let Some(at) = self.seams.branch.fetch(branch)? else {
            return Ok(Err(SubmitRefusal::NoHead(branch.into())));
        };
        if let Some(why) = self.misspelled(branch)? {
            return Ok(Err(why));
        }
        if self.rules_in_force(branch, &at)?.is_none() {
            return Ok(Err(SubmitRefusal::NotLandedOn));
        }
        let session = Session {
            head: at.clone(),
            from: self.seams.driver.named(branch)?,
            dirty: Vec::new(),
            detached: false,
        };
        let submitted = SubmittedHead {
            head: at,
            from_remote: true,
            copy: None,
        };
        Ok(Ok((session, submitted)))
    }

    /// Refuse `session`'s submission of `head` to `branch`, whose revision
    /// is `tip`, when the head's tree fails the settings check
    /// (`a-candidate-whose-tree-gives-no-readable-gate-fails-the-settings-check`);
    /// otherwise the warnings to take it with. The settings are read at the
    /// head, and the tasks are listed in the session's worktree: a session
    /// with none on this host, or whose worktree is not at the head, has its
    /// settings alone read. What the branch's own revision fails for too is
    /// no refusal but a warning, since the submission waits on the branch
    /// (`a-branch-already-naming-a-check-nothing-gives-blames-no-one`).
    /// Since the head may lack what the branch has landed, it is read beside
    /// the revision it was cut from too, which no round's reading is. A
    /// table of the head that asks for approvals which nothing reads is a
    /// warning too. Writes nothing.
    pub fn check_settings(
        &self,
        session: &Session,
        head: &Rev,
        branch: &str,
        tip: &Rev,
    ) -> Result<std::result::Result<Vec<String>, SubmitRefusal>> {
        let mut read = self.check_tree(session, head, branch, tip)?;
        if let Ok(warnings) = &mut read {
            warnings.extend(self.warns_never_approved(head)?);
        }
        Ok(read)
    }

    /// [`Sluice::check_settings`] of what a round's settings check reads.
    fn check_tree(
        &self,
        session: &Session,
        head: &Rev,
        branch: &str,
        tip: &Rev,
    ) -> Result<std::result::Result<Vec<String>, SubmitRefusal>> {
        let refused = |refusals| -> Result<_> {
            let behind = !self.seams.branch.contains(head, tip)?;
            Ok(Err(SubmitRefusal::Settings { refusals, behind }))
        };
        let waits = |held: Vec<GateEntry>| -> Vec<String> {
            held.iter()
                .map(|e| {
                    format!(
                        "{}: the submission waits until work lands that {}",
                        branch_lacks(branch, e),
                        mended_by(e)
                    )
                })
                .collect()
        };
        let unread = |e: &anyhow::Error| {
            vec![format!(
                "the task runner could not be started, so whether each check that {branch} \
                 requires has a task was not read: {e:#}"
            )]
        };
        let cut_from = self.cut_from(head, branch, tip);
        let settings = match self.settings_at(branch, head, Some(tip), cut_from.as_ref())? {
            SettingsRead::Refused(why) => {
                return match self.part_refusals(tip, &why) {
                    Ok((own, held)) if own.is_empty() => Ok(Ok(waits(held))),
                    Ok((own, _)) => refused(own),
                    Err(e) if passes_through(&e) => Err(e),
                    Err(_) => refused(why),
                }
            }
            SettingsRead::Read(settings) => settings,
        };
        let worktree = session.from.path.as_ref().filter(|_| session.head == *head);
        let (Some(worktree), Some(listing)) = (worktree, settings.listing()) else {
            return Ok(Ok(Vec::new()));
        };
        let listed = match self.seams.tests.listed_in(Path::new(worktree), &listing) {
            Ok(listed) => listed,
            Err(e) if passes_through(&e) => return Err(e),
            Err(e) => return Ok(Ok(unread(&e))),
        };
        let Some(why) = listed.refused() else {
            return Ok(Ok(Vec::new()));
        };
        let (own, held) = match self.part_refusals(tip, &settings.refusals(&why)) {
            Ok(parted) => parted,
            Err(e) if passes_through(&e) => return Err(e),
            Err(e) => return Ok(Ok(unread(&e))),
        };
        if !own.is_empty() {
            return refused(own);
        }
        Ok(Ok(waits(held)))
    }

    /// The warning of a submit to `branch` where the policy of the
    /// repository's default branch names a push and that of `branch` names
    /// none; none where both or neither do, and where either is not read.
    pub fn names_no_push(&self, branch: &str) -> Option<String> {
        let names = |of: &str| {
            let at = self.seams.branch.held(of).ok()??;
            Some(self.policy_at(&at).ok()??.cache.is_some())
        };
        let default = self.seams.quarantine.default_branch()?;
        let lacks = default != branch && names(&default)? && !names(branch)?;
        lacks.then(|| {
            format!(
                "{branch}'s .config/sluice.toml names no [cache] push, and {default}'s does: a \
                 pass of a check that makes files answers nothing on {default}; add the line to \
                 {branch}"
            )
        })
    }

    /// The warning of a submit to `branch` where the branch does not trust
    /// this computer and no other leads it ([`Sluice::untrusted`]).
    pub fn warns_untrusted(&self, branch: &str) -> Option<String> {
        untrusted_words(branch, self.untrusted(branch))
    }

    /// The revision of `branch` that `head` was cut from, its merge base with
    /// the branch's revision `tip`; `None` where that is `tip` itself, where
    /// the two share no commit, and where it cannot be read, which then
    /// counts for nothing.
    fn cut_from(&self, head: &Rev, branch: &str, tip: &Rev) -> Option<Rev> {
        match self.seams.branch.merge_base(head, tip) {
            Ok(base) => base.filter(|base| base != tip),
            Err(e) => {
                debug!(
                    sluice.branch = branch,
                    "the revision of {branch} that {head} was cut from could not be read: {e:#}"
                );
                None
            }
        }
    }

    /// Refuse `session`'s submission to `branch`, whose revision is `tip`,
    /// when its gate requires checks the runner keeps out of CI in the
    /// session's worktree
    /// (`a-submit-is-refused-while-its-gate-requires-a-check-the-runner-never-runs`);
    /// otherwise the warnings to take it with.
    /// A session with no worktree on this host has nothing to ask. Writes
    /// nothing.
    pub fn check_kept_out(
        &self,
        session: &Session,
        branch: &str,
        tip: &Rev,
    ) -> Result<std::result::Result<Vec<String>, SubmitRefusal>> {
        let Some(path) = &session.from.path else {
            return Ok(Ok(Vec::new()));
        };
        Ok(match self.kept_out_in(branch, tip, Path::new(path))? {
            Ok(kept) if !kept.is_empty() => Err(SubmitRefusal::KeptOut(kept)),
            Ok(_) => Ok(Vec::new()),
            Err(why) => Ok(vec![why]),
        })
    }

    /// The checks `branch`'s gate at `tip` requires that the runner keeps out
    /// of CI in the worktree at `worktree`, which holds the head to submit.
    /// The gate and its lines are the branch's; only the runner's own setting
    /// is the worktree's. `Err` says why the runner could not be asked, for a
    /// warning: the submission is taken unchecked. Writes nothing.
    pub fn kept_out_in(
        &self,
        branch: &str,
        tip: &Rev,
        worktree: &Path,
    ) -> Result<std::result::Result<Vec<KeptOut>, String>> {
        let Some(policy) = self.policy_at(tip)? else {
            return Ok(Ok(Vec::new()));
        };
        let Some(rules) = policy.rules_for(branch)? else {
            return Ok(Ok(Vec::new()));
        };
        if rules.require.is_empty() {
            return Ok(Ok(Vec::new()));
        }
        let kept = match self
            .seams
            .tests
            .kept_out(worktree, &policy.tests, &rules.require)
        {
            Ok(k) => k,
            Err(e) => {
                return Ok(Err(format!(
                    "could not check which of {branch}'s required checks the task runner in \
                     this worktree keeps out of CI, so the submission was taken unchecked: {e:#}"
                )))
            }
        };
        Ok(Ok(kept
            .into_iter()
            .map(|k| {
                let line = rules
                    .require
                    .iter()
                    .position(|r| *r == k.entry)
                    .and_then(|i| rules.require_lines.get(i).copied())
                    .unwrap_or(0);
                KeptOut {
                    task: k.task,
                    entry: k.entry,
                    line,
                }
            })
            .collect()))
    }

    /// The conflicts a place's head would meet if submitted now, placed
    /// after everything already submitted
    /// (`a-forecast-forms-what-a-submit-would-and-changes-nothing`).
    /// Writes nothing.
    pub fn forecast(
        &self,
        worktree: &str,
        branch: &str,
        after: &[u64],
    ) -> Result<Result<Forecasted, SubmitRefusal>> {
        let session = self.seams.driver.session(worktree)?;
        if session.detached {
            return Ok(Err(SubmitRefusal::Detached));
        }
        self.forecast_head(&session.head, &session.from.worktree, branch, after)
    }

    /// The same for the revision of the branch `from`, the head a place on
    /// it would hold, read with no place of it: a bolt's against the branch
    /// it lands on. Its own submissions are those made from that branch.
    pub fn forecast_branch(
        &self,
        from: &str,
        branch: &str,
        after: &[u64],
    ) -> Result<Result<Forecasted, SubmitRefusal>> {
        let Some(head) = self.branch_read(from)? else {
            if self.held {
                return Err(crate::Unheld::Branch(from.into()).into());
            }
            return Ok(Err(SubmitRefusal::NoHead(from.into())));
        };
        self.forecast_head(&head, from, branch, after)
    }

    /// The forecast of `head` on the branch as a round reads it, or, where
    /// this sluice reads held, as the host holds it since the host
    /// process's last reading, with nothing fetched: a branch the host
    /// holds no revision of is then [`crate::Unheld`], and a head it lacks
    /// is left out ([`Forecasted::left_out`]). `own` is the work the head is, as its
    /// driver names it: submissions of it are left out, as a submission of
    /// it would withdraw them.
    pub fn forecast_head(
        &self,
        head: &Rev,
        own: &str,
        branch: &str,
        after: &[u64],
    ) -> Result<Result<Forecasted, SubmitRefusal>> {
        let Some(tip) = self.branch_read(branch)? else {
            if self.held {
                return Err(crate::Unheld::Branch(branch.into()).into());
            }
            return Ok(Err(SubmitRefusal::NoBranch));
        };
        if self.rules_in_force(branch, &tip)?.is_none() {
            return Ok(Err(SubmitRefusal::NotManaged));
        }
        Ok(Ok(self.forecast_onto(
            head, own, branch, tip, after, !self.held,
        )?))
    }

    /// The forecast of `head` as a submission of `own` to the branch `view`
    /// is of, formed on the queue a reader's read of it found, with nothing
    /// fetched. `None` where that read names no revision of the branch, or
    /// could not read it, or the host lacks the revision, the head, a
    /// queued submission's work or a combination formed on that revision:
    /// the forecast is then read as a round reads the branch.
    pub fn forecast_read(
        &self,
        view: &BranchView,
        head: &Rev,
        own: &str,
        after: &[u64],
    ) -> Result<Option<Result<Forecasted, SubmitRefusal>>> {
        if view.unread.is_some() {
            return Ok(None);
        }
        let Some(queue) = Queue::from_view(view) else {
            return Ok(None);
        };
        let branch = self.seams.branch;
        if !branch.holds(&queue.tip)? || !branch.holds(head)? || self.lacks(&queue)? {
            return Ok(None);
        }
        if self.rules_in_force(&view.branch, &queue.tip)?.is_none() {
            return Ok(Some(Err(SubmitRefusal::NotManaged)));
        }
        Ok(Some(Ok(self.forecast_on(
            &view.branch,
            &queue,
            head,
            own,
            after,
        )?)))
    }

    /// Whether this host lacks work a forecast on `queue` may form from:
    /// a queued submission's head, or a combination formed on its tip.
    fn lacks(&self, queue: &Queue) -> Result<bool> {
        let branch = self.seams.branch;
        for s in queue.subs.values() {
            if !branch.holds(&s.head)? {
                return Ok(true);
            }
        }
        for c in queue.combinations.iter().filter(|c| c.on == queue.tip) {
            if !branch.holds(&c.revision)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// The forecast on `tip`, the branch's revision as its caller just read
    /// it. Work submitted from another host, or a combination one formed,
    /// that is not on this host is fetched first, as a round fetches it,
    /// where `fetch` lets it: a submit's forecast. `sluice exec`'s, which
    /// reads, fetches nothing
    /// (`sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`,
    /// item 2). A head still lacking is left out, and a combination still
    /// lacking is formed again ([`Sluice::forecast_on`]).
    pub(crate) fn forecast_onto(
        &self,
        head: &Rev,
        own: &str,
        branch: &str,
        tip: Rev,
        after: &[u64],
        fetch: bool,
    ) -> Result<Forecasted> {
        let line = self.read_line(branch)?;
        let queue = Queue::from_line(&line, tip);
        if fetch && self.lacks(&queue)? {
            self.seams.state.fetch_work(branch)?;
        }
        self.forecast_on(branch, &queue, head, own, after)
    }

    /// The forecast of `head`, submitted by `own`, on `queue`, read from
    /// the records or a reader's read of them: the conflicts it would meet,
    /// each named with whom
    /// (`a-conflict-names-what-is-contested-and-every-entry-it-is-contested-with`).
    /// A submission whose head this host lacks is left out, naming the
    /// host it was submitted on, and a round's combination this host lacks
    /// is formed again, the same commit
    /// (`a-candidate-is-its-head-merged-onto-its-revision`).
    fn forecast_on(
        &self,
        branch: &str,
        queue: &Queue,
        head: &Rev,
        own: &str,
        after: &[u64],
    ) -> Result<Forecasted> {
        let tip = queue.tip.clone();
        // The queue as the next step would order it, with the head at the
        // back.
        const PROBE: u64 = u64::MAX;
        let mut entries = Vec::new();
        let mut left_out = Vec::new();
        for (id, s) in &queue.subs {
            if s.state == State::Landing || s.from.worktree == own {
                continue;
            }
            if !self.seams.branch.holds(&s.head)? {
                left_out.push(LeftOut {
                    id: *id,
                    host: s.from.host.clone(),
                });
                continue;
            }
            entries.push(Entry {
                id: *id,
                priority: s.priority,
                after: s.after.clone(),
            });
        }
        entries.push(Entry {
            id: PROBE,
            priority: i64::MIN,
            after: Vec::new(),
        });
        let out = |id: &u64| left_out.iter().any(|l: &LeftOut| l.id == *id);
        let pinned: Vec<Vec<u64>> = queue
            .combinations
            .iter()
            .filter(|c| c.on == tip && c.state.pins())
            .map(|c| c.submissions.iter().copied().filter(|i| !out(i)).collect())
            .collect();
        // A manual branch's submissions whose head no approval the gate
        // counts names wait out of the chain, ahead of nothing; where the
        // approvals cannot be read, each one waits, as the round holds them
        // (design.md D3, D4).
        let awaiting = match self.rules_in_force(branch, &tip)? {
            None => BTreeSet::new(),
            Some(rules) => {
                let queued = || {
                    queue
                        .subs
                        .iter()
                        .map(|(id, s)| (*id, &s.head, s.drive.as_deref(), s.state))
                };
                crate::approvals::awaiting_of(&rules, queued(), self.seams.approvals)
                    .map(|awaiting| awaiting.into_keys().collect())
                    .unwrap_or_else(|_| {
                        queued()
                            .filter(|q| crate::approvals::before_the_gate(q.3))
                            .map(|q| q.0)
                            .collect()
                    })
            }
        };
        let ord = order::order(&entries, &queue.landed, &pinned, &awaiting);
        // Its `after` entries are ahead of it, waiting or not.
        let mut ahead_ids: Vec<u64> = ord.chain.into_iter().filter(|i| *i != PROBE).collect();
        for a in after {
            if !ahead_ids.contains(a) && queue.subs.contains_key(a) && !out(a) {
                ahead_ids.push(*a);
            }
        }

        let mut prev = tip.clone();
        let mut prefix: Vec<u64> = Vec::new();
        let mut ahead: Vec<(u64, Rev)> = Vec::new();
        for id in ahead_ids {
            prefix.push(id);
            // A candidate a round formed on this revision with exactly these
            // submissions is the same merge: taken, not formed again, where
            // this host holds it.
            let formed = queue
                .combinations
                .iter()
                .find(|c| c.on == tip && c.submissions == prefix);
            if let Some(c) = formed {
                if self.seams.branch.holds(&c.revision)? {
                    prev = c.revision.clone();
                    ahead.push((id, prev.clone()));
                    continue;
                }
            }
            // An entry ahead that conflicts itself would leave the chain.
            match self.merged(&prev, &queue.sub(id)?.head)? {
                Some(Formed::Revision(r)) => {
                    prev = r.clone();
                    ahead.push((id, r));
                }
                Some(Formed::Conflict { .. }) | None => {
                    prefix.pop();
                }
            }
        }
        let forecast = match self.seams.branch.form(&prev, head)? {
            Formed::Revision(_) => Forecast::Clear,
            Formed::Conflict { paths } => {
                let work = |id| queue.sub(id).map(|s| (s.head.clone(), s.from.clone()));
                Forecast::Conflict {
                    with: self.contested(&work, &tip, &ahead, head)?,
                    paths,
                }
            }
        };
        Ok(Forecasted {
            head: head.clone(),
            onto: tip,
            ahead: ahead.iter().map(|(id, _)| *id).collect(),
            forecast,
            left_out,
        })
    }

    /// Change a queued submission's `after` or priority, until it is under
    /// test. A number more than one branch holds is refused, naming each,
    /// and nothing is changed
    /// (`a-number-two-branches-hold-names-neither-alone`).
    pub fn amend(
        &self,
        id: u64,
        by: &Requester,
        after: Option<Vec<u64>>,
        priority: Option<i64>,
    ) -> Result<Result<(), AmendRefusal>> {
        self.amend_in(None, id, by, after, priority)
    }

    /// [`Sluice::amend`] of `branch`'s submission `id`, reading `branch`
    /// alone: a branch that holds no such number answers
    /// `NoSuchSubmission(vec![])`, and one that cannot be read names
    /// itself alone.
    pub fn amend_on(
        &self,
        branch: &str,
        id: u64,
        by: &Requester,
        after: Option<Vec<u64>>,
        priority: Option<i64>,
    ) -> Result<Result<(), AmendRefusal>> {
        self.amend_in(Some(branch), id, by, after, priority)
    }

    /// [`Sluice::amend`], on `on` alone where it is named.
    fn amend_in(
        &self,
        on: Option<&str>,
        id: u64,
        by: &Requester,
        after: Option<Vec<u64>>,
        priority: Option<i64>,
    ) -> Result<Result<(), AmendRefusal>> {
        let branch = match self.find(id, on)? {
            Found::On(branch) => branch,
            Found::Unfound(unread) => return Ok(Err(AmendRefusal::NoSuchSubmission(unread))),
            Found::Several(several) => return Ok(Err(AmendRefusal::Several(several))),
        };
        let amend = queue::Amend {
            submission: id,
            by: by.clone(),
            after,
            priority,
            finished: self.only_finished(&branch, id)?,
        };
        let refused = |refusal| match refusal {
            Refusal::Amend(_, why) => Ok(Err(why)),
            other => not_its_own(&branch, &other),
        };
        if let Err(refusal) = self.weigh(&branch, Request::Amend(amend.clone()))? {
            return refused(refusal);
        }
        match self.turn(&branch, |_| Ok(Request::Amend(amend.clone())))? {
            Ok(_) => Ok(Ok(())),
            Err(refusal) => refused(refusal),
        }
    }

    /// Withdraw a submission, by its submitter, its planner or the operator
    /// (`an-entry-leaves-only-by-landing-withdrawal-or-a-bound-the-policy-states`).
    /// A number more than one branch holds is refused, naming each, and
    /// nothing is withdrawn.
    pub fn withdraw(&self, id: u64, by: &Requester) -> Result<Result<Withdrew, WithdrawRefusal>> {
        self.withdraw_in(None, id, by)
    }

    /// [`Sluice::withdraw`] of `branch`'s submission `id`, reading
    /// `branch` alone, as [`Sluice::amend_on`] reads it.
    pub fn withdraw_on(
        &self,
        branch: &str,
        id: u64,
        by: &Requester,
    ) -> Result<Result<Withdrew, WithdrawRefusal>> {
        self.withdraw_in(Some(branch), id, by)
    }

    /// [`Sluice::withdraw`], on `on` alone where it is named.
    fn withdraw_in(
        &self,
        on: Option<&str>,
        id: u64,
        by: &Requester,
    ) -> Result<Result<Withdrew, WithdrawRefusal>> {
        let branch = match self.find(id, on)? {
            Found::On(branch) => branch,
            Found::Unfound(unread) => return Ok(Err(WithdrawRefusal::NoSuchSubmission(unread))),
            Found::Several(several) => return Ok(Err(WithdrawRefusal::Several(several))),
        };
        let withdraw = queue::Withdraw {
            submission: id,
            by: by.clone(),
            finished: self.only_finished(&branch, id)?,
        };
        // Withdrawn or landed is final: answered from the records, with no
        // lock taken and nothing written. One withdrawn already was asked
        // for before, so asking again changes nothing.
        let mut turned = self.weigh(&branch, Request::Withdraw(withdraw.clone()))?;
        let changes = turned.as_ref().is_ok_and(|t| !t.changes.is_empty());
        if changes {
            turned = self.turn(&branch, |_| Ok(Request::Withdraw(withdraw.clone())))?;
        }
        match turned {
            Ok(_) => self.withdrew(&branch, id, changes),
            Err(Refusal::Withdraw(_, why)) => Ok(Err(why)),
            Err(other) => not_its_own(&branch, &other),
        }
    }

    /// What became of a withdrawal of `id` that stands, asked for `now` or
    /// before.
    fn withdrew(
        &self,
        branch: &str,
        id: u64,
        now: bool,
    ) -> Result<Result<Withdrew, WithdrawRefusal>> {
        let line = self.read_line(branch)?;
        let state = match line.subs.get(&id) {
            Some(live) => Some(live.state),
            None => self.finished_sub(branch, id)?.map(|s| s.state),
        };
        let lead = line.doc.lead.filter(|lead| *lead != self.peer.name);
        Ok(match state {
            Some(State::Withdrawn) if now => Ok(Withdrew::Now),
            Some(State::Withdrawn) => Ok(Withdrew::Already),
            // It landed since it was asked for.
            Some(state) if state.is_final() => Err(WithdrawRefusal::Final(state)),
            Some(state) => Ok(Withdrew::Asked {
                branch: branch.into(),
                state,
                lead,
            }),
            None => Err(WithdrawRefusal::NoSuchSubmission(Vec::new())),
        })
    }

    /// A submission as last written, read with no step running, from the
    /// branches that read: none where no branch read holds the number, or
    /// where more than one does, since such a number names none of them
    /// alone (`a-number-two-branches-hold-names-neither-alone`).
    pub fn state(&self, id: u64) -> Result<Option<Submission>> {
        self.state_in(None, id)
    }

    /// [`Sluice::state`] of `branch`'s submission `id`, reading `branch`
    /// alone, whatever other branch holds the number.
    pub fn state_on(&self, branch: &str, id: u64) -> Result<Option<Submission>> {
        self.state_in(Some(branch), id)
    }

    /// [`Sluice::state`], on `on` alone where it is named.
    fn state_in(&self, on: Option<&str>, id: u64) -> Result<Option<Submission>> {
        let Found::On(branch) = self.find(id, on)? else {
            return Ok(None);
        };
        self.held_on(&branch, id)
    }

    /// Submission `id` as `branch`'s records hold it, live or finished.
    fn held_on(&self, branch: &str, id: u64) -> Result<Option<Submission>> {
        let Some(mut found) = self.reach(branch, id)? else {
            return Ok(None);
        };
        if !found.state.is_out() {
            let line = self.read_line(branch)?;
            let at = match self.seams.branch.held(branch)? {
                Some(at) => Some(at),
                None => line.doc.base.clone(),
            };
            // A policy that cannot be read says nothing of its waits.
            let rules = at.and_then(|at| self.rules_in_force(branch, &at).ok().flatten());
            self.show_waits(&line, rules.as_ref(), [&mut found]);
        }
        self.explain(branch, &mut found);
        // Where the run that a flaky failure contradicts keeps its output is
        // on that run's own record.
        if found.failed.iter().any(|f| f.flaky.is_some()) {
            let line = self.read_line(branch)?;
            for f in &mut found.failed {
                let Some(k) = &mut f.flaky else { continue };
                k.other.log = self.kept_log(&line, None, &f.task, &k.other)?;
            }
        }
        Ok(Some(found))
    }

    /// Say of each of `subs`, live submissions of `line`, what it waits for
    /// that no event of the branch says: an approval, the end of its branch's
    /// own submission to its base, or the hold that a passed one lands after.
    pub(crate) fn show_waits<'s>(
        &self,
        line: &Line,
        rules: Option<&crate::Rules>,
        subs: impl IntoIterator<Item = &'s mut Submission>,
    ) {
        let Some(rules) = rules else {
            return;
        };
        let live = line.subs.values();
        let mut waiting: BTreeSet<u64> =
            match crate::approvals::awaiting_approval(rules, live, self.seams.approvals) {
                Ok(awaiting) => awaiting.into_keys().collect(),
                // None that is not read counts, so each waits.
                Err(_) => line.subs.keys().copied().collect(),
            };
        if let Some(base) = crate::takes::followed(&line.doc, Some(rules)) {
            let takes = crate::takes::open_takes(line, &base);
            let all = !takes.is_empty() && self.takes_wait(&line.branch, &base);
            let waits = |take: &&crate::takes::OpenTake| all || take.state == State::Waiting;
            waiting.extend(takes.iter().filter(waits).map(|take| take.id));
        }
        let ready = landing::ready(line, rules, &line.chain(), &self.now());
        let (held_back, held) = match ready {
            Ready::Waits { submissions, held } => (submissions, Some(held)),
            _ => (Vec::new(), None),
        };
        for s in subs {
            if s.state == State::Queued && waiting.contains(&s.id) {
                s.state = State::Waiting;
            }
            s.held = held.clone().filter(|_| held_back.contains(&s.id));
        }
    }

    /// Submission `id` as `sluice wait <n>` and `sluice status <n>` look it
    /// up: as last written.
    /// Every branch is read. A branch that cannot be read is passed by
    /// where one branch read holds the number; named, with the words it
    /// was refused with, where none does
    /// (`a-branch-that-cannot-be-read-is-refused-alone`); and named beside
    /// the branches that hold it where more than one does, since such a
    /// number names none of them alone
    /// (`a-number-two-branches-hold-names-neither-alone`).
    pub fn lookup(&self, id: u64) -> Result<Lookup> {
        self.lookup_in(None, id)
    }

    /// [`Sluice::lookup`] of `branch`'s submission `id`, reading `branch`
    /// alone: one that holds no such number answers `Unfound(vec![])`, and one that cannot be read is named
    /// alone, so no other branch is ever named.
    pub fn lookup_on(&self, branch: &str, id: u64) -> Result<Lookup> {
        self.lookup_in(Some(branch), id)
    }

    /// [`Sluice::lookup`], on `on` alone where it is named.
    fn lookup_in(&self, on: Option<&str>, id: u64) -> Result<Lookup> {
        Ok(match self.find(id, on)? {
            Found::On(branch) => match self.held_on(&branch, id)? {
                Some(s) => Lookup::Found(s),
                None => Lookup::Unfound(Vec::new()),
            },
            Found::Unfound(unread) => Lookup::Unfound(unread),
            Found::Several(several) => Lookup::Several(several),
        })
    }

    /// The commit submission `id`'s work is on its branch as, if it is: its
    /// record's `landed_as` once it landed; or, while the records hold the
    /// landing that lands it, its commit there once the branch is at the
    /// landing's revision or past it, as a round confirms a landing
    /// (`a-landing-stands-once-the-branch-holds-its-work`). None where the
    /// number is on no branch read, or on more than one, since it then names
    /// none of them alone. Read with no step running; it writes nothing.
    pub fn landed_as(&self, id: u64) -> Result<Option<Rev>> {
        self.landed_as_in(None, id)
    }

    /// [`Sluice::landed_as`] of `branch`'s submission `id`, reading
    /// `branch` alone.
    pub fn landed_as_on(&self, branch: &str, id: u64) -> Result<Option<Rev>> {
        self.landed_as_in(Some(branch), id)
    }

    /// [`Sluice::landed_as`], on `on` alone where it is named.
    fn landed_as_in(&self, on: Option<&str>, id: u64) -> Result<Option<Rev>> {
        let Found::On(branch) = self.find(id, on)? else {
            return Ok(None);
        };
        let line = self.read_line(&branch)?;
        let Some(sub) = line.subs.get(&id) else {
            let finished = self.finished_sub(&branch, id)?;
            return Ok(finished
                .filter(|s| s.state == State::Landed)
                .and_then(|s| s.landed_as));
        };
        if sub.state == State::Landed {
            return Ok(sub.landed_as.clone());
        }
        let Some(intent) = &line.doc.landing else {
            return Ok(None);
        };
        let Some(commit) = intent.commits.iter().find(|c| c.id == id) else {
            return Ok(None);
        };
        let moved = match self.seams.branch.held(&branch)? {
            Some(at) => at == intent.to || self.seams.branch.contains(&at, &intent.to)?,
            None => false,
        };
        Ok(moved.then(|| commit.commit.clone()))
    }

    /// Submission `id` of `branch` when it is among the finished records
    /// alone, which nothing changes again.
    fn only_finished(&self, branch: &str, id: u64) -> Result<Option<Submission>> {
        let line = self.read_line(branch)?;
        if line.subs.contains_key(&id) || !line.finished.contains_key(&id) {
            return Ok(None);
        }
        self.finished_sub(branch, id)
    }

    /// A submission moved to the finished records, read by its branch
    /// and number.
    pub(crate) fn finished_sub(&self, branch: &str, id: u64) -> Result<Option<Submission>> {
        match self
            .seams
            .state
            .read_finished(branch, &crate::records::finished_name(id))?
        {
            None => Ok(None),
            Some(bytes) => Ok(Some(serde_json::from_slice(&bytes).with_context(|| {
                format!("reading {branch}'s finished submission {id}")
            })?)),
        }
    }

    /// The latest submission from each of `worktrees` the branch has had,
    /// live or finished, from one read of its live records and one file
    /// each for those whose latest is finished.
    pub fn latest_of(
        &self,
        branch: &str,
        worktrees: &[String],
    ) -> Result<BTreeMap<String, Submission>> {
        let line = self.read_line(branch)?;
        let mut out = BTreeMap::new();
        for w in worktrees {
            let live = line.subs.values().rfind(|s| &s.from.worktree == w);
            let finished = line
                .finished
                .values()
                .filter(|f| &f.worktree == w)
                .map(|f| f.id)
                .max();
            let latest = match (live, finished) {
                (Some(s), Some(f)) if f > s.id => self.finished_sub(branch, f)?,
                (Some(s), _) => Some(s.clone()),
                (None, Some(f)) => self.finished_sub(branch, f)?,
                (None, None) => None,
            };
            if let Some(s) = latest {
                out.insert(w.clone(), s);
            }
        }
        Ok(out)
    }

    /// The submission before `sub` from its worktree on its branch, live or
    /// finished, from one read of the live records and one file at most.
    pub fn before(&self, sub: &Submission) -> Result<Option<Submission>> {
        let line = self.read_line(&sub.branch)?;
        let ours = |id: u64, worktree: &str| id < sub.id && worktree == sub.from.worktree;
        let live = line.subs.values().rfind(|s| ours(s.id, &s.from.worktree));
        let finished = line.finished.values();
        let finished = finished.filter(|f| ours(f.id, &f.worktree)).map(|f| f.id);
        match (live, finished.max()) {
            (Some(s), f) if f.is_none_or(|f| f < s.id) => Ok(Some(s.clone())),
            (_, Some(f)) => self.finished_sub(&sub.branch, f),
            (_, None) => Ok(None),
        }
    }

    /// Every submission the branch has had, live and finished, in order:
    /// its history, for a reader that asks for it. A file among the
    /// finished records that is no finished submission's, such as one an
    /// earlier sluice left, is no part of it.
    pub fn history(&self, branch: &str) -> Result<Vec<Submission>> {
        let mut all = self.read_line(branch)?.subs;
        for (name, bytes) in self.seams.state.read_all_finished(branch)? {
            if crate::records::finished_id(&name).is_none() {
                continue;
            }
            let s: Submission = serde_json::from_slice(&bytes)
                .with_context(|| format!("reading {branch}'s finished {name}"))?;
            all.entry(s.id).or_insert(s);
        }
        Ok(all.into_values().collect())
    }

    /// [`Sluice::history`], with what the results say of each check that a
    /// submission failed, as `sluice status <n>` says it.
    pub fn explained_history(&self, branch: &str) -> Result<Vec<Submission>> {
        let mut all = self.history(branch)?;
        for sub in all.iter_mut().filter(|s| !s.failed.is_empty()) {
            self.explain(branch, sub);
        }
        Ok(all)
    }

    /// Whether sluice guards `branch` at its revision `at`: the policy read
    /// from that revision names it. An update to it by anything but sluice
    /// is refused (`the-protection-refuses-a-change-of-a-guarded-refs-value`).
    pub fn protects(&self, branch: &str, at: &Rev) -> Result<bool> {
        Ok(self.rules_in_force(branch, at)?.is_some())
    }

    /// The kind of `[branches]` table by which sluice guards `branch` at its
    /// revision `at`, as [`Sluice::protects`] reads it; `None` where none does.
    pub fn guarded_by(&self, branch: &str, at: &Rev) -> Result<Option<GuardedBy>> {
        if !self.protects(branch, at)? {
            return Ok(None);
        }
        let Some(policy) = self.policy_of(branch, at)? else {
            return Ok(None);
        };
        Ok(policy
            .table_for(branch)?
            .map(|i| match policy.branches[i].0 == branch {
                true => GuardedBy::Name,
                false => GuardedBy::Pattern,
            }))
    }

    /// The branch that the policy at `at`, a revision of `branch`, names, and
    /// that `branch` is where names are joined as `spelling` joins them.
    pub fn named_by_policy(
        &self,
        branch: &str,
        at: &Rev,
        spelling: Spelling,
    ) -> Result<Option<String>> {
        let policy = self.policy_of(branch, at)?;
        Ok(policy.and_then(|p| p.spelled(branch, spelling)))
    }

    /// Why a submit does not take `branch`, a branch's name in another
    /// spelling than the one that this host holds it under: its queue is that
    /// name's, and one branch has one.
    fn misspelled(&self, branch: &str) -> Result<Option<SubmitRefusal>> {
        let there = self.seams.branch.spelled(branch)?;
        Ok(there.map(|there| {
            SubmitRefusal::Unfit(format!(
                "{branch} is {there} on this host, whose file system joins the two names: name it \
                 {there}"
            ))
        }))
    }

    /// The submissions that still need `branch`: in a chain, or landing.
    /// Its deletion is refused while there are any. Read from the records
    /// as the host holds them, with no fetch, since the protection that
    /// asks fetches nothing to judge a write.
    pub fn needing(&self, branch: &str) -> Result<Vec<u64>> {
        Ok(Line::load(branch, self.seams.state.read_held(branch)?)?
            .subs
            .values()
            .filter(|s| !s.state.is_out())
            .map(|s| s.id)
            .collect())
    }

    /// Report an update to `branch` that protection refused on this host:
    /// logged once for each cause while it stands, `by` the host process's
    /// words of what wrote and which rule refused it, and counted in the branch's document after
    /// (`a-refused-write-is-logged-once-per-cause-and-counted-in-the-live-records`).
    /// The caller holds the branch's lock.
    pub fn record_protected(
        &self,
        branch: &str,
        from: &Rev,
        to: Option<&Rev>,
        by: &str,
    ) -> Result<()> {
        let now = self.now();
        let reference = format!("refs/heads/{branch}");
        self.update(branch, |l| {
            let write = Protected {
                reference: reference.clone(),
                by: by.into(),
                from: from.clone(),
                to: to.cloned(),
            };
            self.settle(l, &now, Request::Protected(write))?;
            Ok(())
        })
    }

    /// Whether `branch`'s records hold a submission not out, a combination
    /// under test, a check asked for that a machine may take, a merged commit
    /// where the branch's own list has yet to be asked for, a checkout to
    /// release, one a round left untried among them, an outcome that nobody
    /// was handed, an act with no recorded end, or a landing of the base it
    /// follows to take in, the question `sluice run` asks
    /// of each branch on every pass, read from the records alone: no
    /// revision of the branch, and no policy but, for the list, the one at the
    /// revision the records last saw, which is read once. So a branch with
    /// nothing in play costs its pass the records' read. A run goes on after
    /// its queue has emptied, and is read, or dropped as obsolete, at the
    /// driver's next pass.
    pub fn in_play(&self, branch: &str) -> Result<bool> {
        let line = self.held_line(branch)?;
        // A landing that the forge refused has its rounds a minute apart, and
        // they tell what is owed too.
        let landing = line.doc.landing.as_ref();
        let tells = !landing.is_some_and(|l| l.refused.is_some()) && {
            let owed = self.undelivered(&line);
            owed.iter().any(|o| !self.delivery_waits(&line, o))
        };
        Ok(tells || self.has_acts(&line)?)
    }

    /// Whether anything of [`Sluice::in_play`] is there beside the outcomes
    /// that this host is to tell, which needs no lead and no remote.
    pub(crate) fn has_acts(&self, line: &Line) -> Result<bool> {
        let branch = line.branch.as_str();
        // A landing of its base that it lacks is taken in by its next round
        // (`sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`).
        if matches!(self.owed_take(line), Ok(Some(_))) {
            return Ok(true);
        }
        // A landing the forge refused holds the branch: nothing of it
        // is in play but its places to release, and its rounds, which
        // push it again, come at the pace of a branch with nothing in
        // play ([`Sluice::holds_refused_landing`]).
        if line
            .doc
            .landing
            .as_ref()
            .is_some_and(|l| l.refused.is_some())
        {
            let asked = line.doc.asked.iter().any(|a| a.at_work());
            return Ok(asked || self.left_in_play(line)?);
        }
        // What is owed waits for no other work.
        let leads = line.doc.lead.as_deref() == Some(self.peer.name.as_str());
        let for_a_drive = || {
            let owed = self.undelivered_as(line, true);
            owed.iter().any(|o| o.drive.is_some())
        };
        // No act is left to make on a branch that is gone.
        let acts = || -> Result<bool> {
            Ok(!line.doc.open_acts.is_empty() && self.seams.branch.held(branch)?.is_some())
        };
        if (leads && acts()?) || (!leads && for_a_drive()) {
            return Ok(true);
        }
        Ok(line.subs.values().any(|s| !s.state.is_out())
            || line.doc.asked.iter().any(|a| a.at_work())
            || self.owes_list(line)
            || line.doc.candidates.iter().any(|c| c.state.under_test())
            || self.left_in_play(line)?)
    }

    /// Whether `branch` holds a landing the forge refused, read from the
    /// records alone, as [`Sluice::in_play`] reads them: work whose rounds
    /// push it again once a minute at most, the pace of a branch with
    /// nothing in play
    /// (`rounds-alone-push-a-held-landing-once-a-minute-at-most`).
    pub fn holds_refused_landing(&self, branch: &str) -> Result<bool> {
        let line = Line::load(branch, self.seams.state.read_held(branch)?)?;
        Ok(line
            .doc
            .landing
            .as_ref()
            .is_some_and(|l| l.refused.is_some()))
    }

    /// A branch's queue as last written, at the revision its records last
    /// saw, as the overview reads it: a remote branch is not fetched for a
    /// read. Only a branch whose records have seen no revision yet is read
    /// from the branch itself.
    ///
    /// Its policy at the branch's revision as this host holds it, so a
    /// policy mended outside sluice is read whole with no round run, and
    /// one refused there names that revision; at the revision its records
    /// last saw only where the host holds none. Nothing is fetched for it
    /// and nothing written.
    ///
    /// A branch removed is read from its records as any other, and said to
    /// be gone: by that read where it was made, and otherwise by the
    /// revision the host holds of it, with no fetch
    /// (`sluice-removes-a-branch-only-once-its-work-landed-elsewhere`).
    pub fn status(&self, branch: &str) -> Result<Status> {
        let own = self.seams.state.own(branch)?;
        let snapshot = self.state_read(branch)?;
        let found = snapshot.version > 0 || !snapshot.files.is_empty();
        let kept_out = kept_out(&Line::read_log(&snapshot)?);
        let line = Line::load(branch, snapshot)?.with_own(own);
        // The revision this host holds of the branch, read with no fetch,
        // once the branch is read where its records have seen no revision:
        // what says it gone and what its policy is read at.
        let (at, held, gone) = match &line.doc.base {
            Some(base) => {
                let held = self.seams.branch.held(branch)?;
                let gone = held.is_none();
                (Some(base.clone()), held, gone)
            }
            None => {
                let read = self.branch_read(branch)?;
                let gone = read.is_none();
                let last = read.or_else(|| line.doc.named.deleted_at.clone());
                (last, self.seams.branch.held(branch)?, gone)
            }
        };
        let recorded = found || (gone && self.seams.state.branches()?.iter().any(|b| b == branch));
        let policy = match held.or_else(|| at.clone()) {
            Some(rev) => self.policy_of(branch, &rev)?,
            None => None,
        };
        let rules = match &policy {
            Some(p) => p.rules_for(branch)?.cloned(),
            None => None,
        };
        let parallel = rules.as_ref().map(|r| r.parallel);
        // The branch's own faults first: nobody is blamed for one, and work
        // that mends it lands.
        let faults = policy.iter().flat_map(unread_keys);
        let says = |e: GateEntry| {
            format!(
                "{}; work that {} lands",
                branch_lacks(branch, &e),
                mended_by(&e)
            )
        };
        let mut warnings: Vec<String> = faults.map(says).collect();
        // A check that the branch's own lists leave nowhere to run.
        if let (Some(policy), Some(rules)) = (&policy, &rules) {
            let under_test = line.doc.candidates.iter().filter(|c| c.state.under_test());
            let mut checks: Vec<String> = Vec::new();
            for c in under_test {
                let open = c.runs.iter().filter(|r| r.state == RunState::Open);
                checks.extend(open.flat_map(|r| placed_checks(c, r, rules)));
            }
            warnings.extend(crate::settings::left_no_place(branch, policy, &checks));
        }
        let lands = rules.as_ref().filter(|_| !gone);
        warnings.extend(lands.and_then(|r| self.never_approved(branch, r)));
        warnings.extend(policy.map(|p| p.warnings).unwrap_or_default());
        warnings.extend(kept_out.iter().map(|t| kept_out_warning(branch, t)));
        warnings.extend(self.take_waits(&line, rules.as_ref()));
        let mut untrusted = None;
        if line.subs.values().any(|s| !s.state.is_out()) {
            let read = self.untrusted_on(&line);
            untrusted = read.as_ref().ok().cloned().flatten();
            warnings.extend(untrusted_words(branch, read));
        }
        let refused = self
            .refusal(branch)?
            .filter(|r| r.ended.is_none())
            .and_then(|r| {
                let latest = r.latest()?.clone();
                Some(Refused {
                    remote: r.remote,
                    asked: latest.asked,
                    said: latest.said,
                    since: r.since,
                    rounds: r.rounds,
                })
            });
        let intake_refused = self
            .intake_refusal(branch)?
            .filter(|r| r.ended.is_none())
            .and_then(|r| {
                let latest = r.latest()?.clone();
                Some(Refused {
                    remote: r.remote,
                    asked: latest.asked,
                    said: latest.said,
                    since: r.since,
                    rounds: r.rounds,
                })
            });
        let refused_writes =
            crate::refused_writes::standing(&line.doc.refused_writes, || self.now());
        let on_remote =
            !refused_writes.is_empty() && self.seams.branch.copy(branch)? != HostCopy::Itself;
        // The approvals read as a round reads them; where they cannot be,
        // every queued submission waits with none counted, as the round
        // holds them.
        let (awaiting, approvals_unread) = match &rules {
            Some(r) => match crate::approvals::awaiting_approval(
                r,
                line.subs.values(),
                self.seams.approvals,
            ) {
                Ok(awaiting) => (awaiting, None),
                Err(why) => {
                    let queued = line
                        .subs
                        .values()
                        .filter(|s| crate::approvals::before_the_gate(s.state))
                        .map(|s| (s.id, Vec::new()))
                        .collect();
                    (queued, Some(why))
                }
            },
            None => (BTreeMap::new(), None),
        };
        let awaiting_approval = awaiting
            .iter()
            .filter_map(|(id, by)| line.subs.get(id).map(|s| (s, by)))
            .map(|(s, by)| AwaitingApproval {
                submission: s.id,
                artifact: s.head.clone(),
                approvers: rules
                    .as_ref()
                    .map(|r| r.approvers.clone())
                    .unwrap_or_default(),
                approvals: rules.as_ref().map_or(1, |r| r.approvals),
                approved_by: by.clone(),
            })
            .collect();
        let held: BTreeSet<u64> = awaiting.keys().copied().collect();
        let chain = line.order(at.as_ref(), true, &held).chain;
        let remote = self.seams.branch.remote(branch)?;
        let mut failed_releases = line.doc.failed_releases.clone();
        if remote.is_none() {
            // Every checkout of the branch is this host's.
            failed_releases.iter_mut().for_each(|f| f.host = None);
        }
        let home = Some(crate::overview::HomeView::of(remote));
        let quarantine = rules
            .as_ref()
            .filter(|r| r.quarantine)
            .map(|_| self.quarantine_view());
        let follows = match gone {
            true => None,
            false => crate::takes::followed(&line.doc, rules.as_ref()),
        };
        let waits_for_head = self.waits_for_head(&line)?;
        let after_merge = self.after_merge(&line, rules.as_ref())?;
        let mut submissions: Vec<Submission> = line.subs.values().cloned().collect();
        self.show_waits(&line, rules.as_ref(), &mut submissions);
        for sub in submissions.iter_mut().filter(|s| !s.failed.is_empty()) {
            self.explain(branch, sub);
        }
        let mut line = line;
        line.own = self.seams.state.own(branch)?;
        held::forget_moot(&mut line);
        Ok(Status {
            after_merge,
            quarantine,
            follows,
            awaiting_approval,
            approvals_unread,
            home,
            waits_for_head,
            untrusted,
            branch: branch.into(),
            at,
            gone,
            recorded,
            testing: line
                .doc
                .candidates
                .iter()
                .filter(|c| c.state.under_test())
                .count(),
            window: rules
                .as_ref()
                .map_or(line.doc.window, |r| line.window(r.parallel)),
            parallel,
            held: line.doc.held.clone(),
            key_held: line.doc.key_held.clone().map(|mut hold| {
                let queued = |id: &u64| line.subs.get(id).is_some_and(|s| !s.state.is_out());
                hold.ids.retain(queued);
                hold
            }),
            gate_held: line.doc.gate_held.clone(),
            start_failures: crate::start_failures::views(&line.doc, &self.now()),
            landing_refused: line
                .doc
                .landing
                .as_ref()
                .and_then(|l| Some((l.ids.clone(), l.refused.clone()?))),
            copy: line.doc.copies.get(&self.peer.name).cloned(),
            finished: line.finished.len(),
            named: line
                .finished
                .values()
                .map(|f| (f.id, f.name().to_string()))
                .collect(),
            failed_releases,
            refused_writes,
            on_remote,
            chain,
            submissions,
            warnings,
            stale: self.seams.state.stale(branch).map(|r| r.remote),
            waits: self.seams.state.waits(branch)?,
            store_refused: line.own.refused,
            pushes_unanswered: line.own.unanswered,
            refused,
            intake_refused,
        })
    }
}

impl Sluice<'_> {
    /// Each live submission of `line` from another host whose head this
    /// host lacks, and which no combination holds, with that host.
    fn waits_for_head(&self, line: &Line) -> Result<BTreeMap<u64, String>> {
        let formed: BTreeSet<u64> = line
            .doc
            .candidates
            .iter()
            .flat_map(|c| c.submissions.iter().copied())
            .collect();
        let mut waits = BTreeMap::new();
        for s in line.subs.values() {
            let Some(host) = s.from.host.as_deref() else {
                continue;
            };
            if s.state.is_out() || host == self.peer.name || formed.contains(&s.id) {
                continue;
            }
            if !self.seams.branch.holds(&s.head)? {
                waits.insert(s.id, host.to_string());
            }
        }
        Ok(waits)
    }
}

/// The words of `read`, what `branch` lacks to trust this computer, one that
/// could not be read among them.
fn untrusted_words(branch: &str, read: Result<Option<Untrusted>>) -> Option<String> {
    match read {
        Ok(untrusted) => untrusted.map(|u| u.words()),
        Err(e) => Some(format!(
            "whether {branch} trusts this computer could not be read: {e:#}"
        )),
    }
}

/// A branch whose records could not be read, in the reader's words,
/// whole: a lookup passes it by, and a collection reads the other branches
/// still (`a-branch-that-cannot-be-read-is-refused-alone`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unread {
    pub branch: String,
    pub error: String,
}

/// A number more than one branch holds: it names none of them alone, so a
/// lookup by it is refused naming each
/// (`a-number-two-branches-hold-names-neither-alone`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Several {
    /// Each branch that holds the number, in the records' order.
    pub branches: Vec<String>,
    /// Each branch that could not be read, with its words.
    pub unread: Vec<Unread>,
}

impl Unread {
    /// `branch`, refused with `e`, worded as the overview words a branch
    /// it could not read.
    pub fn of(branch: &str, e: &anyhow::Error) -> Unread {
        Unread {
            branch: branch.into(),
            error: format!("{e:#}"),
        }
    }
}

/// The required checks the latest run of each system said its task runner
/// keeps out of CI, so never runs.
pub fn kept_out(log: &[crate::records::LogLine]) -> Vec<String> {
    let mut seen: BTreeMap<Option<String>, Vec<String>> = BTreeMap::new();
    for l in log {
        if let Event::Detail {
            system, kept_out, ..
        } = &l.event
        {
            seen.insert(system.clone(), kept_out.clone());
        }
    }
    let mut all: Vec<String> = seen.into_values().flatten().collect();
    all.sort();
    all.dedup();
    all
}

/// What `sluice status` and a waiting `submit` say of a check `kept_out`
/// names.
pub fn kept_out_warning(branch: &str, task: &str) -> String {
    format!(
        "{branch} requires {task}, which its task runner keeps out of CI, so it is never run: \
         {branch} cannot pass while it is required"
    )
}

/// A blame or a conflict that a submit from its worktree withdrew: its
/// reader acted on it by submitting again, which confirms it (5, 67).
struct ActedOn {
    id: u64,
    /// Its key as sluice prints it, `<id>:<outcome>`.
    key: String,
    /// Its reader's work, the worktree's branch.
    reader: String,
    /// The drive whose store holds its delivery.
    drive: String,
}

impl Sluice<'_> {
    /// Commit, in the store of `withdrawn`'s drive and under its hold, its
    /// reader's confirmation of the blame or conflict a submit on `branch`
    /// withdrew, with weir's `confirm`, and say it on the host's log naming
    /// `resubmission` as who confirmed; one at or before the reader's
    /// position adds nothing. A commit that fails is said there and leaves
    /// the outcome owed (`sluices-outcomes-are-events-of-its-store`).
    fn confirm_resubmitted(&self, branch: &str, withdrawn: &ActedOn) {
        let deliveries = self.seams.deliveries;
        let repository = self.peer.repository.as_str();
        let _hold = deliveries.hold(&withdrawn.drive);
        let store = DriveStore::new(deliveries, &withdrawn.drive);
        let key = format!("{repository}:{branch}:{}", withdrawn.key);
        let reader = StoreReader::of(repository, &withdrawn.reader).to_string();
        let now = self.now();
        let confirmed = store.events().and_then(|events| {
            match weir_delivery::confirm(&events, &key, &reader, &now)
                .map_err(|refused| anyhow!("weir refuses its confirmation: {refused}"))?
            {
                weir_delivery::Confirmed::Add(add) => store.commit(&add).map(|()| true),
                weir_delivery::Confirmed::AlreadyConfirmed(_) => Ok(false),
            }
        });
        match confirmed {
            Ok(true) => deliveries.say(&confirmed_line(
                repository,
                branch,
                withdrawn.id,
                &withdrawn.key,
                &withdrawn.reader,
                "resubmission",
            )),
            Ok(false) => {}
            Err(e) => deliveries.say(&format!(
                "{repository}: {branch} #{} {}: the resubmission's confirmation for {} is not \
                 recorded in {}, so it stays owed: {e:#}",
                withdrawn.id,
                withdrawn.key,
                withdrawn.reader,
                store_name(&withdrawn.drive)
            )),
        }
    }
}

/// Each head of `req` refused, since the branch kept moving.
fn kept_moving(req: &GroupRequest) -> Vec<(String, SubmitRefusal)> {
    req.heads
        .iter()
        .map(|h| (h.name().to_string(), SubmitRefusal::KeptMoving))
        .collect()
}

/// Each head of `submit` as the queue answers it, taken or given back, by
/// its number in `ids`: those ahead of it in the order that a round takes
/// the queue in, as status reads it, and how its worktree's own head differs.
fn answers(line: &Line, submit: &queue::Submit, ids: &[u64]) -> Vec<Accepted> {
    let chain = line
        .order(line.doc.base.as_ref(), true, &BTreeSet::new())
        .chain;
    submit
        .heads
        .iter()
        .zip(ids)
        .map(|(head, id)| Accepted {
            id: *id,
            submission_id: line.id_of(*id),
            head: head.submitted.head.clone(),
            ahead: order::ahead_of(*id, &chain, |i| line.subs.get(&i)),
            withdrew: Vec::new(),
            warnings: Vec::new(),
            copy: head.submitted.copy.clone(),
            already_submitted: false,
        })
        .collect()
}

/// The entries `ids`, given back to a submit that is delivered again, the
/// first with the act's `warning`.
fn given(
    line: &Line,
    submit: &queue::Submit,
    ids: &[u64],
    mut warning: Option<String>,
) -> Vec<Accepted> {
    answers(line, submit, ids)
        .into_iter()
        .map(|a| Accepted {
            already_submitted: true,
            warnings: warning.take().into_iter().collect(),
            ..a
        })
        .collect()
}

/// The heads that a submit took, each with the earlier submissions of its
/// work: those that `changes` withdrew, which come after the heads where this
/// host leads, and those that wait still, which the branch's lead withdraws.
fn taken(line: &Line, submit: &queue::Submit, changes: &[Change]) -> Vec<Accepted> {
    let heads = changes.iter().filter_map(|change| match change {
        Change::Submitted(new) => Some((new.submission, Vec::new())),
        _ => None,
    });
    let mut each: Vec<(u64, Vec<u64>)> = heads.collect();
    let work = |id: u64| line.subs.get(&id).map(|s| s.from.worktree.as_str());
    for change in changes {
        let Change::Withdrawn { submission, .. } = change else {
            continue;
        };
        let same = each
            .iter()
            .position(|(id, _)| work(*id) == work(*submission));
        if let Some((_, withdrew)) = same.and_then(|at| each.get_mut(at)) {
            withdrew.push(*submission);
        }
    }
    let ids: Vec<u64> = each.iter().map(|(id, _)| *id).collect();
    for (id, withdrew) in &mut each {
        withdrew.extend(earlier(line, *id));
    }
    let leaves = |id: &u64| each.iter().any(|(_, withdrew)| withdrew.contains(id));
    let mut accepted = answers(line, submit, &ids);
    for a in &mut accepted {
        a.ahead.retain(|id| !leaves(id));
    }
    let withdrew = each.into_iter().map(|(_, withdrew)| withdrew);
    accepted
        .into_iter()
        .zip(withdrew)
        .map(|(a, withdrew)| Accepted { withdrew, ..a })
        .collect()
}

impl Sluice<'_> {
    /// The repository's list as a status shows it: each test on it, read
    /// through the list; each found flaky that waits for an approval of its
    /// quarantine under the list's manual gate, read through the approvals
    /// as a round reads them, so one whose entry an approval the gate counts
    /// names waits for the next round alone, and every one waits where they
    /// cannot be read; and whether the list has a gate.
    pub fn quarantine_view(&self) -> QuarantineView {
        let (gate, default_branch) = self.list_gate();
        let mut view = QuarantineView {
            gate: gate.is_some(),
            default_branch,
            ..QuarantineView::default()
        };
        match self.seams.quarantine.list() {
            Ok(rows) => view.tests = rows,
            Err(e) => {
                view.unread = Some(format!("{e:#}"));
                return view;
            }
        }
        let Some(gate) = gate.filter(|g| g.policy == crate::policy::Promotion::Manual) else {
            return view;
        };
        let repository = self.seams.quarantine.repository();
        let drive = self.seams.quarantine.drive().ok();
        for row in view
            .tests
            .iter()
            .filter(|r| r.state == sluice_seams::QuarantineState::Flaky)
        {
            let entry = crate::quarantine::entry(&repository, &row.task, &row.test);
            let approved = drive.as_deref().is_some_and(|drive| {
                self.seams
                    .approvals
                    .approvals(drive, &entry)
                    .is_ok_and(|by| {
                        by.iter().any(|a| {
                            gate.approvers.is_empty() || gate.approvers.contains(&a.approver)
                        })
                    })
            });
            if !approved {
                view.waits.push(QuarantineWait {
                    task: row.task.clone(),
                    test: row.test.clone(),
                    entry,
                    approvers: gate.approvers.clone(),
                });
            }
        }
        view
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::collections::BTreeMap;

    use sluice_seams::Decided;

    use chrono::{DateTime, TimeZone, Utc};
    use sluice_events::Event;
    use sluice_seams::StoreCommit;
    use sluice_seams::{
        Adopted, Branch, Brought, CheckedOut, Checkout, Delivery, Driver, GoneRelease, Guard,
        Holder, HostRun, Landed, LandingCommit, LastResult, Moved, Notification, Over, Place,
        Platform, PreviewEnd, PreviewPlace, Progress, Proof, ReleasePolicy, Released, RunHandle,
        RunLogs, RunReport, RunRequest, Running, SessionPlace, Settings, Signed, State as Records,
        Submitter, Taken, TaskProgress, Tests, Written, FINISHED,
    };

    use super::*;
    use crate::policy::POLICY_PATH;
    use crate::records::SUBMISSION_SCHEMA;
    use crate::{Clock, Seams};

    const BRANCH: &str = "main";

    /// A host with one branch under a policy, its places, and its
    /// records, holding what a submit reads and writes and nothing more.
    #[derive(Default)]
    struct Host {
        places: RefCell<BTreeMap<String, Session>>,
        records: RefCell<Snapshot>,
        writes: Cell<usize>,
        next_id: Cell<u64>,
        /// The policy every revision holds.
        policy: RefCell<String>,
        /// Branches with records that cannot be read.
        unreadable: RefCell<Vec<String>>,
        /// The results log as each branch's gate reads it, each a branch
        /// with records.
        results: RefCell<BTreeMap<String, Vec<u8>>>,
        /// The stores of the host's drives, the fakes' in memory.
        stores: sluice_fakes::Fakes,
    }

    impl Host {
        fn new() -> Host {
            let h = Host::default();
            h.next_id.set(1);
            *h.policy.borrow_mut() = "[branches.main]\n".into();
            h
        }

        /// A clean place `worktree` holding a head of its own.
        fn place(&self, worktree: &str) {
            self.places.borrow_mut().insert(
                worktree.into(),
                Session {
                    head: Rev::new(format!("head-of-{worktree}")),
                    from: Submitter {
                        agent: format!("agent-{worktree}"),
                        worktree: worktree.into(),
                        path: None,
                        head: None,
                        host: None,
                        session: None,
                    },
                    dirty: Vec::new(),
                    detached: false,
                },
            );
        }

        fn dirty(&self, worktree: &str, path: &str) {
            let mut places = self.places.borrow_mut();
            places.get_mut(worktree).unwrap().dirty = vec![path.into()];
        }

        fn sluice(&self) -> Sluice<'_> {
            let seams = Seams {
                checkout: self,
                tests: self,
                branch: self,
                driver: self,
                state: self,
                deliveries: &self.stores.deliveries,
                approvals: &sluice_seams::NoApprovals,
                quarantine: &sluice_seams::NoQuarantine,
            };
            Sluice::new(seams, &Noon)
        }

        fn group(&self, worktrees: &[&str], after: &[u64]) -> GroupRequest {
            GroupRequest {
                branch: BRANCH.into(),
                heads: worktrees
                    .iter()
                    .map(|w| SubmitHead::Worktree(w.to_string()))
                    .collect(),
                after: after.to_vec(),
                priority: 0,
                subjects: Vec::new(),
                trace: None,
                drive: None,
                launch: None,
                expects: Vec::new(),
            }
        }
    }

    struct Noon;

    impl Clock for Noon {
        fn now(&self) -> DateTime<Utc> {
            Utc.with_ymd_and_hms(2026, 10, 23, 12, 0, 0).unwrap()
        }
    }

    struct Held;

    impl Guard for Held {}

    impl Driver for Host {
        fn session(&self, worktree: &str) -> Result<Session> {
            self.places
                .borrow()
                .get(worktree)
                .cloned()
                .ok_or_else(|| anyhow::anyhow!("no place {worktree}"))
        }

        fn named(&self, branch: &str) -> Result<Submitter> {
            Ok(Submitter {
                agent: branch.into(),
                worktree: branch.into(),
                path: None,
                head: Some(branch.into()),
                host: None,
                session: None,
            })
        }

        fn notify(&self, _: &Notification) -> Result<Delivery> {
            unreachable!("a submit tells no one")
        }
    }

    impl Branch for Host {
        fn fetch(&self, branch: &str) -> Result<Option<Rev>> {
            Branch::held(self, branch)
        }

        fn held(&self, branch: &str) -> Result<Option<Rev>> {
            Ok((branch == BRANCH).then(|| Rev::new("tip")))
        }

        fn named(&self, _: &str, _: &str) -> Result<sluice_seams::Named> {
            unreachable!("a submit names no revision")
        }

        fn named_here(&self, _: &str, _: &str) -> Result<sluice_seams::Named> {
            unreachable!("a submit names no revision")
        }

        fn shortened(&self, _: &str) -> Result<Named> {
            unreachable!("a submit here shortens no commit")
        }

        fn copy(&self, _: &str) -> Result<HostCopy> {
            Ok(HostCopy::Itself)
        }

        fn level(&self, _: &str, _: Option<&Rev>, _: &Rev) -> Result<Moved> {
            unreachable!("a submit levels no copy")
        }

        fn read_file(&self, _: &Rev, path: &str) -> Result<Option<Vec<u8>>> {
            Ok((path == POLICY_PATH).then(|| self.policy.borrow().clone().into_bytes()))
        }

        fn form(&self, _: &Rev, _: &Rev) -> Result<Formed> {
            unreachable!("a submit forms nothing")
        }

        fn merges(&self, _: &Rev, _: &Rev) -> Result<sluice_seams::Merges> {
            unreachable!("a submit merges nothing")
        }

        fn contesting(
            &self,
            _: &Rev,
            _: &Rev,
            _: &[String],
            _: usize,
        ) -> Result<(Vec<sluice_seams::ContestingCommit>, usize)> {
            unreachable!("a submit lists no commit")
        }

        fn commit(&self, _: &str, _: &LandingCommit) -> Result<Rev> {
            unreachable!("a submit commits nothing")
        }

        fn contains(&self, _: &Rev, _: &Rev) -> Result<bool> {
            unreachable!("a submit reads no history")
        }

        fn message(&self, _: &Rev) -> Result<String> {
            Ok(String::new())
        }

        fn lacked(&self, _: &Rev, _: &Rev) -> Result<Vec<Rev>> {
            unreachable!("a submit reads no history")
        }

        /// No head here shares a commit with a branch.
        fn merge_base(&self, _: &Rev, tip: &Rev) -> Result<Option<Rev>> {
            Ok(Some(tip.clone()))
        }

        fn changed_in(&self, _: &Rev, _: &Rev, _: &str) -> Result<Vec<String>> {
            Ok(Vec::new())
        }

        fn may_write_workflows(&self, _: &str) -> Result<Option<bool>> {
            Ok(None)
        }

        fn remote(&self, _: &str) -> Result<Option<String>> {
            Ok(None)
        }

        fn lead(&self, _: &str) -> Result<Option<Holder>> {
            Ok(None)
        }

        fn take_lead(&self, _: &str, _: &Holder, _: Over<'_>) -> Result<Taken> {
            unreachable!("a submit takes no lead")
        }

        fn move_to(&self, _: &str, _: &Holder, _: &Rev, _: &Rev) -> Result<Landed> {
            unreachable!("a submit moves no branch")
        }

        fn make(&self, _: &str, _: &Rev) -> Result<Moved> {
            unreachable!("a submit makes no branch")
        }

        fn remove(&self, _: &str, _: &Holder, _: &Rev) -> Result<Landed> {
            unreachable!("a submit removes no branch")
        }

        fn set_aside(&self, _: &str, _: &str, _: &Holder, _: &Rev) -> Result<Landed> {
            unreachable!("a submit moves no branch aside")
        }
    }

    impl Records for Host {
        fn own_key(&self) -> Result<Option<String>> {
            Ok(None)
        }

        fn own_public(&self) -> Result<Option<String>> {
            Ok(None)
        }

        fn lists(&self, _: &str, _: &Rev, _: &sluice_seams::connected::Signs) -> Result<bool> {
            Ok(true)
        }

        fn has_another_clone(&self) -> Result<bool> {
            Ok(false)
        }

        fn lock<'a>(&'a self, _: &str) -> Result<Option<Box<dyn Guard + 'a>>> {
            Ok(Some(Box::new(Held)))
        }

        fn pool_waits(&self, _: &str) -> Result<BTreeMap<String, String>> {
            Ok(BTreeMap::new())
        }

        fn keep_pool_waits(&self, _: &str, _: &BTreeMap<String, String>) -> Result<()> {
            Ok(())
        }

        fn work(
            &self,
            _: &str,
            _: &sluice_seams::OpenAct,
            _: &dyn sluice_seams::Hand,
        ) -> Result<()> {
            unreachable!("no test here begins an act")
        }

        fn open_in(&self, _: &str, _: &str) -> Result<Option<Vec<u64>>> {
            Ok(None)
        }

        fn wait_lock<'a>(&'a self, _: &str) -> Result<Box<dyn Guard + 'a>> {
            Ok(Box::new(Held))
        }

        fn read_held(&self, branch: &str) -> Result<Snapshot> {
            Records::read(self, branch)
        }

        fn read(&self, branch: &str) -> Result<Snapshot> {
            if self.unreadable.borrow().iter().any(|b| b == branch) {
                anyhow::bail!("remote: Repository not found.");
            }
            let records = self.records.borrow();
            Ok(Snapshot {
                version: records.version,
                files: records
                    .files
                    .iter()
                    .filter(|(path, _)| !path.starts_with(FINISHED))
                    .map(|(path, bytes)| (path.clone(), bytes.clone()))
                    .collect(),
            })
        }

        fn read_finished(&self, branch: &str, name: &str) -> Result<Option<Vec<u8>>> {
            Ok(self.read_all_finished(branch)?.remove(name))
        }

        fn read_all_finished(&self, _: &str) -> Result<BTreeMap<String, Vec<u8>>> {
            let prefix = format!("{FINISHED}/");
            Ok(self
                .records
                .borrow()
                .files
                .iter()
                .filter_map(|(path, bytes)| {
                    Some((path.strip_prefix(&prefix)?.to_string(), bytes.clone()))
                })
                .collect())
        }

        fn commit(&self, branch: &str, commit: StoreCommit) -> Result<Written> {
            let read = Records::read(self, branch)?;
            let mut records = self.records.borrow_mut();
            if records.version != commit.read_at {
                return Ok(Written::Refused);
            }
            let mut line = Line::load(branch, read)?;
            let first = Some(self.next_id.get());
            let events = &commit.events;
            crate::machine::log::read_own(&mut line, events, "copy", &commit.files, first);
            let changes = line.changes();
            let submitted = events.iter();
            let submitted = submitted.filter(|e| matches!(e, Event::WorkSubmitted(_)));
            self.next_id
                .set(self.next_id.get() + submitted.count() as u64);
            records.files.extend(changes.put);
            for (path, bytes) in changes.append {
                records.files.entry(path).or_default().extend(bytes);
            }
            records
                .files
                .retain(|path, _| !changes.remove.contains(path));
            records.version += 1;
            self.writes.set(self.writes.get() + 1);
            Ok(Written::Written(records.version))
        }

        fn branches(&self) -> Result<Vec<String>> {
            let mut all = self.unreadable.borrow().clone();
            all.push(BRANCH.into());
            for b in self.results.borrow().keys() {
                if !all.contains(b) {
                    all.push(b.clone());
                }
            }
            Ok(all)
        }

        fn next_number(&self, _branch: &str) -> Result<sluice_seams::NextNumber> {
            Ok(sluice_seams::NextNumber {
                number: self.next_id.get(),
                starts: false,
            })
        }

        fn results_for(&self, branch: &str, ask: &sluice_seams::ResultAsk) -> Result<Vec<u8>> {
            Ok(ask.answer(
                &self
                    .results
                    .borrow()
                    .get(branch)
                    .cloned()
                    .unwrap_or_default(),
            ))
        }

        fn client(&self) -> String {
            "copy".into()
        }

        fn note(&self, _: Vec<Event>, _: Brought) -> Result<()> {
            unreachable!("a submit notes no fact")
        }

        fn own(&self, _: &str) -> Result<sluice_seams::Own> {
            Ok(sluice_seams::Own::default())
        }

        fn change_own(&self, _: &str, _: &mut dyn FnMut(&mut sluice_seams::Own)) -> Result<()> {
            Ok(())
        }

        fn number_of(&self, branch: &str, id: &str) -> Result<Option<u64>> {
            let line = Line::load(branch, Records::read(self, branch)?)?;
            let mut subs = line.subs.values();
            let of = subs.find(|s| s.uid.as_deref() == Some(id));
            Ok(of.map(|s| s.id))
        }

        fn connected(&self, _: &str) -> Result<sluice_seams::connected::Connected> {
            Ok(sluice_seams::connected::Connected::Alone)
        }

        fn shows(&self, _: sluice_seams::Alive) -> Result<()> {
            unreachable!("a submit shows no sign of life")
        }

        fn counted(&self, _: &str, _: Vec<sluice_seams::SignedRun>) -> Result<Signed> {
            unreachable!("a submit counts no result")
        }

        fn signed(&self, _: &str, _: &[u8]) -> Result<Signed> {
            unreachable!("a submit records no result")
        }

        fn outputs(&self) -> String {
            "outputs".into()
        }

        fn progress(&self, _: &str) -> Result<BTreeMap<String, Vec<TaskProgress>>> {
            Ok(BTreeMap::new())
        }

        fn put_progress(&self, _: &str, _: &str, _: Option<&[TaskProgress]>) -> Result<()> {
            unreachable!("a submit keeps no progress")
        }
    }

    impl Checkout for Host {
        fn materialize(&self, _: &str, _: &Rev, _: &Settings) -> Result<Place> {
            unreachable!("a submit makes no place")
        }

        fn release(&self, _: &str) -> Result<()> {
            unreachable!("a submit releases no place")
        }

        fn gone(&self, _: &str) -> Result<bool> {
            unreachable!("a submit reads no place")
        }

        fn path(&self, _: &str) -> Result<Option<std::path::PathBuf>> {
            unreachable!("a submit reads no place")
        }

        fn free(&self, _: &str) -> Result<()> {
            unreachable!("a submit releases no place")
        }

        fn release_gone(&self, _: &str) -> Result<GoneRelease> {
            unreachable!("a submit releases no place")
        }

        fn remove_unnamed_scratch(&self) -> Result<Vec<std::path::PathBuf>> {
            Ok(Vec::new())
        }

        fn made(&self) -> Result<Vec<String>> {
            unreachable!("a submit reads no place")
        }

        fn adopt(&self, _: &str, _: &str, _: &Settings, _: &str) -> Result<Place> {
            unreachable!("a submit adopts no place")
        }

        fn adopted(&self, _: &str) -> Result<Option<Adopted>> {
            unreachable!("a submit reads no place")
        }

        fn release_session(&self, _: &str, _: Option<&ReleasePolicy>) -> Result<Released> {
            unreachable!("a submit releases no place")
        }

        fn session_places(&self) -> Result<Vec<SessionPlace>> {
            unreachable!("a submit reads no place")
        }

        fn ran(&self, _: &str, _: &LastResult) -> Result<()> {
            unreachable!("a submit runs nothing")
        }

        fn checked(&self, _: &str, _: Option<&sluice_seams::BaseCheck>) -> Result<()> {
            unreachable!("a submit checks no place")
        }

        fn checked_out(&self) -> Result<Vec<CheckedOut>> {
            unreachable!("a submit reads no worktree")
        }

        fn preview(
            &self,
            _: &str,
            _: &Rev,
            _: &str,
            _: Option<&str>,
            _: Option<&sluice_seams::Asked>,
            _: &Settings,
            _: &BTreeMap<String, String>,
            _: &str,
        ) -> Result<(Place, PreviewPlace)> {
            unreachable!("a submit previews nothing")
        }

        fn preview_run(&self, _: &str, _: &RunHandle) -> Result<()> {
            unreachable!("a submit previews nothing")
        }

        fn preview_up(&self, _: &str, _: &str) -> Result<bool> {
            unreachable!("a submit previews nothing")
        }

        fn previews(&self) -> Result<Vec<PreviewPlace>> {
            unreachable!("a submit previews nothing")
        }

        fn release_preview(&self, _: &str, _: PreviewEnd, _: u32) -> Result<bool> {
            unreachable!("a submit previews nothing")
        }

        fn note_end(&self, _: &str, _: Option<PreviewEnd>) -> Result<()> {
            unreachable!("a submit previews nothing")
        }

        fn ended_previews(&self) -> Result<Vec<PreviewPlace>> {
            unreachable!("a submit previews nothing")
        }

        fn forget_ended(&self, _: &str) -> Result<()> {
            unreachable!("a submit previews nothing")
        }
    }

    impl Tests for Host {
        fn start(&self, _: &RunRequest, _: sluice_seams::Part) -> Result<RunHandle> {
            unreachable!("a submit runs nothing")
        }

        fn hold(
            &self,
            _: sluice_seams::RunKind,
            _: &str,
            _: &sluice_seams::DeclaredCost,
        ) -> Result<Option<sluice_seams::Part>> {
            unreachable!("a submit runs nothing")
        }

        fn hold_take(
            &self,
            _: &str,
            _: &sluice_seams::GoesLast,
            _: &sluice_seams::DeclaredCost,
        ) -> Result<Option<sluice_seams::Part>> {
            unreachable!("a submit runs nothing")
        }

        fn host_room(&self) -> Result<sluice_seams::HostRoom> {
            unreachable!("a submit runs nothing")
        }

        fn progress(&self, _: &RunHandle) -> Result<Progress> {
            unreachable!("a submit runs nothing")
        }

        fn found(&self, _: &str) -> Result<Option<sluice_seams::Found>> {
            unreachable!("a submit runs nothing")
        }

        fn unmet(&self, _: &sluice_seams::Limits) -> Result<Option<String>> {
            unreachable!("a submit runs nothing")
        }

        fn switched(&self, _: &RunHandle) -> Result<Option<String>> {
            Ok(None)
        }

        fn refused(&self, _: &RunHandle) -> Result<sluice_seams::Refusals> {
            Ok(sluice_seams::Refusals::None)
        }

        fn bound(&self) -> Result<usize> {
            unreachable!("a submit runs nothing")
        }

        fn platform(&self) -> Result<Platform> {
            unreachable!("a submit runs nothing")
        }

        fn running(&self) -> Result<Running> {
            unreachable!("a submit runs nothing")
        }

        fn proven(&self, _: &RunHandle, _: &RunReport) -> Result<Proof> {
            unreachable!("a submit runs nothing")
        }

        fn one_command(&self, _: &sluice_seams::Settings) -> Result<bool> {
            unimplemented!()
        }
        fn session_runs(&self) -> Result<Vec<HostRun>> {
            unreachable!("a submit runs nothing")
        }

        fn logs(&self, _: &RunHandle, _: &[String]) -> Result<RunLogs> {
            unreachable!("a submit runs nothing")
        }

        fn whole_logs(&self, _: &RunHandle, _: &[String]) -> Result<RunLogs> {
            unreachable!("a submit runs nothing")
        }

        fn tasks(&self, _: &RunHandle) -> Result<Vec<TaskProgress>> {
            unreachable!("a submit runs nothing")
        }

        fn timed(&self, _: &RunHandle) -> Result<Vec<TaskProgress>> {
            unreachable!("a submit runs nothing")
        }
    }

    fn line(h: &Host) -> Line {
        Line::load(BRANCH, Records::read(h, BRANCH).unwrap()).unwrap()
    }

    /// Submission `id` of `main`, from `worktree`, in `state`, as decided:
    /// a landing with its commit, a blame with its combination.
    fn decided(id: u64, worktree: &str, state: State) -> Submission {
        let mut s: Submission = serde_json::from_value(serde_json::json!({
            "schema": SUBMISSION_SCHEMA, "id": id, "branch": BRANCH, "head": format!("h{id}"),
            "from": { "agent": "a", "worktree": worktree },
            "submitted": "t", "after": [], "priority": 0, "attempt": 1,
            "state": state.word(),
        }))
        .unwrap();
        match state {
            State::Landed => s.landed_as = Some(Rev::new(format!("landed-{id}"))),
            State::Failed => {
                s.tested = Some(crate::records::Tested {
                    combination: Rev::new(format!("c{id}")),
                    on: Rev::new("tip"),
                    submissions: vec![id],
                });
                s.result = Some("failed".into());
                s.sent_back = Some(crate::records::SentBack {
                    name: WayBack::Blamed,
                    at: "t".into(),
                });
            }
            _ => {}
        }
        s
    }

    fn keep(h: &Host, s: &Submission) {
        h.records.borrow_mut().files.insert(
            crate::records::submission_file(s.id),
            crate::records::to_document(s),
        );
    }

    fn me(worktree: &str) -> Submitter {
        Submitter {
            agent: "a".into(),
            worktree: worktree.into(),
            path: None,
            head: None,
            host: None,
            session: None,
        }
    }

    /// The repository a test's sluice names, `Peer::default()`'s.
    const REPO: &str = "this-repository";

    /// `local`'s store of the host's drives.
    fn store(h: &Host) -> crate::deliveries::DriveStore<&sluice_fakes::FakeDeliveries> {
        crate::deliveries::DriveStore::new(&h.stores.deliveries, crate::deliveries::LOCAL)
    }

    /// The events weir's call `call` gives over `local`'s store, added
    /// there.
    fn add_to(
        h: &Host,
        call: impl FnOnce(&[weir_delivery::Numbered]) -> Vec<weir_delivery::Event>,
    ) {
        let store = store(h);
        let added = call(&store.events().unwrap());
        store.commit(&added).unwrap();
    }

    /// The delivery of `repository`'s outcome under `key` on `branch`, owed
    /// to `reader`, in `drive`'s store, as a round records it.
    fn owe_in(h: &Host, drive: &str, repository: &str, branch: &str, key: &str, reader: &str) {
        let store = crate::deliveries::DriveStore::new(&h.stores.deliveries, drive);
        let held = store.events().unwrap();
        let recorded = weir_delivery::record(
            &held,
            &format!("{repository}:{branch}:{key}"),
            "[sluice] an outcome.",
            &[&format!("{repository}:{reader}")],
            "2026-10-23T11:00:00Z",
            168 * 3600,
        )
        .unwrap();
        match recorded {
            weir_delivery::Recorded::Add(d) => store.commit(&[d.into()]).unwrap(),
            weir_delivery::Recorded::Held { .. } => panic!("{key} recorded twice"),
        }
    }

    /// The delivery of the outcome under `key` on `branch`, owed to
    /// `reader`, in `local`'s store, as a round records it.
    fn owe_on(h: &Host, branch: &str, key: &str, reader: &str) {
        owe_in(h, crate::deliveries::LOCAL, REPO, branch, key, reader);
    }

    /// The delivery of the outcome under `key` on `main`, owed to `reader`.
    fn owe(h: &Host, key: &str, reader: &str) {
        owe_on(h, BRANCH, key, reader);
    }

    /// `s` kept among the live records, and, decided, its outcome owed to
    /// its work.
    fn keep_owed(h: &Host, s: &Submission) {
        keep(h, s);
        if let Some(key) = s.notification() {
            owe(h, &key, &s.from.worktree);
        }
    }

    fn found(h: &Host, worktree: &str) -> Vec<u64> {
        let s = h.sluice();
        let owed = s.owed(&me(worktree), crate::owed::Collect::All).unwrap();
        owed.outcomes.iter().map(|o| o.submission.id).collect()
    }

    fn found_one(h: &Host, id: u64, worktree: &str) -> Vec<u64> {
        let s = h.sluice();
        let one = crate::owed::Collect::One {
            branch: BRANCH.into(),
            id,
        };
        let owed = s.owed(&me(worktree), one).unwrap();
        owed.outcomes.iter().map(|o| o.submission.id).collect()
    }

    /// A folder collects its own work's outcomes, by its branch or the
    /// branch its pull request was opened from, and not another's.
    #[test]
    fn another_worktrees_outcome_is_not_found() {
        let h = Host::new();
        keep_owed(&h, &decided(1, "unit-b", State::Failed));
        keep_owed(&h, &decided(2, "unit-a", State::Landed));
        let mut pull = decided(3, "pull/7", State::Failed);
        pull.from.head = Some("unit-a".into());
        keep_owed(&h, &pull);
        assert_eq!(found(&h, "unit-a"), [2, 3]);
        assert_eq!(found(&h, "unit-b"), [1]);
        assert!(found(&h, "unit-c").is_empty());
    }

    /// A submission withdrawn, still queued, or whose reader confirmed its
    /// outcome is owed nothing.
    #[test]
    fn a_withdrawn_queued_or_confirmed_submission_is_not_found() {
        let h = Host::new();
        let mut withdrawn = decided(1, "unit-a", State::Failed);
        keep_owed(&h, &withdrawn);
        withdrawn.state = State::Withdrawn;
        keep(&h, &withdrawn);
        keep(&h, &decided(2, "unit-a", State::Queued));
        keep(&h, &decided(3, "unit-a", State::Testing));
        keep_owed(&h, &decided(4, "unit-a", State::Failed));
        position_at(&h, "4:failed", "unit-a");
        assert!(found(&h, "unit-a").is_empty());
    }

    /// `reader`'s confirmation of the delivery under `key` on `main`,
    /// moving its position there.
    fn position_at(h: &Host, key: &str, reader: &str) {
        let (key, reader) = (format!("{REPO}:{BRANCH}:{key}"), format!("{REPO}:{reader}"));
        add_to(h, |held| {
            match weir_delivery::confirm(held, &key, &reader, "2026-10-23T11:30:00Z").unwrap() {
                weir_delivery::Confirmed::Add(add) => add,
                weir_delivery::Confirmed::AlreadyConfirmed(_) => Vec::new(),
            }
        });
    }

    /// The delivery under `key` on `main` handed to `reader` by the
    /// round's notice.
    fn handed_over(h: &Host, key: &str, reader: &str) {
        let (key, reader) = (format!("{REPO}:{BRANCH}:{key}"), format!("{REPO}:{reader}"));
        add_to(h, |held| {
            match weir_delivery::deliver(
                held,
                &key,
                &reader,
                "notice",
                "2026-10-23T11:01:00Z",
                false,
            )
            .unwrap()
            {
                weir_delivery::Delivered::Add(add) => add,
                weir_delivery::Delivered::AlreadyConfirmed(_) => Vec::new(),
            }
        });
    }

    /// The ways the delivery under `key` on `main` was handed over, in
    /// order.
    fn handed(h: &Host, key: &str) -> Vec<String> {
        let key = format!("{REPO}:{BRANCH}:{key}");
        store(h)
            .events()
            .unwrap()
            .into_iter()
            .filter_map(|n| match n.event {
                weir_delivery::Event::Handover(o) if o.key.as_str() == key => {
                    Some(o.by.to_string())
                }
                _ => None,
            })
            .collect()
    }

    fn found_new(h: &Host, worktree: &str) -> Vec<u64> {
        let s = h.sluice();
        let owed = s.owed(&me(worktree), crate::owed::Collect::New).unwrap();
        owed.outcomes.iter().map(|o| o.submission.id).collect()
    }

    /// `a-reader-keeps-its-own-position`: a folder's reader is owed each
    /// delivery naming it that lies past the position sluice holds for it
    /// in the store, a confirmation passing every earlier delivery of that
    /// reader there, and every one where it holds none; `--new` takes only
    /// those no way handed over.
    #[test]
    fn a_reader_is_owed_each_delivery_past_its_position() {
        let h = Host::new();
        keep_owed(&h, &decided(1, "unit-a", State::Landed));
        keep_owed(&h, &decided(2, "unit-b", State::Failed));
        keep_owed(&h, &decided(3, "unit-a", State::Landed));
        keep_owed(&h, &decided(4, "unit-a", State::Failed));
        assert_eq!(found(&h, "unit-a"), [1, 3, 4], "no position: every one");

        position_at(&h, "3:landed", "unit-a");
        assert_eq!(found(&h, "unit-a"), [4], "3's confirmation passed 1");
        assert_eq!(found(&h, "unit-b"), [2], "unit-b holds no position");

        keep_owed(&h, &decided(5, "unit-a", State::Landed));
        handed_over(&h, "4:failed", "unit-a");
        assert_eq!(found(&h, "unit-a"), [4, 5], "a hand-over moves nothing");
        assert_eq!(found_new(&h, "unit-a"), [5], "--new: none handed over");

        position_at(&h, "1:landed", "unit-a");
        assert_eq!(found(&h, "unit-a"), [4, 5], "a position moves forward only");
    }

    /// A landing moved to the finished records and owed is found, and
    /// handed over in its store alone, its record, the index and the
    /// branch's log left as they were, the host's log saying where it
    /// reached; it stays owed.
    #[test]
    fn a_finished_owed_landing_is_found_and_handed_over() {
        let h = Host::new();
        let landed = decided(5, "unit-a", State::Landed);
        let index = crate::records::to_line(&crate::records::FinishedLine {
            id: 5,
            state: State::Landed,
            worktree: "unit-a".into(),
            subject: None,
            uid: None,
        });
        {
            let mut records = h.records.borrow_mut();
            records.files.insert(
                crate::records::finished_file(5),
                crate::records::to_document(&landed),
            );
            records
                .files
                .insert(crate::records::FINISHED_INDEX.into(), index.clone());
        }
        owe(&h, "5:landed", "unit-a");
        let s = h.sluice();
        let owed = s.owed(&me("unit-a"), crate::owed::Collect::All).unwrap();
        assert_eq!(owed.outcomes.len(), 1);
        assert_eq!(owed.outcomes[0].key, "5:landed");
        assert_eq!(owed.outcomes[0].reader, "unit-a");
        assert_eq!(
            owed.outcomes[0].decided,
            Decided::Landed {
                landed_as: Rev::new("landed-5"),
                beside: false,
                covered_by: None,
            }
        );
        owed.hand("inbox", "/w/unit-a", false).unwrap();
        assert_eq!(s.state(5).unwrap().unwrap(), landed, "its record as it was");
        assert_eq!(
            h.records.borrow().files[crate::records::FINISHED_INDEX],
            index
        );
        assert!(!h.records.borrow().files.contains_key("log"));
        assert_eq!(handed(&h, "5:landed"), ["inbox"]);
        let said = h.stores.world.said().join("\n");
        assert!(
            said.contains("#5 5:landed") && said.contains("inbox") && said.contains("/w/unit-a"),
            "{said}"
        );
        assert_eq!(found(&h, "unit-a"), [5], "owed until it is confirmed");
    }

    /// An outcome decided before deliveries were recorded is owed by
    /// nothing, whatever an earlier sluice marked on its record.
    #[test]
    fn an_outcome_decided_before_deliveries_is_owed_by_nothing() {
        let h = Host::new();
        keep(&h, &decided(2, "unit-a", State::Landed));
        assert!(found(&h, "unit-a").is_empty());
        assert!(found_one(&h, 2, "unit-a").is_empty());
    }

    /// A submission blamed and then withdrawn, as a resubmission withdraws
    /// it, keeps its blame and the outbox item the blame left, and is owed
    /// nothing, live or finished.
    #[test]
    fn a_withdrawn_submissions_earlier_blame_is_never_owed() {
        let h = Host::new();
        let mut blamed = decided(4, "unit-a", State::Failed);
        owe(&h, "4:failed", "unit-a");
        blamed.state = State::Withdrawn;
        blamed.withdrawn = Some(crate::records::Withdrawal {
            by: "resubmission".into(),
            at: "2026-10-29T02:40:56Z".into(),
            handed_over_to: None,
        });
        keep(&h, &blamed);
        let mut doc = crate::records::BranchDoc::new(BRANCH);
        doc.outbox.push(crate::records::OutboxItem {
            id: "4:failed".into(),
            submission: 4,
            host: None,
            drive: None,
            refused: false,
            outcome: crate::records::DecidedRecord::Failed {
                failed: vec!["cli:test".into()],
                combination: Rev::new("c4"),
                submissions: vec![4],
                timed_out: false,
                logs: Vec::new(),
            },
        });
        let mut finished = decided(3, "unit-a", State::Failed);
        owe(&h, "3:failed", "unit-a");
        finished.state = State::Withdrawn;
        let index = crate::records::to_line(&crate::records::FinishedLine {
            id: 3,
            state: State::Withdrawn,
            worktree: "unit-a".into(),
            subject: None,
            uid: None,
        });
        {
            let mut records = h.records.borrow_mut();
            records.files.insert(
                crate::records::BRANCH_FILE.into(),
                crate::records::to_document(&doc),
            );
            records.files.insert(
                crate::records::finished_file(3),
                crate::records::to_document(&finished),
            );
            records
                .files
                .insert(crate::records::FINISHED_INDEX.into(), index);
        }
        assert!(found(&h, "unit-a").is_empty());
        assert!(found_one(&h, 4, "unit-a").is_empty());
        assert!(found_one(&h, 3, "unit-a").is_empty());
    }

    /// An outcome whose outbox item stands is read as the item has it, and
    /// handing it over leaves the item for the round, which pushes nothing
    /// handed over (`the-round-pushes-an-outcome-at-most-once`).
    #[test]
    fn an_outcome_queued_is_read_as_its_item_and_handed_over_by_its_key() {
        let h = Host::new();
        let failed = decided(4, "unit-a", State::Failed);
        keep_owed(&h, &failed);
        let mut doc = crate::records::BranchDoc::new(BRANCH);
        doc.outbox.push(crate::records::OutboxItem {
            id: "4:failed".into(),
            submission: 4,
            host: None,
            drive: None,
            refused: false,
            outcome: crate::records::DecidedRecord::Failed {
                failed: vec!["cli:test".into()],
                combination: Rev::new("c4"),
                submissions: vec![4],
                timed_out: false,
                logs: Vec::new(),
            },
        });
        h.records.borrow_mut().files.insert(
            crate::records::BRANCH_FILE.into(),
            crate::records::to_document(&doc),
        );
        let s = h.sluice();
        let owed = s.owed(&me("unit-a"), crate::owed::Collect::All).unwrap();
        assert_eq!(owed.outcomes[0].key, "4:failed");
        assert!(matches!(
            &owed.outcomes[0].decided,
            Decided::Failed { failed, .. } if failed == &["cli:test"]
        ));
        owed.hand("inbox", "herdr:w1:p2@/run/herdr.sock", false)
            .unwrap();
        assert_eq!(line(&h).doc.outbox.len(), 1, "the round's to let go");
        assert_eq!(handed(&h, "4:failed"), ["inbox"]);
        let said = h.stores.world.said().join("\n");
        assert!(
            said.contains("4:failed") && said.contains("herdr:w1:p2@/run/herdr.sock"),
            "{said}"
        );
    }

    /// A collect dropped before it hands over writes nothing, so it is owed
    /// with no hand-over by it.
    #[test]
    fn a_collect_dropped_without_handing_over_writes_nothing() {
        let h = Host::new();
        keep_owed(&h, &decided(2, "unit-a", State::Landed));
        let before = h.writes.get();
        {
            let s = h.sluice();
            let owed = s.owed(&me("unit-a"), crate::owed::Collect::All).unwrap();
            assert_eq!(owed.outcomes.len(), 1);
            assert!(owed.outcomes[0].owed.handovers.is_empty());
        }
        assert_eq!(h.writes.get(), before);
        assert_eq!(found(&h, "unit-a"), [2]);
    }

    /// A wait reporting its own worktree's owed outcome finds that
    /// submission alone, by its branch or the branch its pull request was
    /// opened from, and a landing moved to the finished records too.
    #[test]
    fn the_narrowed_collect_finds_the_askers_owed_submission() {
        let h = Host::new();
        keep_owed(&h, &decided(1, "unit-a", State::Failed));
        keep_owed(&h, &decided(2, "unit-a", State::Landed));
        let mut pull = decided(3, "pull/7", State::Failed);
        pull.from.head = Some("unit-a".into());
        keep_owed(&h, &pull);
        assert_eq!(found_one(&h, 2, "unit-a"), [2]);
        assert_eq!(found_one(&h, 1, "unit-a"), [1]);
        assert_eq!(found_one(&h, 3, "unit-a"), [3]);
        let landed = decided(5, "unit-a", State::Landed);
        let index = crate::records::to_line(&crate::records::FinishedLine {
            id: 5,
            state: State::Landed,
            worktree: "unit-a".into(),
            subject: None,
            uid: None,
        });
        {
            let mut records = h.records.borrow_mut();
            records.files.insert(
                crate::records::finished_file(5),
                crate::records::to_document(&landed),
            );
            records
                .files
                .insert(crate::records::FINISHED_INDEX.into(), index);
        }
        owe(&h, "5:landed", "unit-a");
        assert_eq!(found_one(&h, 5, "unit-a"), [5]);
    }

    /// A wait on another worktree's submission, on one not decided or on no
    /// submission finds nothing.
    #[test]
    fn the_narrowed_collect_finds_nothing_not_the_askers_to_hand_over() {
        let h = Host::new();
        keep_owed(&h, &decided(1, "unit-b", State::Failed));
        keep(&h, &decided(3, "unit-a", State::Queued));
        assert!(found_one(&h, 1, "unit-a").is_empty());
        assert!(found_one(&h, 3, "unit-a").is_empty());
        assert!(found_one(&h, 9, "unit-a").is_empty());
        assert_eq!(found_one(&h, 1, "unit-b"), [1]);
    }

    /// Handing the narrowed collect over hands over the one submission
    /// named, and leaves the asker's others with no hand-over.
    #[test]
    fn the_narrowed_collect_hands_over_only_the_one_named() {
        let h = Host::new();
        keep_owed(&h, &decided(1, "unit-a", State::Failed));
        keep_owed(&h, &decided(2, "unit-a", State::Landed));
        let s = h.sluice();
        let one = crate::owed::Collect::One {
            branch: BRANCH.into(),
            id: 2,
        };
        s.owed(&me("unit-a"), one)
            .unwrap()
            .hand("wait", "/w/unit-a", false)
            .unwrap();
        // The collect's `Owed` holds the store's hold until it drops, so it
        // drops before the next read takes that hold.
        let new = s
            .owed(&me("unit-a"), crate::owed::Collect::New)
            .unwrap()
            .outcomes
            .iter()
            .map(|o| o.submission.id)
            .collect::<Vec<_>>();
        assert_eq!(new, [1], "only the other has no hand-over");
        assert_eq!(found(&h, "unit-a"), [1, 2]);
    }

    /// A branch whose records cannot be read is named with the reader's
    /// words, and every other branch is read still
    /// (`a-branch-that-cannot-be-read-is-refused-alone`).
    #[test]
    fn an_unreadable_branch_is_named_and_the_others_read() {
        let h = Host::new();
        h.unreadable.borrow_mut().push("bolt/x".into());
        keep_owed(&h, &decided(2, "unit-a", State::Landed));
        owe_on(&h, "bolt/x", "7:failed", "unit-a");
        let s = h.sluice();
        let owed = s.owed(&me("unit-a"), crate::owed::Collect::All).unwrap();
        assert_eq!(owed.outcomes.len(), 1);
        assert_eq!(
            owed.unread,
            [Unread {
                branch: "bolt/x".into(),
                error: "remote: Repository not found.".into(),
            }]
        );
    }

    /// `sluices-outcomes-are-events-of-its-store`: a submit from a worktree
    /// that withdraws its blamed submission commits, once its write stands,
    /// that reader's confirmation of the blame in the store, and the host's
    /// log names `resubmission` as who confirmed.
    #[test]
    fn a_resubmission_confirms_the_blame_it_withdraws() {
        let h = Host::new();
        h.place("unit-a");
        keep_owed(&h, &decided(4, "unit-a", State::Failed));
        assert_eq!(found(&h, "unit-a"), [4]);
        let got = h
            .sluice()
            .submit_group(&h.group(&["unit-a"], &[]))
            .unwrap()
            .expect("accepted");
        assert_eq!(got[0].withdrew, [4]);
        let events = store(&h).events().unwrap();
        let owed = weir_delivery::pending(&events, "2026-10-23T12:00:00Z").unwrap();
        assert!(owed.readers.is_empty(), "owed no more");
        assert_eq!(
            owed.positions
                .iter()
                .map(|p| (p.reader.to_string(), p.key.to_string()))
                .collect::<Vec<_>>(),
            [(
                format!("{REPO}:unit-a"),
                format!("{REPO}:{BRANCH}:4:failed")
            )]
        );
        let said = h.stores.world.said().join("\n");
        assert!(
            said.contains("4:failed") && said.contains("unit-a") && said.contains("resubmission"),
            "{said}"
        );
    }

    /// A resubmission's confirmation that the store refuses is said on the
    /// host's log, the submit stands, and the blame stays owed.
    #[test]
    fn a_resubmissions_confirmation_that_fails_leaves_the_blame_owed() {
        let h = Host::new();
        h.place("unit-a");
        keep_owed(&h, &decided(4, "unit-a", State::Failed));
        h.stores
            .world
            .fail_store_adds("local", Some("the disk is full"));
        let got = h
            .sluice()
            .submit_group(&h.group(&["unit-a"], &[]))
            .unwrap()
            .expect("accepted");
        assert_eq!(got[0].withdrew, [4]);
        let said = h.stores.world.said().join("\n");
        assert!(
            said.contains("4:failed") && said.contains("the disk is full"),
            "{said}"
        );
        h.stores.world.fail_store_adds("local", None);
        let s = h.sluice();
        let events = store(&h).events().unwrap();
        let owed = weir_delivery::pending(&events, "2026-10-23T12:00:00Z").unwrap();
        assert!(
            owed.positions.is_empty(),
            "no reader confirmed: {:?}",
            owed.positions
        );
        assert_eq!(s.state(4).unwrap().unwrap().state, State::Withdrawn);
    }

    /// A store the host keeps that cannot be read is named with its own
    /// words, and every other store is read still.
    #[test]
    fn an_unreadable_store_is_named_and_the_others_read() {
        let h = Host::new();
        keep_owed(&h, &decided(2, "unit-a", State::Landed));
        h.stores.world.keep_store("d1");
        h.stores
            .world
            .fail_store_reads("d1", Some("its event log is locked"));
        let s = h.sluice();
        let owed = s.owed(&me("unit-a"), crate::owed::Collect::All).unwrap();
        assert_eq!(
            owed.outcomes
                .iter()
                .map(|o| o.submission.id)
                .collect::<Vec<_>>(),
            [2]
        );
        assert_eq!(owed.unread_stores.len(), 1, "{:?}", owed.unread_stores);
        assert_eq!(owed.unread_stores[0].store, "sluice_d1");
        assert!(
            owed.unread_stores[0]
                .error
                .contains("its event log is locked"),
            "{:?}",
            owed.unread_stores
        );
        assert!(owed.unread.is_empty());
    }

    /// `a-reader-keeps-its-own-position`: a reader's confirmation of a
    /// delivery on `main` passes its earlier delivery of `bolt/x` in the
    /// same store.
    #[test]
    fn a_confirmation_passes_an_earlier_delivery_of_another_branch() {
        let h = Host::new();
        keep(&h, &decided(13, "unit-a", State::Failed));
        owe_on(&h, "bolt/x", "13:failed", "unit-a");
        keep_owed(&h, &decided(12, "unit-a", State::Landed));
        assert_eq!(found(&h, "unit-a"), [13, 12]);
        position_at(&h, "12:landed", "unit-a");
        assert!(found(&h, "unit-a").is_empty());
    }

    /// `a-reader-keeps-its-own-position`: a reader's position is one in
    /// each store, so a confirmation in `local`'s passes nothing of the
    /// drive `d1`'s.
    #[test]
    fn positions_are_held_apart_in_each_store() {
        let h = Host::new();
        keep(&h, &decided(12, "unit-a", State::Landed));
        owe_in(&h, "d1", REPO, BRANCH, "12:landed", "unit-a");
        keep_owed(&h, &decided(13, "unit-a", State::Failed));
        assert_eq!(found(&h, "unit-a"), [12, 13]);
        position_at(&h, "13:failed", "unit-a");
        assert_eq!(found(&h, "unit-a"), [12], "d1's stays owed");
    }

    /// A delivery of another repository's submission on the same branch,
    /// in the same store, is owed to that repository's reader alone.
    #[test]
    fn another_repositorys_outcome_on_the_same_branch_is_not_found() {
        let h = Host::new();
        keep(&h, &decided(12, "unit-a", State::Landed));
        owe_in(&h, "local", "o/s", BRANCH, "12:landed", "unit-a");
        assert!(found(&h, "unit-a").is_empty());
        assert!(found_one(&h, 12, "unit-a").is_empty());
    }

    /// A dirty second place refuses the act whole: nothing is written, no
    /// number is taken, and the refusal names that place.
    #[test]
    fn a_dirty_place_writes_nothing_and_is_named() {
        let h = Host::new();
        for w in ["b1", "b2", "b3"] {
            h.place(w);
        }
        h.dirty("b2", "notes.txt");
        let got = h.sluice().submit_group(&h.group(&["b1", "b2", "b3"], &[]));
        assert_eq!(
            got.unwrap(),
            Err(vec![(
                "b2".to_string(),
                SubmitRefusal::Dirty(vec!["notes.txt".into()])
            )])
        );
        assert_eq!(h.writes.get(), 0);
        assert_eq!(h.next_id.get(), 1, "no number taken");
        assert!(line(&h).subs.is_empty());
    }

    /// A place named twice, by its name or another resolving to it, is
    /// refused, naming the place it repeats; so is every place when the
    /// branch refuses the act.
    #[test]
    fn every_refusal_is_given_with_its_place() {
        let h = Host::new();
        h.place("b1");
        h.place("b2");
        let got = h
            .sluice()
            .submit_group(&h.group(&["b1", "b2", "b1"], &[]))
            .unwrap();
        assert_eq!(
            got,
            Err(vec![("b1".into(), SubmitRefusal::NamedTwice("b1".into()))])
        );
        let got = h
            .sluice()
            .submit_group(&h.group(&["b1", "b2"], &[40]))
            .unwrap();
        assert_eq!(
            got,
            Err(vec![
                ("b1".into(), SubmitRefusal::UnknownAfter(vec![40])),
                ("b2".into(), SubmitRefusal::UnknownAfter(vec![40])),
            ])
        );
        assert_eq!(h.writes.get(), 0);
    }

    /// Three places make one version of the records holding three
    /// submissions in the order given, numbered in it, none naming another
    /// of the act as one it lands after; `after` and `priority` are on
    /// every one alike.
    #[test]
    fn three_places_are_one_write_in_order() {
        let h = Host::new();
        h.place("earlier");
        let earlier = h
            .sluice()
            .submit_group(&h.group(&["earlier"], &[]))
            .unwrap()
            .unwrap()[0]
            .id;
        let before = h.records.borrow().version;
        for w in ["b1", "b2", "b3"] {
            h.place(w);
        }
        let mut req = h.group(&["b1", "b2", "b3"], &[earlier]);
        req.priority = 3;
        let accepted = h.sluice().submit_group(&req).unwrap().unwrap();
        assert_eq!(h.records.borrow().version, before + 1, "one write");
        let ids: Vec<u64> = accepted.iter().map(|a| a.id).collect();
        assert_eq!(ids, vec![2, 3, 4]);
        assert_eq!(accepted[2].ahead, vec![1, 2, 3]);
        let l = line(&h);
        for (id, w) in ids.iter().zip(["b1", "b2", "b3"]) {
            let s = &l.subs[id];
            assert_eq!(s.from.worktree, w);
            assert_eq!(s.state, State::Waiting, "for the one it lands after");
            assert_eq!(s.after, vec![earlier], "none names another of the act");
            assert_eq!(s.priority, 3);
        }
    }

    /// What a submit names ahead of it, and the chain status reads, follow
    /// the order a round takes the queue in, not the order of submission:
    /// one at priority 5 is ahead of one submitted before it at 0, and one
    /// at priority 9 after that one is behind both.
    #[test]
    fn ahead_is_the_queues_order() {
        let h = Host::new();
        for w in ["a", "b", "c"] {
            h.place(w);
        }
        let submit = |w: &str, after: &[u64], priority: i64| {
            let mut req = h.group(&[w], after);
            req.priority = priority;
            h.sluice().submit_group(&req).unwrap().unwrap().remove(0)
        };
        let a = submit("a", &[], 0);
        let b = submit("b", &[], 5);
        assert!(b.ahead.is_empty(), "{:?}", b.ahead);
        let c = submit("c", &[a.id], 9);
        assert_eq!(c.ahead, [b.id, a.id]);
        let status = h.sluice().status(BRANCH).unwrap();
        assert_eq!(status.chain, [b.id, a.id, c.id]);
        assert_eq!(status.ahead_of(a.id), [b.id]);
        assert_eq!(status.ahead_of(c.id), [b.id, a.id]);
    }

    /// A group given a subject per place keeps each on its own submission,
    /// in order; one given none keeps none; any other count is a caller's
    /// error and writes nothing.
    #[test]
    fn each_place_keeps_its_own_subject() {
        let h = Host::new();
        h.place("b1");
        h.place("b2");
        let mut req = h.group(&["b1", "b2"], &[]);
        req.subjects = vec!["Batch review cards".into(), "Card filters".into()];
        let ids: Vec<u64> = h
            .sluice()
            .submit_group(&req)
            .unwrap()
            .unwrap()
            .iter()
            .map(|a| a.id)
            .collect();
        let l = line(&h);
        let subjects: Vec<_> = ids.iter().map(|id| l.subs[id].subject.clone()).collect();
        assert_eq!(
            subjects,
            vec![
                Some("Batch review cards".to_string()),
                Some("Card filters".to_string())
            ]
        );
        let accepted = h
            .sluice()
            .submit_group(&h.group(&["b1", "b2"], &[]))
            .unwrap()
            .unwrap();
        let l = line(&h);
        assert!(accepted.iter().all(|a| l.subs[&a.id].subject.is_none()));
        let before = h.writes.get();
        req.subjects.pop();
        let e = h.sluice().submit_group(&req).unwrap_err();
        assert!(
            format!("{e:#}").contains("1 subjects for 2 worktrees"),
            "{e:#}"
        );
        assert_eq!(h.writes.get(), before);
    }

    /// A submission written before subjects were kept reads as having none,
    /// and one with none writes no `subject`.
    #[test]
    fn a_submission_with_no_subject_reads_and_writes_as_before() {
        let json = serde_json::json!({
            "schema": SUBMISSION_SCHEMA, "id": 4, "branch": "main", "head": "h",
            "from": { "agent": "a", "worktree": "unit/a" },
            "submitted": "2026-10-23T10:00:00Z", "after": [], "priority": 0,
            "attempt": 1, "state": "queued",
        });
        let s: Submission = serde_json::from_value(json.clone()).unwrap();
        assert_eq!(s.subject, None);
        assert_eq!(serde_json::to_value(&s).unwrap(), json);
    }

    /// Submission `id`'s document of `main`, as the records hold it.
    fn document(h: &Host, id: u64) -> serde_json::Value {
        let records = h.records.borrow();
        let bytes = &records.files[&crate::records::submission_file(id)];
        serde_json::from_slice(bytes).unwrap()
    }

    /// `a-submissions-drive-is-the-one-its-caller-names`: a submit that
    /// names a drive gives it to its submission's record, by one head and
    /// by each head of a group alike, and the record's format stays
    /// `sluice/submission@1`.
    #[test]
    fn a_submission_keeps_the_drive_its_submit_names() {
        let h = Host::new();
        h.place("b1");
        h.place("b2");
        h.place("b3");
        let one = h
            .sluice()
            .submit(&SubmitRequest {
                head: SubmitHead::Worktree("b1".into()),
                branch: BRANCH.into(),
                after: Vec::new(),
                priority: 0,
                subject: None,
                trace: None,
                drive: Some("7c9e6679-7425-40de-944b-e07fc1f90ae7".into()),
            })
            .unwrap()
            .unwrap()
            .id;
        assert_eq!(
            line(&h).subs[&one].drive.as_deref(),
            Some("7c9e6679-7425-40de-944b-e07fc1f90ae7")
        );
        let doc = document(&h, one);
        assert_eq!(doc["drive"], "7c9e6679-7425-40de-944b-e07fc1f90ae7");
        assert_eq!(doc["schema"], SUBMISSION_SCHEMA);

        let mut req = h.group(&["b2", "b3"], &[]);
        req.drive = Some("d1".into());
        let accepted = h.sluice().submit_group(&req).unwrap().unwrap();
        assert_eq!(accepted.len(), 2);
        let l = line(&h);
        for a in &accepted {
            assert_eq!(l.subs[&a.id].drive.as_deref(), Some("d1"), "#{}", a.id);
            assert_eq!(document(&h, a.id)["drive"], "d1", "#{}", a.id);
        }
    }

    /// A submit that names no drive makes a submission with none, whose
    /// record holds no `drive` key, and a record with no drive reads and
    /// writes as before.
    #[test]
    fn a_submission_with_no_drive_names_none() {
        let h = Host::new();
        h.place("b1");
        let accepted = h
            .sluice()
            .submit_group(&h.group(&["b1"], &[]))
            .unwrap()
            .unwrap();
        let id = accepted[0].id;
        assert_eq!(line(&h).subs[&id].drive, None);
        let doc = document(&h, id);
        assert!(doc.get("drive").is_none(), "{doc}");
        let s: Submission = serde_json::from_value(doc.clone()).unwrap();
        assert_eq!(serde_json::to_value(&s).unwrap(), doc);
    }

    /// Each place's earlier submission is named as the one that the branch's
    /// lead withdraws for it.
    #[test]
    fn each_places_earlier_submission_is_withdrawn() {
        let h = Host::new();
        h.place("b1");
        h.place("b2");
        h.sluice()
            .submit_group(&h.group(&["b1"], &[]))
            .unwrap()
            .unwrap();
        let accepted = h
            .sluice()
            .submit_group(&h.group(&["b1", "b2"], &[]))
            .unwrap()
            .unwrap();
        assert_eq!(accepted[0].withdrew, vec![1]);
        assert!(accepted[1].withdrew.is_empty());
        let s = h.sluice();
        assert_eq!(s.state(2).unwrap().unwrap().attempt, 2);
    }

    /// A policy field no sluice yet reads leaves the branch guarded; every
    /// reading but guarding's refuses it.
    #[test]
    fn guarding_passes_over_a_field_it_does_not_know() {
        let h = Host::new();
        *h.policy.borrow_mut() = "[branches.main]\nlater = true\n[later]\nx = 1\n".into();
        let tip = Rev::new("tip");
        assert!(h.sluice().guarding().protects(BRANCH, &tip).unwrap());
        assert!(!h.sluice().guarding().protects("unit/x", &tip).unwrap());
        let guarded_by = |branch| h.sluice().guarding().guarded_by(branch, &tip).unwrap();
        assert_eq!(guarded_by(BRANCH), Some(GuardedBy::Name));
        assert_eq!(guarded_by("unit/x"), None);
        let e = format!("{:#}", h.sluice().protects(BRANCH, &tip).unwrap_err());
        assert!(e.contains("later"), "{e}");
    }

    /// A branch whose policy has a manual `[quarantine]` table naming
    /// `member-7f3a` lists each test on the list with its task and state,
    /// and a test found flaky waits for an approval of its entry by
    /// `member-7f3a`; once one counts, it waits no more; a branch with no
    /// table shows no list.
    #[test]
    fn a_branchs_status_lists_its_quarantine() {
        const REFUND: &str = "app::cli::a_refund_is_refused";
        let f = sluice_fakes::Fakes::new();
        f.world.init(
            "main",
            &[(
                POLICY_PATH,
                "[branches.main]\nrequire = [\"#gate\"]\n\n[quarantine]\n\
                 policy = \"manual\"\napprovers = [\"member-7f3a\"]\n",
            )],
        );
        f.world.init(
            "bolt/a",
            &[(
                POLICY_PATH,
                "[branches.\"bolt/a\"]\nrequire = [\"#gate\"]\n",
            )],
        );
        let row = |test: &str, state| sluice_seams::QuarantineRow {
            task: "app:test".into(),
            test: test.into(),
            state,
            branch: Some("main".into()),
            combination: Some("c1".into()),
            found_at: "2026-12-14T10:00:00Z".into(),
            quarantined_at: None,
            approvers: Vec::new(),
            passes: 0,
            released_at: None,
            moved: false,
            cause: None,
        };
        f.quarantine.set(vec![
            row(REFUND, sluice_seams::QuarantineState::Flaky),
            row(
                "app::cli::totals_add_up",
                sluice_seams::QuarantineState::Quarantined,
            ),
        ]);
        let seams = Seams {
            checkout: &f.checkout,
            tests: &f.tests,
            branch: &f.branch,
            driver: &f.driver,
            state: &f.state,
            deliveries: &f.deliveries,
            approvals: &f.approvals,
            quarantine: &f.quarantine,
        };
        let s = Sluice::new(seams, &Noon);
        let q = s.status("main").unwrap().quarantine.expect("main's list");
        let tests: Vec<(&str, &str, sluice_seams::QuarantineState)> = q
            .tests
            .iter()
            .map(|t| (t.task.as_str(), t.test.as_str(), t.state))
            .collect();
        assert_eq!(
            tests,
            [
                ("app:test", REFUND, sluice_seams::QuarantineState::Flaky),
                (
                    "app:test",
                    "app::cli::totals_add_up",
                    sluice_seams::QuarantineState::Quarantined
                ),
            ]
        );
        let entry = crate::quarantine::entry("acme/shop", "app:test", REFUND);
        assert_eq!(
            q.waits,
            [QuarantineWait {
                task: "app:test".into(),
                test: REFUND.into(),
                entry: entry.clone(),
                approvers: vec!["member-7f3a".into()],
            }]
        );
        assert!(q.gate && q.unread.is_none());
        let json = serde_json::to_value(&q).unwrap();
        assert_eq!(
            json["waits"][0]["approvers"],
            serde_json::json!(["member-7f3a"])
        );

        f.approvals.approve("local", &entry, "member-7f3a");
        assert!(s
            .status("main")
            .unwrap()
            .quarantine
            .unwrap()
            .waits
            .is_empty());
        assert_eq!(s.status("bolt/a").unwrap().quarantine, None);
    }

    /// A manual branch's status lists each submission whose head no
    /// approval the gate counts names, with its full head and the branch's
    /// approvers, and leaves it out of the chain; where the approvals
    /// cannot be read, it lists every queued submission with the read's
    /// words. An auto branch's status holds neither (design.md D6).
    #[test]
    fn status_says_which_head_waits_for_an_approval() {
        let f = sluice_fakes::Fakes::new();
        f.world.init(
            "main",
            &[(
                POLICY_PATH,
                "[branches.main]\nrequire = [\"#gate\"]\npolicy = \"manual\"\n\
                 approvers = [\"member-7f3a\", \"member-91c2\"]\n",
            )],
        );
        f.world.init(
            "bolt/a",
            &[(
                POLICY_PATH,
                "[branches.\"bolt/a\"]\nrequire = [\"#gate\"]\n",
            )],
        );
        let seams = Seams {
            checkout: &f.checkout,
            tests: &f.tests,
            branch: &f.branch,
            driver: &f.driver,
            state: &f.state,
            deliveries: &f.deliveries,
            approvals: &f.approvals,
            quarantine: &sluice_seams::NoQuarantine,
        };
        let s = Sluice::new(seams, &Noon);
        let submit = |branch: &str, worktree: &str| -> (u64, Rev) {
            let head = f.world.work(&f.world.tip(branch), &[(worktree, Some("1"))]);
            f.world.session(worktree, "agent", &head);
            let id = s
                .submit(&SubmitRequest {
                    head: SubmitHead::Worktree(worktree.into()),
                    branch: branch.into(),
                    after: vec![],
                    priority: 0,
                    subject: None,
                    trace: None,
                    drive: None,
                })
                .unwrap()
                .unwrap()
                .id;
            (id, head)
        };
        let (four, head) = submit("main", "unit/a");
        let (five, approved) = submit("main", "unit/b");
        f.approvals
            .approve("local", approved.as_str(), "member-91c2");
        let approvers = vec!["member-7f3a".to_string(), "member-91c2".to_string()];

        let main = s.status("main").unwrap();
        assert_eq!(
            main.awaiting_approval,
            [AwaitingApproval {
                submission: four,
                artifact: head,
                approvers: approvers.clone(),
                approvals: 1,
                approved_by: Vec::new(),
            }]
        );
        assert_eq!(main.approvals_unread, None);
        assert_eq!(main.chain, [five]);

        f.approvals.unread(Some("this host reads no approvals"));
        let main = s.status("main").unwrap();
        let waiting: Vec<u64> = main
            .awaiting_approval
            .iter()
            .map(|a| a.submission)
            .collect();
        assert_eq!(waiting, [four, five]);
        assert!(main
            .awaiting_approval
            .iter()
            .all(|a| a.approvers == approvers && a.approved_by.is_empty()));
        assert_eq!(
            main.approvals_unread.as_deref(),
            Some("this host reads no approvals")
        );
        assert!(main.chain.is_empty(), "{:?}", main.chain);

        let (one, _) = submit("bolt/a", "unit/c");
        let auto = s.status("bolt/a").unwrap();
        assert!(auto.awaiting_approval.is_empty());
        assert_eq!(auto.approvals_unread, None);
        assert_eq!(auto.chain, [one]);
    }

    /// A manual branch that asks for two approvals gives each waiting
    /// submission the number it asks for and the approvers counted for its
    /// head, one approver's two approvals counted once
    /// (`a-manual-gate-asks-for-a-number-of-approvals-one-unless-set@882eb460356b`).
    #[test]
    fn status_gives_the_approvals_a_head_has_and_the_number_it_asks_for() {
        let f = sluice_fakes::Fakes::new();
        f.world.init(
            "main",
            &[(
                POLICY_PATH,
                "[branches.main]\nrequire = [\"#gate\"]\npolicy = \"manual\"\n\
                 approvers = [\"member-7f3a\", \"member-91c2\", \"member-c044\"]\n\
                 approvals = 2\n",
            )],
        );
        let seams = Seams {
            checkout: &f.checkout,
            tests: &f.tests,
            branch: &f.branch,
            driver: &f.driver,
            state: &f.state,
            deliveries: &f.deliveries,
            approvals: &f.approvals,
            quarantine: &sluice_seams::NoQuarantine,
        };
        let s = Sluice::new(seams, &Noon);
        let head = f.world.work(&f.world.tip("main"), &[("unit/a", Some("1"))]);
        f.world.session("unit/a", "agent", &head);
        let four = s
            .submit(&SubmitRequest {
                head: SubmitHead::Worktree("unit/a".into()),
                branch: "main".into(),
                after: vec![],
                priority: 0,
                subject: None,
                trace: None,
                drive: None,
            })
            .unwrap()
            .unwrap()
            .id;
        f.approvals.approve("local", head.as_str(), "member-91c2");
        f.approvals.approve("local", head.as_str(), "member-91c2");

        let main = s.status("main").unwrap();
        assert_eq!(
            main.awaiting_approval,
            [AwaitingApproval {
                submission: four,
                artifact: head,
                approvers: ["member-7f3a", "member-91c2", "member-c044"]
                    .map(String::from)
                    .to_vec(),
                approvals: 2,
                approved_by: vec!["member-91c2".to_string()],
            }]
        );
        assert!(main.chain.is_empty(), "{:?}", main.chain);
    }

    /// Whether a branch is in play is read from its records alone, no
    /// revision and no policy read: none while nothing is queued, under
    /// test or to release; one queued submission is in play, and so is a
    /// combination under test whose submission was withdrawn, and then a
    /// checkout whose release failed, until it is released.
    #[test]
    fn in_play_reads_the_records_alone() {
        let f = sluice_fakes::Fakes::new();
        f.world.init(
            "main",
            &[(POLICY_PATH, "[branches.main]\nrequire = [\"#gate\"]\n")],
        );
        let seams = Seams {
            checkout: &f.checkout,
            tests: &f.tests,
            branch: &f.branch,
            driver: &f.driver,
            state: &f.state,
            deliveries: &f.deliveries,
            approvals: &f.approvals,
            quarantine: &sluice_seams::NoQuarantine,
        };
        let s = Sluice::new(seams, &Noon);
        let (revisions, files) = (f.world.revision_reads(), f.world.file_reads());
        assert!(!s.in_play("main").unwrap());
        assert!(!s.in_play("none").unwrap());
        assert_eq!(f.world.revision_reads(), revisions);
        assert_eq!(f.world.file_reads(), files);

        let head = f.world.work(&f.world.tip("main"), &[("a", Some("1"))]);
        f.world.session("unit/a", "agent", &head);
        s.submit(&SubmitRequest {
            head: SubmitHead::Worktree("unit/a".into()),
            branch: "main".into(),
            after: vec![],
            priority: 0,
            subject: None,
            trace: None,
            drive: None,
        })
        .unwrap()
        .unwrap();
        let in_play = || {
            let (revisions, files) = (f.world.revision_reads(), f.world.file_reads());
            let in_play = s.in_play("main").unwrap();
            assert_eq!(f.world.revision_reads(), revisions);
            assert_eq!(f.world.file_reads(), files);
            in_play
        };
        assert!(in_play());

        f.world.task("a:test", "");
        f.world.hold_runs(true);
        s.step("main").unwrap();
        s.withdraw(1, &Requester::Operator).unwrap().unwrap();
        let line = s.read_line("main").unwrap();
        assert!(line.subs.values().all(|s| s.state.is_out()));
        assert!(in_play(), "its run goes on");

        f.world.fail_next_release();
        s.step("main").unwrap();
        let line = s.read_line("main").unwrap();
        assert!(line.doc.candidates.is_empty());
        assert_eq!(f.world.live_places().len(), 1);
        assert!(in_play(), "a checkout to release");

        s.step("main").unwrap();
        assert!(f.world.live_places().is_empty());
        assert!(!in_play());
    }
}

#[cfg(test)]
mod forecasts {
    use chrono::{DateTime, TimeZone, Utc};
    use sluice_fakes::Fakes;

    use super::*;
    use crate::policy::POLICY_PATH;
    use crate::{Clock, Seams};

    const POLICY: &str = "[branches.main]\nrequire = [\"#gate\"]\nparallel = 4\n";

    struct Noon;

    impl Clock for Noon {
        fn now(&self) -> DateTime<Utc> {
            Utc.with_ymd_and_hms(2026, 10, 29, 12, 0, 0).unwrap()
        }
    }

    fn sluice(f: &Fakes) -> Sluice<'_> {
        let seams = Seams {
            checkout: &f.checkout,
            tests: &f.tests,
            branch: &f.branch,
            driver: &f.driver,
            state: &f.state,
            deliveries: &f.deliveries,
            approvals: &f.approvals,
            quarantine: &sluice_seams::NoQuarantine,
        };
        Sluice::new(seams, &Noon)
    }

    fn submit(s: &Sluice<'_>, worktree: &str) -> u64 {
        let req = SubmitRequest {
            head: SubmitHead::Worktree(worktree.into()),
            branch: "main".into(),
            after: Vec::new(),
            priority: 0,
            subject: None,
            trace: None,
            drive: None,
        };
        s.submit(&req).unwrap().unwrap().id
    }

    /// `main` with `#1` under test, its combination formed on `main`'s
    /// revision, and `#2` queued behind it; and a head of `unit/c` that
    /// conflicts with `#1`.
    fn queued() -> (Fakes, Rev, Rev) {
        let f = Fakes::new();
        let tip = f.world.init("main", &[(POLICY_PATH, POLICY), ("lib", "1")]);
        f.world.task("a:test", "");
        f.world.hold_runs(true);
        let one = f.world.work(&tip, &[("lib", Some("2"))]);
        f.world.session("unit/a", "agent-a", &one);
        let two = f.world.work(&tip, &[("other", Some("x"))]);
        f.world.session("unit/b", "agent-b", &two);
        let s = sluice(&f);
        assert_eq!(submit(&s, "unit/a"), 1);
        s.step("main").unwrap();
        assert_eq!(submit(&s, "unit/b"), 2);
        let head = f.world.work(&tip, &[("lib", Some("3"))]);
        (f, head, one)
    }

    fn view(s: &Sluice<'_>) -> BranchView {
        s.overview(None)
            .unwrap()
            .into_iter()
            .find(|v| v.branch == "main")
            .expect("main has records")
    }

    /// A forecast formed on a reader's read of the queue is the forecast
    /// the records of the same queue give: the same revision, the same
    /// submissions ahead, and the same conflict, named with whom.
    #[test]
    fn a_forecast_from_a_view_is_the_forecast_from_the_records() {
        let (f, head, _) = queued();
        let s = sluice(&f);
        let tip = f.world.tip("main");
        let view = view(&s);
        assert_eq!(view.revision.as_ref(), Some(&tip));
        assert!(view.candidates.iter().any(|c| c.on.as_ref() == Some(&tip)));
        let records = s
            .forecast_onto(&head, "unit/c", "main", tip, &[], true)
            .unwrap();
        let read = s
            .forecast_read(&view, &head, "unit/c", &[])
            .unwrap()
            .expect("formed on the read")
            .unwrap();
        assert_eq!(read, records);
        assert_eq!(read.ahead, [1, 2]);
        let Forecast::Conflict { paths, with } = &read.forecast else {
            panic!("no conflict: {read:?}");
        };
        assert_eq!(paths, &["lib"]);
        let with: Vec<(u64, &str)> = with
            .iter()
            .map(|c| (c.id, c.from.worktree.as_str()))
            .collect();
        assert_eq!(with, [(1, "unit/a")]);
    }

    /// A read that names no revision of the branch, one that could not read
    /// it, or one from before the revisions a combination was formed on
    /// were named, is no read to form on.
    #[test]
    fn a_view_with_no_revision_gives_none() {
        let (f, head, _) = queued();
        let s = sluice(&f);
        let mut none = view(&s);
        none.revision = None;
        assert_eq!(s.forecast_read(&none, &head, "unit/c", &[]).unwrap(), None);
        let mut before = view(&s);
        before.candidates[0].on = None;
        assert_eq!(
            s.forecast_read(&before, &head, "unit/c", &[]).unwrap(),
            None
        );
        let unread = BranchView::unread("main", &anyhow::anyhow!("refused"));
        assert_eq!(
            s.forecast_read(&unread, &head, "unit/c", &[]).unwrap(),
            None
        );
    }

    /// Where the host lacks a queued submission's head, or the head
    /// forecast, the read is not formed on. The records' forecast, after its
    /// ask, leaves out a submission whose head the host still lacks, naming
    /// it, and forms again a round's combination the host lacks, which
    /// gives the same forecast as taking it.
    #[test]
    fn a_missing_head_gives_none() {
        let (f, head, one) = queued();
        let s = sluice(&f);
        let tip = f.world.tip("main");
        let read = view(&s);
        let whole = s
            .forecast_onto(&head, "unit/c", "main", tip.clone(), &[], true)
            .unwrap();
        assert_eq!(whole.ahead, [1, 2]);
        assert!(whole.left_out.is_empty());
        f.world.lack(&one, true);
        assert_eq!(s.forecast_read(&read, &head, "unit/c", &[]).unwrap(), None);
        f.world.lack(&one, false);
        f.world.lack(&head, true);
        assert_eq!(s.forecast_read(&read, &head, "unit/c", &[]).unwrap(), None);
        f.world.lack(&head, false);
        f.world.lack(&one, true);
        let formed = s
            .forecast_onto(&head, "unit/c", "main", tip.clone(), &[], true)
            .unwrap();
        assert_eq!(formed.ahead, [2]);
        let left = LeftOut {
            id: 1,
            host: Some("this-host".into()),
        };
        assert_eq!(formed.left_out, [left]);
        assert_eq!(formed.forecast, Forecast::Clear, "#1 left out");
        f.world.lack(&one, false);
        let combination = s
            .read_line("main")
            .unwrap()
            .doc
            .candidates
            .iter()
            .find(|c| c.submissions == [1])
            .expect("#1's combination")
            .revision
            .clone();
        f.world.lack(&combination, true);
        let again = s
            .forecast_onto(&head, "unit/c", "main", tip, &[], true)
            .unwrap();
        assert_eq!(again, whole, "formed again, the same forecast");
    }
}
