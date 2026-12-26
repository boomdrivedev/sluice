//! What a decision says of the branch, in the form that the store keeps
//! (`each-decision-of-a-branch-is-one-event@034eacc11e84`): each [`Change`]
//! as the named changes of `v8.Decided`.
//!
//! [`super::record::apply`] reads that form alone, so what a decision does
//! to the branch it was made on is what each copy of the store makes of it.
//! Words that only a person reads are cut to their bound with the count of
//! the characters left out. A name, a target and a list that a verdict
//! rests on are never cut.

use sha2::{Digest as _, Sha256};
use sluice_events::v8;
use sluice_seams::{
    Brought, CheckFigures, Enforced, Network, NotRun, Outcome, Printed, Rev, Source, StartFailed,
    TaskTests,
};

use super::record::Writer;
use super::{Change, Judged, RunRead, RunRef, WhyDropped};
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
    pub changes: Vec<v8::Change>,
    /// The files.
    pub files: Brought,
}

/// The id of a run: what owns it, and its place among the owner's runs.
pub(super) fn run_id(run: &RunRef) -> v8::Id {
    v8::Id(format!("{}/{}", run.owner, run.run))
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

/// `text` within `most` characters: longer text ends with the count of the
/// characters left out.
fn cut(text: &str, most: usize) -> String {
    let length = text.chars().count();
    if length <= most {
        return text.into();
    }
    // The count itself takes room, at most that of the whole length.
    let room = most.saturating_sub(format!("… ({length} more)").chars().count());
    let kept: String = text.chars().take(room).collect();
    format!("{kept}… ({} more)", length - room)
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
        false => cut(&clean(text), most),
    }
}

/// The most characters of a submission's title.
const TITLE: usize = 300;

/// The title of a submission as the store keeps it.
pub(super) fn title(text: &str) -> String {
    cut(&clean(text), TITLE)
}

fn read_of(of: crate::refused::Of) -> v8::ReadOf {
    match of {
        crate::refused::Of::Remote => v8::ReadOf::Remote,
        crate::refused::Of::Intake => v8::ReadOf::Intake,
        crate::refused::Of::Pool => v8::ReadOf::Pool,
    }
}

/// `text` as the store keeps it, and so as a branch that was read holds it:
/// what new words are compared as with those that stand.
pub(crate) fn kept(text: &str) -> String {
    said(text, WORDS)
}

fn words(text: &str) -> v8::Words {
    v8::Words(said(text, WORDS))
}

fn words_or_none(text: Option<&str>) -> v8::WordsOrNone {
    v8::WordsOrNone(text.map(|t| said(t, WORDS)))
}

fn short(text: &str) -> v8::ShortWords {
    v8::ShortWords(said(text, SHORT_WORDS))
}

fn short_or_none(text: Option<&str>) -> v8::ShortWordsOrNone {
    v8::ShortWordsOrNone(text.map(|t| said(t, SHORT_WORDS)))
}

/// The highest whole number that the store's schema has, the highest that
/// every reader of JSON holds exactly. A bound that says "no bound" is above.
const MOST: i64 = (1 << 53) - 1;

fn whole(n: impl TryInto<i64>) -> i64 {
    n.try_into().unwrap_or(MOST).min(MOST)
}

pub(super) fn count(n: impl TryInto<i64>) -> v8::Count {
    v8::Count(whole(n))
}

pub(super) fn count_or_none(n: Option<impl TryInto<i64>>) -> v8::CountOrNone {
    v8::CountOrNone(n.map(whole))
}

fn revision(at: &Rev) -> v8::Revision {
    v8::Revision(at.0.clone())
}

fn revision_or_none(at: Option<&Rev>) -> v8::RevisionOrNone {
    v8::RevisionOrNone(at.map(|r| r.0.clone()))
}

fn submission(id: u64) -> v8::Submission {
    v8::Submission(whole(id))
}

fn submissions(ids: &[u64]) -> Vec<v8::Submission> {
    ids.iter().copied().map(submission).collect()
}

fn checks(names: &[String]) -> Vec<v8::Check> {
    names.iter().cloned().map(v8::Check).collect()
}

fn agent(text: &str) -> v8::Agent {
    v8::Agent(text.into())
}

/// The page of a pool's job, where it is an address that the form takes.
fn page(at: Option<&str>) -> v8::AddressOrNone {
    let taken = |at: &&str| at.starts_with("https://") && at.chars().count() <= 300;
    v8::AddressOrNone(at.filter(taken).map(str::to_string))
}

fn name(text: &str) -> v8::Name {
    v8::Name(text.into())
}

fn name_or_none(text: Option<&str>) -> v8::NameOrNone {
    v8::NameOrNone(text.map(str::to_string))
}

fn time(at: &str) -> v8::Time {
    v8::Time(at.into())
}

fn id(text: &str) -> v8::Id {
    v8::Id(text.into())
}

/// The first [`PATHS`] of `paths`, and how many more there are.
fn paths(paths: &[String]) -> (Vec<v8::Path>, v8::Count) {
    let first = paths.iter().take(PATHS).cloned().map(v8::Path).collect();
    (first, count(paths.len().saturating_sub(PATHS)))
}

/// The digest that a file is kept under.
pub(crate) fn digest(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

fn verdict(state: CandidateState) -> v8::CombinationResult {
    match state {
        CandidateState::Passed => v8::CombinationResult::Passed,
        CandidateState::TimedOut => v8::CombinationResult::TimedOut,
        CandidateState::NotPassed => v8::CombinationResult::NotPassed,
        CandidateState::Failed | CandidateState::Formed | CandidateState::Testing => {
            v8::CombinationResult::Failed
        }
    }
}

pub(super) fn outcome(outcome: Outcome) -> v8::Outcome {
    match outcome {
        Outcome::Pass => v8::Outcome::Pass,
        Outcome::Fail => v8::Outcome::Fail,
    }
}

/// The words of one check that has no outcome, or of one whose failure needs
/// them: a check that its run left out within the bound says why it was left
/// out, and one that the check profile refused says why its key is not borne
/// out.
fn failed_check(f: &FailedTask) -> v8::FailedCheck {
    v8::FailedCheck {
        failed_by: checks(&f.failed_by[..f.failed_by.len().min(FAILED_BY)]),
        failed_by_left_out: count(
            f.failed_by_left_out + f.failed_by.len().saturating_sub(FAILED_BY),
        ),
        flaky: v8::FlakyOrNone(f.flaky.as_ref().map(flaky)),
        hash: v8::KeyOrNone((!f.hash.is_empty()).then(|| f.hash.clone())),
        not_run: short_or_none(f.not_run.as_deref()),
        system: name_or_none(f.system.as_deref()),
        task: v8::Check(f.task.clone()),
        unsigned: short_or_none(f.unsigned.as_deref()),
        unsigned_pass: short_or_none(f.unsigned_pass.as_deref()),
    }
}

fn flaky(k: &FlakyKey) -> v8::FlakyOrNoneInner {
    v8::FlakyOrNoneInner {
        at: v8::TimeOrNone(k.at.clone()),
        here: outcome(k.here),
        host: name_or_none(k.host.as_deref()),
        other: v8::OtherResult {
            at: time(&k.other.at),
            branch: v8::Branch(k.other.branch.clone()),
            host: name_or_none(k.other.host.as_deref()),
            outcome: outcome(k.other.outcome),
            revision: revision(&k.other.combination),
        },
    }
}

fn not_run(n: &NotRun) -> v8::NotRun {
    v8::NotRun {
        key: v8::KeyOrNone(n.key.clone()),
        reason: short(&n.reason),
        task: v8::Check(n.task.clone()),
    }
}

/// The opening of `r`, the run that `run` names. Said again of a run that
/// stands, it gives the run's checks anew, and that a computer that lives
/// may take it.
fn opened(line: &Line, run: &RunRef, r: &SystemRun) -> v8::Change {
    let asked = line.doc.asked.iter().any(|a| a.id == run.owner);
    let follows = r.follows.map(|n| {
        let before = RunRef {
            owner: run.owner.clone(),
            run: n,
        };
        run_id(&before).0
    });
    v8::Change::RunOpened {
        checks: checks(&r.checks),
        combination: v8::IdOrNone((!asked).then(|| run.owner.clone())),
        follows: v8::IdOrNone(follows),
        no_replay: v8::Bool(r.no_replay),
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
) -> v8::CheckEnd {
    let (outcome, own) = match end {
        CheckOutcome::Passed => (v8::EndOutcome::Passed, None),
        CheckOutcome::Failed => (v8::EndOutcome::Failed, None),
        CheckOutcome::Unproven => (v8::EndOutcome::Unproven, None),
        CheckOutcome::None { why } => (v8::EndOutcome::None, Some(why.as_str())),
    };
    v8::CheckEnd {
        check: v8::Check(check.into()),
        failed_by: v8::CheckOrNone(by.first().cloned()),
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

/// What the gate counts of a combination's checks, beside those that failed
/// it.
struct Gated<'c> {
    /// The replays that no counted pass proves.
    unproven: Vec<v8::Unproven>,
    /// The checks whose results it does not count.
    uncounted: Vec<v8::Uncounted>,
    /// Why the list of tests in quarantine could not be read.
    quarantine_unread: Option<&'c str>,
}

impl<'c> Gated<'c> {
    /// Of `c`, by the last run that says anything of each check, with
    /// `failed` and the checks in quarantine apart. A check that is not
    /// proven on one system and not counted on another is named as not
    /// proven, since a verdict names a check in one list alone.
    fn of(c: &'c crate::records::Candidate, failed: &[v8::FailedCheck]) -> Self {
        let mut gated = Self {
            unproven: Vec::new(),
            uncounted: Vec::new(),
            quarantine_unread: None,
        };
        for chain in crate::asked::chains(&c.runs) {
            let mut last = std::collections::BTreeMap::new();
            for run in chain.iter().map(|n| &c.runs[*n]) {
                let Some(ended) = &run.ended else {
                    continue;
                };
                let unread = ended.quarantine_unread.as_deref();
                gated.quarantine_unread = unread.or(gated.quarantine_unread);
                last.extend(ended.outcomes.iter().map(|(check, o)| (check, (o, run))));
            }
            for (check, (outcome, run)) in last {
                let elsewhere = failed.iter().any(|f| f.task.0 == *check)
                    || c.quarantined.iter().any(|(q, _)| q == check);
                if elsewhere {
                    continue;
                }
                match outcome {
                    CheckOutcome::Unproven => {
                        let ended = run.ended.as_ref();
                        let of = ended.and_then(|e| e.unproven.iter().find(|u| u.task == *check));
                        gated.unproven.extend(of.map(|u| v8::Unproven {
                            check: v8::Check(check.clone()),
                            key: v8::Key(u.key.clone()),
                            why: short(&u.why),
                        }));
                    }
                    CheckOutcome::None { why } if why == super::checks::UNCOUNTED => {
                        gated.uncounted.push(v8::Uncounted {
                            check: v8::Check(check.clone()),
                            host: name(run.holder().unwrap_or_default()),
                        });
                    }
                    _ => {}
                }
            }
        }
        let unproven = &gated.unproven;
        let unproven_too = |u: &v8::Uncounted| unproven.iter().any(|p| p.check.0 == u.check.0);
        gated.uncounted.retain(|u| !unproven_too(u));
        gated
    }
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
    pub(super) fn file(&mut self, bytes: Vec<u8>, host: &str) -> v8::File {
        let digest = digest(&bytes);
        self.files.small.insert(digest.clone(), bytes);
        v8::File {
            digest: v8::Digest(digest),
            host: name_or_none(Some(host)),
        }
    }

    /// Keeps what a run `printed`, one object, on `host`'s disk.
    fn printed(&mut self, printed: Printed, host: &str) -> v8::FileOrNone {
        let digest = output_digest(&printed);
        self.files.outputs.insert(digest.clone(), printed);
        v8::FileOrNone(Some(v8::FileOrNoneInner {
            digest: v8::Digest(digest),
            host: name_or_none(Some(host)),
        }))
    }

    /// Says `change`, which `by` makes of `line`.
    pub(super) fn say(&mut self, line: &Line, by: Writer<'_>, change: &Change) {
        match change {
            Change::Submitted(new) => self.changes.push(v8::Change::Submitted {
                after: submissions(&new.after),
                agent: agent(&new.from.agent),
                attempt: count(new.attempt),
                drive: v8::IdOrNone(new.drive.clone()),
                from_head: v8::BranchOrNone(new.from.head.clone()),
                group: v8::IdOrNone(new.group.map(|g| g.to_string())),
                head: revision(&new.head),
                host: name_or_none(new.from.host.as_deref()),
                priority: v8::Priority(new.priority),
                promotion_policy: v8::PromotionPolicy::Auto,
                subject: v8::TitleOrNone(new.subject.as_deref().map(title)),
                submission: submission(new.submission),
                submitted_at: time(by.at),
                takes: v8::BaseCommitOrNone(new.takes.as_ref().map(|base| {
                    v8::BaseCommitOrNoneInner {
                        branch: v8::Branch(base.clone()),
                        revision: revision(&new.head),
                    }
                })),
                work: v8::Work(new.from.worktree.clone()),
            }),
            Change::Withdrawn {
                submission: n,
                by,
                handed_over_to,
            } => self.changes.push(v8::Change::Withdrawn {
                by: agent(by),
                handed_over_to: name_or_none(handed_over_to.as_deref()),
                submission: submission(*n),
            }),
            Change::Amended {
                submission: n,
                after,
                priority,
            } => self.changes.push(v8::Change::Amended {
                after: submissions(after),
                priority: v8::Priority(*priority),
                submission: submission(*n),
            }),
            Change::Conflicted {
                submission: n,
                paths: files,
                with,
            } => {
                let (paths, paths_left_out) = paths(files);
                self.changes.push(v8::Change::Conflicted {
                    on: revision(&line.doc.base.clone().unwrap_or_else(|| Rev::new(""))),
                    paths,
                    paths_left_out,
                    submission: submission(*n),
                    with: with.iter().map(|c| submission(c.id)).collect(),
                });
            }
            Change::Blamed {
                submission: n,
                combination,
                ..
            } => self.changes.push(v8::Change::Blamed {
                combination: id(combination),
                submission: submission(*n),
            }),
            _ => {
                self.combinations(line, by, change);
                self.runs(line, by, change);
                self.landings(line, by, change);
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
            } => self.changes.push(v8::Change::Combined {
                combination: id(combination),
                every_check: v8::Bool(*every_check),
                on: revision(on),
                revision: revision(at),
                runs: Vec::new(),
                submissions: submissions(ids),
            }),
            // Said again, a combination keeps its runs and is under test.
            Change::EveryCheck { combination } | Change::TestedAgain { combination } => {
                let every = matches!(change, Change::EveryCheck { .. });
                let Some(c) = line.candidate(combination) else {
                    return;
                };
                self.changes.push(v8::Change::Combined {
                    combination: id(combination),
                    every_check: v8::Bool(every || c.every_check),
                    on: revision(&c.on),
                    revision: revision(&c.revision),
                    runs: Vec::new(),
                    submissions: submissions(&c.submissions),
                });
            }
            Change::CombinationDropped { combination, .. } => {
                self.changes.push(v8::Change::CombinationDropped {
                    combination: id(combination),
                    why: words("the queue does not hold it any more"),
                });
            }
            Change::NotAsked {
                combination,
                checks: dropped,
            } => {
                let none = CheckOutcome::None {
                    why: NOT_ASKED.into(),
                };
                self.changes.push(v8::Change::RunEnded {
                    detail: v8::DetailOrNone(None),
                    kept_out: Vec::new(),
                    never_cached: Vec::new(),
                    outcomes: dropped
                        .iter()
                        .map(|c| check_end(c, &none, None, (&[], 0)))
                        .collect(),
                    output: v8::FileOrNone(None),
                    page: page(None),
                    run: v8::Id(format!("{combination}/{DROPPED}")),
                    timed_out: v8::Bool(false),
                    untaken: v8::Bool(false),
                    why: v8::WordsOrNone(None),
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
                self.judged(line, c, judged.result, failed, judged.window);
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
                self.judged(
                    line,
                    c,
                    CandidateState::Failed,
                    failed,
                    line.doc.window.max(1),
                );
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
        self.changes.push(v8::Change::RunEnded {
            detail: v8::DetailOrNone(None),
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
            run: v8::Id(format!("{}/{SETTINGS}", c.id)),
            timed_out: v8::Bool(false),
            untaken: v8::Bool(false),
            why: v8::WordsOrNone(None),
        });
    }

    /// The verdict `result` of `c`, with each check that failed.
    fn judged<'f>(
        &mut self,
        line: &Line,
        c: &crate::records::Candidate,
        result: CandidateState,
        failed: impl Iterator<Item = &'f FailedTask>,
        window: usize,
    ) {
        let failed: Vec<v8::FailedCheck> = failed.map(failed_check).collect();
        let unsigned = failed.iter().filter(|f| f.unsigned_pass.0.is_some());
        let unsigned = unsigned.map(|f| f.task.clone()).collect();
        // A check that passed by quarantine on one system and fails on another
        // failed: a verdict names a check in one list alone.
        let passed =
            |(check, _): &&(String, Vec<String>)| failed.iter().all(|f| f.task.0 != *check);
        let quarantined = c.quarantined.iter().filter(passed).map(|(check, tests)| {
            let tests = RecordedTests::Read {
                failed: tests.clone(),
                flaky: Vec::new(),
            };
            (check.clone(), crate::records::to_document(&tests))
        });
        let quarantined: Vec<(String, Vec<u8>)> = quarantined.collect();
        let host = line.doc.lead.clone().unwrap_or_default();
        let quarantined = quarantined
            .into_iter()
            .map(|(check, tests)| v8::Quarantined {
                check: v8::Check(check),
                tests: self.file(tests, &host),
            })
            .collect();
        let gate = Gated::of(c, &failed);
        self.changes.push(v8::Change::Judged {
            combination: id(&c.id),
            failed,
            quarantine_unread: words_or_none(gate.quarantine_unread),
            quarantined,
            result: verdict(result),
            uncounted: gate.uncounted,
            unproven: gate.unproven,
            unsigned,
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
                    self.changes.push(opened(line, &run, r));
                }
                if let Some(taken) = taken {
                    let run = RunRef {
                        owner: combination.clone(),
                        run: taken.run,
                    };
                    self.changes.push(v8::Change::RunClaimed {
                        by: name(&taken.by),
                        place: v8::RefOrNone(None),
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
                self.changes.push(opened(line, &run, r));
            }
            Change::RunNarrowed { run, checks } => {
                let Some(r) = run_in(line, run) else {
                    return;
                };
                let narrowed = SystemRun {
                    checks: checks.clone(),
                    ..r
                };
                self.changes.push(opened(line, run, &narrowed));
            }
            Change::RunClaimed { run, by, place } => {
                self.changes.push(v8::Change::RunClaimed {
                    by: name(by),
                    place: v8::RefOrNone(place.clone()),
                    run: run_id(run),
                });
            }
            Change::RunDispatched { run, unanswered } => {
                let holder = run_in(line, run).and_then(|r| r.claim).map(|c| c.by);
                let pool = holder.as_deref().and_then(crate::start_failures::pool_of);
                let Some(pool) = pool else {
                    return;
                };
                self.changes.push(v8::Change::RunDispatched {
                    dispatched_at: time(by.at),
                    pool: name(pool.trim_start_matches("pool/")),
                    run: run_id(run),
                    unanswered: words_or_none(unanswered.as_deref()),
                });
            }
            Change::RunStarted { run, handle, since } => {
                // A pool's job is known by its claim.
                let holder = || run_in(line, run).and_then(|r| r.claim).map(|c| c.by);
                let handle = handle.as_ref().map(|h| h.0.clone()).or_else(holder);
                self.changes.push(v8::Change::RunStarted {
                    handle: v8::Ref(handle.unwrap_or_else(|| run_id(run).0)),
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
                        .push(v8::Change::RunClosed { run: run_id(run) });
                }
            }
            Change::EndReadAgain { run, ended } => {
                self.ended(run, ended, &[], (None, None), None, by.host);
            }
            Change::ResultRecorded {
                owner,
                result: r,
                executor,
                system,
                signer,
            } => {
                let asked = line.doc.asked.iter().any(|a| a.id == *owner);
                let (kind, host) = match &r.source {
                    Source::Ran { host } => (v8::ResultKind::Ran, Some(host.as_str())),
                    Source::Replayed { .. } => (v8::ResultKind::Replayed, None),
                };
                let ran = host.is_some();
                let tests = r.tests.as_ref().filter(|_| ran).map(|tests: &TaskTests| {
                    let tests = document(&RecordedTests::of(tests));
                    let v8::File { digest, host } = self.file(tests, by.host);
                    v8::FileOrNone(Some(v8::FileOrNoneInner { digest, host }))
                });
                self.changes.push(v8::Change::ResultRecorded {
                    attempts: count_or_none(r.attempts),
                    check: v8::Check(r.task.clone()),
                    combination: v8::IdOrNone((!asked).then(|| owner.clone())),
                    executor: v8::ExecutorOrNone(ran.then(|| held_to(executor)).flatten()),
                    figures: v8::FiguresOrNone(ran.then(|| figures(&r.figures))),
                    host: name_or_none(host),
                    key: v8::Key(r.hash.clone()),
                    kind,
                    outcome: outcome(r.outcome),
                    signer: name_or_none(signer.as_deref()),
                    system: name_or_none(system.as_deref()),
                    tests: tests.unwrap_or(v8::FileOrNone(None)),
                    took_ms: count_or_none(r.took_ms),
                });
            }
            Change::ResultSigned { run, signed } => {
                let asked = line.doc.asked.iter().any(|a| a.id == run.owner);
                let combination = (!asked).then_some(run.owner.as_str());
                let run = run_id(run);
                let of = Some((&run, combination));
                self.changes.push(result_signed(signed, of, None));
            }
            Change::RunLost { run, lost, counts } => self.changes.push(v8::Change::RunLost {
                counts: v8::Bool(*counts),
                host: name(&lost.host),
                not_run: lost.not_run.iter().map(not_run).collect(),
                run: run_id(run),
                system: name_or_none(lost.system.as_deref()),
            }),
            Change::ClaimLapsed { run, host } => self.changes.push(v8::Change::ClaimLapsed {
                host: name(host),
                run: run_id(run),
            }),
            Change::RunClosed { run } => {
                self.changes
                    .push(v8::Change::RunClosed { run: run_id(run) });
            }
            Change::RunUnplaceable { run, none: true } => {
                self.changes.push(v8::Change::RunUnplaceable {
                    run: run_id(run),
                    why: words("no computer and no pool that lives may take it"),
                });
            }
            // One that may be taken again is said to be opened again.
            Change::RunUnplaceable { run, none: false } => {
                if let Some(r) = run_in(line, run) {
                    self.changes.push(opened(line, run, &r));
                }
            }
            Change::RunDeclined { run, host, why } => {
                self.changes.push(v8::Change::RunDeclined {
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
        let mut outcomes: Vec<v8::CheckEnd> = outcomes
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
            None => v8::FileOrNone(None),
        };
        let detail = read.and_then(|r| r.detail.as_deref());
        let of_runner = detail.filter(|d| !d.said.is_empty()).map(|d| {
            let (changed, changed_left_out) = paths(&d.said.changed);
            v8::DetailOrNoneInner {
                changed,
                changed_left_out,
                estimate_ms: count_or_none(d.said.estimate_ms),
                took_ms: count_or_none(d.said.took_ms),
            }
        });
        let beside = read
            .filter(|_| !failed.is_empty())
            .and_then(|r| Told::of(r).say());
        self.changes.push(v8::Change::RunEnded {
            detail: v8::DetailOrNone(of_runner),
            kept_out: detail.map_or(Vec::new(), |d| checks(&d.kept_out)),
            never_cached: checks(&ended.never_cached),
            outcomes,
            output,
            page: page(at),
            run: run_id(run),
            timed_out: v8::Bool(ended.timed_out),
            untaken: v8::Bool(ended.untaken),
            why: words_or_none(ended.why.as_deref().or(beside.as_deref())),
        });
    }

    /// What is said of the branch in Git, and of a landing.
    fn landings(&mut self, line: &Line, by: Writer<'_>, change: &Change) {
        match change {
            Change::LandingStarted(intent) => {
                let tested = |c: &crate::records::LandingCommitRecord| {
                    let mut all = line.doc.candidates.iter();
                    all.find(|x| x.revision == c.tested && !intent.beside)
                };
                let commits = intent.commits.iter().map(|c| v8::Commit {
                    commit: revision(&c.commit),
                    submission: submission(c.id),
                    tested: v8::IdOrNone(tested(c).map(|x| x.id.clone())),
                });
                let covering = intent.covering.as_ref().map(|v| v8::CoveringOrNoneInner {
                    ran: count(v.ran),
                    replayed: count(v.replayed),
                    result: v8::CombinationResult::Passed,
                    revision: revision(&v.at),
                });
                self.changes.push(v8::Change::LandingStarted {
                    beside: v8::Bool(intent.beside),
                    commits: commits.collect(),
                    covering: v8::CoveringOrNone(covering),
                    from: revision(&intent.from),
                    to: revision(&intent.to),
                });
            }
            Change::LandingRefused { words: said } => {
                self.changes.push(v8::Change::LandingRefused {
                    at: time(by.at),
                    words: words(said),
                });
            }
            Change::LandingDropped(why) => {
                // One whose submission left was refused with the branch where
                // it was expected.
                let expected = line.doc.landing.as_ref().map(|l| &l.from);
                let (found, why) = match why {
                    WhyDropped::Left => (expected, "a submission of it left the queue"),
                    WhyDropped::Lost => (expected, "its commit is on another computer"),
                    WhyDropped::Moved { found } => {
                        (found.as_ref(), "the branch is not where it was expected")
                    }
                };
                self.changes.push(v8::Change::LandingDropped {
                    found: revision_or_none(found),
                    why: words(why),
                });
            }
            Change::Landed(landed) => {
                let commits = landed.commits.iter().map(|c| v8::Commit {
                    commit: revision(&c.commit),
                    submission: submission(c.id),
                    tested: v8::IdOrNone(None),
                });
                self.changes.push(v8::Change::Landed {
                    commits: commits.collect(),
                    how: match landed.beside {
                        true => v8::LandedHow::Beside,
                        false => v8::LandedHow::Tested,
                    },
                });
                // Under another gate, or with a check of it unread, the
                // branch stands there with no verdict that covers it.
                if !landed.covered {
                    self.changes.push(v8::Change::BranchMoved {
                        from: revision(&landed.to),
                        to: revision(&landed.to),
                    });
                }
            }
            Change::FoundLanded {
                submissions: ids,
                to,
            } => {
                let commits = ids.iter().map(|n| v8::Commit {
                    commit: revision(to),
                    submission: submission(*n),
                    tested: v8::IdOrNone(None),
                });
                self.changes.push(v8::Change::Landed {
                    commits: commits.collect(),
                    how: v8::LandedHow::Elsewhere,
                });
            }
            Change::BranchMoved { from, to } => self.changes.push(v8::Change::BranchMoved {
                from: revision(from.as_ref().unwrap_or(to)),
                to: revision(to),
            }),
            // Found again where it was before it was held.
            Change::BranchReleased => {
                let Some(hold) = &line.doc.held else {
                    return;
                };
                let to = line.doc.base.as_ref().unwrap_or(&hold.lacks);
                self.changes.push(v8::Change::BranchMoved {
                    from: revision(&hold.read),
                    to: revision(to),
                });
            }
            Change::BranchHeld { read, lacks } => self.changes.push(v8::Change::BranchHeld {
                lacks: revision(lacks),
                read: revision(read),
            }),
            Change::BranchAccepted {
                revision: at,
                lacked,
            } => self.changes.push(v8::Change::BranchAccepted {
                lacked: revision(lacked),
                revision: revision(at),
            }),
            Change::BranchCreated { from, at } => {
                self.changes.push(v8::Change::BranchCreated {
                    made_from: v8::Branch(from.clone()),
                });
                self.changes.push(v8::Change::BranchMoved {
                    from: revision(at),
                    to: revision(at),
                });
            }
            Change::BranchSetAside { to } => self.changes.push(v8::Change::BranchSetAside {
                ref_: v8::Ref(to.clone()),
            }),
            _ => self.holds(line, change),
        }
    }

    /// What is said of a wait with nobody blamed. A wait that stands is said
    /// again whole where what it waits for, or who waits, is another.
    fn holds(&mut self, line: &Line, change: &Change) {
        let base = || line.doc.base.clone().unwrap_or_else(|| Rev::new(""));
        let formed = |at: &Rev| {
            let c = line.doc.candidates.iter().find(|c| c.revision == *at);
            v8::IdOrNone(c.map(|c| c.id.clone()))
        };
        let mut gate = |entries: &[HeldEntry], at: &Rev, found: v8::IdOrNone, ids: &[u64]| {
            for e in entries {
                self.changes.push(v8::Change::KeyHeld {
                    check: v8::Check(e.check.clone()),
                    combination: found.clone(),
                    file: v8::Path(POLICY_PATH.into()),
                    of: v8::HoldOf::Settings,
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
            } => gate(entries, at, v8::IdOrNone(None), submissions),
            Change::GateHoldEnded { entries, revision } => {
                let at = revision.clone().unwrap_or_else(base);
                for e in entries {
                    self.changes.push(v8::Change::KeyHoldEnded {
                        check: v8::Check(e.check.clone()),
                        of: v8::HoldOf::Settings,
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
            } => self.changes.push(v8::Change::KeyHeld {
                check: v8::Check(check.clone()),
                combination: formed(combination),
                file: v8::Path(file.clone()),
                of: v8::HoldOf::Key,
                revision: revision(on),
                submissions: submissions(ids),
                why: words(why),
            }),
            Change::KeyHoldJoined { submissions: more } => {
                let Some(hold) = &line.doc.key_held else {
                    return;
                };
                let ids: Vec<u64> = hold.ids.iter().chain(more).copied().collect();
                self.changes.push(v8::Change::KeyHeld {
                    check: v8::Check(hold.check.clone()),
                    combination: v8::IdOrNone(None),
                    file: v8::Path(hold.file.clone()),
                    of: v8::HoldOf::Key,
                    revision: revision(&hold.at),
                    submissions: submissions(&ids),
                    why: words(&hold.why),
                });
            }
            Change::KeyHoldEnded {
                check,
                revision: at,
            } => self.changes.push(v8::Change::KeyHoldEnded {
                check: v8::Check(check.clone()),
                of: v8::HoldOf::Key,
                revision: revision(&at.clone().unwrap_or_else(base)),
            }),
            _ => {}
        }
    }

    /// What a computer or a person says of the branch, and what is asked for
    /// at a landed revision.
    fn facts(&mut self, line: &Line, by: Writer<'_>, change: &Change) {
        match change {
            Change::LeadTaken { host, take } => self.changes.push(v8::Change::LeadTaken {
                client: id(by.client),
                from: name_or_none(line.doc.lead.as_deref()),
                host: name(host),
                take: count(*take),
            }),
            Change::ActStarted(act) => self.changes.push(v8::Change::ActStarted {
                act: id(&act.id),
                kind: act.kind.into(),
                target: v8::Target(act.target.clone()),
            }),
            Change::ActEnded { act, came } => self.changes.push(v8::Change::ActEnded {
                act: id(act),
                forge_id: v8::IdOrNone(came.forge_id.clone()),
                outcome: came.result.into(),
                why: words_or_none(came.why.as_deref()),
            }),
            Change::CopyBehind {
                host,
                holds,
                lacks,
                why,
            } => self.changes.push(v8::Change::CopyBehind {
                holds: revision_or_none(holds.as_ref()),
                host: name(host),
                lacks: revision(lacks),
                why: words(why),
            }),
            Change::CopyLevelled { host, holds } => {
                self.changes.push(v8::Change::CopyLevelled {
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
                self.changes.push(v8::Change::WriteRefused {
                    command: words(raw),
                    first_at: time(first),
                    from: revision(from),
                    host: name(host),
                    last_at: time(last),
                    ref_: v8::Ref(reference.clone()),
                    times: count(*times),
                    to: revision_or_none(to.as_ref()),
                });
            }
            Change::WriteRefusalEnded { cause, .. } => {
                self.changes.push(v8::Change::WriteRefusalEnded {
                    command: words(&cause.command),
                    first_at: time(&cause.first),
                    from: revision(&cause.from),
                    host: name(&cause.host),
                    last_at: time(&cause.last),
                    ref_: v8::Ref(cause.reference.clone()),
                    times: count(cause.times),
                    to: revision_or_none(cause.to.as_ref()),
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
            } => self.changes.push(v8::Change::PlaceReleased {
                gone: v8::Bool(*gone),
                failed: words_or_none(failed.as_deref()),
                forced: words_or_none(forced.as_deref()),
                place: v8::Ref(place.clone()),
                ran: v8::Bool(*ran),
                worktree: v8::WorkOrNone(worktree.clone()),
            }),
            Change::ReleaseFailed {
                host,
                place,
                failed,
                tries,
                stopped,
                ..
            } => self.changes.push(v8::Change::ReleaseFailed {
                failed: words(failed),
                host: name(host),
                place: v8::Ref(place.clone()),
                stopped: v8::Bool(*stopped),
                tries: count(*tries),
            }),
            Change::ReleaseDecided { places } => {
                for some in places.chunks(100) {
                    self.changes.push(v8::Change::ReleaseDecided {
                        places: some.iter().cloned().map(v8::Ref).collect(),
                    });
                }
            }
            Change::ProofMissing { host, unkept } => {
                let mut standing = line.doc.proof_missing.clone();
                let mut unkept = unkept.clone();
                for n in &mut unkept {
                    n.reason = kept(&n.reason);
                }
                crate::proof::note(&mut standing, host, &unkept, false, by.at);
                let touched = |p: &&crate::records::ProofMissing| {
                    p.host == *host && unkept.iter().any(|n| n.reason == p.why)
                };
                for p in standing.iter().filter(touched) {
                    self.changes.push(v8::Change::ProofMissing {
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
                    self.changes.push(v8::Change::ProofKept {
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
                self.start_failed(line, by, host, (system.as_deref(), asked), failed);
            }
            Change::TasksUnread { host, failed } => {
                self.start_failed(line, by, host, (None, false), failed);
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
                self.changes.push(v8::Change::ChecksAsked {
                    ask: id(ask),
                    checks: now
                        .map(|c| v8::AskedCheck {
                            by: name(&c.by),
                            check: v8::Check(c.check.clone()),
                            tasks: checks(&c.tasks),
                        })
                        .collect(),
                    revision: revision(at),
                    runs: Vec::new(),
                });
            }
            // An ask that is said again with no check has what it wanted.
            Change::AskOpened { ask, .. } | Change::AskFailed { ask, error: None } => {
                let Some(a) = line.doc.asked.iter().find(|a| a.id == *ask) else {
                    return;
                };
                self.changes.push(v8::Change::ChecksAsked {
                    ask: id(ask),
                    checks: Vec::new(),
                    revision: revision(&a.revision),
                    runs: Vec::new(),
                });
            }
            Change::AskFailed {
                ask,
                error: Some(why),
            } => self.changes.push(v8::Change::AskFailed {
                ask: id(ask),
                error: words(why),
            }),
            Change::ReadRefused(read) => self.changes.push(v8::Change::ReadRefused {
                asked: words(&read.asked),
                host: name(by.host),
                of: read_of(read.of),
                remote: name(&read.remote),
                rounds: count(read.rounds),
                said: words(&read.said),
                since_at: time(&read.since),
            }),
            Change::ReadAgain(read) => self.changes.push(v8::Change::ReadAgain {
                asked: words(&read.asked),
                host: name(by.host),
                of: read_of(read.of),
                remote: name(&read.remote),
                rounds: count(read.rounds),
                said: words(&read.said),
                since_at: time(&read.since),
            }),
            Change::OutcomeNotDelivered {
                submission: n,
                key,
                why,
            } => self.changes.push(v8::Change::OutcomeNotDelivered {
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
        line: &Line,
        by: Writer<'_>,
        host: &str,
        (system, asked): (Option<&str>, bool),
        failed: &StartFailed,
    ) {
        let mut standing = line.doc.start_failures.iter();
        let stands =
            standing.find(|f| f.host == host && f.system.as_deref() == system && f.asked == asked);
        self.changes.push(v8::Change::StartFailed {
            asked: v8::Bool(asked),
            host: name(host),
            runs: count(stands.map_or(1, |f| f.runs + 1)),
            since_at: time(stands.map_or(by.at, |f| &f.since)),
            step: name(&failed.step),
            system: name_or_none(system),
            words: words(&failed.words),
        });
    }

    fn started_again<'f>(&mut self, ended: impl Iterator<Item = &'f crate::records::StartFailure>) {
        for f in ended {
            self.changes.push(v8::Change::StartedAgain {
                asked: v8::Bool(f.asked),
                host: name(&f.host),
                runs: count(f.runs),
                since_at: time(&f.since),
                step: name(&f.step),
                system: name_or_none(f.system.as_deref()),
                words: words(&f.words),
            });
        }
    }
}

/// The signed results `signed`: of a run, by its id and its combination's
/// where it is one's, or of an agent's own run at `revision`.
fn result_signed(
    signed: &sluice_seams::SignedRun,
    run: Option<(&v8::Id, Option<&str>)>,
    revision: Option<&str>,
) -> v8::Change {
    let (run, combination) = match run {
        Some((run, combination)) => (Some(run.0.clone()), combination.map(str::to_string)),
        None => (None, None),
    };
    let signatures = signed.signatures.iter();
    v8::Change::ResultSigned {
        bundle: v8::FileOrNone(signed.bundle.as_ref().map(|digest| v8::FileOrNoneInner {
            digest: v8::Digest(digest.clone()),
            host: v8::NameOrNone(None),
        })),
        combination: v8::IdOrNone(combination),
        payload: v8::Base64(signed.payload.clone()),
        payload_type: v8::Name(signed.payload_type.clone()),
        revision: v8::RevisionOrNone(revision.map(str::to_string)),
        run: v8::IdOrNone(run),
        signatures: signatures
            .map(|(keyid, sig)| v8::Signature {
                keyid: v8::NameOrNone(keyid.clone()),
                sig: v8::Sig(sig.clone()),
            })
            .collect(),
        signer: v8::Name(signed.signer.clone()),
        system: v8::NameOrNone(None),
    }
}

/// The run that `run` names, as `line` holds it.
fn run_in(line: &Line, run: &RunRef) -> Option<SystemRun> {
    line.owner(&run.owner)?.runs.get(run.run).cloned()
}

/// What an executor held a run to; none for a kind that the form does not
/// know.
/// What the processes of a check measured.
pub(super) fn figures(f: &CheckFigures) -> v8::FiguresOrNoneInner {
    v8::FiguresOrNoneInner {
        cpu_ms: count_or_none(f.cpu_ms),
        peak_memory_bytes: count_or_none(f.peak_memory),
        run_cpu_ms: count_or_none(f.run_cpu_ms),
        run_peak_memory_bytes: count_or_none(f.run_peak_memory),
        unmeasured: short_or_none(f.unmeasured.as_deref()),
    }
}

pub(super) fn held_to(e: &Enforced) -> Option<v8::ExecutorOrNoneInner> {
    Some(v8::ExecutorOrNoneInner {
        confined: v8::Bool(e.confined),
        docker: v8::Bool(e.docker),
        grant: name_or_none(e.grant.as_deref()),
        kind: match e.kind.as_str() {
            "open" => v8::ExecutorKind::Open,
            "sandbox" => v8::ExecutorKind::Sandbox,
            "container" => v8::ExecutorKind::Container,
            _ => return None,
        },
        memory_bytes: count_or_none(e.memory),
        network: v8::NetworkOrNone(e.network.map(|n| {
            match n {
                Network::Denied => "denied",
                Network::Localhost => "localhost",
                Network::Allowed => "allowed",
            }
            .to_string()
        })),
        processors: count_or_none(e.processors),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What an ended run left undecided is said by the verdict, by the last
    /// run that says anything of each check, and a check that failed the
    /// combination is said once.
    #[test]
    fn a_verdict_says_what_the_gate_does_not_count() {
        let end = |outcomes: Vec<(&str, CheckOutcome)>| crate::records::Ended {
            outcomes: outcomes
                .into_iter()
                .map(|(check, o)| (check.to_string(), o))
                .collect(),
            unproven: vec![crate::records::UnprovenKey {
                task: "a:test".into(),
                key: "k1".into(),
                why: "no run of its key is recorded".into(),
            }],
            quarantine_unread: Some("the store is not open".into()),
            ..super::super::checks::with_none(&[], "2026-12-25T12:00:00Z")
        };
        let uncounted = || CheckOutcome::None {
            why: super::super::checks::UNCOUNTED.into(),
        };
        let run = |ended, follows| {
            let mut run: crate::records::SystemRun = serde_json::from_value(serde_json::json!({
                "checks": [],
                "state": "closed",
                "claim": { "by": "two", "at": "2026-12-25T12:00:00Z" },
            }))
            .unwrap();
            run.ended = Some(ended);
            run.follows = follows;
            run
        };
        let mut c: crate::records::Candidate = serde_json::from_value(serde_json::json!({
            "id": "c1",
            "on": "b0",
            "submissions": [1],
            "revision": "r1",
            "state": "testing",
        }))
        .unwrap();
        c.runs = vec![run(
            end(vec![
                ("a:test", CheckOutcome::Unproven),
                ("b:test", uncounted()),
                ("c:test", CheckOutcome::Failed),
            ]),
            None,
        )];
        let said = Gated::of(&c, &[]);
        let unproven: Vec<_> = said
            .unproven
            .iter()
            .map(|u| (&*u.check.0, &*u.key.0))
            .collect();
        assert_eq!(unproven, [("a:test", "k1")]);
        let of: Vec<_> = said
            .uncounted
            .iter()
            .map(|u| (&*u.check.0, &*u.host.0))
            .collect();
        assert_eq!(of, [("b:test", "two")]);
        assert_eq!(said.quarantine_unread, Some("the store is not open"));

        // The run after it decided one of them, and the other failed.
        c.runs
            .push(run(end(vec![("a:test", CheckOutcome::Passed)]), Some(0)));
        let failed = FailedTask {
            task: "b:test".into(),
            hash: String::new(),
            log: None,
            flaky: None,
            system: None,
            not_run: Some(super::super::checks::UNCOUNTED.into()),
            failed_by: Vec::new(),
            failed_by_left_out: 0,
            unsigned: None,
            unsigned_pass: None,
            settings: Vec::new(),
        };
        let said = Gated::of(&c, &[failed_check(&failed)]);
        assert!(said.unproven.is_empty() && said.uncounted.is_empty());
    }
}
