//! How sluice words a failed check, the same in a waiting `submit` and on
//! a pull request, and a required check that can never pass. An outcome's
//! notice is the core's, `sluice_core::notice`, since the round records it
//! as its delivery's message.

use sluice_core::notice::NO_CHECK_READS;
use sluice_core::ops::OtherHead;
use sluice_core::records::{BesideWhy, FlakyKey, Recorded, State};
use sluice_core::takes::OpenTake;
use sluice_core::workflows::{is_barred, BARRED};
use sluice_core::{BranchHeld, KeptOut};
use sluice_seams::{Named, Outcome, Rev, SettingsRefusal, Submitter};

use crate::profiles::fetches::CopyAge;
use crate::profiles::github::readable::FORM;

/// `passed` or `failed`.
pub fn outcome(o: Outcome) -> &'static str {
    match o {
        Outcome::Pass => "passed",
        Outcome::Fail => "failed",
    }
}

/// Where a recorded run ran: a session's worktree, which an older record
/// names, or a combination.
pub fn recorded_place(r: &Recorded) -> String {
    match &r.worktree {
        Some(w) if w.is_empty() => "in an agent's own run".into(),
        Some(w) => format!("in {w}"),
        None => format!("on {}", r.combination.short()),
    }
}

/// A key read as flaky, against the result it contradicts.
pub fn flaky(task: &str, k: &FlakyKey) -> String {
    format!(
        "{task} {} in this run and {} on the same inputs at {} {}",
        outcome(k.here),
        outcome(k.other.outcome),
        k.other.at,
        recorded_place(&k.other)
    )
}

/// How a head whose key reads flaky lands: once a real fix changes what
/// the test reads, never a change to what it reads only to have it tested
/// again, and no step of the operator's. A fail the host caused is a fault
/// of sluice, which sluice fixes so such a run records no outcome.
pub fn flaky_way_on(tasks: &[&str]) -> String {
    format!(
        "the same head lands once a real fix changes what {} {}; a fail the host caused, not the test, is a fault of sluice",
        tasks.join(", "),
        if tasks.len() == 1 { "reads" } else { "read" }
    )
}

/// The tests a run's time limit ended, which have no result.
pub fn cut_off(tasks: &[&str]) -> String {
    format!(
        "timed out: {} {} running when the time limit ended the run",
        tasks.join(", "),
        if tasks.len() == 1 { "was" } else { "were" }
    )
}

/// Who moves a submission on: the agent working in the worktree it came
/// from, named by that worktree's branch, since the session that built
/// the work submits it.
pub fn agent_in(branch: &str) -> String {
    format!("the agent working in {branch}")
}

/// Who moves a submission on, as its way on names them.
#[derive(Clone, Copy, Debug)]
pub enum Mover<'a> {
    /// The agent working in the worktree it came from, named by that
    /// worktree's branch, a pull request's the one it was opened from.
    Agent(&'a str),
    /// For `branch` submitted by name to `target`, in which no agent works:
    /// whoever submits it by name, once a fix lands on the branch
    /// (`a-submission-by-name-is-the-branchs-own-work`).
    ByName { branch: &'a str, target: &'a str },
}

impl<'a> Mover<'a> {
    /// Who moves on the submission to `target` that `from` made.
    pub fn of(from: &'a Submitter, target: &'a str) -> Mover<'a> {
        if from.by_name() {
            Mover::ByName {
                branch: &from.worktree,
                target,
            }
        } else {
            Mover::Agent(from.head.as_deref().unwrap_or(&from.worktree))
        }
    }
}

/// The submit that moves `branch`'s submission to `target` on, once a fix
/// lands on the branch.
fn submit_by_name(branch: &str, target: &str) -> String {
    format!("sluice submit {target} --head {branch}")
}

/// The way on after a run its time limit ended, for `mover`. Nothing was
/// recorded for a test it cut off, so the same head is tested afresh, a
/// pull request's too.
pub fn timed_out_way_on(mover: Mover<'_>, tasks: &[&str]) -> String {
    let (recorded, which) = match tasks {
        [] => (String::new(), "a test".to_string()),
        [one] => (format!("nothing was recorded for {one}: "), one.to_string()),
        _ => (
            format!("nothing was recorded for {}: ", tasks.join(", ")),
            "one".to_string(),
        ),
    };
    match mover {
        Mover::Agent(worktree) => format!(
            "{recorded}if the host was slow, {} submits the same head again; \
             if {which} never ends, it fixes it there and submits again",
            agent_in(worktree)
        ),
        Mover::ByName { branch, target } => format!(
            "{recorded}if the host was slow, {} submits the same head again; \
             if {which} never ends, a fix lands on {branch} first",
            submit_by_name(branch, target)
        ),
    }
}

/// The way on after a check failed on this submission, for `mover`.
pub fn fix_way_on(mover: Mover<'_>) -> String {
    match mover {
        Mover::Agent(worktree) => {
            format!("{} fixes it there and submits again", agent_in(worktree))
        }
        Mover::ByName { branch, target } => format!(
            "once a fix lands on {branch}, {} submits it again",
            submit_by_name(branch, target)
        ),
    }
}

/// What mends a tree the settings check refused for `refusals`: a task only
/// where each is a check a gate requires and nothing gives, and sluice's own
/// command where each is a workflow that is not as it writes it.
fn settings_mend(refusals: &[SettingsRefusal]) -> &'static str {
    let ungiven = |r: &SettingsRefusal| r.gate.is_some() && r.entry.is_some() && r.rule.is_none();
    let off_form = |r: &SettingsRefusal| r.rule.as_deref() == Some(FORM);
    if refusals.iter().all(ungiven) {
        "adds the task or stops requiring it, in the same work,"
    } else if refusals.iter().all(off_form) {
        "writes the workflows with sluice init actions --force"
    } else {
        "mends the settings"
    }
}

/// The way on after a submission's combination failed the settings check for
/// `refusals`, for `mover`: never a run again of unchanged work, which is
/// refused for the same.
pub fn settings_way_on(mover: Mover<'_>, refusals: &[SettingsRefusal]) -> String {
    // The refusal says the way itself, and no submit is part of it.
    if is_barred(refusals) {
        return "Sluice lands no such change from this computer: submit the rest of the work \
                without it"
            .into();
    }
    match mover {
        Mover::Agent(worktree) => format!(
            "{} {} and submits again",
            agent_in(worktree),
            settings_mend(refusals)
        ),
        Mover::ByName { .. } => fix_way_on(mover),
    }
}

/// Why no result of a required check was asked for.
pub const NOT_ASKED: &str = "the tree's policy drops it and no task gives it";

/// A required check of which no result was asked for, and why.
pub fn not_asked(task: &str) -> String {
    format!("not asked for: {task}: {NOT_ASKED}")
}

/// The way on after the host could not run `tasks`, for `mover`.
pub fn could_not_run_way_on(mover: Mover<'_>, tasks: &[&str]) -> String {
    let again = match mover {
        Mover::Agent(worktree) => format!("{} submits again", agent_in(worktree)),
        Mover::ByName { branch, target } => {
            format!("{} submits it again", submit_by_name(branch, target))
        }
    };
    format!(
        "the host could not run {}: once it can, {again}",
        tasks.join(", ")
    )
}

/// The way on after a pass no signed result the gate counts bears out,
/// for `mover`: sluice does not run the same combination again, which
/// signs nothing new, and a host the gate trusts or a policy that trusts the
/// host that ran it comes first
/// (`a-pass-no-signed-result-bears-out-blames-its-entry-once-with-why`).
pub fn unsigned_way_on(mover: Mover<'_>) -> String {
    let again = match mover {
        Mover::Agent(worktree) => format!("{} submits again", agent_in(worktree)),
        Mover::ByName { branch, target } => {
            format!("{} submits it again", submit_by_name(branch, target))
        }
    };
    format!(
        "sluice does not run the same combination again, which signs nothing new: \
         once a host that signs as a signer the branch's policy trusts can run it, \
         or the policy trusts the signer that ran it, {again}"
    )
}

/// The way on after a conflict with what is ahead of it on `onto`, for
/// `mover`. A fix to a branch submitted by name merges `onto` at `at`, the
/// revision it was tested on, or the branch's where it was not tested; an
/// agent merges or rebases in its own worktree, and `at` is not read for
/// it.
pub fn conflict_way_on(mover: Mover<'_>, onto: &str, at: Option<&Rev>) -> String {
    match mover {
        Mover::Agent(worktree) => format!(
            "{} merges or rebases onto {onto} there and submits again",
            agent_in(worktree)
        ),
        Mover::ByName { branch, target } => {
            let at = at.map_or(String::new(), |r| format!(" at {}", r.short()));
            format!(
                "once a fix that merges {onto}{at} lands on {branch}, {} submits it again",
                submit_by_name(branch, target)
            )
        }
    }
}

/// A waiting submit's last line for a submission landed beside the queue as
/// `landed_as`.
pub fn landed_beside(landed_as: &Rev) -> String {
    format!(
        "landed as {} beside the queue: {NO_CHECK_READS}",
        landed_as.short()
    )
}

/// A waiting submit's last line for a submission whose work
/// `branch` holds by a landing not its own, as `landed_as`.
pub fn landed_elsewhere(branch: &str, landed_as: &Rev) -> String {
    format!(
        "landed as {}: {branch} holds its work, by a landing not its own",
        landed_as.short()
    )
}

/// A wait's last line for its own submission, whose work `branch` holds
/// as `landed_as` by the landing of `by`, what carried that work and the
/// wait followed: `#<b>` or `pull request #<n>`
/// (`a-wait-reports-its-own-submissions-end-and-never-anothers`).
pub fn landed_carried(branch: &str, landed_as: &Rev, by: &str) -> String {
    format!(
        "landed as {}: {branch} holds its work, by {by}'s landing",
        landed_as.short()
    )
}

/// A wait's last line for its own submission `id`
/// (`a-wait-reports-its-own-submissions-end-and-never-anothers`), which
/// `left` the queue (`withdrawn by <who>`), once `by`, what carried its
/// work and the wait followed, stopped short as `how` says (`failed`,
/// `is in conflict`, `was withdrawn by <who>`, `was closed without
/// landing`, `was sent back`).
pub fn carrier_stopped(id: u64, left: &str, by: &str, how: &str) -> String {
    format!("#{id} {left}: {by}, which carried its work, {how}")
}

/// What a submission that takes the queue though no check reads its changes
/// at the branch's revision waits for: entry `behind`, whose checks would
/// read it or whose work it conflicts with.
pub fn waits_beside(behind: u64, why: BesideWhy) -> String {
    match why {
        BesideWhy::Read => format!("waits behind #{behind}: its checks read this change"),
        BesideWhy::Conflict => format!("conflicts with #{behind}'s work"),
    }
}

/// What a submission from another host waits for while this host lacks its
/// head and no combination holds it: that host's push of the head.
pub fn waits_for_head(host: &str) -> String {
    format!("waits for its head from {host}")
}

/// What a forecast says of a submission it left out, since this host lacks
/// its head: the host that holds it, where its records name one.
pub fn left_out(id: u64, host: Option<&str>) -> String {
    format!(
        "left out #{id}: its head is on {}",
        host.unwrap_or("another host")
    )
}

/// The line `sluice inbox` ends an outcome with, naming the key to
/// confirm it by; an expired one's opening with when it expired, still
/// owed (`an-expired-outcome-stays-shown-until-its-reader-confirms`).
pub fn confirm_line(o: &sluice_core::OwedOutcome) -> String {
    let confirm = format!(
        "Confirm it once you have acted on it: sluice confirm {}",
        o.key
    );
    match o.owed.expired {
        true => format!(
            "Expired at {}, still owed. {confirm}",
            o.owed.delivery.expires_at()
        ),
        false => confirm,
    }
}

/// `sluice confirm`'s line for a key it confirmed: the key, and the
/// outcome it names on its branch.
pub fn confirmed(key: &str, id: u64, branch: &str) -> String {
    let what = match key.rsplit_once(':').map(|(_, w)| w) {
        Some("landed") => format!("#{id} landed on {branch}"),
        Some("failed") => format!("#{id} failed on {branch}"),
        Some("conflict") => format!("#{id} conflicts on {branch}"),
        _ => format!("#{id} on {branch}"),
    };
    format!("confirmed {key} ({what})")
}

/// A check that could not run, and why.
pub fn could_not_run(task: &str, why: &str) -> String {
    format!("{task} could not run: {why}")
}

/// Where what a failed run printed is kept, the run on `system` where the
/// branch's policy names systems
/// (`a-failed-checks-output-is-kept-for-the-last-twenty-failed-combinations`).
pub fn run_log(system: Option<&str>, at: &str) -> String {
    format!("log of the run{}: {at}", on_system(system))
}

/// A failed run whose output was gone before sluice read it, on `system`
/// where the branch's policy names systems.
pub fn no_run_log(system: Option<&str>) -> String {
    format!(
        "no log of the run{}: what it printed was gone before sluice read it",
        on_system(system)
    )
}

/// ` on <system>`, or nothing where no system is named.
fn on_system(system: Option<&str>) -> String {
    system.map(|s| format!(" on {s}")).unwrap_or_default()
}

/// A run whose executor could not read what its sandbox refused it, which
/// was read as refused nothing, with the words of what failed.
pub fn refusals_unread(why: &str) -> String {
    format!("sluice could not read what its sandbox refused the run: {why}")
}

/// A check failed under a key the combination's tree does not bear out,
/// with the check profile's words for why.
pub fn not_borne_out(task: &str, why: &str) -> String {
    format!("{task}: {}", key_not_borne_out(why))
}

/// A check whose pass no signed result the gate counts bears out, with
/// why (`a-landing-reads-its-verdict-again-from-the-signed-runs`).
pub fn unsigned_pass(task: &str, why: &str) -> String {
    format!("{task}: {}", pass_not_signed(why))
}

/// Why a check's pass is not signed, as its row in a report says it beside
/// the check's name.
pub fn pass_not_signed(why: &str) -> String {
    format!("no signed result the gate counts bears out its pass: {why}")
}

/// Why a check failed under its key, as its row in a report says it beside
/// the check's name.
pub fn key_not_borne_out(why: &str) -> String {
    format!("the combination's tree does not bear its key out: {why}")
}

/// A withdrawal of `id` that is asked for and has no answer yet, while the
/// submission is `state` on `branch`, which `lead` leads where another host
/// does.
pub fn asked_out(id: u64, branch: &str, state: State, lead: Option<&str>) -> String {
    let until = match (state, lead) {
        (State::Landing, _) => {
            "it is landing now, and is withdrawn only if that push is refused".into()
        }
        (_, Some(lead)) => {
            format!("{lead} leads {branch} and answers; until then it can still land")
        }
        (_, None) => {
            format!("the host that leads {branch} answers; until then it can still land")
        }
    };
    format!("asked to withdraw #{id}: {until}")
}

/// The decision `a-key-the-tree-does-not-bear-out-holds-the-branch`: the
/// branch held on a check whose key names a file the tree does not hold,
/// with the check, the file, the entries it holds and the way on.
pub fn key_held(branch: &str, hold: &sluice_core::records::KeyHold) -> String {
    let ids: Vec<String> = hold.ids.iter().map(|id| format!("#{id}")).collect();
    format!(
        "held: {check}'s key names {file}, which the tree of {branch} does not hold, \
         so nobody is blamed and {ids} wait; they are tested again once a revision of \
         {branch} changes {check}'s inputs ({why})",
        check = hold.check,
        file = hold.file,
        ids = and_list(&ids),
        why = hold.why,
    )
}

/// A branch whose own policy requires checks that no task of its own tree
/// gives, or has a key sluice cannot read: each with the gate that
/// requires it or why it cannot be read, the submissions that wait,
/// and what lets them land
/// (`a-branch-already-naming-a-check-nothing-gives-blames-no-one`).
pub fn gate_held(hold: &sluice_core::records::GateHold) -> String {
    let entries: Vec<String> = hold.entries.iter().map(|e| e.why.clone()).collect();
    let ids: Vec<String> = hold.ids.iter().map(|id| format!("#{id}")).collect();
    let wait = if ids.len() == 1 { "waits" } else { "wait" };
    let checks = hold.entries.iter().filter(|e| !e.is_key()).count();
    let mends = match (checks, entries.len() - checks) {
        (1, 0) => "adds the task or stops requiring it",
        (_, 0) => "adds the tasks or stops requiring them",
        (0, _) => "names a setup that sluice knows",
        (_, _) => "mends each",
    };
    format!(
        "held: {}; nobody is blamed and {} {wait}, and work that {mends} lands",
        entries.join(", and "),
        and_list(&ids),
    )
}

/// A submission to a manual branch that waits for an approval of its head,
/// by its number, its short head and who may approve it: the branch's
/// approvers, or any member of the drive where it names none
/// (`a-manual-branchs-submission-waits-outside-the-chain-until-an-approval-names-its-head@c7c5a90c0d75`).
/// Where the gate asks for more than one, it says how many it waits for,
/// how many it has and by whom, and how many more it waits for and from
/// whom: the branch's approvers not yet counted, in the order it names
/// them, each once
/// (`a-manual-gate-asks-for-a-number-of-approvals-one-unless-set@882eb460356b`).
pub fn awaiting_approval(wait: &sluice_core::AwaitingApproval) -> String {
    let head = wait.artifact.short();
    if wait.approvals <= 1 {
        return format!(
            "#{} waits for an approval of {head} by {}",
            wait.submission,
            approved_by(&wait.approvers)
        );
    }
    let has = match wait.approved_by.as_slice() {
        [] => "none".to_string(),
        by => format!("{}, by {}", by.len(), by.join(", ")),
    };
    let more = wait.approvals.saturating_sub(wait.approved_by.len());
    let from = if wait.approvers.is_empty() {
        if wait.approved_by.is_empty() {
            "any member of the drive".to_string()
        } else {
            "any other member of the drive".to_string()
        }
    } else {
        let mut left: Vec<&str> = Vec::new();
        for a in &wait.approvers {
            if !wait.approved_by.contains(a) && !left.contains(&a.as_str()) {
                left.push(a);
            }
        }
        left.join(", ")
    };
    format!(
        "#{} waits for {} approvals of {head} and has {has}: {more} more from {from}",
        wait.submission, wait.approvals
    )
}

/// Who may approve under a manual gate naming `approvers`: the one it names,
/// `one of` them where it names several, or any member of the drive where
/// it names none. One reading for a submission's wait and a quarantine's.
fn approved_by(approvers: &[String]) -> String {
    match approvers {
        [] => "a member of the drive".to_string(),
        [one] => one.clone(),
        many => format!("one of {}", many.join(", ")),
    }
}

/// A test on the list, found flaky, that waits for an approval of its
/// quarantine: `<task> <test> waits for an approval of quarantine <entry>
/// by <who>`, the entry by its first 12 characters, who as a submission's
/// wait says it.
pub fn quarantine_wait(wait: &sluice_core::QuarantineWait) -> String {
    let entry: String = wait.entry.chars().take(12).collect();
    format!(
        "{} {} waits for an approval of quarantine {entry} by {}",
        wait.task,
        wait.test,
        approved_by(&wait.approvers)
    )
}

/// The list of quarantined tests has no gate, since the repository's
/// default branch, `default`, or none, has no `[quarantine]` table: each
/// test found flaky waits.
pub fn quarantine_has_no_gate(default: Option<&str>) -> String {
    let why = match default {
        Some(branch) => format!("{branch}'s policy has no [quarantine] table"),
        None => "the repository has no default branch".to_string(),
    };
    format!("the list of quarantined tests has no gate: {why}, so each test found flaky waits")
}

/// A manual branch's approvals that could not be read, with the read's
/// words: its round starts, drops and lands nothing until they are.
pub fn approvals_unread(why: &str) -> String {
    format!("the approvals could not be read: {why}")
}

/// A host or pool whose runs of `branch` could not start, the queue's own
/// fault (`a-run-whose-gate-never-started-blames-no-one`): its system, the
/// step that failed last and its words, since when and over how many runs,
/// and when it tries again, while it waits. No submission waits for a
/// check that was asked for.
pub fn start_failed(
    branch: &str,
    failure: &sluice_core::start_failures::StartFailureView,
) -> String {
    let on = failure.system.as_ref();
    let next = failure.next_at.as_ref();
    format!(
        "could not start: {runs} {of} {branch} on {host}{on} since {since}, its {step} failing, \
         so nobody is blamed and its {who} wait to be tried again{next}: {words}",
        on = on.map(|s| format!(" ({s})")).unwrap_or_default(),
        next = next.map(|at| format!(" at {at}")).unwrap_or_default(),
        who = match failure.asked {
            true => "asked checks",
            false => "submissions",
        },
        runs = failure.runs,
        of = if failure.runs == 1 {
            "run of"
        } else {
            "runs of"
        },
        host = failure.host,
        since = failure.since,
        step = failure.step,
        words = failure.words,
    )
}

/// A required check the gate read as passed by passing over its failed
/// results, each of whose reports named quarantined tests alone, with
/// those tests: `passed: <task> (quarantined: <test>, ...)`, as `sluice
/// exec`, `sluice wait` and `sluice status <n>` say it.
pub fn quarantined_check(task: &str, tests: &[String]) -> String {
    format!("passed: {task} (quarantined: {})", tests.join(", "))
}

/// The list of quarantined tests could not be read, so each failure
/// counted: `quarantine list not read: <why>`.
pub fn quarantine_unread(why: &str) -> String {
    format!("quarantine list not read: {why}")
}

/// A required check its runner skipped for the tasks `by` it depends on,
/// which ran and failed, and `more` that `by` does not name; the tasks
/// joined with `, ` and the last with ` and `.
pub fn failed_by(check: &str, by: &[String], more: usize) -> String {
    let what = if by.len() + more > 1 {
        "tasks it depends on"
    } else {
        "a task it depends on"
    };
    format!(
        "{check} failed by {}, {what}",
        and_list(&and_more(by, more))
    )
}

/// `items`, and last how many `more` there are, where there are any.
pub fn and_more(items: &[String], more: usize) -> Vec<String> {
    let more = (more > 0).then(|| format!("{more} more"));
    items.iter().cloned().chain(more).collect()
}

/// `items` joined with `, `, the last with ` and `.
pub fn and_list(items: &[String]) -> String {
    match items {
        [rest @ .., last] if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => items.concat(),
    }
}

/// A submission refused because `branch` requires checks the task runner
/// in the submitting worktree keeps out of CI: each, through the tag that
/// names it, with its line of the policy, and the way on for the agent
/// working in `worktree`
/// (`a-submit-is-refused-while-its-gate-requires-a-check-the-runner-never-runs`).
pub fn kept_out_refusal(branch: &str, worktree: &str, kept: &[KeptOut]) -> String {
    let mut s = String::from("refused: ");
    for k in kept {
        let through = if k.entry == k.task {
            String::new()
        } else {
            format!(" through {}", k.entry)
        };
        s.push_str(&format!(
            "{branch} requires {}{through} (.config/sluice.toml line {}), which the task runner \
             in this worktree keeps out of CI, so it is never run and {branch} cannot pass while \
             it is required\n",
            k.task, k.line
        ));
    }
    let which = if kept.len() == 1 { "it" } else { "each" };
    s.push_str(&format!(
        "{} lets {which} run in CI there, or drops it from {branch}'s policy in the same \
         submission that lets it run, and submits again",
        agent_in(worktree)
    ));
    s
}

/// The refusal of a submit whose head lacks `missing` commits that its branch
/// holds, as `held` says, the `first` of them by id and subject. Where no
/// request is open from the branch, the commits may be the agent's own, from
/// before a rebase of a branch it pushed itself, so it also gives the push
/// that replaces them.
pub fn lacks_head_refusal(
    worktree: &str,
    held: &BranchHeld,
    missing: usize,
    first: &[(Rev, String)],
) -> String {
    let (s, them, they_are) = match missing {
        1 => ("", "it", "it is"),
        _ => ("s", "them", "they are"),
    };
    let of = match held {
        BranchHeld::Request(n) => {
            format!("of pull request #{n}, which this submit would take off its branch")
        }
        BranchHeld::Branch { .. } => {
            "that its branch on the remote holds, which this submit would take off it".into()
        }
    };
    let mut said = format!("refused: {worktree} lacks {missing} commit{s} {of}:");
    for (rev, subject) in first {
        said.push_str(&format!("\n  {} {subject}", rev.short()));
    }
    if missing > first.len() {
        said.push_str(&format!("\n  and {} more", missing - first.len()));
    }
    said.push_str(&format!(
        "\n{} takes {them} into its branch and submits again",
        agent_in(worktree)
    ));
    if let BranchHeld::Branch { remote, branch, at } = held {
        said.push_str(&format!(
            "\nIf {they_are} your own from before a rebase: `git push {} {} {}`, then submit again.",
            word(&format!("--force-with-lease={branch}:{at}")),
            word(remote),
            word(&format!("HEAD:{branch}")),
        ));
    }
    said
}

/// `text` as one word of a shell, quoted only where a shell could read it as
/// anything else.
fn word(text: &str) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "-_./:=@+,".contains(c);
    match text.chars().all(plain) {
        true => text.into(),
        false => crate::protect::quoted(text),
    }
}

/// A submission to `branch` refused because the tree of its head fails the
/// settings check: each thing refused, where it is and why, and the way on
/// for the agent working in `worktree`; `behind` where the head lacks the
/// branch's revision, whose settings it may lack alone
/// (`a-candidate-whose-tree-gives-no-readable-gate-fails-the-settings-check`).
pub fn settings_refusal(
    branch: &str,
    worktree: &str,
    refusals: &[SettingsRefusal],
    behind: bool,
) -> String {
    let mut s = format!("refused: {worktree} fails the settings check:");
    for r in refusals {
        s.push_str(&format!("\n  {r}"));
    }
    if behind {
        s.push_str(&format!(
            "\n{worktree} lacks the latest of {branch}: take {branch} in first, which may be \
             all it needs"
        ));
    }
    let way_on = settings_way_on(Mover::Agent(worktree), refusals);
    s.push_str(&format!("\n{way_on}"));
    s
}

/// A submit refused since the commit that it would take, of `head`, is not the
/// one that it names.
pub fn other_head_refusal(head: &str, other: &OtherHead) -> String {
    let OtherHead {
        given, head: at, ..
    } = other;
    let holds = match other.submission {
        Some(id) => {
            format!("submission {id}, the one made under this submit's number, holds commit {at}")
        }
        None => format!("the head of {head} is commit {at}"),
    };
    match &other.expected {
        Named::Commit(expected) => {
            format!("refused: this submit is for commit {expected}, and {holds}")
        }
        Named::NotUnique => format!(
            "refused: more than one commit begins with {given}, and {holds}: name the commit in full"
        ),
        Named::Branch | Named::Nothing => format!(
            "refused: no commit here begins with {given}, and {holds}"
        ),
    }
}

/// A submission refused since its own work changes the workflows `files`, for
/// the agent working in `worktree`.
pub fn workflows_refusal(worktree: &str, files: &[String]) -> String {
    format!(
        "refused: {worktree} changes {}, and {BARRED}",
        files.join(", ")
    )
}

/// What a read, a wait or the overview says where it finds no submission,
/// `said`, and the commands that move its reader on: how old each of the
/// `copies` that it read is, in the overview's words, and `sluice refresh`
/// before `next`, since another host may have queued what this one has not
/// fetched. With no copy, the branch is kept on this host alone, whose
/// records are read as they stand: they have no age, and no refresh finds
/// more.
pub fn found_none(said: &str, copies: &[CopyAge], next: Vec<String>) -> (String, Vec<String>) {
    if copies.is_empty() {
        return (said.to_string(), next);
    }
    let ages: Vec<String> = copies.iter().map(CopyAge::words).collect();
    let text = format!(
        "{said} in this host's copy: {}; sluice refresh fetches it again",
        ages.join("; ")
    );
    let refresh = std::iter::once("sluice refresh".to_string());
    (text, refresh.chain(next).collect())
}

/// The takes of a base that its branch holds under test, each by its number
/// and its state as `sluice status` says it: `#5, testing`
/// (`a-branchs-submission-to-its-base-and-a-take-into-it-never-run-at-once@f166d61f3617`).
pub fn open_takes(takes: &[OpenTake]) -> String {
    let each: Vec<String> = takes
        .iter()
        .map(|t| format!("#{}, {}", t.id, t.state.word()))
        .collect();
    match each.split_last() {
        None => String::new(),
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{}, and {last}", rest.join(", ")),
    }
}

/// A submission of `branch`'s own work to `base` refused while `branch`
/// holds takes of `base` under test: each take, and when a submission of it is
/// taken
/// (`a-branchs-submission-to-its-base-and-a-take-into-it-never-run-at-once@f166d61f3617`).
pub fn take_open_refusal(branch: &str, base: &str, takes: &[OpenTake]) -> String {
    let once = match takes {
        [one] => format!("#{}", one.id),
        _ => "each".into(),
    };
    format!(
        "refused: {branch} takes {base} in as {}: a submission of {branch} to {base} is taken \
         once {once} is decided",
        open_takes(takes)
    )
}

/// A take of `base` asked for into `branch`, which is over: why it has no use,
/// and the command that makes a branch to go on with.
pub fn over_refusal(branch: &str, base: &str) -> String {
    format!(
        "refused: {branch} is over: {base} holds all of its work. Make a new branch from {base}: {}",
        new_branch(base)
    )
}

/// The command that makes a branch from `base`, whose name is the caller's to
/// give.
pub fn new_branch(base: &str) -> String {
    format!("sluice branch create <branch> --from {base}")
}

/// A size in bytes as the overview gives memory: `12G`, `1.5G`, `512M`,
/// to a tenth of its unit.
pub fn size(bytes: u64) -> String {
    for (unit, name) in [(1u64 << 30, "G"), (1 << 20, "M"), (1 << 10, "K")] {
        if bytes >= unit {
            let tenths = (bytes as f64 / unit as f64 * 10.0).round() / 10.0;
            return format!("{tenths}{name}");
        }
    }
    format!("{bytes}B")
}

/// `8 of 12 cores and 12G of 48G held`: what `holds` holds of
/// `allocation`; or `8 of 12 cores held, memory not declared` where it
/// holds no memory. A run holds memory only where a check of it declares
/// some, so none held is no check declaring any, and the memory is never
/// said to be free.
pub fn held_of(holds: &sluice_seams::Cost, allocation: &sluice_seams::Cost) -> String {
    match holds.memory {
        0 => format!(
            "{} of {} cores held, memory not declared",
            holds.cores, allocation.cores
        ),
        memory => format!(
            "{} of {} cores and {} of {} held",
            holds.cores,
            allocation.cores,
            size(memory),
            size(allocation.memory)
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The push for an agent that rebased a branch it pushed itself names the
    /// commit read there, whole, each of its words one word of a shell; where a
    /// request is open there is none.
    #[test]
    fn a_push_over_a_branch_with_no_request_is_given_whole() {
        let at = Rev::new("c".repeat(40));
        let first = [(at.clone(), "Fix the lock".to_string())];
        let said = |branch: &str, missing| {
            let held = BranchHeld::Branch {
                remote: "origin".into(),
                branch: branch.into(),
                at: at.clone(),
            };
            lacks_head_refusal(branch, &held, missing, &first)
        };
        assert!(
            said("unit/x", 2).ends_with(&format!(
                "\nIf they are your own from before a rebase: `git push \
                 --force-with-lease=unit/x:{at} origin HEAD:unit/x`, then submit again."
            )),
            "{}",
            said("unit/x", 2)
        );
        assert!(said("unit/x", 1).contains("\nIf it is your own from before"));
        let odd = said("unit/a;b's", 1);
        assert!(
            odd.contains(&format!("'--force-with-lease=unit/a;b'\\''s:{at}' origin")),
            "{odd}"
        );
        let open = lacks_head_refusal("unit/x", &BranchHeld::Request(41), 1, &first);
        assert!(!open.contains("force"), "{open}");
    }

    /// A result of an agent's own run names no folder, since no event says it.
    #[test]
    fn a_flaky_key_says_that_the_other_run_was_an_agents_own() {
        let key = FlakyKey {
            here: Outcome::Fail,
            at: None,
            host: None,
            other: Recorded {
                outcome: Outcome::Pass,
                at: "2026-12-25T12:00:00Z".into(),
                branch: "main".into(),
                combination: Rev::new("b".repeat(40)),
                host: Some("studio".into()),
                worktree: Some(String::new()),
                log: None,
            },
        };
        assert_eq!(
            flaky("a:test", &key),
            "a:test failed in this run and passed on the same inputs at \
             2026-12-25T12:00:00Z in an agent's own run"
        );
    }

    /// branch-reads' "Another host queued it": what finds no submission
    /// gives the age of each copy that it read, says where one was never
    /// fetched or its last fetch was refused, and names `sluice refresh`
    /// before the commands it named already. On a branch kept on this host
    /// alone the read is of now, and no refresh is named.
    #[test]
    fn a_read_that_finds_no_submission_gives_the_age_and_the_refresh() {
        let copy = |remote: &str, began: Option<&str>, refused: Option<&str>| CopyAge {
            remote: remote.into(),
            began: began.map(str::to_string),
            ended: began.map(str::to_string),
            refused: refused.map(str::to_string),
        };
        let next = || vec!["sluice status main".to_string()];
        let at = "2026-12-22T10:00:00Z";
        let origin = copy("origin", Some(at), None);
        let (text, then) = found_none(
            "no submission 7 on main",
            std::slice::from_ref(&origin),
            next(),
        );
        assert_eq!(
            text,
            format!(
                "no submission 7 on main in this host's copy: origin as fetched at {at}; \
                 sluice refresh fetches it again"
            )
        );
        assert_eq!(then, ["sluice refresh", "sluice status main"]);

        let copies = [
            copy("fork", None, None),
            copy("origin", Some(at), Some("denied\nmore")),
        ];
        let (text, _) = found_none("no submission 7", &copies, next());
        for word in ["fork never fetched on this host", at, "refused: denied"] {
            assert!(text.contains(word), "{word}: {text}");
        }
        assert!(!text.contains('\n'), "{text}");

        let (text, then) = found_none("no submission 7 on main", &[], next());
        assert_eq!(text, "no submission 7 on main", "it has no age");
        assert_eq!(then, next());
    }

    /// exec-checks' "A room that holds no memory says memory is not
    /// declared": a room whose runs hold no memory says so, never that the
    /// memory is free; one that holds some gives it of the allocation.
    #[test]
    fn memory_held_by_no_check_is_not_declared() {
        let allocation = sluice_seams::Cost {
            cores: 12,
            memory: 48 << 30,
        };
        let held = |cores, memory| held_of(&sluice_seams::Cost { cores, memory }, &allocation);
        assert_eq!(held(12, 0), "12 of 12 cores held, memory not declared");
        assert_eq!(held(9, 12 << 30), "9 of 12 cores and 12G of 48G held");
    }

    /// A check passed over reads as passed, naming each quarantined test
    /// that failed.
    #[test]
    fn a_check_passed_over_names_its_quarantined_tests() {
        assert_eq!(
            quarantined_check("app:test", &["app::cli::a_refund_is_refused".into()]),
            "passed: app:test (quarantined: app::cli::a_refund_is_refused)"
        );
        assert_eq!(
            quarantined_check("app:test", &["a::x".into(), "a::y".into()]),
            "passed: app:test (quarantined: a::x, a::y)"
        );
    }

    /// A list not read says so, with the read's words.
    #[test]
    fn a_list_not_read_says_why() {
        assert_eq!(
            quarantine_unread("sluice_local could not be read: it is not open"),
            "quarantine list not read: sluice_local could not be read: it is not open"
        );
    }

    /// A test that waits for an approval of its quarantine reads as its task,
    /// its test, its entry's first 12 characters and who may approve it: the
    /// one approver, one of several, or any member of the drive.
    #[test]
    fn a_quarantine_wait_reads_as_its_entry_and_approvers() {
        let entry = "0d42e3a1c66bf4c3fddd4dda2e5efbc470cc700b0346da0f7235fa80489bab1a";
        let wait = |approvers: &[&str]| sluice_core::QuarantineWait {
            task: "app:test".into(),
            test: "app::cli::a_refund_is_refused".into(),
            entry: entry.into(),
            approvers: approvers.iter().map(|a| a.to_string()).collect(),
        };
        let start = "app:test app::cli::a_refund_is_refused waits for an approval of quarantine \
                     0d42e3a1c66b by ";
        assert_eq!(
            quarantine_wait(&wait(&["member-7f3a"])),
            format!("{start}member-7f3a")
        );
        assert_eq!(
            quarantine_wait(&wait(&["member-7f3a", "member-91c2"])),
            format!("{start}one of member-7f3a, member-91c2")
        );
        assert_eq!(
            quarantine_wait(&wait(&[])),
            format!("{start}a member of the drive")
        );
    }

    /// A list whose default branch has no table, or a repository with no
    /// default branch, says the list has no gate.
    #[test]
    fn a_list_with_no_gate_says_so() {
        assert_eq!(
            quarantine_has_no_gate(Some("main")),
            "the list of quarantined tests has no gate: main's policy has no [quarantine] table, \
             so each test found flaky waits"
        );
        assert!(quarantine_has_no_gate(None).contains("the repository has no default branch"));
    }

    /// A submission waiting for an approval reads as its number, its short
    /// head and who may approve it: one of the branch's approvers, the one
    /// it names, or any member of the drive; approvals that could not be
    /// read, as the read's words. Its JSON holds the full head and every
    /// approver.
    #[test]
    fn a_wait_for_an_approval_reads_as_its_head_and_approvers() {
        let head = format!("abc1234{}", "0".repeat(33));
        let wait = |approvers: &[&str]| sluice_core::AwaitingApproval {
            submission: 4,
            artifact: Rev::new(head.clone()),
            approvers: approvers.iter().map(|a| a.to_string()).collect(),
            approvals: 1,
            approved_by: Vec::new(),
        };
        assert_eq!(
            awaiting_approval(&wait(&["member-7f3a", "member-91c2"])),
            "#4 waits for an approval of abc1234 by one of member-7f3a, member-91c2"
        );
        assert_eq!(
            awaiting_approval(&wait(&["member-7f3a"])),
            "#4 waits for an approval of abc1234 by member-7f3a"
        );
        assert_eq!(
            awaiting_approval(&wait(&[])),
            "#4 waits for an approval of abc1234 by a member of the drive"
        );
        assert_eq!(
            approvals_unread("this host reads no approvals"),
            "the approvals could not be read: this host reads no approvals"
        );
        assert_eq!(
            serde_json::json!(wait(&["member-7f3a", "member-91c2"])),
            serde_json::json!({
                "submission": 4,
                "artifact": head,
                "approvers": ["member-7f3a", "member-91c2"],
                "approvals": 1,
                "approved_by": [],
            })
        );
        let one_of_two = sluice_core::AwaitingApproval {
            approvals: 2,
            approved_by: vec!["member-91c2".into()],
            ..wait(&["member-7f3a", "member-91c2"])
        };
        let json = serde_json::json!(one_of_two);
        assert_eq!(json["approvals"], 2);
        assert_eq!(json["approved_by"], serde_json::json!(["member-91c2"]));
    }

    /// A submission waiting on a branch that asks for more than one
    /// approval reads as how many it waits for, how many it has and by
    /// whom, and how many more it waits for and from whom: the approvers
    /// not yet counted, or any member of the drive where the branch names
    /// none
    /// (`a-manual-gate-asks-for-a-number-of-approvals-one-unless-set@882eb460356b`).
    #[test]
    fn a_wait_for_more_than_one_approval_reads_as_what_it_has_and_what_it_waits_for() {
        let three = ["member-7f3a", "member-91c2", "member-c044"];
        let wait = |approvers: &[&str], by: &[&str]| sluice_core::AwaitingApproval {
            submission: 4,
            artifact: Rev::new(format!("abc1234{}", "0".repeat(33))),
            approvers: approvers.iter().map(|a| a.to_string()).collect(),
            approvals: 2,
            approved_by: by.iter().map(|a| a.to_string()).collect(),
        };
        assert_eq!(
            awaiting_approval(&wait(&three, &["member-7f3a"])),
            "#4 waits for 2 approvals of abc1234 and has 1, by member-7f3a: \
             1 more from member-91c2, member-c044"
        );
        assert_eq!(
            awaiting_approval(&wait(&three, &[])),
            "#4 waits for 2 approvals of abc1234 and has none: \
             2 more from member-7f3a, member-91c2, member-c044"
        );
        assert_eq!(
            awaiting_approval(&wait(&[], &["member-7f3a"])),
            "#4 waits for 2 approvals of abc1234 and has 1, by member-7f3a: \
             1 more from any other member of the drive"
        );
        assert_eq!(
            awaiting_approval(&wait(&[], &[])),
            "#4 waits for 2 approvals of abc1234 and has none: \
             2 more from any member of the drive"
        );
    }

    /// Where a failed run's output is kept, or that it was gone, on its
    /// system where the policy names systems.
    #[test]
    fn the_runs_log_lines() {
        let at = ".git/sluice/.logs/main/c4/run.out";
        assert_eq!(
            run_log(None, at),
            "log of the run: .git/sluice/.logs/main/c4/run.out"
        );
        assert_eq!(
            run_log(Some("linux-x64"), at),
            "log of the run on linux-x64: .git/sluice/.logs/main/c4/run.out"
        );
        assert_eq!(
            no_run_log(None),
            "no log of the run: what it printed was gone before sluice read it"
        );
        assert_eq!(
            no_run_log(Some("macos-arm64")),
            "no log of the run on macos-arm64: what it printed was gone before sluice read it"
        );
    }

    /// A report of what the sandbox refused that could not be read is said
    /// with the words of what failed.
    #[test]
    fn an_unread_report_is_said() {
        assert_eq!(
            refusals_unread("log: exited 1"),
            "sluice could not read what its sandbox refused the run: log: exited 1"
        );
    }

    /// A key the combination's tree does not bear out is said with why.
    #[test]
    fn a_key_not_borne_out_is_said_with_why() {
        assert_eq!(
            not_borne_out(
                "a:test",
                "a:test: the manifest under its key does not hash to it"
            ),
            "a:test: the combination's tree does not bear its key out: \
             a:test: the manifest under its key does not hash to it"
        );
    }

    /// A pass no signed result bears out is said with why, and its way on
    /// says nothing runs it again and what comes first.
    #[test]
    fn an_unsigned_pass_is_said_with_why_and_its_way_on() {
        assert_eq!(
            unsigned_pass(
                "#gate",
                "no result of it on this combination is signed by a signer \
                 bolt/x's policy at 2e410b0 trusts (sessions)"
            ),
            "#gate: no signed result the gate counts bears out its pass: no result of it \
             on this combination is signed by a signer bolt/x's policy at 2e410b0 trusts \
             (sessions)"
        );
        assert_eq!(
            unsigned_way_on(Mover::Agent("unit/a")),
            "sluice does not run the same combination again, which signs nothing new: \
             once a host that signs as a signer the branch's policy trusts can run it, \
             or the policy trusts the signer that ran it, the agent working in unit/a \
             submits again"
        );
    }

    /// A hold on a key is said with its check, its file and the entries it
    /// holds (`a-key-the-tree-does-not-bear-out-holds-the-branch`).
    #[test]
    fn a_hold_on_a_key_is_said_with_its_check_file_and_entries() {
        let hold = sluice_core::records::KeyHold {
            check: "root:format".into(),
            file: ".claude/settings.json".into(),
            why: "root:format: .claude/settings.json is not in the tree".into(),
            at: sluice_seams::Rev::new("10e4791"),
            ids: vec![5, 6],
            since: "2026-11-24T12:00:00Z".into(),
            told: Vec::new(),
        };
        assert_eq!(
            key_held("main", &hold),
            "held: root:format's key names .claude/settings.json, which the tree of main \
             does not hold, so nobody is blamed and #5 and #6 wait; they are tested again \
             once a revision of main changes root:format's inputs \
             (root:format: .claude/settings.json is not in the tree)"
        );
    }

    /// A host whose runs could not start is said with the step that failed,
    /// its words and how many runs, the queue's fault blaming nobody, and a
    /// pool that waits with its system and its next try
    /// (`a-run-whose-gate-never-started-blames-no-one`).
    #[test]
    fn runs_that_could_not_start_are_said_with_the_step_and_its_words() {
        let failure = sluice_core::start_failures::StartFailureView {
            host: "deneb".into(),
            system: None,
            asked: false,
            step: "equip".into(),
            words: "toolchain: devenv print-dev-env exited 1".into(),
            since: "2026-12-05T10:00:00Z".into(),
            runs: 3,
            next_at: None,
        };
        assert_eq!(
            start_failed("main", &failure),
            "could not start: 3 runs of main on deneb since 2026-12-05T10:00:00Z, its equip \
             failing, so nobody is blamed and its submissions wait to be tried again: \
             toolchain: devenv print-dev-env exited 1"
        );
        // A pool's, which waits, with its system and its next try.
        let failure = sluice_core::start_failures::StartFailureView {
            host: "pool/forge".into(),
            system: Some("linux-x64".into()),
            words: "proto install: could not be run: No such file or directory".into(),
            since: "2026-12-23T12:37:10Z".into(),
            runs: 5,
            next_at: Some("2026-12-23T13:20:00Z".into()),
            ..failure
        };
        assert_eq!(
            start_failed("main", &failure),
            "could not start: 5 runs of main on pool/forge (linux-x64) since \
             2026-12-23T12:37:10Z, its equip failing, so nobody is blamed and its \
             submissions wait to be tried again at 2026-12-23T13:20:00Z: proto install: \
             could not be run: No such file or directory"
        );
    }

    fn kept(task: &str, line: usize) -> KeptOut {
        KeptOut {
            task: task.into(),
            entry: task.into(),
            line,
        }
    }

    /// The way on after a time-out, a blame, a check the host could not run
    /// or a conflict is a submit, which sluice takes, a pull request's
    /// included; none names a draft.
    #[test]
    fn the_ways_on_name_a_submit_and_no_draft() {
        let a = Mover::Agent("unit/a");
        let at = Rev::new("abc1234def");
        let ways = [
            timed_out_way_on(a, &[]),
            timed_out_way_on(a, &["cli:test"]),
            timed_out_way_on(a, &["cli:test", "cli:tools"]),
            fix_way_on(a),
            could_not_run_way_on(a, &["cli:tools"]),
            conflict_way_on(a, "main", Some(&at)),
        ];
        for w in &ways {
            assert!(w.contains("submit"), "{w}");
            assert!(
                !w.contains("draft") && !w.contains("ready for review"),
                "{w}"
            );
            assert!(!w.contains("your worktree"), "{w}");
        }
        assert_eq!(
            fix_way_on(a),
            "the agent working in unit/a fixes it there and submits again"
        );
        assert_eq!(
            could_not_run_way_on(a, &["cli:tools"]),
            "the host could not run cli:tools: once it can, the agent working in unit/a submits \
             again"
        );
        assert_eq!(
            conflict_way_on(a, "main", Some(&at)),
            "the agent working in unit/a merges or rebases onto main there and submits again"
        );
    }

    fn from(worktree: &str, head: Option<&str>) -> Submitter {
        Submitter {
            agent: "a".into(),
            worktree: worktree.into(),
            path: None,
            head: head.map(str::to_string),
            host: None,
            session: None,
        }
    }

    /// The way on of a branch submitted by name is its caller's: a fix
    /// landed on the branch, then the submit by name again; for a conflict,
    /// the fix merges the target at the revision named first. No agent
    /// works in a branch sluice lands on, so none is named
    /// (`a-submission-by-name-is-the-branchs-own-work`); a worktree's own
    /// submission and a pull request's still name theirs.
    #[test]
    fn the_way_on_by_name_is_its_callers() {
        let named = from("bolt/x", Some("bolt/x"));
        let by_name = Mover::of(&named, "main");
        let at = Rev::new("abc1234def");
        assert_eq!(
            fix_way_on(by_name),
            "once a fix lands on bolt/x, sluice submit main --head bolt/x submits it again"
        );
        assert_eq!(
            conflict_way_on(by_name, "main", Some(&at)),
            "once a fix that merges main at abc1234 lands on bolt/x, sluice submit main --head \
             bolt/x submits it again"
        );
        assert_eq!(
            timed_out_way_on(by_name, &["cli:test"]),
            "nothing was recorded for cli:test: if the host was slow, sluice submit main --head \
             bolt/x submits the same head again; if cli:test never ends, a fix lands on bolt/x \
             first"
        );
        assert_eq!(
            could_not_run_way_on(by_name, &["cli:tools"]),
            "the host could not run cli:tools: once it can, sluice submit main --head bolt/x \
             submits it again"
        );
        for w in [
            fix_way_on(by_name),
            conflict_way_on(by_name, "main", Some(&at)),
            conflict_way_on(by_name, "main", None),
            timed_out_way_on(by_name, &[]),
            could_not_run_way_on(by_name, &["cli:tools"]),
        ] {
            assert!(!w.contains("agent"), "{w}");
            assert!(w.contains("sluice submit main --head bolt/x"), "{w}");
        }
        let own = from("unit/a", None);
        assert!(matches!(Mover::of(&own, "main"), Mover::Agent("unit/a")));
        let request = from("pull/9", Some("feature/a"));
        assert!(matches!(
            Mover::of(&request, "main"),
            Mover::Agent("feature/a")
        ));
    }

    #[test]
    fn a_time_limit_names_the_agent_in_the_worktree() {
        assert_eq!(
            timed_out_way_on(Mover::Agent("unit/a"), &["tests:t-cards"]),
            "nothing was recorded for tests:t-cards: if the host was slow, the agent working \
             in unit/a submits the same head again; if tests:t-cards never ends, it fixes it \
             there and submits again"
        );
        assert_eq!(
            timed_out_way_on(Mover::Agent("unit/a"), &["tests:a", "tests:b"]),
            "nothing was recorded for tests:a, tests:b: if the host was slow, the agent \
             working in unit/a submits the same head again; if one never ends, it fixes it \
             there and submits again"
        );
    }

    /// A check failed by the tasks it depends on names each, the last
    /// joined with ` and `.
    #[test]
    fn a_check_failed_by_its_dependencies_names_each() {
        assert_eq!(
            failed_by("root:integration", &["api:integration".into()], 0),
            "root:integration failed by api:integration, a task it depends on"
        );
        assert_eq!(
            failed_by(
                "root:integration",
                &[
                    "api:integration".into(),
                    "ui:integration".into(),
                    "web:integration".into()
                ],
                0
            ),
            "root:integration failed by api:integration, ui:integration and web:integration, \
             tasks it depends on"
        );
        assert_eq!(
            failed_by("root:integration", &["api:integration".into()], 2),
            "root:integration failed by api:integration and 2 more, tasks it depends on"
        );
    }

    /// A landing beside the queue, and what an entry that takes the queue
    /// instead waits behind, in the record's words.
    #[test]
    fn beside_the_queue_in_words() {
        assert_eq!(
            landed_beside(&Rev::new("abc1234def")),
            "landed as abc1234 beside the queue: no required check reads its changes"
        );
        assert_eq!(
            waits_beside(7, BesideWhy::Read),
            "waits behind #7: its checks read this change"
        );
        assert_eq!(
            waits_beside(7, BesideWhy::Conflict),
            "conflicts with #7's work"
        );
    }

    #[test]
    fn a_check_kept_out_of_ci_names_the_agent_in_the_worktree() {
        let one = kept_out_refusal("main", "unit/a", &[kept("cli:e2e", 7)]);
        assert!(
            one.ends_with(
                "\nthe agent working in unit/a lets it run in CI there, or drops it from \
                 main's policy in the same submission that lets it run, and submits again"
            ),
            "{one}"
        );
        let two = kept_out_refusal("main", "unit/a", &[kept("cli:e2e", 7), kept("site:e2e", 8)]);
        assert!(
            two.ends_with(
                "\nthe agent working in unit/a lets each run in CI there, or drops it from \
                 main's policy in the same submission that lets it run, and submits again"
            ),
            "{two}"
        );
        assert!(!two.contains("your worktree"), "{two}");
    }
}
