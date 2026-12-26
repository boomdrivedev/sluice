//! What a decision says of the branch: each [`Change`] in the [`form`] that
//! the function keeps in memory.
//!
//! [`super::record::apply`] reads that form alone, so what a decision does
//! to the branch it was made on is what each reader of its events makes of it.
//! Words that only a person reads are cut to their bound with the count of
//! the characters left out. A name, a target and a list that a verdict
//! rests on are never cut.

use sha2::{Digest as _, Sha256};
use sluice_seams::{Brought, NotRun, Outcome, Printed, Rev, Source, StartFailed, TaskTests};

use super::record::Writer;
use super::{form, Change, Judged, RunRead, RunRef, WhyDropped};
use crate::line::Line;
use crate::policy::POLICY_PATH;
use crate::records::{
    CandidateState, CheckOutcome, FailedTask, FlakyKey, HeldEntry, RecordedTests, RefusedWrite,
    SystemRun, SETTINGS_CHECK,
};

/// How many paths a change names before it says how many more there are.
const PATHS: usize = 50;

/// How many failed dependencies a failed check names.
const FAILED_BY: usize = 8;

/// The longest words that a person reads, in characters.
const WORDS: usize = 2000;

/// The longest words of one check.
const SHORT_WORDS: usize = 200;

/// The run of a combination that stands for the checks of the gate that it
/// drops with their tasks: it is never opened, and it ends with no result of
/// each of them.
const DROPPED: &str = "dropped";

/// The run of a combination that stands for the reading of its settings
/// where no run of it was opened: what the settings check refused of its tree
/// is what it printed.
const SETTINGS: &str = "settings";

/// Why a check that a combination drops has no result.
pub(super) const NOT_ASKED: &str = "the combination drops it with its tasks";

/// What a decision says, and the small files that its changes name by their
/// digest, each to be kept before the decision is written.
#[derive(Clone, Debug, Default)]
pub(super) struct Said {
    /// The named changes, in order.
    pub changes: Vec<form::Change>,
    /// The files.
    pub files: Brought,
}

/// The id of a run: what owns it, and its place among the owner's runs.
pub(super) fn run_id(run: &RunRef) -> form::Id {
    form::Id(format!("{}/{}", run.owner, run.run))
}

/// The run that `id` names, as [`run_id`] made it.
pub(crate) fn run_ref(id: &str) -> Option<RunRef> {
    let (owner, run) = id.rsplit_once('/')?;
    Some(RunRef {
        owner: owner.into(),
        run: run.parse().ok()?,
    })
}

/// How much of a combination's revision a pool's claim holds: enough to
/// tell combinations apart, and short, since a person reads the claim.
const CLAIM_REVISION: usize = 12;

/// The claim of the pool `pool` for run `n` of its branch, a run of
/// `combination`: `pool/<pool>/<n>-<revision>`. `n` counts within one
/// branch, and a pool finds a job by its claim in the whole repository, so
/// the revision keeps an older branch's job of the same number from being
/// read as this claim's
/// (`a-run-is-taken-only-by-a-written-claim@678ec5ad62ac`). The revision
/// stands in the last segment, since a pool's job, whose sluice may be
/// older, reads the pool as all that stands before the last `/`.
pub(crate) fn pool_claim(pool: &str, n: u64, combination: &Rev) -> String {
    let revision: String = combination.as_str().chars().take(CLAIM_REVISION).collect();
    format!("pool/{pool}/{n}-{revision}")
}

/// The pool that `claim` names, and the number of its job.
pub(super) fn pool_job(claim: &str) -> Option<(&str, u64)> {
    let (pool, job) = claim.strip_prefix("pool/")?.rsplit_once('/')?;
    let (n, _) = job.split_once('-')?;
    Some((pool, n.parse().ok()?))
}

/// The combination whose dropped checks the run `id` stands for.
pub(super) fn dropped_of(id: &str) -> Option<&str> {
    id.strip_suffix(DROPPED)?.strip_suffix('/')
}

/// The combination that no run was opened for, since the settings check
/// refused its tree, which the run `id` stands for.
pub(super) fn settings_of(id: &str) -> Option<&str> {
    id.strip_suffix(SETTINGS)?.strip_suffix('/')
}

/// `text` with a stand-in for each secret and each path of this computer,
/// since the store refuses an event that holds one: every copy of it gets
/// the event.
fn clean(text: &str) -> String {
    weir_words::clean(text, &weir_words::Known::default()).words
}

/// Words that say nothing are said so, since the form holds at least one
/// character.
fn said(text: &str, most: usize) -> String {
    match text.is_empty() {
        true => "nothing was said".into(),
        false => crate::told::cut(&clean(text), most),
    }
}

fn read_of(of: crate::refused::Of) -> form::ReadOf {
    match of {
        crate::refused::Of::Remote => form::ReadOf::Remote,
        crate::refused::Of::Intake => form::ReadOf::Intake,
        crate::refused::Of::Pool => form::ReadOf::Pool,
    }
}

fn words(text: &str) -> form::Words {
    form::Words(said(text, WORDS))
}

fn words_or_none(text: Option<&str>) -> form::WordsOrNone {
    form::WordsOrNone(text.map(|t| said(t, WORDS)))
}

fn short(text: &str) -> form::ShortWords {
    form::ShortWords(said(text, SHORT_WORDS))
}

fn short_or_none(text: Option<&str>) -> form::ShortWordsOrNone {
    form::ShortWordsOrNone(text.map(|t| said(t, SHORT_WORDS)))
}

/// The highest whole number that the store's schema has, the highest that
/// every reader of JSON holds exactly. A bound that says "no bound" is above.
const MOST: i64 = (1 << 53) - 1;

fn whole(n: impl TryInto<i64>) -> i64 {
    n.try_into().unwrap_or(MOST).min(MOST)
}

pub(super) fn count(n: impl TryInto<i64>) -> form::Count {
    form::Count(whole(n))
}

pub(super) fn count_or_none(n: Option<impl TryInto<i64>>) -> form::CountOrNone {
    form::CountOrNone(n.map(whole))
}

fn revision(at: &Rev) -> form::Revision {
    form::Revision(at.0.clone())
}

fn revision_or_none(at: Option<&Rev>) -> form::RevisionOrNone {
    form::RevisionOrNone(at.map(|r| r.0.clone()))
}

fn submission(id: u64) -> form::Submission {
    form::Submission(whole(id))
}

fn submissions(ids: &[u64]) -> Vec<form::Submission> {
    ids.iter().copied().map(submission).collect()
}

fn checks(names: &[String]) -> Vec<form::Check> {
    names.iter().cloned().map(form::Check).collect()
}

fn agent(text: &str) -> form::Agent {
    form::Agent(text.into())
}

/// The page of a pool's job, where it is an address that the form takes.
fn page(at: Option<&str>) -> form::AddressOrNone {
    let taken = |at: &&str| at.starts_with("https://") && at.chars().count() <= 300;
    form::AddressOrNone(at.filter(taken).map(str::to_string))
}

fn name(text: &str) -> form::Name {
    form::Name(text.into())
}

fn name_or_none(text: Option<&str>) -> form::NameOrNone {
    form::NameOrNone(text.map(str::to_string))
}

fn time(at: &str) -> form::Time {
    form::Time(at.into())
}

fn id(text: &str) -> form::Id {
    form::Id(text.into())
}

/// The first [`PATHS`] of `paths`, and how many more there are.
fn paths(paths: &[String]) -> (Vec<form::Path>, form::Count) {
    let first = paths.iter().take(PATHS).cloned().map(form::Path).collect();
    (first, count(paths.len().saturating_sub(PATHS)))
}

/// The digest that a file is kept under.
pub(crate) fn digest(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

fn verdict(state: CandidateState) -> form::CombinationResult {
    match state {
        CandidateState::Passed => form::CombinationResult::Passed,
        CandidateState::TimedOut => form::CombinationResult::TimedOut,
        CandidateState::NotPassed => form::CombinationResult::NotPassed,
        CandidateState::Failed | CandidateState::Formed | CandidateState::Testing => {
            form::CombinationResult::Failed
        }
    }
}

pub(super) fn outcome(outcome: Outcome) -> form::Outcome {
    match outcome {
        Outcome::Pass => form::Outcome::Pass,
        Outcome::Fail => form::Outcome::Fail,
    }
}

/// The words of one check that has no outcome, or of one whose failure needs
/// them: a check that its run left out within the bound says why it was left
/// out, and one that the check profile refused says why its key is not borne
/// out.
fn failed_check(f: &FailedTask) -> form::FailedCheck {
    form::FailedCheck {
        failed_by: checks(&f.failed_by[..f.failed_by.len().min(FAILED_BY)]),
        failed_by_left_out: count(
            f.failed_by_left_out + f.failed_by.len().saturating_sub(FAILED_BY),
        ),
        flaky: form::FlakyOrNone(f.flaky.as_ref().map(flaky)),
        hash: form::KeyOrNone((!f.hash.is_empty()).then(|| f.hash.clone())),
        not_run: short_or_none(f.not_run.as_deref()),
        system: name_or_none(f.system.as_deref()),
        task: form::Check(f.task.clone()),
        unsigned: short_or_none(f.unsigned.as_deref()),
        unsigned_pass: short_or_none(f.unsigned_pass.as_deref()),
    }
}

fn flaky(k: &FlakyKey) -> form::FlakyOrNoneInner {
    form::FlakyOrNoneInner {
        at: form::TimeOrNone(k.at.clone()),
        here: outcome(k.here),
        host: name_or_none(k.host.as_deref()),
        other: form::OtherResult {
            at: time(&k.other.at),
            branch: form::Branch(k.other.branch.clone()),
            host: name_or_none(k.other.host.as_deref()),
            outcome: outcome(k.other.outcome),
            revision: revision(&k.other.combination),
        },
    }
}

fn not_run(n: &NotRun) -> form::NotRun {
    form::NotRun {
        key: form::KeyOrNone(n.key.clone()),
        reason: short(&n.reason),
        task: form::Check(n.task.clone()),
    }
}

/// The opening of `r`, the run that `run` names. Said again of a run that
/// stands, it gives the run's checks anew, and that a computer that lives
/// may take it.
fn opened(run: &RunRef, r: &SystemRun) -> form::Change {
    let follows = r.follows.map(|n| {
        let before = RunRef {
            owner: run.owner.clone(),
            run: n,
        };
        run_id(&before).0
    });
    form::Change::RunOpened {
        checks: checks(&r.checks),
        follows: form::IdOrNone(follows),
        no_replay: form::Bool(r.no_replay),
        run: run_id(run),
        system: name_or_none(r.system.as_deref()),
    }
}

/// The end of `check`, failed by the tasks `by` and as many more.
fn check_end(
    check: &str,
    end: &CheckOutcome,
    why: Option<&str>,
    (by, more): (&[String], usize),
) -> form::CheckEnd {
    let (outcome, own) = match end {
        CheckOutcome::Passed => (form::EndOutcome::Passed, None),
        CheckOutcome::Failed => (form::EndOutcome::Failed, None),
        CheckOutcome::Unproven => (form::EndOutcome::Unproven, None),
        CheckOutcome::None { why } => (form::EndOutcome::None, Some(why.as_str())),
    };
    form::CheckEnd {
        check: form::Check(check.into()),
        failed_by: form::CheckOrNone(by.first().cloned()),
        failed_by_left_out: count(more + by.len().saturating_sub(1)),
        outcome,
        why: short_or_none(own.or(why)),
    }
}

/// What the settings check refused, each in its words.
fn refusals<'r>(refused: impl IntoIterator<Item = &'r sluice_seams::SettingsRefusal>) -> String {
    let words: Vec<String> = refused.into_iter().map(ToString::to_string).collect();
    words.join("; ")
}

/// Words that a person reads beside what failed in a run, each on a line of
/// the why of its end.
#[derive(Clone, Debug, Default)]
pub(super) struct Told {
    /// What the executor refused the run.
    pub refused: Option<String>,
    /// Why what it refused could not be read.
    pub refusals_unread: Option<String>,
    /// Why the list of quarantined tests could not be read.
    pub quarantine_unread: Option<String>,
}

/// How a place of a preview begins in the store, where no branch's own
/// checkout does.
pub(crate) const PREVIEW: &str = "preview/";

/// What a result's test report said, as it is kept.
fn document(tests: &RecordedTests) -> Vec<u8> {
    crate::records::to_document(tests)
}

/// The digest of that.
pub(super) fn tests_digest(tests: &RecordedTests) -> String {
    digest(&document(tests))
}

const REFUSALS_UNREAD: &str = "what the executor refused could not be read: ";
const QUARANTINE_UNREAD: &str = "the list of quarantined tests could not be read: ";

impl Told {
    fn of(read: &RunRead) -> Self {
        let detail = read.detail.as_ref();
        Self {
            refused: detail.and_then(|d| d.refused.clone()),
            refusals_unread: detail.and_then(|d| d.refusals_unread.clone()),
            quarantine_unread: read.quarantine_unread.clone(),
        }
    }

    fn say(&self) -> Option<String> {
        let refusals = self.refusals_unread.as_ref();
        let quarantine = self.quarantine_unread.as_ref();
        let all: Vec<String> = [
            refusals.map(|w| format!("{REFUSALS_UNREAD}{}", one_line(w))),
            quarantine.map(|w| format!("{QUARANTINE_UNREAD}{}", one_line(w))),
            self.refused.clone(),
        ]
        .into_iter()
        .flatten()
        .collect();
        (!all.is_empty()).then(|| all.join("\n"))
    }

    /// The words that `why` holds.
    pub(super) fn read(why: &str) -> Self {
        let mut beside = Self::default();
        let mut refused = Vec::new();
        for line in why.lines() {
            if let Some(w) = line.strip_prefix(REFUSALS_UNREAD) {
                beside.refusals_unread = Some(w.into());
            } else if let Some(w) = line.strip_prefix(QUARANTINE_UNREAD) {
                beside.quarantine_unread = Some(w.into());
            } else {
                refused.push(line);
            }
        }
        beside.refused = (!refused.is_empty()).then(|| refused.join("\n"));
        beside
    }
}

fn one_line(words: &str) -> String {
    words
        .split('\n')
        .map(str::trim)
        .collect::<Vec<_>>()
        .join(" ")
}

/// The id of an event, a UUID that its maker makes of `parts`, which no other
/// event has together.
pub(crate) fn event_id(parts: &[&[u8]]) -> String {
    let mut hash = Sha256::new();
    for part in parts {
        hash.update((part.len() as u64).to_be_bytes());
        hash.update(part);
    }
    let mut bytes = [0; 16];
    bytes.copy_from_slice(&hash.finalize()[..16]);
    // The version that RFC 9562 keeps for an id made in its maker's own way,
    // and its variant.
    bytes[6] = bytes[6] & 0x0f | 0x80;
    bytes[8] = bytes[8] & 0x3f | 0x80;
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    [
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..],
    ]
    .join("-")
}

/// The digest that what a run `printed` is kept under.
pub fn output_digest(printed: &Printed) -> String {
    digest(&crate::records::to_document(printed))
}

impl Said {
    /// Nothing said yet, by a computer that keeps what failed runs printed
    /// in the folder `outputs`.
    pub(super) fn kept_in(outputs: &str) -> Said {
        Said {
            changes: Vec::new(),
            files: Brought {
                folder: outputs.into(),
                ..Brought::default()
            },
        }
    }

    /// Keeps `bytes` under their digest, which this gives, on `host`'s disk.
    pub(super) fn file(&mut self, bytes: Vec<u8>, host: &str) -> form::File {
        let digest = digest(&bytes);
        self.files.small.insert(digest.clone(), bytes);
        form::File {
            digest: form::Digest(digest),
            host: name_or_none(Some(host)),
        }
    }

    /// Keeps what a run `printed`, one object, on `host`'s disk.
    fn printed(&mut self, printed: Printed, host: &str) -> form::FileOrNone {
        let digest = output_digest(&printed);
        self.files.outputs.insert(digest.clone(), printed);
        form::FileOrNone(Some(form::FileOrNoneInner {
            digest: form::Digest(digest),
            host: name_or_none(Some(host)),
        }))
    }

    /// Says `change`, which `by` makes of `line`.
    pub(super) fn say(&mut self, line: &Line, by: Writer<'_>, change: &Change) {
        match change {
            Change::Submitted(new) => self.changes.push(form::Change::Submitted {
                after: submissions(&new.after),
                agent: agent(&new.from.agent),
                attempt: count(new.attempt),
                drive: form::IdOrNone(new.drive.clone()),
                from_head: form::BranchOrNone(new.from.head.clone()),
                group: form::IdOrNone(new.group.map(|g| g.to_string())),
                head: revision(&new.head),
                host: name_or_none(new.from.host.as_deref()),
                priority: form::Priority(new.priority),
                subject: form::TitleOrNone(new.subject.as_deref().map(crate::told::title)),
                submission: submission(new.submission),
                submitted_at: time(by.at),
                takes: form::BaseCommitOrNone(new.takes.as_ref().map(|base| {
                    form::BaseCommitOrNoneInner {
                        branch: form::Branch(base.clone()),
                    }
                })),
                work: form::Work(new.from.worktree.clone()),
            }),
            Change::Withdrawn {
                submission: n,
                by,
                handed_over_to,
            } => self.changes.push(form::Change::Withdrawn {
                by: agent(by),
                handed_over_to: name_or_none(handed_over_to.as_deref()),
                submission: submission(*n),
            }),
            Change::Amended {
                submission: n,
                after,
                priority,
            } => self.changes.push(form::Change::Amended {
                after: submissions(after),
                priority: form::Priority(*priority),
                submission: submission(*n),
            }),
            Change::Conflicted {
                submission: n,
                paths: files,
                with,
            } => {
                let (paths, _) = paths(files);
                self.changes.push(form::Change::Conflicted {
                    paths,
                    submission: submission(*n),
                    with: with.iter().map(|c| submission(c.id)).collect(),
                });
            }
            Change::Blamed {
                submission: n,
                combination,
                ..
            } => self.changes.push(form::Change::Blamed {
                combination: id(combination),
                submission: submission(*n),
            }),
            _ => {
                self.combinations(line, by, change);
                self.runs(line, by, change);
                self.landings(line, change);
                self.facts(line, by, change);
            }
        }
    }

    /// What is said of a combination.
    fn combinations(&mut self, line: &Line, by: Writer<'_>, change: &Change) {
        match change {
            Change::Combined {
                combination,
                on,
                revision: at,
                submissions: ids,
                every_check,
            } => self.changes.push(form::Change::Combined {
                combination: id(combination),
                every_check: form::Bool(*every_check),
                on: revision(on),
                revision: revision(at),
                submissions: submissions(ids),
            }),
            // Said again, a combination keeps its runs and is under test.
            Change::EveryCheck { combination } | Change::TestedAgain { combination } => {
                let every = matches!(change, Change::EveryCheck { .. });
                let Some(c) = line.candidate(combination) else {
                    return;
                };
                self.changes.push(form::Change::Combined {
                    combination: id(combination),
                    every_check: form::Bool(every || c.every_check),
                    on: revision(&c.on),
                    revision: revision(&c.revision),
                    submissions: submissions(&c.submissions),
                });
            }
            Change::CombinationDropped { combination, .. } => {
                self.changes.push(form::Change::CombinationDropped {
                    combination: id(combination),
                });
            }
            Change::NotAsked {
                combination,
                checks: dropped,
            } => {
                let none = CheckOutcome::None {
                    why: NOT_ASKED.into(),
                };
                self.changes.push(form::Change::RunEnded {
                    detail: form::DetailOrNone(None),
                    kept_out: Vec::new(),
                    never_cached: Vec::new(),
                    outcomes: dropped
                        .iter()
                        .map(|c| check_end(c, &none, None, (&[], 0)))
                        .collect(),
                    output: form::FileOrNone(None),
                    page: page(None),
                    run: form::Id(format!("{combination}/{DROPPED}")),
                    timed_out: form::Bool(false),
                    untaken: form::Bool(false),
                    why: form::WordsOrNone(None),
                });
            }
            Change::Judged(judged) => {
                let Some(c) = line.candidate(&judged.combination) else {
                    return;
                };
                // What this verdict says of a check stands in place of what
                // its run's end said.
                let said = |f: &&FailedTask| {
                    let same = |j: &FailedTask| {
                        j.task == f.task
                            && j.system == f.system
                            && (j.hash == f.hash || f.hash.is_empty())
                    };
                    !judged.failed.iter().any(same)
                };
                self.refused(c, judged, by.host);
                let failed = c.failed.iter().filter(said).chain(&judged.failed);
                self.judged(c, judged.result, failed, judged.window);
            }
            Change::PassUnsigned {
                combination,
                failed,
                ..
            } => {
                let Some(c) = line.candidate(combination) else {
                    return;
                };
                let failed = c.failed.iter().chain(failed);
                self.judged(c, CandidateState::Failed, failed, line.doc.window.max(1));
            }
            _ => {}
        }
    }

    /// What the settings check refused of the tree of `c`, where no run of it
    /// says so.
    fn refused(&mut self, c: &crate::records::Candidate, judged: &Judged, host: &str) {
        let of_runs = c.runs.iter().filter_map(|r| r.ended.as_ref());
        let of_runs: Vec<_> = of_runs.flat_map(|e| &e.settings).collect();
        let refused = judged.failed.iter().flat_map(|f| &f.settings);
        let refused: Vec<_> = refused.collect();
        if refused.is_empty() || refused == of_runs {
            return;
        }
        let why = refusals(refused.iter().copied());
        let settings = refused.into_iter().cloned().collect();
        let output = self.printed(
            Printed {
                settings,
                ..Printed::default()
            },
            host,
        );
        self.changes.push(form::Change::RunEnded {
            detail: form::DetailOrNone(None),
            kept_out: Vec::new(),
            never_cached: Vec::new(),
            outcomes: vec![check_end(
                SETTINGS_CHECK,
                &CheckOutcome::Failed,
                Some(&why),
                (&[], 0),
            )],
            output,
            page: page(None),
            run: form::Id(format!("{}/{SETTINGS}", c.id)),
            timed_out: form::Bool(false),
            untaken: form::Bool(false),
            why: form::WordsOrNone(None),
        });
    }

    /// The verdict `result` of `c`, with each check that failed.
    fn judged<'f>(
        &mut self,
        c: &crate::records::Candidate,
        result: CandidateState,
        failed: impl Iterator<Item = &'f FailedTask>,
        window: usize,
    ) {
        let failed: Vec<form::FailedCheck> = failed.map(failed_check).collect();
        self.changes.push(form::Change::Judged {
            combination: id(&c.id),
            failed,
            result: verdict(result),
            window: count(window),
        });
    }

    /// What is said of a run.
    fn runs(&mut self, line: &Line, by: Writer<'_>, change: &Change) {
        match change {
            Change::TestBegan {
                combination,
                runs,
                taken,
                ..
            } => {
                for (run, r) in runs.iter().enumerate() {
                    let run = RunRef {
                        owner: combination.clone(),
                        run,
                    };
                    self.changes.push(opened(&run, r));
                }
                if let Some(taken) = taken {
                    let run = RunRef {
                        owner: combination.clone(),
                        run: taken.run,
                    };
                    self.changes.push(form::Change::RunClaimed {
                        by: name(&taken.by),
                        place: form::RefOrNone(None),
                        run: run_id(&run),
                    });
                }
            }
            Change::RunOpened { owner, opened: r } => {
                let runs = line.owner(owner).map_or(0, |x| x.runs.len());
                let run = RunRef {
                    owner: owner.clone(),
                    run: runs,
                };
                self.changes.push(opened(&run, r));
            }
            Change::RunNarrowed { run, checks } => {
                let Some(r) = run_in(line, run) else {
                    return;
                };
                let narrowed = SystemRun {
                    checks: checks.clone(),
                    ..r
                };
                self.changes.push(opened(run, &narrowed));
            }
            Change::RunClaimed { run, by, place } => {
                self.changes.push(form::Change::RunClaimed {
                    by: name(by),
                    place: form::RefOrNone(place.clone()),
                    run: run_id(run),
                });
            }
            Change::RunDispatched { run, unanswered } => {
                let holder = run_in(line, run).and_then(|r| r.claim).map(|c| c.by);
                if holder
                    .as_deref()
                    .and_then(crate::start_failures::pool_of)
                    .is_none()
                {
                    return;
                }
                self.changes.push(form::Change::RunDispatched {
                    dispatched_at: time(by.at),
                    run: run_id(run),
                    unanswered: words_or_none(unanswered.as_deref()),
                });
            }
            Change::RunStarted { run, handle, since } => {
                // A pool's job is known by its claim.
                let holder = || run_in(line, run).and_then(|r| r.claim).map(|c| c.by);
                let handle = handle.as_ref().map(|h| h.0.clone()).or_else(holder);
                self.changes.push(form::Change::RunStarted {
                    handle: form::Ref(handle.unwrap_or_else(|| run_id(run).0)),
                    run: run_id(run),
                    started_at: time(since),
                });
            }
            Change::RunEnded {
                run,
                ended,
                failed,
                output,
                left,
                read,
                page,
            } => {
                self.ended(
                    run,
                    ended,
                    failed,
                    (output.as_ref(), page.as_deref()),
                    read.as_deref(),
                    by.host,
                );
                if !left {
                    self.changes
                        .push(form::Change::RunClosed { run: run_id(run) });
                }
            }
            Change::EndReadAgain { run, ended } => {
                self.ended(run, ended, &[], (None, None), None, by.host);
            }
            Change::ResultRecorded {
                result: r, system, ..
            } => {
                let (kind, host) = match &r.source {
                    Source::Ran { host } => (form::ResultKind::Ran, Some(host.as_str())),
                    Source::Replayed { .. } => (form::ResultKind::Replayed, None),
                };
                let ran = host.is_some();
                let tests = r.tests.as_ref().filter(|_| ran).map(|tests: &TaskTests| {
                    let tests = document(&RecordedTests::of(tests));
                    let form::File { digest, host } = self.file(tests, by.host);
                    form::FileOrNone(Some(form::FileOrNoneInner { digest, host }))
                });
                self.changes.push(form::Change::ResultRecorded {
                    check: form::Check(r.task.clone()),
                    host: name_or_none(host),
                    key: form::Key(r.hash.clone()),
                    kind,
                    outcome: outcome(r.outcome),
                    system: name_or_none(system.as_deref()),
                    tests: tests.unwrap_or(form::FileOrNone(None)),
                });
            }
            Change::RunLost { run, lost, counts } => self.changes.push(form::Change::RunLost {
                counts: form::Bool(*counts),
                host: name(&lost.host),
                not_run: lost.not_run.iter().map(not_run).collect(),
                run: run_id(run),
                system: name_or_none(lost.system.as_deref()),
            }),
            Change::ClaimLapsed { run, host } => self.changes.push(form::Change::ClaimLapsed {
                host: name(host),
                run: run_id(run),
            }),
            Change::RunClosed { run } => {
                self.changes
                    .push(form::Change::RunClosed { run: run_id(run) });
            }
            Change::RunUnplaceable { run, none: true } => {
                self.changes
                    .push(form::Change::RunUnplaceable { run: run_id(run) });
            }
            // One that may be taken again is said to be opened again.
            Change::RunUnplaceable { run, none: false } => {
                if let Some(r) = run_in(line, run) {
                    self.changes.push(opened(run, &r));
                }
            }
            Change::RunDeclined { run, host, why } => {
                self.changes.push(form::Change::RunDeclined {
                    host: name(host),
                    run: run_id(run),
                    why: words(why),
                });
            }
            _ => {}
        }
    }

    /// The end of `run`. What the settings check refused of its tree is kept
    /// as what the run printed.
    fn ended(
        &mut self,
        run: &RunRef,
        ended: &crate::records::Ended,
        failed: &[FailedTask],
        (output, at): (Option<&Printed>, Option<&str>),
        read: Option<&RunRead>,
        host: &str,
    ) {
        let why_of = |check: &str| {
            if check == SETTINGS_CHECK && !ended.settings.is_empty() {
                return Some(refusals(&ended.settings));
            }
            let f = failed.iter().find(|f| f.task == check)?;
            f.unsigned.clone().or(f.not_run.clone())
        };
        let by_of = |check: &str| {
            let f = failed.iter().find(|f| f.task == check);
            f.map_or((&[][..], 0), |f| (&f.failed_by[..], f.failed_by_left_out))
        };
        let unproven = |check: &str| {
            let u = read?.unproven.iter().find(|u| u.task == check)?;
            Some(u.why.clone())
        };
        let outcomes = ended.outcomes.iter();
        let mut outcomes: Vec<form::CheckEnd> = outcomes
            .map(|(c, o)| check_end(c, o, unproven(c).or(why_of(c)).as_deref(), by_of(c)))
            .collect();
        // A tag that failed names the tasks that failed it.
        for f in failed {
            if !ended.outcomes.contains_key(&f.task) {
                outcomes.push(check_end(
                    &f.task,
                    &CheckOutcome::Failed,
                    why_of(&f.task).as_deref(),
                    (&f.failed_by, f.failed_by_left_out),
                ));
            }
        }
        // Refused by a pool's job alone, its tree is read again.
        let refused = !ended.settings.is_empty();
        if refused && !ended.outcomes.contains_key(SETTINGS_CHECK) {
            let unread = CheckOutcome::None {
                why: "a pool's job refused the tree, and no computer read it yet".into(),
            };
            outcomes.push(check_end(SETTINGS_CHECK, &unread, None, (&[], 0)));
        }
        let output = match output.cloned().or(refused.then(Printed::default)) {
            Some(printed) => self.printed(
                Printed {
                    settings: ended.settings.clone(),
                    ..printed
                },
                host,
            ),
            None => form::FileOrNone(None),
        };
        let detail = read.and_then(|r| r.detail.as_deref());
        let of_runner = detail.filter(|d| !d.said.is_empty()).map(|d| {
            let (changed, _) = paths(&d.said.changed);
            form::DetailOrNoneInner {
                changed,
                estimate_ms: count_or_none(d.said.estimate_ms),
                took_ms: count_or_none(d.said.took_ms),
            }
        });
        let beside = read
            .filter(|_| !failed.is_empty())
            .and_then(|r| Told::of(r).say());
        self.changes.push(form::Change::RunEnded {
            detail: form::DetailOrNone(of_runner),
            kept_out: detail.map_or(Vec::new(), |d| checks(&d.kept_out)),
            never_cached: checks(&ended.never_cached),
            outcomes,
            output,
            page: page(at),
            run: run_id(run),
            timed_out: form::Bool(ended.timed_out),
            untaken: form::Bool(ended.untaken),
            why: words_or_none(ended.why.as_deref().or(beside.as_deref())),
        });
    }

    /// What is said of the branch in Git, and of a landing.
    fn landings(&mut self, line: &Line, change: &Change) {
        match change {
            Change::LandingStarted(intent) => {
                let tested = |c: &crate::records::LandingCommitRecord| {
                    let mut all = line.doc.candidates.iter();
                    all.find(|x| x.revision == c.tested && !intent.beside)
                };
                let commits = intent.commits.iter().map(|c| form::Commit {
                    commit: revision(&c.commit),
                    submission: submission(c.id),
                    tested: form::IdOrNone(tested(c).map(|x| x.id.clone())),
                });
                let covering = intent.covering.as_ref().map(|v| form::CoveringOrNoneInner {
                    ran: count(v.ran),
                    replayed: count(v.replayed),
                    revision: revision(&v.at),
                });
                self.changes.push(form::Change::LandingStarted {
                    beside: form::Bool(intent.beside),
                    commits: commits.collect(),
                    covering: form::CoveringOrNone(covering),
                    from: revision(&intent.from),
                    to: revision(&intent.to),
                });
            }
            Change::LandingRefused { words: said } => {
                self.changes
                    .push(form::Change::LandingRefused { words: words(said) });
            }
            Change::LandingDropped(why) => {
                // One whose submission left was refused with the branch where
                // it was expected.
                let expected = line.doc.landing.as_ref().map(|l| &l.from);
                let found = match why {
                    WhyDropped::Left | WhyDropped::Lost => expected,
                    WhyDropped::Moved { found } => found.as_ref(),
                };
                self.changes.push(form::Change::LandingDropped {
                    found: revision_or_none(found),
                });
            }
            Change::Landed(landed) => {
                let commits = landed.commits.iter().map(|c| form::Commit {
                    commit: revision(&c.commit),
                    submission: submission(c.id),
                    tested: form::IdOrNone(None),
                });
                self.changes.push(form::Change::Landed {
                    commits: commits.collect(),
                    how: match landed.beside {
                        true => form::LandedHow::Beside,
                        false => form::LandedHow::Tested,
                    },
                });
                // Under another gate, or with a check of it unread, the
                // branch stands there with no verdict that covers it.
                if !landed.covered {
                    self.changes.push(form::Change::BranchMoved {
                        from: revision(&landed.to),
                        to: revision(&landed.to),
                    });
                }
            }
            Change::FoundLanded {
                submissions: ids,
                to,
            } => {
                let commits = ids.iter().map(|n| form::Commit {
                    commit: revision(to),
                    submission: submission(*n),
                    tested: form::IdOrNone(None),
                });
                self.changes.push(form::Change::Landed {
                    commits: commits.collect(),
                    how: form::LandedHow::Elsewhere,
                });
            }
            Change::BranchMoved { from, to } => self.changes.push(form::Change::BranchMoved {
                from: revision(from.as_ref().unwrap_or(to)),
                to: revision(to),
            }),
            // Found again where it was before it was held.
            Change::BranchReleased => {
                let Some(hold) = &line.doc.held else {
                    return;
                };
                let to = line.doc.base.as_ref().unwrap_or(&hold.lacks);
                self.changes.push(form::Change::BranchMoved {
                    from: revision(&hold.read),
                    to: revision(to),
                });
            }
            Change::BranchHeld { read, lacks } => self.changes.push(form::Change::BranchHeld {
                lacks: revision(lacks),
                read: revision(read),
            }),
            Change::BranchAccepted {
                revision: at,
                lacked,
            } => self.changes.push(form::Change::BranchAccepted {
                lacked: revision(lacked),
                revision: revision(at),
            }),
            Change::BranchCreated { from, at } => {
                self.changes.push(form::Change::BranchCreated {
                    made_from: form::Branch(from.clone()),
                });
                self.changes.push(form::Change::BranchMoved {
                    from: revision(at),
                    to: revision(at),
                });
            }
            Change::BranchSetAside { .. } => self.changes.push(form::Change::BranchSetAside {}),
            _ => self.holds(line, change),
        }
    }

    /// What is said of a wait with nobody blamed. A wait that stands is said
    /// again whole where what it waits for, or who waits, is another.
    fn holds(&mut self, line: &Line, change: &Change) {
        let base = || line.doc.base.clone().unwrap_or_else(|| Rev::new(""));
        let formed = |at: &Rev| {
            let c = line.doc.candidates.iter().find(|c| c.revision == *at);
            form::IdOrNone(c.map(|c| c.id.clone()))
        };
        let mut gate = |entries: &[HeldEntry], at: &Rev, found: form::IdOrNone, ids: &[u64]| {
            for e in entries {
                self.changes.push(form::Change::KeyHeld {
                    check: form::Check(e.check.clone()),
                    combination: found.clone(),
                    file: form::Path(POLICY_PATH.into()),
                    of: form::HoldOf::Settings,
                    revision: revision(at),
                    submissions: submissions(ids),
                    why: words(&e.why),
                });
            }
        };
        match change {
            Change::GateHeld {
                entries,
                combination,
                submissions,
            } => gate(entries, &base(), formed(combination), submissions),
            Change::GateHoldChanged {
                at,
                entries,
                submissions,
            } => gate(entries, at, form::IdOrNone(None), submissions),
            Change::GateHoldEnded { entries, revision } => {
                let at = revision.clone().unwrap_or_else(base);
                for e in entries {
                    self.changes.push(form::Change::KeyHoldEnded {
                        check: form::Check(e.check.clone()),
                        of: form::HoldOf::Settings,
                        revision: self::revision(&at),
                    });
                }
            }
            Change::KeyHeld {
                check,
                file,
                why,
                combination,
                on,
                submissions: ids,
            } => self.changes.push(form::Change::KeyHeld {
                check: form::Check(check.clone()),
                combination: formed(combination),
                file: form::Path(file.clone()),
                of: form::HoldOf::Key,
                revision: revision(on),
                submissions: submissions(ids),
                why: words(why),
            }),
            Change::KeyHoldJoined { submissions: more } => {
                let Some(hold) = &line.doc.key_held else {
                    return;
                };
                let ids: Vec<u64> = hold.ids.iter().chain(more).copied().collect();
                self.changes.push(form::Change::KeyHeld {
                    check: form::Check(hold.check.clone()),
                    combination: form::IdOrNone(None),
                    file: form::Path(hold.file.clone()),
                    of: form::HoldOf::Key,
                    revision: revision(&hold.at),
                    submissions: submissions(&ids),
                    why: words(&hold.why),
                });
            }
            Change::KeyHoldEnded {
                check,
                revision: at,
            } => self.changes.push(form::Change::KeyHoldEnded {
                check: form::Check(check.clone()),
                of: form::HoldOf::Key,
                revision: revision(&at.clone().unwrap_or_else(base)),
            }),
            _ => {}
        }
    }

    /// What a computer or a person says of the branch, and what is asked for
    /// at a landed revision.
    fn facts(&mut self, line: &Line, by: Writer<'_>, change: &Change) {
        match change {
            Change::LeadTaken { host, take } => self.changes.push(form::Change::LeadTaken {
                client: id(by.client),
                host: name(host),
                take: count(*take),
            }),
            Change::ActStarted(act) => self.changes.push(form::Change::ActStarted {
                act: id(&act.id),
                kind: act.kind.into(),
                target: form::Target(act.target.clone()),
            }),
            Change::ActEnded { act, .. } => {
                self.changes.push(form::Change::ActEnded { act: id(act) })
            }
            Change::CopyBehind {
                host,
                holds,
                lacks,
                why,
            } => self.changes.push(form::Change::CopyBehind {
                holds: revision_or_none(holds.as_ref()),
                host: name(host),
                lacks: revision(lacks),
                why: words(why),
            }),
            Change::CopyLevelled { host, holds } => {
                self.changes.push(form::Change::CopyLevelled {
                    holds: revision_or_none(Some(holds)),
                    host: name(host),
                });
            }
            Change::WriteRefused { cause, by: raw } => {
                let RefusedWrite {
                    host,
                    reference,
                    command: _,
                    times,
                    first,
                    last,
                    from,
                    to,
                } = cause;
                self.changes.push(form::Change::WriteRefused {
                    command: words(raw),
                    first_at: time(first),
                    from: revision(from),
                    host: name(host),
                    last_at: time(last),
                    ref_: form::Ref(reference.clone()),
                    times: count(*times),
                    to: revision_or_none(to.as_ref()),
                });
            }
            Change::WriteRefusalEnded { cause, .. } => {
                self.changes.push(form::Change::WriteRefusalEnded {
                    command: words(&cause.command),
                    host: name(&cause.host),
                    ref_: form::Ref(cause.reference.clone()),
                });
            }
            Change::PlaceReleased {
                place,
                worktree,
                ran,
                failed,
                forced,
                gone,
                by: _,
            } => self.changes.push(form::Change::PlaceReleased {
                gone: form::Bool(*gone),
                failed: words_or_none(failed.as_deref()),
                forced: words_or_none(forced.as_deref()),
                place: form::Ref(place.clone()),
                ran: form::Bool(*ran),
                worktree: form::WorkOrNone(worktree.clone()),
            }),
            Change::ReleaseFailed {
                host,
                place,
                failed,
                tries,
                stopped,
                ..
            } => self.changes.push(form::Change::ReleaseFailed {
                failed: words(failed),
                host: name(host),
                place: form::Ref(place.clone()),
                stopped: form::Bool(*stopped),
                tries: count(*tries),
            }),
            Change::ReleaseDecided { places } => {
                for some in places.chunks(100) {
                    self.changes.push(form::Change::ReleaseDecided {
                        places: some.iter().cloned().map(form::Ref).collect(),
                    });
                }
            }
            Change::ProofMissing { host, unkept } => {
                let mut standing = line.doc.proof_missing.clone();
                let mut unkept = unkept.clone();
                for n in &mut unkept {
                    n.reason = crate::told::Words::of(&n.reason).into();
                }
                crate::proof::note(&mut standing, host, &unkept, false, by.at);
                let touched = |p: &&crate::records::ProofMissing| {
                    p.host == *host && unkept.iter().any(|n| n.reason == p.why)
                };
                for p in standing.iter().filter(touched) {
                    self.changes.push(form::Change::ProofMissing {
                        host: name(host),
                        runs: count(p.runs),
                        since_at: time(&p.since),
                        why: words(&p.why),
                    });
                }
            }
            Change::ProofKept { host } => {
                let ended = line.doc.proof_missing.iter().filter(|p| p.host == *host);
                for p in ended {
                    self.changes.push(form::Change::ProofKept {
                        host: name(host),
                        runs: count(p.runs),
                        since_at: time(&p.since),
                        why: words(&p.why),
                    });
                }
            }
            Change::StartFailed { run, host, failed } => {
                let system = run_in(line, run).and_then(|r| r.system);
                let asked = line.doc.asked.iter().any(|a| a.id == run.owner);
                self.start_failed(host, (system.as_deref(), asked), failed);
            }
            Change::TasksUnread { host, failed } => {
                self.start_failed(host, (None, false), failed);
            }
            Change::StartedAgain { host, system } => {
                let every = !host.starts_with("pool/");
                let ended = line.doc.start_failures.iter();
                self.started_again(
                    ended.filter(|f| f.host == *host && (every || f.system == *system)),
                );
            }
            Change::TasksRead { host } => {
                let ended = line.doc.start_failures.iter();
                self.started_again(ended.filter(|f| crate::start_failures::is_unread(f, host)));
            }
            Change::ChecksAsked {
                ask,
                revision: at,
                checks: asked,
            } => {
                let now = asked.iter().filter(|c| c.wanted && c.at == by.at);
                self.changes.push(form::Change::ChecksAsked {
                    ask: id(ask),
                    checks: now
                        .map(|c| form::AskedCheck {
                            by: name(&c.by),
                            check: form::Check(c.check.clone()),
                            tasks: checks(&c.tasks),
                        })
                        .collect(),
                    revision: revision(at),
                });
            }
            // An ask that is said again with no check has what it wanted.
            Change::AskOpened { ask, .. } | Change::AskFailed { ask, error: None } => {
                let Some(a) = line.doc.asked.iter().find(|a| a.id == *ask) else {
                    return;
                };
                self.changes.push(form::Change::ChecksAsked {
                    ask: id(ask),
                    checks: Vec::new(),
                    revision: revision(&a.revision),
                });
            }
            Change::AskFailed {
                ask,
                error: Some(why),
            } => self.changes.push(form::Change::AskFailed {
                ask: id(ask),
                error: words(why),
            }),
            Change::ReadRefused(read) => self.changes.push(form::Change::ReadRefused {
                asked: words(&read.asked),
                host: name(by.host),
                of: read_of(read.of),
                remote: name(&read.remote),
                said: words(&read.said),
            }),
            Change::ReadAgain(read) => self.changes.push(form::Change::ReadAgain {
                host: name(by.host),
                of: read_of(read.of),
                remote: name(&read.remote),
                rounds: count(read.rounds),
                since_at: time(&read.since),
            }),
            Change::OutcomeNotDelivered {
                submission: n,
                key,
                why,
            } => self.changes.push(form::Change::OutcomeNotDelivered {
                key: id(key),
                submission: submission(*n),
                why: words(why),
            }),
            _ => {}
        }
    }

    /// `host` could not start a run `on` that system, of an ask or not.
    fn start_failed(
        &mut self,
        host: &str,
        (system, asked): (Option<&str>, bool),
        failed: &StartFailed,
    ) {
        self.changes.push(form::Change::StartFailed {
            asked: form::Bool(asked),
            host: name(host),
            step: name(&failed.step),
            system: name_or_none(system),
            words: words(&failed.words),
        });
    }

    fn started_again<'f>(&mut self, ended: impl Iterator<Item = &'f crate::records::StartFailure>) {
        for f in ended {
            self.changes.push(form::Change::StartedAgain {
                asked: form::Bool(f.asked),
                host: name(&f.host),
                system: name_or_none(f.system.as_deref()),
            });
        }
    }
}

/// The run that `run` names, as `line` holds it.
fn run_in(line: &Line, run: &RunRef) -> Option<SystemRun> {
    line.owner(&run.owner)?.runs.get(run.run).cloned()
}
