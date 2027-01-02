//! The `sluice` command: its arguments, what it says, and its exits.
//!
//! Every command runs against [`Seams`] it is given, so the same code
//! runs over the fakes in tests and over the real profiles that
//! [`profiles`] binds.

pub mod asks;
pub mod branch;
/// The build script's reading of the checkout's revision, which its test
/// runs (`a_build_names_the_revision_its_checkout_is_at`).
#[cfg(test)]
#[path = "../build/revision.rs"]
mod build_revision;
pub mod caller;
pub mod cgroups;
pub mod check;
pub mod costs;
pub mod credentials;
pub mod descriptors;
pub mod earlier;
pub mod equip;
pub mod exec;
pub mod failed_output;
pub mod guard;
pub mod hand_over;
pub mod home;
pub mod host_count;
pub mod host_process;
pub mod host_settings;
pub mod identity;
pub mod init;
pub mod instance;
pub mod job;
pub mod json;
pub mod overview;
pub mod own_steps;
pub mod pool;
pub mod pool_hand_over;
pub mod preview;
pub mod profiles;
pub mod programs;
pub mod progress;
pub mod protect;
#[cfg(test)]
#[path = "../../sluice-events/tests/published/mod.rs"]
mod published;
pub mod refresh;
pub mod retry;
pub mod run_push;
pub mod runs;
#[cfg(test)]
pub(crate) mod scratch_repo;
pub mod scrub;
pub mod sessions;
pub mod setup_install;
pub mod signing;
pub mod source_pack;
pub mod subscriber;
pub mod telemetry;
pub mod told;
pub mod version;
pub mod words;

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use anyhow::Result;
use clap::{Parser, Subcommand};
use sluice_core::ops::OtherHead;
use sluice_core::overview::{in_queue, BranchView, CandidateView, Held};
use sluice_core::records::{Beside, BranchHold, CopyBehind, Event, FailedTask, State, Submission};
use sluice_core::start_failures::StartFailureView;
use sluice_core::{
    Accepted, AmendRefusal, Clock, Collect, CopyDiffers, Forecast, Forecasted, GroupRequest,
    Lookup, Owed, Requester, Seams, Several, Sluice, Status, SubmitHead, SubmitRefusal,
    SubmitRequest, Unread, WithdrawRefusal, Withdrew,
};
use sluice_seams::{Decided, Named, Rev, Session, SessionPlace, Submitter};
use told::Kind;

/// Exits of a waiting submit and `sluice wait`.
pub const LANDED: i32 = 0;
pub const FAILED: i32 = 1;
pub const CONFLICT: i32 = 2;
/// sluice itself failed, or a wait could not read: the cause is on
/// stderr, and it is no outcome.
pub const INTERNAL: i32 = 3;
/// The submission was withdrawn while it was waited on.
pub const WITHDRAWN: i32 = 4;
/// `sluice wait --timeout` ran out with the submission undecided.
pub const WAITING: i32 = 5;
/// The forge refused the submission's landing, with the branch where the
/// landing expected it: held, with the forge's words. No reader takes it
/// as a failure ([`FAILED`])
/// (`a-landing-the-forge-refused-is-held-with-its-words-for-its-submitters`).
/// Also where no host can run the submission's tests, so that no wait ends
/// ([`Sluice::no_host_can_run`]): it stays in the queue.
pub const REFUSED: i32 = 6;
/// A submission of a claimed worktree or branch that did not come from its
/// submitter: nothing was submitted, and only the submitter at the claim's
/// socket submits that branch (`a-worktree-names-its-one-submitter`).
pub const CLAIMED: i32 = 7;
/// How long a waiting submit or `sluice wait` gives each call to a remote,
/// tried again under the retry policy through a forge's 5xx answers and
/// whatever else the remote never judged, before it says it could not read
/// ([`INTERNAL`]); what it could not read decides nothing
/// (`every-call-to-a-remote-runs-under-one-retry-policy`).
pub const UNANSWERED_FOR: chrono::TimeDelta = chrono::TimeDelta::minutes(5);
/// A command line sluice cannot read: an unknown command, flag or value.
/// Kept apart from [`CONFLICT`], so a mistyped flag is never read as a
/// conflict.
pub const USAGE: i32 = 64;

/// The revision this binary was built from, which it names with the build
/// that made it and in place of any version, as timber's binary does
/// (`timbers-binary-names-its-revision-and-its-build`): a host holding two
/// builds tells them apart by it.
pub const REVISION: &str = env!("SLUICE_REVISION");

/// The build that made these bytes: the compiler and the target.
pub const BUILD: &str = env!("SLUICE_BUILD");

/// This binary's build, which weir names each store's tables by, so a
/// store that another build of sluice filled is filled again from its own
/// log at its opening
/// (`every-copy-of-a-stores-tables-names-the-build-that-filled-them`): the
/// revision and the build that `sluice --version` prints.
pub fn store_build() -> weir_resident::store::Build {
    weir_resident::store::Build::new(REVISION, BUILD)
}

/// What `sluice --version` prints after the name: the revision the binary
/// was built from and the build that made it, and no version
/// (`a-build-names-its-revision-and-takes-nothing-from-outside-its-tree`).
pub const VERSION_LINE: &str = concat!(
    "revision ",
    env!("SLUICE_REVISION"),
    ", built by ",
    env!("SLUICE_BUILD")
);

/// The highest whole number that the store takes: every reader of JSON holds
/// it exactly.
const MOST_WHOLE: i64 = sluice_core::told::MOST;

/// Why `command` can not take `priority`, which an ask of `sluice host` gives
/// past the check of the command's own arguments; none where it can.
fn priority_refused(command: &str, priority: i64) -> Option<String> {
    (priority.unsigned_abs() > MOST_WHOLE.unsigned_abs()).then(|| {
        format!(
            "sluice {command}: --priority {priority} is not between {} and {MOST_WHOLE}",
            -MOST_WHOLE
        )
    })
}

/// The root's help: examples, and the telemetry flags every command takes,
/// listed here alone so they do not repeat in each command's help.
const ROOT_AFTER_HELP: &str = "\
Examples:
  $ sluice                  where this worktree stands
  $ sluice submit main      land this worktree's head on main
  $ sluice overview         every branch's queue

Telemetry, taken by every command:
      --otel                       Export traces, metrics and logs over
                                   OTLP/HTTP, where the host's [telemetry] in
                                   ~/.config/sluice/config.toml says; this flag
                                   and SLUICE_OTEL choose for this command alone,
                                   --otel=false or SLUICE_OTEL=0 turning the
                                   host's send = true off. OTEL_SDK_DISABLED=true
                                   turns them all off, and OTEL_TRACES_EXPORTER,
                                   OTEL_METRICS_EXPORTER or OTEL_LOGS_EXPORTER at
                                   none turns one alone off
                                   [env: SLUICE_OTEL=1|true|yes|on|0|false|no|off]
      --otel-service-name <NAME>   The service the telemetry is reported as
                                   [env: SLUICE_OTEL_SERVICE_NAME]
                                   [default: the host's [telemetry], else sluice]
      --otel-logs <LOGS>           How much of a failed check's output is sent as
                                   logs: off, summary (where it is kept, never
                                   what it says) or tail (its end, scrubbed of
                                   what reads as a secret) [env: SLUICE_OTEL_LOGS]
                                   [default: the host's [telemetry], else summary]
      --otel-logs-limit <BYTES>    The most of a failed check's output sent at
                                   tail [env: SLUICE_OTEL_LOGS_LIMIT]
                                   [default: the host's [telemetry], else 8192]";

/// `sluice submit --help`'s examples and exits; the exits are those of
/// the reference's "Exit codes".
const SUBMIT_AFTER_HELP: &str = "\
Examples:
  $ sluice submit main
  $ sluice submit main --no-wait
  $ sluice submit main --no-wait --subject \"Batch review cards\"   its pull request's title
  $ sluice submit main --after 12,14 --priority 5
  $ sluice submit main --worktree ../b1 --worktree ../b2   both heads as one act
  $ sluice submit main --head feature/x --no-wait   a branch sluice lands on, by name
  $ sluice submit main --match-head-commit 4f1c9ae   that commit, or nothing

Exit codes:
  0    landed, whatever failed after the landing (said on stderr)
  1    failed: this submission was blamed, or its pull request closed
  2    a conflict, or a refusal
  3    sluice itself failed, or it could not read the forge for 5m and
       whether it landed is not known; the cause is on stderr
  4    withdrawn while it waited
  6    held: the forge refused its landing; its words are on stdout
  64   a command line sluice cannot read
  130  stopped with Ctrl-C; the submission stays queued

Several worktrees are submitted all or none; the exit is 0 when every one
landed, and otherwise the exit of the first, in the order given, that did not.";

/// `sluice wait --help`'s examples and exits.
const CHECK_AFTER_HELP: &str = "\
Examples:
  $ sluice check v1.4.0 --check '#check-e2e'
  $ sluice check 4f1c9ae --check cli:e2e --check site:e2e --wait --json
  $ sluice check 4f1c9ae --check '#check-e2e' --status
  $ sluice check 4f1c9ae --check cli:build --again

A check that is running there is joined, and one that passed there is
answered from its record. One that failed runs again. No merge waits for
any of them, and nothing takes an ask back.

With --again each check runs once more, also where it passed or runs there,
with no saved answer. Its pass gives the next landing a signed result whose
files are pushed. No gate, no submission and no ask without --again reads
it.

With --status it asks for none: it says where each check stands, from the
records as this host holds them, and starts no sluice host. A tag nobody
asked for there, and a name no task has, read as not asked.

Exit codes:
  0    asked or answered; with --wait, every check passed; with --status,
       wherever the checks stand
  1    with --wait, every check ended and one or more failed
  2    refused: the revision, a check or the branch; nothing was asked for
  3    sluice itself failed; with --status, or no sluice host answers
  5    --timeout ran out; the checks go on
  64   a command line sluice cannot read
  130  the wait was stopped; the checks go on";

const WAIT_AFTER_HELP: &str = "\
Examples:
  $ sluice wait 12
  $ sluice wait 12 --timeout 9m --json   an agent's loop: again while it exits 5
  $ sluice wait main                     this worktree's last submission to main
  $ sluice wait main --pull-request 41   pull request 41 into main, from any folder

Exit codes:
  0    landed, whatever failed after the landing (said on stderr)
  1    failed: it was blamed, or its pull request closed; or no such
       submission on any branch, every branch read; or no such pull
       request into the branch
  2    a conflict
  3    sluice itself failed, or it could not read the forge for 5m and
       whether it landed is not known: the cause is on stderr; or the
       number is on none of the branches it could read, and each branch
       it could not read is named with why
  4    withdrawn
  5    still waiting: --timeout ran out, and the submission stays queued
  6    held: the forge refused its landing; its words are on stdout
  64   a command line sluice cannot read; or the number is on more than
       one branch and no --branch names one: each branch is named; or
       --pull-request with a submission's number
  130  stopped with Ctrl-C; the submission stays queued";

/// `sluice inbox --help`'s examples and exits.
const INBOX_AFTER_HELP: &str = "\
Examples:
  $ sluice inbox                    once, when a session starts again
  $ sluice inbox --json
  $ sluice inbox --confirm --json   a caller that keeps what it is given
  $ sluice inbox --new              only what nothing has handed over yet

Each outcome is handed over again by every inbox until it is confirmed:
sluice confirm <key> once it has been acted on.

Exit codes:
  0    handed over every outcome owed, or there was none
  3    a branch's records could not be read, said on stderr after the rest
       is handed over; or sluice itself failed
  64   a command line sluice cannot read";

/// `sluice outcomes --help`'s examples and exits
/// (`sluice-outcomes-reads-every-delivery-after-a-position`).
const OUTCOMES_AFTER_HELP: &str = "\
Examples:
  $ sluice outcomes --json                  the outcomes in the host's own store
  $ sluice outcomes --after 41 --json       those past the position 41
  $ sluice outcomes --drive d1 --after 7    those in the drive d1's store

It records nothing and holds no position for its reader: save the position
it gives with what you do with the outcomes, and give it back as --after.

Exit codes:
  0    read the store and each outcome's branch
  2    --after is not a whole number, or --drive is no drive
  3    the store, or an outcome's branch, could not be read, the position
       kept before it; no sluice host runs; or sluice itself failed
  64   a command line sluice cannot read";

/// `sluice confirm --help`'s examples and exits.
const CONFIRM_AFTER_HELP: &str = "\
Examples:
  $ sluice confirm 12:landed
  $ sluice confirm 12:landed 15:conflict
  $ sluice confirm 13:failed --as operator   a removed worktree's

Exit codes:
  0    confirmed, or at or before its reader's position, which it names
  1    no outcome is owed under a key
  2    a key's outcome is owed to another worktree: --as operator confirms it
  3    a branch's records could not be read, so a key not found may be
       there; or sluice itself failed
  64   a command line sluice cannot read";

/// The setup of sluice's unit tests: the kit's, with its pool for
/// blocking work bounded as `sluice host` bounds its own.
#[cfg(test)]
pub(crate) fn kit_setup() -> weir_resident::kit::Setup {
    weir_resident::kit::Setup {
        blocking: host_process::BLOCKING_THREADS,
        ..weir_resident::kit::Setup::default()
    }
}

/// Runs `test`, a unit test's synchronous body, in the kit: on the kit's
/// pool for blocking work, as sluice host runs its core's calls, given the
/// kit and the programs of the kit's scripted child call, which starts no
/// process (`weir-residents-kit-makes-a-unit-test-the-easy-test`). The test's
/// process is told of a settings folder that is not there before the first of
/// its tests starts, so none reads the settings of the person who runs it
/// (`a-test-reads-no-file-of-its-hosts-home@ca9854ac7889`).
#[cfg(test)]
pub(crate) fn in_kit<T: Send + 'static>(
    test: impl FnOnce(weir_resident::kit::Kit, programs::Programs) -> T + Send + 'static,
) -> T {
    static TOLD: std::sync::Once = std::sync::Once::new();
    TOLD.call_once(|| std::env::set_var("XDG_CONFIG_HOME", "/no-such-folder/config"));
    weir_resident::kit::run(kit_setup(), |kit| async move {
        let programs = kit_programs(&kit);
        let given = kit.clone();
        kit.tasks().core(move |_| test(given, programs)).await
    })
}

/// The programs of `kit`'s scripted child call, which starts no process:
/// each call answered as the test scripts it on [`Kit::scripted`].
///
/// [`Kit::scripted`]: weir_resident::kit::Kit::scripted
#[cfg(test)]
pub(crate) fn kit_programs(kit: &weir_resident::kit::Kit) -> programs::Programs {
    programs::Programs::new(
        std::sync::Arc::new(kit.scripted()),
        None,
        runs::fake::Unscripted::given(),
    )
}

/// The kit's clock as sluice reads the time: its wall time on the paused
/// clock, which moves only as the test moves it.
#[cfg(test)]
pub(crate) fn kit_clock(
    kit: &weir_resident::kit::Kit,
) -> impl Fn() -> chrono::DateTime<chrono::Utc> + Send + Sync + Copy + 'static {
    let clock = kit.clock();
    move || {
        let now = clock.now();
        chrono::DateTime::from_timestamp(now.unix_timestamp(), now.nanosecond())
            .expect("the kit's clock reads a time chrono holds")
    }
}

/// The kit's clock now, as sluice reads the time.
#[cfg(test)]
pub(crate) fn kit_now(kit: &weir_resident::kit::Kit) -> chrono::DateTime<chrono::Utc> {
    kit_clock(kit)()
}

/// The instant now on the kit's paused clock, as sluice's waits read one,
/// for a test that runs in the kit: the instant the kit's clock moves on
/// from, which moves only as the test moves it.
#[cfg(test)]
pub(crate) fn kit_instant() -> std::time::Instant {
    tokio::time::Instant::now().into_std()
}

/// A lock of a part of a repository's bound core, which a thread's panic
/// does not poison: the core moves between the threads of the host's
/// pool for blocking work, so each part it shares is behind a `Mutex`, and
/// each lock is held within one call, never across a call to another seam
/// (`a-residents-core-stays-synchronous-behind-a-tokio-edge@914dd32ed8dd`).
pub trait Locked<T> {
    /// The value, locked until the guard drops.
    fn locked(&self) -> std::sync::MutexGuard<'_, T>;
}

impl<T> Locked<T> for std::sync::Mutex<T> {
    fn locked(&self) -> std::sync::MutexGuard<'_, T> {
        self.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

/// `--timeout`'s value, read as the policy reads a duration; one it cannot
/// read is a command line sluice cannot read, exit 64. `wt submit`'s own
/// `--timeout` is read by it too.
pub fn timeout(text: &str) -> std::result::Result<std::time::Duration, String> {
    sluice_core::policy::parse_duration(text).map_err(|e| format!("{e:#}"))
}

/// When a wait bounded by `timeout` that starts now runs out.
pub fn deadline(
    clock: &dyn Clock,
    timeout: Option<std::time::Duration>,
) -> Option<chrono::DateTime<chrono::Utc>> {
    let long = |t| chrono::Duration::from_std(t).unwrap_or(chrono::Duration::MAX);
    clock.now().checked_add_signed(long(timeout?))
}

#[derive(Parser, Debug)]
#[command(
    name = "sluice",
    version = VERSION_LINE,
    about = "A merge queue for agents in worktrees.",
    long_about = "A merge queue for agents in worktrees.\n\n\
                  With no command, where this worktree stands: its submission, the \
                  branches' queues, its ports and what to run next.",
    after_help = ROOT_AFTER_HELP,
    args_conflicts_with_subcommands = true
)]
pub struct Cli {
    /// None: the home view, where this worktree stands.
    #[command(subcommand)]
    pub command: Option<Command>,
    /// With no command: the home view as one JSON document.
    #[arg(long)]
    pub json: bool,
    /// With no command: the worktree to show.
    // With `status`, `amend` or `withdraw` of a number more than one
    // branch holds, the worktree whose submission of it the number names
    // (`a-number-two-branches-hold-names-neither-alone`); `sluice host`
    // sets it to the folder the command ran in.
    #[arg(long, default_value = ".")]
    pub worktree: String,
    // The telemetry flags are hidden, here and in every command, and
    // listed in ROOT_AFTER_HELP instead.
    /// Export traces, metrics and logs over OTLP/HTTP, where the host's
    /// `[telemetry]` in `~/.config/sluice/config.toml` says. This
    /// flag, or SLUICE_OTEL, chooses for this command alone:
    /// `--otel=false` or SLUICE_OTEL=0 turns the host's `send = true` off.
    /// OTEL_SDK_DISABLED=true turns them all off, and OTEL_TRACES_EXPORTER,
    /// OTEL_METRICS_EXPORTER or OTEL_LOGS_EXPORTER at `none` turns that one
    /// alone off. SLUICE_OTEL takes `1`, `true`, `yes` or `on`, and `0`,
    /// `false`, `no` or `off`.
    #[arg(
        long,
        global = true,
        hide = true,
        env = "SLUICE_OTEL",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true",
        value_parser = clap::builder::BoolishValueParser::new()
    )]
    pub otel: Option<bool>,
    /// The service the telemetry is reported as; where unset, the host's
    /// `[telemetry] service`, else `sluice`.
    #[arg(long, global = true, hide = true, env = "SLUICE_OTEL_SERVICE_NAME")]
    pub otel_service_name: Option<String>,
    /// While telemetry is on, how much of a failed check's output is sent
    /// as logs: `off`, `summary` (where it is kept, never what it says) or
    /// `tail` (its end, scrubbed of what reads as a secret); where unset,
    /// the host's `[telemetry] logs`, else `summary`.
    #[arg(long, global = true, hide = true, env = "SLUICE_OTEL_LOGS", value_enum)]
    pub otel_logs: Option<telemetry::Logs>,
    /// The most of a failed check's output sent at `tail`, in bytes, held
    /// to 65536; where unset, the host's `[telemetry] logs_tail_bytes`,
    /// else 8192.
    #[arg(long, global = true, hide = true, env = "SLUICE_OTEL_LOGS_LIMIT")]
    pub otel_logs_limit: Option<usize>,
    /// The trace context the command was started under, which `main`
    /// reads from the environment it started with and clap never parses;
    /// it names only where the command's span nests
    /// (`a-command-nests-its-span-under-its-callers-trace-context`).
    #[arg(skip)]
    pub caller: Option<telemetry::Caller>,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Submit this worktree's head to a branch, and wait for the outcome.
    #[command(after_help = SUBMIT_AFTER_HELP)]
    Submit {
        /// The branch to land on.
        branch: String,
        /// Submissions this one lands after.
        #[arg(long, value_delimiter = ',')]
        after: Vec<u64>,
        /// Higher lands sooner; equal ones go in the order submitted.
        #[arg(long, default_value_t = 0, value_parser = clap::value_parser!(i64).range(-MOST_WHOLE..=MOST_WHOLE))]
        priority: i64,
        /// Return once submitted.
        #[arg(long)]
        no_wait: bool,
        /// One line saying what lands: the title of the pull request this
        /// submit opens, or of one it opened before, and the name of its
        /// landing; with several worktrees, once for each, in their order.
        /// With none, a landing with no pull request is named by the first
        /// line of the worktree's last commit.
        #[arg(long, value_name = "TEXT", conflicts_with_all = ["check", "status"])]
        subject: Vec<String>,
        /// The drive the submission's work belongs to, as its caller names
        /// it: letters, digits, `-` and `_`. Its events go to that drive's
        /// store; with none, to the host's own drive, `local`. `host` is no
        /// drive: `sluice_host` is sluice's store of the host.
        #[arg(
            long,
            value_name = "ID",
            value_parser = drive_id,
            conflicts_with_all = ["check", "status"]
        )]
        drive: Option<String>,
        /// Only say whether it would conflict; submit nothing.
        #[arg(long)]
        check: bool,
        /// The branch to submit in place of this worktree's head, a branch
        /// sluice lands on, from anywhere in the repository; with --check,
        /// the branch whose revision to forecast.
        #[arg(long, value_name = "BRANCH")]
        head: Option<String>,
        /// The commit that this submit is for, whole or shortened to four
        /// characters or more. Where the head is another one as sluice takes
        /// it, nothing is submitted, and the refusal names both. With several
        /// worktrees, once for each, in their order.
        #[arg(
            long,
            value_name = "COMMIT",
            value_parser = commit_id,
            conflicts_with = "check"
        )]
        match_head_commit: Vec<String>,
        /// Only say where this worktree's last submission, or its pull
        /// request, stands.
        #[arg(long)]
        status: bool,
        /// The worktree to submit from, this folder where none is given;
        /// given more than once, every one's head as one act, in the order
        /// given.
        #[arg(long)]
        worktree: Vec<String>,
        /// One JSON document on stdout.
        #[arg(long)]
        json: bool,
        /// Waiting, confirm the outcome it reports on receipt, for a
        /// caller that keeps what it is given.
        #[arg(long, conflicts_with_all = ["no_wait", "check", "status"])]
        confirm: bool,
        /// Waiting, confirm on receipt a landing alone: `wt submit`'s, for
        /// a landing whose worktree it removes.
        #[arg(long, hide = true)]
        confirm_landing: bool,
        /// What Flume submits for, which only an ask of `sluice host` names.
        #[arg(skip)]
        launch: Option<host_process::protocol::LaunchAsk>,
    },
    /// Wait for a submission's outcome, running sluice's rounds meanwhile
    /// unless `sluice run` drives the repository on this host, as a waiting
    /// submit does.
    #[command(after_help = WAIT_AFTER_HELP)]
    Wait {
        /// A submission's number, or a branch: this worktree's last
        /// submission to it.
        target: String,
        /// Return after this long, as `90s`, `9m` or `1h30m`, with the
        /// submission as it stands.
        #[arg(long, value_parser = timeout)]
        timeout: Option<std::time::Duration>,
        /// The worktree whose last submission a branch names.
        #[arg(long, default_value = ".")]
        worktree: String,
        /// One JSON document on stdout: the submission's record.
        #[arg(long)]
        json: bool,
        /// Confirm the outcome it reports on receipt, for a caller that
        /// keeps what it is given.
        #[arg(long)]
        confirm: bool,
        /// Confirm on receipt a landing alone: `wt submit`'s, for a
        /// landing whose worktree it removes.
        #[arg(long, hide = true)]
        confirm_landing: bool,
        /// The branch the submission's number is on, where more than one
        /// branch holds it.
        #[arg(long)]
        branch: Option<String>,
        /// A pull request into the branch the target names, by its
        /// number: follows it from any folder of the repository, on any
        /// host.
        #[arg(long, value_name = "N")]
        pull_request: Option<u64>,
    },
    /// Hand over every outcome still owed to this worktree's submissions,
    /// printing each with the key to confirm it by; each is handed over
    /// again until it is confirmed.
    #[command(after_help = INBOX_AFTER_HELP)]
    Inbox {
        /// The worktree whose outcomes are collected.
        #[arg(long, default_value = ".")]
        worktree: String,
        /// One JSON document on stdout: `{"outcomes":[...]}`, each the
        /// submission's record with its `delivery`.
        #[arg(long)]
        json: bool,
        /// Confirm each outcome on receipt, for a caller that keeps what it
        /// is given for readers of its own.
        #[arg(long)]
        confirm: bool,
        /// Only the outcomes no way has handed over yet: no notice pushed,
        /// no inbox or wait that printed them.
        #[arg(long)]
        new: bool,
    },
    /// Every outcome of this repository in one drive's store past a
    /// position, for a tool that keeps its own position: the outcomes in
    /// the store's order, and the position to give back. It records nothing.
    #[command(after_help = OUTCOMES_AFTER_HELP)]
    Outcomes {
        /// The drive whose store is read: letters, digits, `-` and `_`;
        /// with none, the host's own drive, `local`. `host` is no drive:
        /// `sluice_host` is sluice's store of the host.
        #[arg(long, value_name = "ID")]
        drive: Option<String>,
        /// The position an earlier read gave, one whole number of the
        /// store's order; without it, the store is read from its first
        /// event.
        #[arg(long, value_name = "NUMBER")]
        after: Option<String>,
        /// One JSON document on stdout: `{"outcomes":[...],"position":N}`,
        /// each outcome the submission's record with its `notice` and
        /// `delivery`.
        #[arg(long)]
        json: bool,
    },
    /// Confirm an outcome once it has been acted on, by the key its notice
    /// and `sluice inbox` give it, so it is handed over no more.
    #[command(after_help = CONFIRM_AFTER_HELP)]
    Confirm {
        /// Each outcome's key, as `12:landed`.
        #[arg(required = true)]
        keys: Vec<String>,
        /// `operator`: confirm for the outcome's own reader, such as a
        /// worktree removed before it confirmed.
        #[arg(long = "as", value_parser = ["operator"])]
        who: Option<String>,
        /// The worktree whose outcomes are confirmed.
        #[arg(long, default_value = ".")]
        worktree: String,
        /// One JSON document on stdout: `{"confirmed":[...]}`.
        #[arg(long)]
        json: bool,
    },
    /// One round of a branch's work, then exit.
    #[command(after_help = "Example:\n  $ sluice step main")]
    Step {
        /// The branch to run a round of.
        branch: String,
        /// One JSON document on stdout; the rest on stderr.
        #[arg(long)]
        json: bool,
    },
    /// Follow the host process's passes of the repository, printing each,
    /// until stopped. Nothing needs it: sluice starts its own host
    /// process, which moves every queue on the host.
    #[command(hide = true)]
    Run {
        /// Stop after this many passes; a run whose last pass passed a
        /// branch by exits 3, naming it.
        #[arg(long)]
        rounds: Option<usize>,
    },
    /// A branch's queue, or one submission; with neither, every worktree
    /// sluice holds ports or runs for.
    #[command(after_help = "Examples:\n  $ sluice status main --all\n  $ sluice status 42 --json")]
    Status {
        /// A branch, or a submission's number.
        target: Option<String>,
        /// With a branch, every submission it has had, not only those
        /// still in the queue, as text or `--json`.
        #[arg(long)]
        all: bool,
        /// One JSON document on stdout.
        #[arg(long)]
        json: bool,
        /// The branch the submission's number is on, where more than one
        /// branch holds it.
        #[arg(long)]
        branch: Option<String>,
    },
    /// Every branch's queue at a glance: its combinations under test, its
    /// submissions, its latest landings and blames, and the worktrees and
    /// previews held.
    #[command(after_help = "Examples:\n  $ sluice overview\n  $ sluice overview --json --watch")]
    Overview {
        /// One JSON document on stdout.
        #[arg(long)]
        json: bool,
        /// Print the document again, as one line, each time it changes.
        #[arg(long, requires = "json")]
        watch: bool,
        /// Watch the folders that the lines of standard input name: `add
        /// <folder>` and `remove <folder>`, each document printed with
        /// its `folder`.
        #[arg(long, requires = "watch")]
        stdin: bool,
    },
    /// Bring this host's copy of the repository's remotes up, or read a
    /// branch as its remote holds it now, through sluice host.
    #[command(
        long_about = "Bring this host's copy of the repository's remotes up, or read a branch \
                      as its remote holds it now, through sluice host: in place of a git \
                      fetch, which nothing else on the host runs.\n\n\
                      sluice host is the one fetcher of each repository on the host. It \
                      fetches within its floor: a refresh within 10 seconds of a fetch gets \
                      that fetch's answer, and after a refusal it fetches nothing until the \
                      wait ends, answering with the copy, its age and the remote's words.\n\n\
                      With a branch, it asks the remote the branch's policy names, or the one \
                      --remote names, and prints the branch's revision there; a branch the \
                      policy keeps in this host's own refs is read there, with nothing \
                      fetched. With none, it asks each remote, or the one --remote names, and \
                      prints each one's copy as the overview gives it.",
        after_help = "Examples:\n  $ sluice refresh\n  $ sluice refresh main --json\n  \
                      $ sluice refresh bolt/x --remote origin\n\n\
                      Exit codes:\n  0    each remote asked answered, and the branch is there\n  \
                      1    the remote has no such branch\n  2    the repository has no such remote\n  \
                      3    a remote's refusal stands, its words on stderr, or sluice itself failed\n  \
                      64   a command line sluice cannot read"
    )]
    Refresh {
        /// The branch to read as its remote holds it now; with none, each
        /// remote's copy.
        branch: Option<String>,
        /// The remote to ask, one of the repository's; with a branch, the
        /// branch is read there whatever its policy names.
        #[arg(long, value_name = "NAME")]
        remote: Option<String>,
        /// One JSON document on stdout, whatever the exit.
        #[arg(long)]
        json: bool,
    },
    /// Run named checks at a revision the branch holds: checks too slow for
    /// a merge, which nothing runs unless it is asked.
    #[command(after_help = CHECK_AFTER_HELP)]
    Check {
        /// The revision: a commit, whole or shortened, or a tag.
        revision: String,
        /// A check to run there, a task or a tag of the runner's; give it
        /// once for each.
        #[arg(long = "check", value_name = "NAME", required_unless_present = "again")]
        checks: Vec<String>,
        /// The branch that holds the revision; the repository's default
        /// branch where none is given.
        #[arg(long)]
        branch: Option<String>,
        /// Follow the checks until each has ended, and exit by them; each
        /// change is said on stderr.
        #[arg(long)]
        wait: bool,
        /// Stop waiting after this long, as `90s`, `9m` or `1h30m`; the
        /// checks go on.
        #[arg(long, requires = "wait", value_parser = timeout)]
        timeout: Option<std::time::Duration>,
        /// Say where each check stands there and ask for none: a read, which
        /// starts nothing.
        #[arg(long, conflicts_with_all = ["wait", "timeout"])]
        status: bool,
        /// Run each check once more, also where it passed or runs there, and
        /// take no saved answer; its pass names pushed files again, and
        /// changes nothing else that is known of the check.
        #[arg(long, conflicts_with = "status")]
        again: bool,
        /// One JSON document on stdout.
        #[arg(long)]
        json: bool,
    },
    /// Change a queued submission's order, until it is under test.
    #[command(
        after_help = "Examples:\n  $ sluice amend 42 --after 40\n  $ sluice amend 42 --priority 5"
    )]
    Amend {
        /// The submission's number.
        id: u64,
        /// Submissions this one lands after, in place of those it had.
        #[arg(long, value_delimiter = ',')]
        after: Option<Vec<u64>>,
        /// Its new priority: higher lands sooner.
        #[arg(long, value_parser = clap::value_parser!(i64).range(-MOST_WHOLE..=MOST_WHOLE))]
        priority: Option<i64>,
        /// Who asks: `planner`, `operator`, or a session's agent.
        #[arg(long = "as", default_value = "planner")]
        by: String,
        /// One JSON document on stdout; the rest on stderr.
        #[arg(long)]
        json: bool,
        /// The branch the submission's number is on, where more than one
        /// branch holds it.
        #[arg(long)]
        branch: Option<String>,
    },
    /// Withdraw a submission.
    #[command(after_help = "Example:\n  $ sluice withdraw 42")]
    Withdraw {
        /// The submission's number.
        id: u64,
        /// Who asks: `planner`, `operator`, or a session's agent.
        #[arg(long = "as", default_value = "operator")]
        by: String,
        /// One JSON document on stdout; the rest on stderr.
        #[arg(long)]
        json: bool,
        /// The branch the submission's number is on, where more than one
        /// branch holds it.
        #[arg(long)]
        branch: Option<String>,
    },
    /// Run the checks this worktree's head affects against a branch, or a
    /// command after `--`, under the host's bound, the worktree's ports
    /// and the branch's limits.
    #[command(after_help = "Examples:\n  $ sluice exec main\n  $ sluice exec main -- cargo test")]
    Exec {
        /// The branch whose policy the run is held to.
        branch: String,
        /// The command to run instead of the checks.
        #[arg(last = true)]
        command: Vec<String>,
        /// The worktree to run in.
        #[arg(long, default_value = ".")]
        worktree: String,
        /// One JSON document on stdout; the rest on stderr.
        #[arg(long)]
        json: bool,
        /// Release the worktree once the run ends.
        #[arg(long)]
        release: bool,
        /// The run a host process that handed over passed on, which this
        /// command follows on from where it was; never on a command line.
        #[arg(skip)]
        carried: Option<Box<exec::Carried>>,
    },
    /// Show what each check of a branch's gate costs this host, beside what
    /// its last results here measured.
    #[command(
        long_about = "Show what each check of a branch's gate costs this host, beside what \
                      its last results here measured: the cost [costs] declares for it and \
                      the keys that give it, or this host's even share where none does; and \
                      for each of its tasks, over its last twenty results on this host, the \
                      median cores, CPU time over wall time, the largest peak memory and the \
                      median wall time. A host that hides its processes' environments, as \
                      macOS does, measures no check under moon, and says so. What it shows \
                      decides nothing: each run is counted at its declared cost.",
        after_help = "Examples:\n  $ sluice costs main\n  $ sluice costs main --json"
    )]
    Costs {
        /// The branch whose gate it shows.
        branch: String,
        /// One JSON document on stdout.
        #[arg(long)]
        json: bool,
    },
    /// Equip this worktree for a branch's runner, as sluice equips every
    /// checkout before it runs anything there; it holds nothing.
    #[command(
        long_about = "Equip this worktree for a branch's runner, as sluice equips every \
                      checkout before it runs anything there: the toolchain the branch's \
                      policy names, then the runner's own steps, through its setup. It \
                      holds nothing: no ports, no record, no part of the host's bound.",
        after_help = "Examples:\n  $ sluice equip main\n  $ sluice equip main --at 2eb676c --json\n\n\
                      Exit codes:\n  0    every step passed, or there was none\n  \
                      1    a step failed\n  2    a refusal\n  3    sluice itself failed\n  \
                      64   a command line sluice cannot read"
    )]
    Equip {
        /// The branch whose policy equips it.
        branch: String,
        /// The revision whose policy equips it, whether or not it names the
        /// branch; the branch's current revision where none is given.
        #[arg(long)]
        at: Option<String>,
        /// One JSON document on stdout.
        #[arg(long)]
        json: bool,
    },
    /// Bring up a running copy of a revision a branch has landed, at
    /// addresses a person opens; held until `sluice release <preview>`.
    #[command(
        after_help = "Examples:\n  $ sluice preview main 2eb676c\n  $ sluice preview main 2eb676c --wait --json"
    )]
    Preview {
        /// The branch that landed it.
        branch: String,
        /// The revision.
        revision: String,
        /// The drive the preview belongs to, as its caller names it:
        /// letters, digits, `-` and `_`. Its events go to that drive's
        /// store; with none, to the host's own drive, `local`. `host` is no
        /// drive: `sluice_host` is sluice's store of the host.
        #[arg(long, value_name = "ID", value_parser = drive_id)]
        drive: Option<String>,
        /// Return once its command has ended, exiting 1 if it failed.
        #[arg(long)]
        wait: bool,
        /// One JSON document on stdout; the rest on stderr.
        #[arg(long)]
        json: bool,
    },
    /// Every preview on this host, with its addresses and state.
    #[command(after_help = "Examples:\n  $ sluice previews\n  $ sluice previews --json")]
    Previews {
        /// One JSON document on stdout.
        #[arg(long)]
        json: bool,
    },
    /// Release this worktree: run the policy's release command, end what
    /// its runs left running, free its ports. The worktree stays. Given a
    /// preview, or a checkout held because its release failed, release
    /// that.
    #[command(
        after_help = "Examples:\n  $ sluice release\n  $ sluice release 2eb676c\n  $ sluice release sluice/try/main/48 --accept-failure"
    )]
    Release {
        /// A preview, by its name or its revision, or a held checkout, by
        /// its name.
        name: Option<String>,
        /// The worktree to release.
        #[arg(long, default_value = ".")]
        worktree: String,
        /// Free what sluice holds for it without running the release
        /// command: its runs ended, the checkout sluice made removed, its
        /// ports let go.
        #[arg(long)]
        accept_failure: bool,
        /// One JSON document on stdout; the rest on stderr.
        #[arg(long)]
        json: bool,
    },
    /// Run one check run's command to its end; started by a step.
    #[command(hide = true)]
    Supervise { dir: std::path::PathBuf },
    /// Run as this user's sluice host process, which moves every
    /// repository's queues on the host; started by the commands that need it.
    #[command(hide = true)]
    Host {
        /// Stop the host process of this state folder, which ends its
        /// runs, and wait for its end; where none runs, exit at once and
        /// start none.
        #[arg(long)]
        stop: bool,
    },
    /// Keep this user's sluice host process running, on a machine that
    /// chooses to; nothing needs it.
    ///
    /// sluice starts its own host process when work arrives and lets it end
    /// once nothing is in play, so nothing needs `sluice daemon`. A machine
    /// that runs queues for others, and runs no sluice command itself, may
    /// keep it running under its service manager: it is the host process,
    /// in the foreground, and never ends for being idle. It
    /// stops on SIGTERM or SIGINT, and its runs end with it.
    #[command(after_help = "Example:\n  $ sluice daemon")]
    Daemon,
    /// Have this user's sluice host process start afresh as this sluice,
    /// keeping its runs, where it runs another sluice; it starts none.
    ///
    /// A service manager's activation runs it after it installs a new
    /// sluice, in place of a restart, which would end the runs.
    #[command(after_help = "Example:\n  $ sluice hand-over")]
    HandOver,
    /// Close this host to new checks before a restart, and wait until each
    /// check that runs has ended.
    ///
    /// Run it before you restart the machine or the service that keeps
    /// `sluice daemon`; a new sluice needs none, since `sluice hand-over`
    /// keeps the checks that run. The one that first keeps the queue in the
    /// drive's store needs an empty queue instead:
    /// https://sluice.boomdrive.dev/guides/upgrade-to-the-store/. A drain
    /// ends no check and has no time limit: it names each check it waits
    /// for, of every repository on the host, and exits 0 once none is left.
    /// What is submitted or asked for meanwhile waits. Ctrl-C ends the wait alone, and the host stays
    /// drained. The restart opens the host again; so does `sluice
    /// undrain`.
    #[command(after_help = "Examples:\n  $ sluice drain\n  $ sluice drain --no-wait --json")]
    Drain {
        /// Close the host, name the checks that run, and exit at once.
        #[arg(long)]
        no_wait: bool,
        /// One JSON document on stdout, once the wait ends.
        #[arg(long)]
        json: bool,
    },
    /// Open a drained host again: the checks that wait start as room
    /// allows.
    ///
    /// Run it where no restart follows a `sluice drain`; a restart opens
    /// the host by itself.
    #[command(after_help = "Example:\n  $ sluice undrain")]
    Undrain {
        /// One JSON document on stdout.
        #[arg(long)]
        json: bool,
    },
    /// Install the hook that refuses updates to protected branches by
    /// anything but sluice; `submit`, `step` and `run` install it too.
    #[command(
        after_help = "Examples:\n  $ sluice protect\n  $ sluice protect --remove\n  $ sluice protect --list --json"
    )]
    Protect {
        /// Take it out instead.
        #[arg(long)]
        remove: bool,
        /// List the patterns of the branches the policy committed at this
        /// folder's head protects, one a line, or with `--json` as
        /// `{"protected", "pull_requests"}`; install nothing.
        #[arg(long, conflicts_with = "remove")]
        list: bool,
        /// One JSON document on stdout; the rest on stderr.
        #[arg(long)]
        json: bool,
    },
    /// Run by git's hook: `reference-transaction <state>`, updates on stdin.
    #[command(hide = true)]
    Hook { name: String, state: String },
    /// Run by the Claude Code plugin's guard: a `PreToolUse` input on
    /// stdin, judged by `sluice host`; prints the deny document, or
    /// nothing (`the-guards-judgment-runs-in-sluice-host`).
    #[command(hide = true)]
    Guard,
    // sluice makes a branch only from a branch it lands on
    // (`sluice-makes-a-branch-only-from-a-branch-it-lands-on`), removes one
    // only once its work landed elsewhere
    // (`sluice-removes-a-branch-only-once-its-work-landed-elsewhere`), and
    // accepts the revision of a branch held for lacking its last landing
    // (`a-round-forms-nothing-on-a-revision-that-lacks-the-last-landing`).
    /// Make or remove a branch sluice lands on, on its remote when its
    /// policy names one, or accept the revision a held branch is read at.
    #[command(
        after_help = "Examples:\n  $ sluice branch create feature/x --from main\n  $ sluice branch delete feature/x --into main\n  $ sluice branch accept feature/x 10e4791"
    )]
    Branch {
        #[command(subcommand)]
        command: BranchCommand,
    },
    /// sluice's identity on a forge.
    #[command(after_help = "Example:\n  $ sluice forge check main")]
    Forge {
        #[command(subcommand)]
        command: ForgeCommand,
    },
    /// Set sluice up in this working copy.
    #[command(after_help = "Example:\n  $ sluice init actions")]
    Init {
        #[command(subcommand)]
        command: InitCommand,
    },
    /// The pools a branch's runs go to.
    #[command(after_help = "Example:\n  $ sluice pool check main")]
    Pool {
        #[command(subcommand)]
        command: PoolCommand,
    },
    /// Run by the workflow `sluice init actions` writes: a pool's job's
    /// run, and its signed result
    /// (`a-launched-run-runs-in-one-job-and-is-signed-in-another`).
    #[command(
        hide = true,
        after_help = "Example:\n  $ sluice job run --event \"$GITHUB_EVENT_PATH\" --out \"$RUNNER_TEMP/sluice-run\" --checkout \"$RUNNER_TEMP/sluice-checkout\""
    )]
    Job {
        #[command(subcommand)]
        command: JobCommand,
    },
    /// Run by sluice's own git calls as their credential helper:
    /// `credential get`, git's credential protocol on stdin.
    #[command(hide = true)]
    Credential { operation: String },
    /// Mark each record that an earlier sluice left of a branch, so that
    /// sluice refuses the branch there and lands nothing beside this one.
    ///
    /// A step of the upgrade from a sluice that kept its queue in files or
    /// refs: https://sluice.boomdrive.dev/guides/upgrade-to-the-store/. Run
    /// it once every host's older sluice has stopped, in each clone. It marks
    /// the records in the clone, and those on each remote that the default
    /// branch's policy names or that this clone fetched a record from. It names
    /// every other remote and leaves it, goes on past one that refuses, and
    /// names that.
    #[command(after_help = "Examples:\n  $ sluice mark-earlier\n  $ sluice mark-earlier upstream")]
    MarkEarlier {
        /// A remote to mark though the policy does not name it.
        #[arg(value_name = "REMOTE")]
        remotes: Vec<String>,
    },
}

/// Who pushes a branch that lives on a remote, for `sluice status`.
pub struct Pusher {
    pub remote: String,
    /// sluice's own identity there; `None` for the host's credentials.
    pub identity: Option<String>,
}

pub trait Pushers {
    /// `None` for a branch that lives on no remote.
    fn pusher(&self, branch: &str) -> Result<Option<Pusher>>;
}

/// Every branch local.
impl Pushers for () {
    fn pusher(&self, _: &str) -> Result<Option<Pusher>> {
        Ok(None)
    }
}

/// What `sluice submit` to a branch with pull requests opened or updated.
pub struct Opened {
    pub number: u64,
    /// The commit that it offers.
    pub head: Rev,
    /// What it did: the branch pushed, if it pushed one, and the pull
    /// request.
    pub said: String,
    /// The worktree's head, this host's copy of a branch sluice lands on,
    /// where it differs from the remote's revision submitted.
    pub copy: Option<CopyDiffers>,
    /// The submission a group submit queued for it, having taken its group
    /// whole; `None` for one submit's, which intake takes.
    pub submission: Option<Accepted>,
}

/// A pull request of a group submit short of its conditions.
pub struct Short {
    /// Its worktree, as the act named it.
    pub worktree: String,
    pub number: u64,
    /// The reviews and checks it lacks on its head, as a waiting pull
    /// request names them.
    pub lacks: Vec<String>,
}

/// Why a group submit to a branch with pull requests queued nothing.
pub enum GroupRefused {
    /// Worktrees refused before anything was pushed, each with why.
    Worktrees(Vec<(String, SubmitRefusal)>),
    /// Every branch pushed and its pull request opened or updated, as
    /// `opened` says, and each left a draft at its head: `short` fall
    /// short of their conditions.
    Short {
        opened: Vec<Opened>,
        short: Vec<Short>,
    },
}

/// A pull request's queue on the host that posts sluice's check
/// on its head, as that check carries it for any host to read: the
/// posting host; whether its records hold a submission of the request at
/// that head, that submission's number and state as its record names it,
/// `None` while not taken in; the submissions ahead of it there and not
/// out of the queue, in queue order; and what a waiting request waits
/// for, in the words its check's title gives.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Queue {
    pub host: String,
    pub taken_in: bool,
    pub submission: Option<u64>,
    pub state: Option<String>,
    pub ahead: Vec<Ahead>,
    pub waits_for: Vec<String>,
}

/// One submission ahead of a pull request's in its queue: its number on
/// the posting host, and its pull request's number, `None` for a
/// worktree's.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Ahead {
    pub submission: u64,
    pub pull_request: Option<u64>,
}

/// The host that keeps a branch on its remote, the lead its records name,
/// which takes its pull requests in.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TakenInBy {
    pub host: String,
}

/// The pull requests into a branch on its remote that this host follows
/// and does not keep, its queue holding none at its head, each as the host
/// that keeps the branch shows it, for `sluice status <branch>`.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Across {
    /// The host the branch's records name as keeping it; `None` where none
    /// does yet.
    pub taken_in_by: Option<TakenInBy>,
    pub pull_requests: Vec<AcrossRow>,
}

/// One pull request a host follows, as last read.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AcrossRow {
    pub pull_request: u64,
    /// Its title, which a person knows it by.
    pub title: String,
    /// The branch it is opened from.
    pub from: String,
    pub head: String,
    pub draft: bool,
    /// Where it stands, as a wait across hosts prints it: sluice's check's
    /// title on its head, `waiting` where none stands; `landed` or `closed
    /// without landing` once a read found it so, said once.
    pub state: String,
    /// The queue sluice's check on its head carries; `None` where the
    /// check carries none, or none stands.
    pub queue: Option<Queue>,
    /// When a process of the host last read it from GitHub; `None` where
    /// none has.
    pub read_at: Option<chrono::DateTime<chrono::Utc>>,
}

/// The state of an [`AcrossRow`] found merged.
pub const ACROSS_LANDED: &str = "landed";
/// The state of an [`AcrossRow`] found closed and not merged.
pub const ACROSS_CLOSED: &str = "closed without landing";

impl Across {
    /// The heading of the rows in words: the host that keeps `branch` and
    /// takes its pull requests in, or that none keeps it yet.
    pub fn heading(&self, branch: &str) -> String {
        match &self.taken_in_by {
            Some(by) => format!("pull requests {} takes in:", by.host),
            None => format!("pull requests this host follows; no host keeps {branch} yet:"),
        }
    }

    /// One row in words: its number and title, then the submission the check
    /// names on the host that posted it and where it stands there, or that it
    /// waits to be taken in by the host that keeps the branch and on what.
    pub fn line(&self, row: &AcrossRow) -> String {
        let mark = self.taken_in_by.as_ref().map(|by| by.host.as_str());
        let held = row
            .queue
            .as_ref()
            .filter(|q| q.taken_in)
            .and_then(|q| Some((q.submission?, q.host.as_str())));
        let at = match held {
            _ if row.state == ACROSS_LANDED || row.state == ACROSS_CLOSED => row.state.clone(),
            Some((id, host)) if Some(host) == mark => {
                format!("submission {id} there · {}", row.state)
            }
            Some((id, host)) => format!("submission {id} on {host} · {}", row.state),
            None => {
                let by = mark.map_or(String::new(), |h| format!(" by {h}"));
                match row.state.strip_prefix("waiting: ") {
                    Some(on) => format!("waiting to be taken in{by}: {on}"),
                    None => format!("waiting to be taken in{by}"),
                }
            }
        };
        let draft = if row.draft { " (a draft)" } else { "" };
        format!("#{} {}{draft} · {at}", row.pull_request, row.title)
    }
}

/// A map by submission number, written as pairs: a wait's ask carries it
/// inside a request whose fields serde reads flattened, which reads no
/// number from a key.
mod number_keyed {
    use std::collections::BTreeMap;

    pub fn serialize<S: serde::Serializer>(
        map: &BTreeMap<u64, String>,
        to: S,
    ) -> Result<S::Ok, S::Error> {
        serde::Serialize::serialize(&map.iter().collect::<Vec<_>>(), to)
    }

    pub fn deserialize<'de, D: serde::Deserializer<'de>>(
        from: D,
    ) -> Result<BTreeMap<u64, String>, D::Error> {
        let pairs: Vec<(u64, String)> = serde::Deserialize::deserialize(from)?;
        Ok(pairs.into_iter().collect())
    }
}

/// Where a pull request stands, for a submit that follows it.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Followed {
    /// Not decided yet: its state, and lines beneath it.
    Open {
        title: String,
        lines: Vec<String>,
        /// Where another host keeps its branch and takes its pull requests
        /// in, that host, as the branch's records name it; `None` where none
        /// keeps it yet, and on the host that keeps it.
        taken_in_by: Option<TakenInBy>,
        /// Where another host takes its branch's pull requests in, the queue
        /// sluice's check on its current head carries; `None` where the check
        /// carries none, and on the host that takes them in.
        queue: Option<Queue>,
        /// The submission intake took for it on its current head,
        /// undecided; `None` while it waits to be taken in.
        submission: Option<Submission>,
        /// What each submission is called on a pull request, as
        /// [`Followed::Done`] names them.
        #[serde(with = "number_keyed")]
        names: BTreeMap<u64, String>,
        /// The revision the forge holds as its head; `None` when the forge
        /// returned no pull to read it from.
        head: Option<String>,
        /// Whether it is a draft, which intake does not take in.
        draft: bool,
    },
    /// Its submission on its head landed, failed or conflicts, with what
    /// each submission is called on a pull request.
    Done(
        Submission,
        #[serde(with = "number_keyed")] BTreeMap<u64, String>,
    ),
    /// Merged, while another host takes its branch's pull requests in:
    /// sluice's check's title and summary on its head, where it says it
    /// landed, and the head and draft mark the forge held for it, which
    /// `--status` answers with.
    Landed {
        title: String,
        summary: String,
        head: String,
        draft: bool,
    },
    /// Sent back on its head, while another host takes its branch's pull
    /// requests in: failed, or in conflict, as sluice's check there names
    /// it, and the head and draft mark the forge holds for it, which
    /// `--status` answers with.
    SentBack {
        conflict: bool,
        title: String,
        summary: String,
        head: String,
        draft: bool,
    },
    /// Closed without landing.
    Closed,
}

/// One cause an intake pass met: what it asked, `<branch>'s pull requests`
/// or `pull/<n>`, and the words it was refused with.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct IntakeCause {
    pub asked: String,
    pub said: String,
}

impl IntakeCause {
    /// The cause in a warning's words: `taking in <branch>'s pull
    /// requests: <asked>: <said>`.
    pub fn line(&self, branch: &str) -> String {
        format!(
            "taking in {branch}'s pull requests: {}: {}",
            self.asked, self.said
        )
    }
}

/// What one intake pass did: whether the branch takes pull requests,
/// whether the pass asked the forge for them, and each cause it met.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Intake {
    pub takes: bool,
    pub asked: bool,
    pub causes: Vec<IntakeCause>,
}

/// A branch whose work arrives as pull requests on its remote, as its
/// policy's `pull_requests` says: the driver that takes them into its queue
/// and opens them for `submit`.
pub trait PullRequests {
    /// The branches `sluice run` serves for their pull requests, beside
    /// those with records: each the policy on the default branch's
    /// revision turns pull requests on for.
    fn branches(&self, seams: Seams<'_>) -> Result<Vec<String>>;

    /// Before a round of `branch`: submit each pull request ready, withdraw
    /// each changed, and post each one's state, where this host keeps the
    /// branch on its remote. Whether the branch takes pull requests, and
    /// each cause the pass met, printing none of them.
    fn intake(&self, seams: Seams<'_>, clock: &dyn Clock, branch: &str) -> Result<Intake>;

    /// After a round of `branch` that stepped: each pull request a submit
    /// opened whose submission that round sent back is marked a draft and
    /// shown held for the next submit, before any follower reads the pass,
    /// with nothing asked of the forge: the requests as this pass's intake
    /// read them, and what the host keeps of them. Each cause it met,
    /// printing none of them.
    fn settle(&self, _seams: Seams<'_>, _clock: &dyn Clock, _branch: &str) -> Result<Intake> {
        Ok(Intake::default())
    }

    /// Those of `subs`, a landing of `branch`, that may not land now, each
    /// with why, asked right before the landing is written and again before a
    /// later round pushes it: a pull request that has no word any more, and one
    /// whose word cannot be read. The next intake takes the first out of the
    /// queue, and reads the second again. One that the forge's reads of it
    /// alone find with no word, its one query refused, is of the second.
    fn withheld(
        &self,
        _seams: Seams<'_>,
        _clock: &dyn Clock,
        _branch: &str,
        _subs: &[&Submission],
    ) -> BTreeMap<u64, String> {
        BTreeMap::new()
    }

    /// Those of `subs`, queued on `branch`, that [`PullRequests::withheld`]
    /// gave and that no intake settled since, with nothing asked.
    fn sitting_out(&self, _branch: &str, _subs: &[&Submission]) -> BTreeSet<u64> {
        BTreeSet::new()
    }

    /// Whether another host keeps `branch` on its remote and takes its pull
    /// requests in, as this process last found it, by its intake or by
    /// following a request into it.
    fn elsewhere(&self, _branch: &str) -> bool {
        false
    }

    /// Open the pull request from `head`'s branch into `branch`, or update
    /// the one open, and mark it ready; `subject`, the submitter's line
    /// saying what lands, titles it, and the branch where none is given.
    /// A worktree's branch sluice lands on nowhere is pushed first; a
    /// branch sluice lands on, a worktree's or one named, is asked for as
    /// its remote holds it, and nothing is pushed
    /// (`a-submit-pushes-nothing-to-a-branch-sluice-lands-on`). A branch
    /// named is read through the core's session, never the driver's. The
    /// pull request carries `priority`, so whichever host takes it in
    /// queues it at the priority its submit named. Where the head is another
    /// commit than `expects`, nothing is pushed, opened or withdrawn.
    #[allow(clippy::too_many_arguments)]
    fn open(
        &self,
        seams: Seams<'_>,
        clock: &dyn Clock,
        head: &SubmitHead,
        branch: &str,
        subject: Option<&str>,
        priority: i64,
        expects: Option<&str>,
    ) -> Result<Result<Opened, SubmitRefusal>>;

    /// Push each of `worktrees`' branches and open or update its
    /// pull request into `branch`, in order, each marked one of the group
    /// and titled by its own of `subjects`, which are empty or one per
    /// worktree, or none of them when any worktree is refused; then, for
    /// more than one, mark each ready and queue them all in one write, or,
    /// when any falls short of its conditions, leave each a draft and
    /// queue none. Each carries `priority`, as in [`PullRequests::open`], and
    /// has its own commit of `expects`, which are empty or one per worktree.
    #[allow(clippy::too_many_arguments)]
    fn open_group(
        &self,
        _seams: Seams<'_>,
        _clock: &dyn Clock,
        _worktrees: &[String],
        _subjects: &[String],
        branch: &str,
        _priority: i64,
        _expects: &[String],
    ) -> Result<Result<Vec<Opened>, GroupRefused>> {
        anyhow::bail!("{branch} takes no pull requests")
    }

    /// The pull request `worktree`'s work is in, open or landed.
    fn find(
        &self,
        seams: Seams<'_>,
        clock: &dyn Clock,
        branch: &str,
        worktree: &str,
    ) -> Result<Option<u64>>;

    /// Whether the forge holds pull request `number`, open or closed, into
    /// `branch`: what a wait by pull request reads before it follows one
    /// (`a-pull-requests-wait-is-named-by-its-number`).
    fn holds(&self, seams: Seams<'_>, clock: &dyn Clock, branch: &str, number: u64)
        -> Result<bool>;

    /// The act that pull request `number` into `branch`, open and ready,
    /// waits for where nobody offered its head, as its state names it:
    /// neither a submit nor enough approvals by those who may push. `None`
    /// where its head has a word.
    fn unoffered(
        &self,
        _seams: Seams<'_>,
        _clock: &dyn Clock,
        _branch: &str,
        _number: u64,
    ) -> Result<Option<&'static str>> {
        Ok(None)
    }

    /// Whether `sub`, a pull request's submission, is `session`'s own work,
    /// submitted under a name that the public may not read: the request
    /// names it nowhere, so the submission is in its author's name.
    fn unnamed_own(
        &self,
        _seams: Seams<'_>,
        _clock: &dyn Clock,
        _sub: &Submission,
        _session: &Session,
    ) -> Result<bool> {
        Ok(false)
    }

    /// Whether pull request `number` into `branch`, whose submission left
    /// the queue at the head it has now, was brought back since, by this
    /// host's records. `false` where they hold no such leaving.
    fn offered_again(
        &self,
        _seams: Seams<'_>,
        _clock: &dyn Clock,
        _branch: &str,
        _number: u64,
    ) -> Result<bool> {
        Ok(false)
    }

    /// Where pull request `number` into `branch` stands, as the last
    /// intake read it.
    fn follow(
        &self,
        seams: Seams<'_>,
        clock: &dyn Clock,
        branch: &str,
        number: u64,
    ) -> Result<Followed>;

    /// The pull requests into `branch` this host follows whose submissions
    /// its queue does not hold at their heads, each read as the host's one
    /// bound allows, with the host the branch's intake mark names; one read
    /// merged or closed is given once and followed no longer. `None` where
    /// it follows none, or the branch's records are on its remote.
    fn across(
        &self,
        _seams: Seams<'_>,
        _clock: &dyn Clock,
        _branch: &str,
    ) -> Result<Option<Across>> {
        Ok(None)
    }

    /// As [`PullRequests::across`], as the host last kept them, reading
    /// GitHub for none of them and following none no longer: for a reader's
    /// document, which reads them again only once what the host keeps of
    /// them, or the intake mark, moved (`a-read-of-sluice-changes-nothing`).
    fn kept_across(
        &self,
        _seams: Seams<'_>,
        _clock: &dyn Clock,
        _branch: &str,
    ) -> Result<Option<Across>> {
        Ok(None)
    }

    /// The pull request a submission's place names, where it names one.
    fn request_of(&self, _place: &str) -> Option<u64> {
        None
    }

    /// Whether `sub` was withdrawn by its host's hand-over of its
    /// branch's pull requests to another host.
    fn handed_over(&self, _sub: &Submission) -> bool {
        false
    }
}

/// No branch takes pull requests.
impl PullRequests for () {
    fn branches(&self, _: Seams<'_>) -> Result<Vec<String>> {
        Ok(Vec::new())
    }

    fn intake(&self, _: Seams<'_>, _: &dyn Clock, _: &str) -> Result<Intake> {
        Ok(Intake::default())
    }

    fn open(
        &self,
        _: Seams<'_>,
        _: &dyn Clock,
        _: &SubmitHead,
        branch: &str,
        _: Option<&str>,
        _: i64,
        _: Option<&str>,
    ) -> Result<Result<Opened, SubmitRefusal>> {
        anyhow::bail!("{branch} takes no pull requests")
    }

    fn find(&self, _: Seams<'_>, _: &dyn Clock, _: &str, _: &str) -> Result<Option<u64>> {
        Ok(None)
    }

    /// With no forge, no pull request exists.
    fn holds(&self, _: Seams<'_>, _: &dyn Clock, _: &str, _: u64) -> Result<bool> {
        Ok(false)
    }

    fn follow(&self, _: Seams<'_>, _: &dyn Clock, branch: &str, _: u64) -> Result<Followed> {
        anyhow::bail!("{branch} takes no pull requests")
    }
}

/// Take in `branch`'s pull requests before its round. One that cannot be
/// read is said and the round goes on, landing what is queued; a failure
/// that stands is said once, as a round's is, until intake reads again or
/// it fails in other words
/// (`a-refused-remote-read-is-logged-once-per-cause-and-host`). A spent
/// allowance of GitHub's calls is the error returned: one the retry policy
/// stopped on at once, a round's, is said once for its pause on `out`, or
/// on stderr under `--json`; one it waited out to its end, a wait's
/// deadline or Ctrl-C, carries how long, and was said on stderr as the
/// wait began.
fn intake(
    pulls: &dyn PullRequests,
    s: &Sluice<'_>,
    clock: &dyn Clock,
    branch: &str,
    json: bool,
    out: &mut dyn Write,
) -> Intaken {
    thread_local! {
        /// The end of the last pause a round said it passed by.
        static SAID: std::cell::Cell<Option<chrono::DateTime<chrono::Utc>>> =
            const { std::cell::Cell::new(None) };
    }
    let e = match pulls.intake(s.seams(), clock, branch) {
        Ok(i) => return Intaken::noted(s, branch, i.asked, i.causes),
        Err(e) => e,
    };
    // A pass that failed whole met one cause, its list.
    let Some(limited) = retry::limited(&e) else {
        let causes = vec![IntakeCause {
            asked: format!("{branch}'s pull requests"),
            said: format!("{e:#}"),
        }];
        return Intaken::noted(s, branch, true, causes);
    };
    let waited = e.downcast_ref::<retry::Spent>().is_some();
    if !waited && SAID.get() != Some(limited.until) {
        SAID.set(Some(limited.until));
        let line = format!("{branch}'s pull requests passed by: {limited}");
        if json || writeln!(out, "{line}").is_err() {
            telemetry::warn(&format!("sluice: {line}"));
        }
    }
    Intaken {
        causes: Vec::new(),
        logged: Vec::new(),
        limited: Some(e),
    }
}

/// After a round of `branch` that stepped, what it sent back of a pull
/// request shown on it, a submit's request marked a draft, with nothing
/// asked of the forge: each cause it met noted as an intake's are, ending
/// none. A spent allowance is said by the next
/// intake, which meets it first.
fn settle(pulls: &dyn PullRequests, s: &Sluice<'_>, clock: &dyn Clock, branch: &str) -> Intaken {
    match pulls.settle(s.seams(), clock, branch) {
        Ok(i) => Intaken::noted(s, branch, false, i.causes),
        Err(e) if retry::limited(&e).is_some() => Intaken {
            causes: Vec::new(),
            logged: Vec::new(),
            limited: Some(e),
        },
        Err(e) => {
            let causes = vec![IntakeCause {
                asked: format!("{branch}'s pull requests"),
                said: format!("{e:#}"),
            }];
            Intaken::noted(s, branch, false, causes)
        }
    }
}

/// What [`intake`] met: each cause, which a step and a
/// submit say; those whose lines its note wrote to the branch's log, which
/// a pass says in the host process's log; and a spent allowance, said once
/// for its pause.
struct Intaken {
    causes: Vec<IntakeCause>,
    logged: Vec<IntakeCause>,
    limited: Option<anyhow::Error>,
}

impl Intaken {
    /// `causes`, an intake pass's of `branch`, noted in this host's refusal
    /// of its intake, each logged once
    /// (`a-refused-remote-read-is-logged-once-per-cause-and-host`); a pass
    /// that `asked` the forge and met none ends the refusal, and one that
    /// asked nothing leaves it as it stands. A note that fails is warned of,
    /// and logs nothing.
    fn noted(s: &Sluice<'_>, branch: &str, asked: bool, causes: Vec<IntakeCause>) -> Intaken {
        let remote = s.remote_of(branch).ok().flatten().unwrap_or_default();
        let noted = match (causes.is_empty(), asked) {
            (true, false) => Ok(Vec::new()),
            (true, true) => s.note_intake_read(branch).map(|_| Vec::new()),
            (false, _) => {
                let read: Vec<sluice_seams::ReadRefused> = causes
                    .iter()
                    .map(|c| sluice_seams::ReadRefused {
                        remote: remote.clone(),
                        asked: c.asked.clone(),
                        said: c.said.clone(),
                        note: None,
                    })
                    .collect();
                s.note_intake_refused(branch, &read)
            }
        };
        let logged = match noted {
            Ok(logged) => logged
                .into_iter()
                .map(|r| IntakeCause {
                    asked: r.asked,
                    said: r.said,
                })
                .collect(),
            Err(e) => {
                telemetry::warn(&format!(
                    "sluice: warning: keeping {branch}'s intake refusal: {e:#}"
                ));
                Vec::new()
            }
        };
        Intaken {
            causes,
            logged,
            limited: None,
        }
    }

    /// Each cause, said on stderr as a warning: a submit's own first intake's.
    fn say(&self, branch: &str) {
        for c in &self.causes {
            telemetry::warn(&format!("sluice: warning: {}", c.line(branch)));
        }
    }
}

/// A branch command, as `sluice branch` and its request to `sluice host`
/// name it.
#[derive(Subcommand, Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "command", rename_all = "kebab-case")]
pub enum BranchCommand {
    /// Make the branch at another branch's current revision, only if it
    /// is absent and that revision's policy gives it a gate.
    #[command(after_help = "Example:\n  $ sluice branch create feature/x --from main")]
    Create {
        /// The branch to make.
        branch: String,
        /// The branch sluice lands on to make it from.
        #[arg(long)]
        from: String,
        /// One JSON document on stdout.
        #[arg(long)]
        json: bool,
    },
    /// Remove the branch, only once nothing is queued on it and its
    /// revision has landed into another branch.
    #[command(after_help = "Example:\n  $ sluice branch delete feature/x --into main")]
    Delete {
        /// The branch to remove.
        branch: String,
        /// The branch its work landed into.
        #[arg(long, default_value = "main")]
        into: String,
        /// One JSON document on stdout.
        #[arg(long)]
        json: bool,
    },
    /// Move a branch whose work ended aside, so that a new branch can take its
    /// name: to `ended/<branch>`, with a number after it where that is taken,
    /// here and on its remote, with every commit on it. Refused while the
    /// branch has an open submission, a worktree or a live lead on another
    /// host.
    #[command(after_help = "Example:\n  $ sluice branch set-aside feature/x")]
    SetAside {
        /// The branch to move.
        branch: String,
        /// One JSON document on stdout.
        #[arg(long)]
        json: bool,
    },
    /// Accept the revision a held branch is read at, which lacks its last
    /// landing, as the one it stands on: the next round forms the queue on
    /// it. The operator's to do, never a session's.
    #[command(after_help = "Example:\n  $ sluice branch accept feature/x 10e4791")]
    Accept {
        /// The held branch.
        branch: String,
        /// The revision it is held at, as `sluice status <branch>` names it.
        revision: String,
        /// One JSON document on stdout.
        #[arg(long)]
        json: bool,
    },
    /// Say which host leads the branch, as its remote names it, or, with
    /// `--from`, move the lead to this host from the one named, whose store
    /// does not sync with this one's. What is open in that store stays there.
    /// The operator's to do, never a session's.
    #[command(
        after_help = "Examples:\n  $ sluice branch lead main\n  $ sluice branch lead main --from box"
    )]
    Lead {
        /// The branch.
        branch: String,
        /// The host that leads it now, as this command names it.
        #[arg(long)]
        from: Option<String>,
        /// One JSON document on stdout.
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand, Debug)]
pub enum PoolCommand {
    /// Whether the policy at the branch's revision gives its queue what runs
    /// it: a trusted signer that a host signs as, and, for each required
    /// check that runs only in pools of hosts, one that the branch trusts.
    /// Names each pool of hosts by its signer; `sluice forge check` reads a
    /// pool on GitHub. Exits 1 naming each that fails.
    #[command(after_help = "Example:\n  $ sluice pool check main")]
    Check {
        /// The branch whose policy names the pools.
        branch: String,
    },
}

#[derive(Subcommand, Debug)]
pub enum ForgeCommand {
    /// Whether the host's [forge] identity is set up so only sluice may
    /// move the branch on its remote; exits 1 naming what is not.
    #[command(after_help = "Examples:\n  $ sluice forge check\n  $ sluice forge check main")]
    Check {
        /// The branch; the one checked out here by default.
        branch: Option<String>,
        /// One JSON document on stdout.
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand, Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "command", rename_all = "kebab-case")]
pub enum InitCommand {
    /// Write the workflows a pool on GitHub Actions runs, append its signer
    /// and pool to the policy where it names no pool on GitHub, and say what
    /// to set on GitHub. A workflow that differs is left, exit 1, unless
    /// --force.
    #[command(after_help = "Examples:\n  $ sluice init actions\n  $ sluice init actions --force")]
    Actions {
        /// The working copy to set up.
        #[arg(long, default_value = ".")]
        worktree: PathBuf,
        /// Write a workflow that differs from what sluice writes.
        #[arg(long)]
        force: bool,
    },
}

#[derive(Subcommand, Debug)]
pub enum JobCommand {
    /// Start a pool's run, or a pull request's head, in its run job. With
    /// --event, the run is the one that the job's inputs state: no record is
    /// read or written and no key held, and how the run ended, what proves
    /// its keys and the files its checks made are left in --out for the sign
    /// job. Exits 0 once it says how the run ended, a check that failed and
    /// a run that could not start among them, and 3 where the run was lost,
    /// leaving nothing. With --head, a pull request's head, which nothing
    /// signs or records: it prints each check and exits 1 where one did not
    /// pass. Keeps the checkout it made, with its ports and scratch, for the
    /// job's own steps after it, and names it in --checkout's file: the
    /// checkout's path on its first line, its place's name on its second;
    /// `sluice job release` releases it after those steps. Where it made no
    /// checkout it writes no file; stopped, by Ctrl-C or SIGTERM, it releases
    /// the checkout at once and writes none.
    #[command(
        after_help = "Examples:\n  $ sluice job run --event \"$GITHUB_EVENT_PATH\" --out run --checkout checkout\n  $ sluice job run --event \"$GITHUB_EVENT_PATH\" --out run --checkout checkout --own-machine\n  $ sluice job run --head 4f2c9e1 --branch main --system linux-x64 --checkout checkout\n  $ sluice job run --codebuild"
    )]
    Run {
        /// The event that started the workflow run, whose inputs state the
        /// run: the file at `GITHUB_EVENT_PATH`.
        #[arg(long, requires = "out", conflicts_with_all = ["head", "branch", "system"])]
        event: Option<PathBuf>,
        /// A pull request's head, run with no claim.
        #[arg(
            long,
            requires = "branch",
            required_unless_present_any = ["event", "codebuild"],
            conflicts_with = "out"
        )]
        head: Option<String>,
        /// With --head, the branch that the head lands on.
        #[arg(long, requires = "head")]
        branch: Option<String>,
        /// With --head, the system the policy names the runner as.
        #[arg(long, requires = "head")]
        system: Option<String>,
        /// The directory that what the run came to is left in.
        #[arg(long)]
        out: Option<PathBuf>,
        /// The file that names the checkout kept for the job's own steps,
        /// which `sluice job release --checkout` reads.
        #[arg(long, required_unless_present = "codebuild")]
        checkout: Option<PathBuf>,
        #[command(flatten)]
        machine: JobMachine,
        /// This is a build of a pool on AWS CodeBuild. It reads its run from
        /// the variables that the build was started with, makes its own
        /// checkout of the source that they name, installs the setups of the
        /// tree under test, and leaves what the run came to in the pool's
        /// bucket, for the build that signs. It takes no other option.
        #[arg(long, conflicts_with_all = ["event", "head", "branch", "system", "out", "checkout", "own_machine"])]
        codebuild: bool,
    },
    // The setup is the tree's under test, and the gate the branch's
    // (`a-pool-names-the-setup-of-its-machines@6ba3a963658c`,
    // `a-branchs-gate-is-read-from-its-current-revision@53ce3bf5686b`).
    /// Print the setups that the tree under test names for the run's pool,
    /// or with no --event for the branch's one pool on GitHub, in the order
    /// of their install: each on its own line with the releases it installs,
    /// or the earlier setup that gives it, and no line where the tree names
    /// none. The tree is the revision that --event's inputs name, --head's,
    /// or with neither the commit checked out in this folder. Which pool it
    /// is, and the checks, are the branch's own, at the base that the inputs
    /// name or else at its current revision. Writes nothing. Where the
    /// branch's policy names no such pool on GitHub, or the tree's setup
    /// cannot be read, it prints nothing, says why and exits 1.
    #[command(
        after_help = "Examples:\n  $ sluice job setup --event \"$GITHUB_EVENT_PATH\"\n  proto 0.64.2\n  $ sluice job setup --head 4f2c9e1 --branch main\n  devenv 2.4.0, with nix 2.36.0\n  proto, given by devenv\n  $ sluice job setup --branch main --json\n  {\"pool\":\"github\",\"setup\":[]}"
    )]
    Setup {
        /// The branch whose policy names the pool.
        #[arg(long, required_unless_present = "event")]
        branch: Option<String>,
        /// The event that started the workflow run, whose inputs state the
        /// run: the file at `GITHUB_EVENT_PATH`.
        #[arg(long, conflicts_with_all = ["branch", "head"])]
        event: Option<PathBuf>,
        /// A pull request's head, which names the setup, for the branch's
        /// one pool on GitHub; with no --event either, the commit checked
        /// out in this folder.
        #[arg(long)]
        head: Option<String>,
        /// With --event, what the workflow's sign job installs: read from the
        /// commit that the workflow runs from, `GITHUB_SHA`, and not from the
        /// tree under test, of which that job runs nothing.
        #[arg(long, requires = "event")]
        sign: bool,
        /// Print `{"pool":"<name>","setup":[...]}`, each setup with its
        /// releases, archives and SHA-256.
        #[arg(long)]
        json: bool,
    },
    /// Release the checkout `sluice job run` kept, named in --checkout's
    /// file, after the job's own steps, whatever they came to: by the
    /// release the policy names, its ports and scratch freed, and the file
    /// removed. Run in the clone `sluice job run` ran in. A release that
    /// fails is said, exiting 1, deciding nothing of the run's outcome.
    /// Where the file does not exist it releases nothing, says so and exits 0.
    #[command(
        after_help = "Examples:\n  $ sluice job release --checkout \"$RUNNER_TEMP/sluice-checkout\"\n  $ sluice job release --checkout \"$RUNNER_TEMP/sluice-checkout\" --own-machine"
    )]
    Release {
        /// The file `sluice job run --checkout` named its checkout in.
        #[arg(long)]
        checkout: PathBuf,
        #[command(flatten)]
        machine: JobMachine,
    },
    /// Keep of a run job's artifact, --from, only the results that the tree
    /// of the run's revision bears out, running nothing of it, and write the
    /// statement that sluice's action signs to --out, with the files of the
    /// checks that passed in its folder files/. The policy at the commit the
    /// workflow runs from, `GITHUB_SHA`, holds the key of each file too. It
    /// pushes nothing: `sluice job bundle` does. A run that could not start is
    /// signed too, with why. It fails, writing nothing to sign, where the
    /// artifact is not in its form or the run's base is no revision of the
    /// branch.
    #[command(
        after_help = "Examples:\n  $ sluice job sign --event \"$GITHUB_EVENT_PATH\" --from sluice-run.zip --out sign\n  $ sluice job sign --codebuild"
    )]
    Sign {
        /// The event that started the workflow run, whose inputs state the
        /// run: the file at `GITHUB_EVENT_PATH`.
        #[arg(long, required_unless_present = "codebuild")]
        event: Option<PathBuf>,
        /// The run job's artifact, as the zip that GitHub gives.
        #[arg(long, required_unless_present = "codebuild")]
        from: Option<PathBuf>,
        /// The directory that what is to be signed is written to.
        #[arg(long, required_unless_present = "codebuild")]
        out: Option<PathBuf>,
        /// This is a build of a pool on AWS CodeBuild. It reads its run from
        /// the variables that the build was started with, checks the build
        /// that ran the checks and the run's commits at GitHub, signs with
        /// the pool's key, pushes the files that the checks made, and leaves
        /// the signed result in the pool's bucket. It takes no other option.
        #[arg(long, conflicts_with_all = ["event", "from", "out"])]
        codebuild: bool,
    },
    /// Say whether the bundle that sluice's action made of the run's result is
    /// one that the host that leads the branch can record, and push the run's
    /// files with it, before the job leaves it as the artifact `sluice-signed`.
    /// The push is the `[cache]` push of the policy at the commit the workflow
    /// runs from, `GITHUB_SHA`, in a checkout of that commit. It fails where
    /// the bundle is of another run than the one that the inputs state, where
    /// the proof of its signature has more than 64,000 characters, where a
    /// file is not the one that the bundle names, and where the push fails.
    #[command(
        after_help = "Examples:\n  $ sluice job bundle --event \"$GITHUB_EVENT_PATH\" --bundle attestation.json --files sign/files"
    )]
    Bundle {
        /// The event that started the workflow run, whose inputs state the
        /// run: the file at `GITHUB_EVENT_PATH`.
        #[arg(long)]
        event: PathBuf,
        /// The bundle that sluice's action made of the run's statement.
        #[arg(long)]
        bundle: PathBuf,
        /// The folder files/ of what `sluice job sign` wrote. Needed where the
        /// run made files and the policy names a push of them.
        #[arg(long)]
        files: Option<PathBuf>,
    },
}

/// The machine a pool's job runs on, as its workflow's runner states it:
/// one flag, taken by each `sluice job` command that runs a check or a
/// release command, `run` and `release`, with one meaning
/// (`a-pools-runner-holds-the-sandbox-as-the-runs-own-machine@0ca915b0a864`).
#[derive(clap::Args, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct JobMachine {
    /// The machine was made for this one run and is gone after it, as
    /// a runner GitHub hosts is: it holds the policy's sandbox, so the
    /// checks and the release command run under the open executor, and
    /// a memory limit is refused. sluice's action passes it
    /// to `sluice job run` and `sluice job release` on a runner GitHub
    /// hosts alone.
    #[arg(long)]
    pub own_machine: bool,
}

impl JobCommand {
    /// Whether the command states the run's own machine, `--own-machine`.
    /// `setup`, `sign` and `bundle` run no check and no release command,
    /// so they take no machine.
    pub fn own_machine(&self) -> bool {
        match self {
            // A build's machine is made for the build.
            JobCommand::Run {
                machine, codebuild, ..
            } => machine.own_machine || *codebuild,
            JobCommand::Release { machine, .. } => machine.own_machine,
            JobCommand::Setup { .. } | JobCommand::Sign { .. } | JobCommand::Bundle { .. } => false,
        }
    }
}

/// What a waiting command does between rounds.
pub trait Pause {
    /// Wait for the next round; `false` when the wait was stopped.
    fn pause(&self) -> bool;

    /// Whether the host process that runs the command hands over: a
    /// `sluice exec` then passes its run on at its next pause
    /// ([`exec::HandedOver`]). Never, for a command run in its own process.
    fn handing_over(&self) -> bool {
        false
    }

    /// The command told what it found, and waits from now on for what may
    /// never come. Where its caller stops it meanwhile, `answer` is its
    /// answer at once, and the work goes on with nobody to hear it. Never,
    /// for a command run in its own process, which ends with its caller.
    fn may_part(&self, _answer: host_process::protocol::Output) {}

    /// The wait is over. True where its caller was given that answer.
    fn parted(&self) -> bool {
        false
    }
}

/// Set by Ctrl-C once [`stop_on_interrupt`] is in force.
static INTERRUPTED: AtomicBool = AtomicBool::new(false);

extern "C" fn interrupted(_: nix::libc::c_int) {
    INTERRUPTED.store(true, Ordering::SeqCst);
}

/// Whether Ctrl-C was pressed since [`stop_on_interrupt`] took it.
pub(crate) fn was_interrupted() -> bool {
    INTERRUPTED.load(Ordering::SeqCst)
}

/// Ctrl-C ends a wait and nothing else: the submission stays queued
/// (`an-entry-leaves-only-by-landing-withdrawal-or-a-bound-the-policy-states`).
/// A session's command, which `sluice host` runs, asks it to stop as
/// Ctrl-C stopped it.
pub fn stop_on_interrupt() -> Result<()> {
    use nix::sys::signal::{sigaction, SaFlags, SigAction, SigHandler, SigSet, Signal};
    let action = SigAction::new(
        SigHandler::Handler(interrupted),
        SaFlags::empty(),
        SigSet::empty(),
    );
    // SAFETY: the handler only stores to an atomic.
    unsafe { sigaction(Signal::SIGINT, &action) }?;
    Ok(())
}

/// A pool stopping a job's run ends it as Ctrl-C does, so `sluice job run`
/// ends its run and releases its checkout before it exits
/// (`a-pools-job-releases-its-checkout-before-it-ends`).
pub fn stop_on_terminate() -> Result<()> {
    use nix::sys::signal::{sigaction, SaFlags, SigAction, SigHandler, SigSet, Signal};
    let action = SigAction::new(
        SigHandler::Handler(interrupted),
        SaFlags::empty(),
        SigSet::empty(),
    );
    // SAFETY: the handler only stores to an atomic.
    unsafe { sigaction(Signal::SIGTERM, &action) }?;
    Ok(())
}

/// A pause between rounds that skips its time and moves its own clock on
/// by it, a clock nothing else moves: a test follows a wait over minutes
/// in a moment, with every time it reads, a deadline's and the host's
/// interval's among them, as the wait would have read it.
pub struct Skipped {
    every: std::time::Duration,
    start: std::cell::Cell<chrono::DateTime<chrono::Utc>>,
    moved: std::cell::Cell<std::time::Duration>,
}

impl Skipped {
    pub fn new(every: std::time::Duration) -> Skipped {
        Skipped {
            every,
            start: std::cell::Cell::new(chrono::Utc::now()),
            moved: std::cell::Cell::default(),
        }
    }
}

impl Skipped {
    /// Its time set to `at`, a command's that asked for a pass: each pass
    /// of a test's host process is at the time of the command that asked
    /// for it, however many ask, and a command started later starts from
    /// its own time.
    pub fn set(&self, at: chrono::DateTime<chrono::Utc>) {
        match (at - self.start.get()).to_std() {
            Ok(moved) => self.moved.set(moved),
            // A command's time before the clock's start: the clock starts
            // there, so the pass is at the command's own time.
            Err(_) => {
                self.start.set(at);
                self.moved.set(std::time::Duration::ZERO);
            }
        }
    }
}

impl Pause for Skipped {
    fn pause(&self) -> bool {
        self.moved.set(self.moved.get() + self.every);
        !INTERRUPTED.load(Ordering::SeqCst)
    }
}

impl Clock for Skipped {
    fn now(&self) -> chrono::DateTime<chrono::Utc> {
        self.start.get() + chrono::TimeDelta::from_std(self.moved.get()).unwrap_or_default()
    }
}

/// How long a command pauses between its reads, the tick its reader names:
/// a watching overview reads about once a second; a run, a waiting submit
/// or `sluice wait` rounds every three.
pub fn tick(command: Option<&Command>) -> Duration {
    match command {
        Some(Command::Overview { .. }) => Duration::from_secs(1),
        _ => Duration::from_secs(3),
    }
}

pub struct Sleep(pub std::time::Duration);

impl Pause for Sleep {
    fn pause(&self) -> bool {
        let until = std::time::Instant::now() + self.0;
        while std::time::Instant::now() < until {
            if INTERRUPTED.load(Ordering::SeqCst) {
                return false;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        !INTERRUPTED.load(Ordering::SeqCst)
    }
}

/// The exit of a wait stopped by Ctrl-C.
pub const STOPPED: i32 = 130;

fn requester(by: &str) -> Requester {
    match by {
        "planner" => Requester::Planner,
        "operator" => Requester::Operator,
        agent => Requester::Session(agent.into()),
    }
}

impl Cli {
    /// What this command was given of telemetry, by its flags or its
    /// `SLUICE_OTEL*` variables, which choose for it alone over the host's
    /// `[telemetry]` (`sluices-telemetry-is-the-hosts-own-setting`).
    pub fn choices(&self) -> telemetry::Choices {
        telemetry::Choices {
            otel: self.otel,
            service: self.otel_service_name.clone(),
            logs: self.otel_logs,
            logs_limit: self.otel_logs_limit,
        }
    }

    /// The command's words as `sluice --help` lists them: `sluice exec`,
    /// `sluice job run`, and `sluice` for the home view, which name its
    /// span in its caller's trace.
    pub fn words(&self) -> String {
        let words = match &self.command {
            None => return "sluice".into(),
            Some(command) => match command {
                Command::Submit { .. } => "submit",
                Command::Wait { .. } => "wait",
                Command::Inbox { .. } => "inbox",
                Command::Outcomes { .. } => "outcomes",
                Command::Confirm { .. } => "confirm",
                Command::Step { .. } => "step",
                Command::Run { .. } => "run",
                Command::Status { .. } => "status",
                Command::Overview { .. } => "overview",
                Command::Refresh { .. } => "refresh",
                Command::Check { .. } => "check",
                Command::Amend { .. } => "amend",
                Command::Withdraw { .. } => "withdraw",
                Command::Exec { .. } => "exec",
                Command::Equip { .. } => "equip",
                Command::Costs { .. } => "costs",
                Command::Preview { .. } => "preview",
                Command::Previews { .. } => "previews",
                Command::Release { .. } => "release",
                Command::Supervise { .. } => "supervise",
                Command::Host { .. } => "host",
                Command::Daemon => "daemon",
                Command::HandOver => "hand-over",
                Command::Drain { .. } => "drain",
                Command::Undrain { .. } => "undrain",
                Command::Protect { .. } => "protect",
                Command::Hook { .. } => "hook",
                Command::Guard => "guard",
                Command::Branch { command } => match command {
                    BranchCommand::Create { .. } => "branch create",
                    BranchCommand::Delete { .. } => "branch delete",
                    BranchCommand::SetAside { .. } => "branch set-aside",
                    BranchCommand::Accept { .. } => "branch accept",
                    BranchCommand::Lead { .. } => "branch lead",
                },
                Command::Forge { command } => match command {
                    ForgeCommand::Check { .. } => "forge check",
                },
                Command::Init { command } => match command {
                    InitCommand::Actions { .. } => "init actions",
                },
                Command::Pool { command } => match command {
                    PoolCommand::Check { .. } => "pool check",
                },
                Command::Job { command } => match command {
                    JobCommand::Run { .. } => "job run",
                    JobCommand::Setup { .. } => "job setup",
                    JobCommand::Sign { .. } => "job sign",
                    JobCommand::Bundle { .. } => "job bundle",
                    JobCommand::Release { .. } => "job release",
                },
                Command::Credential { .. } => "credential",
                Command::MarkEarlier { .. } => "mark-earlier",
            },
        };
        format!("sluice {words}")
    }

    /// Whether the command was asked for JSON, so that even a failure
    /// before or outside it is said as JSON.
    pub fn json(&self) -> bool {
        match &self.command {
            None => self.json,
            Some(
                Command::Submit { json, .. }
                | Command::Wait { json, .. }
                | Command::Inbox { json, .. }
                | Command::Outcomes { json, .. }
                | Command::Confirm { json, .. }
                | Command::Status { json, .. }
                | Command::Overview { json, .. }
                | Command::Refresh { json, .. }
                | Command::Check { json, .. }
                | Command::Exec { json, .. }
                | Command::Equip { json, .. }
                | Command::Costs { json, .. }
                | Command::Preview { json, .. }
                | Command::Previews { json }
                | Command::Step { json, .. }
                | Command::Amend { json, .. }
                | Command::Withdraw { json, .. }
                | Command::Release { json, .. }
                | Command::Protect { json, .. }
                | Command::Drain { json, .. }
                | Command::Undrain { json }
                | Command::Forge {
                    command: ForgeCommand::Check { json, .. },
                }
                | Command::Job {
                    command: JobCommand::Setup { json, .. },
                }
                | Command::Branch {
                    command:
                        BranchCommand::Create { json, .. }
                        | BranchCommand::Delete { json, .. }
                        | BranchCommand::SetAside { json, .. }
                        | BranchCommand::Accept { json, .. }
                        | BranchCommand::Lead { json, .. },
                },
            ) => *json,
            Some(_) => false,
        }
    }
}

/// What a kept `sluice run`, a follower of sluice's host process, carries
/// from one pass to the next: the passes it followed toward its `--rounds`,
/// and whether it said that nothing needs it. It holds nothing its settings
/// decide but its own telemetry.
pub struct Following {
    rounds: Option<usize>,
    /// How long it waits for the host process's next pass.
    tick: Duration,
    n: usize,
    told: bool,
}

impl Following {
    /// A `sluice run` that has followed no pass yet, ending after
    /// `rounds` passes where it names a bound.
    pub fn new(rounds: Option<usize>) -> Following {
        Following {
            rounds,
            tick: tick(Some(&Command::Run { rounds })),
            n: 0,
            told: false,
        }
    }

    /// A `sluice run` started afresh from one that handed it `doc`, ending
    /// once `rounds` passes, those already followed among them, where it
    /// names a bound; it says again nothing the run said.
    pub fn handed(rounds: Option<usize>, doc: &hand_over::HandOver) -> Following {
        Following {
            n: doc.passes,
            told: doc.told,
            ..Following::new(rounds)
        }
    }

    /// How long it waits for the host process's next pass.
    pub fn tick(&self) -> Duration {
        self.tick
    }

    /// The passes followed toward `--rounds`.
    pub fn passes(&self) -> usize {
        self.n
    }

    /// Whether it said that nothing needs it.
    pub fn told(&self) -> bool {
        self.told
    }

    /// Its start, where it was not handed over: said once that nothing
    /// needs `sluice run`. `sluice host` checks the host's systems as it
    /// binds the repository.
    pub fn start(&mut self) -> Result<()> {
        if !self.told {
            // A machine that chooses to keep the host process running
            // keeps `sluice daemon`.
            telemetry::warn(
                "sluice: sluice starts its own host process; nothing needs `sluice run`, and \
                 `sluice daemon` keeps it running on a machine that chooses to",
            );
            self.told = true;
        }
        Ok(())
    }

    /// One pass followed: the host process's next pass's report, asked of
    /// it where passes are taken only when asked, its lines printed as a
    /// pass of `sluice run` printed them. A follower
    /// that could not reach the process, or was told no pass within its
    /// tick, pauses and reaches it again at its next.
    pub fn next(
        &mut self,
        runner: &mut subscriber::Runner<'_>,
        clock: &dyn Clock,
        pause: &dyn Pause,
        out: &mut dyn Write,
    ) -> Result<Driven> {
        let Some(report) = runner.next(clock) else {
            if INTERRUPTED.load(Ordering::SeqCst) || !pause.pause() {
                return Ok(Driven::Ended(STOPPED));
            }
            return Ok(Driven::Next);
        };
        for line in &report.lines {
            writeln!(out, "{line}")?;
        }
        out.flush()?;
        self.n += 1;
        if self.rounds.is_some_and(|r| self.n >= r) {
            // One line per branch, as `main` writes a failed step's, said
            // whether or not stdout said it this pass.
            for (branch, words) in &report.failed {
                telemetry::error(&format!("sluice: {branch}: {words}"));
            }
            return Ok(Driven::Ended(if report.failed.is_empty() {
                0
            } else {
                INTERNAL
            }));
        }
        // Where passes are taken only when asked, the next is asked after
        // the follower's own pause.
        if runner.asked_only() && !pause.pause() {
            return Ok(Driven::Ended(STOPPED));
        }
        Ok(Driven::Next)
    }
}

/// What a pass of `sluice run` ended with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Driven {
    /// The next pass is due.
    Next,
    /// The run ends with this exit: its `--rounds` reached, or its pause
    /// stopped.
    Ended(i32),
}

/// Run one command; returns its exit code. Started under a caller's trace
/// context, its whole run is one span in the caller's trace
/// (`a-command-nests-its-span-under-its-callers-trace-context`).
pub fn run(
    cli: Cli,
    seams: Seams<'_>,
    host: &dyn exec::Host,
    pushers: &dyn Pushers,
    pulls: &dyn PullRequests,
    clock: &dyn Clock,
    pause: &dyn Pause,
    out: &mut dyn Write,
) -> Result<i32> {
    name_submission_spans();
    let words = cli.words();
    let caller = cli.caller.clone();
    telemetry::command(caller.as_ref(), &words, || {
        dispatch(cli, seams, host, pushers, pulls, clock, pause, out)
    })
}

/// Set, as each command starts and whatever its telemetry settings say,
/// the function each submission it makes names its own span by
/// ([`telemetry::submission_span`]; the design of
/// `sluice-traces-each-submission`, decision 2).
pub fn name_submission_spans() {
    sluice_core::life::set_name(telemetry::submission_span);
}

/// A round of a branch as `sluice host` answered `step` with it, printed
/// as `sluice step` prints it: every warning its round's intake met on
/// stderr, what it said, and its line, or its document under `--json`.
pub fn say_step(stepped: &serde_json::Value, json: bool, out: &mut dyn Write) -> Result<i32> {
    let warnings = stepped["warnings"].as_array().cloned().unwrap_or_default();
    for w in warnings.iter().filter_map(|w| w.as_str()) {
        telemetry::warn(&format!("sluice: warning: {w}"));
    }
    let said = stepped["said"].as_array().cloned().unwrap_or_default();
    for line in said.iter().filter_map(|l| l.as_str()) {
        if json {
            telemetry::say(line);
        } else {
            writeln!(out, "{line}")?;
        }
    }
    if json {
        writeln!(out, "{}", crate::json::line(&stepped["document"]))?;
    } else {
        writeln!(out, "{}", stepped["line"].as_str().unwrap_or_default())?;
    }
    Ok(0)
}

/// `sluice submit`, made in `sluice host`: what it made, which a waiting
/// submit's command follows. Started under a caller's trace context, it is
/// one span in the caller's trace
/// (`a-command-nests-its-span-under-its-callers-trace-context`).
pub fn submit_run(
    cli: Cli,
    seams: Seams<'_>,
    host: &dyn exec::Host,
    pushers: &dyn Pushers,
    pulls: &dyn PullRequests,
    clock: &dyn Clock,
    out: &mut dyn Write,
) -> Result<Submitted> {
    name_submission_spans();
    let words = cli.words();
    let caller = cli.caller.clone();
    let Some(Command::Submit {
        branch,
        after,
        priority,
        no_wait,
        subject,
        drive,
        head,
        match_head_commit,
        status,
        worktree,
        json,
        confirm,
        confirm_landing,
        launch,
        ..
    }) = cli.command
    else {
        anyhow::bail!("the request is no submit");
    };
    let ask = host_process::protocol::SubmitAsk {
        branch,
        after,
        priority,
        no_wait,
        subject,
        drive,
        head,
        match_head_commit,
        status,
        worktree,
        json,
        confirm,
        confirm_landing,
        launch,
    };
    let mut made = None;
    telemetry::command(caller.as_ref(), &words, || {
        let s = Sluice::new(seams, clock).as_peer(host.peer());
        let here = host_process::Here {
            s: &s,
            host,
            pulls,
            clock,
        };
        // The context the command was started under, which each submission
        // it makes keeps (`a-round-links-to-each-submissions-trace-context`).
        let trace = caller.as_ref().map(|c| c.traceparent.clone());
        let submitted = submit_command(&here, pushers, ask, false, trace, out)?;
        let code = match &submitted {
            Submitted::Done(code) => *code,
            Submitted::Wait { .. } => 0,
        };
        made = Some(submitted);
        Ok(code)
    })?;
    made.ok_or_else(|| anyhow::anyhow!("the submit made nothing"))
}

/// The command `cli` names, run.
fn dispatch(
    cli: Cli,
    seams: Seams<'_>,
    host: &dyn exec::Host,
    pushers: &dyn Pushers,
    pulls: &dyn PullRequests,
    clock: &dyn Clock,
    pause: &dyn Pause,
    out: &mut dyn Write,
) -> Result<i32> {
    // A pool's job holds the records only as it read them, and writes none.
    let cli = match cli.command {
        Some(Command::Job { command }) => {
            return job::run(command, seams, host, clock, pause, out);
        }
        command => Cli { command, ..cli },
    };
    let s = Sluice::new(seams, clock).as_peer(host.peer());
    // A one-shot read, a status in each form, one of named checks among
    // them, a one-shot overview, the home view and a forecast, asks sluice's host process for a reading of the
    // repository current within its tick, starting it where none answers,
    // and then reads every branch as the host holds it, fetching nothing of
    // its own (`reads-go-through-the-resident`): a forecast beside a reader
    // that keeps its tick is answered at once, and forms from that reader's
    // document where it holds what the forecast forms from.
    let one_shot = matches!(
        &cli.command,
        None | Some(Command::Status { .. })
            | Some(Command::Overview { watch: false, .. })
            | Some(Command::Submit { check: true, .. })
            | Some(Command::Check { status: true, .. })
    );
    let (s, _reading) = match one_shot {
        true => {
            let reading = host_process::ask::read(
                &host_process::Here {
                    s: &s,
                    host,
                    pulls,
                    clock,
                },
                false,
            );
            (s.holding(), reading)
        }
        false => (s, None),
    };
    let here = host_process::Here {
        s: &s,
        host,
        pulls,
        clock,
    };
    let Some(command) = cli.command else {
        return home::run(&s, host, &cli.worktree, cli.json, out);
    };
    // The context the command was started under, which each submission it
    // makes keeps, whether or not it sends telemetry
    // (`a-round-links-to-each-submissions-trace-context`).
    let trace = cli.caller.as_ref().map(|c| c.traceparent.clone());
    // The repository, where it has sluice, listed for the host process to
    // find again.
    if matches!(
        command,
        Command::Exec { .. } | Command::Preview { .. } | Command::Equip { .. }
    ) {
        host_process::ask::note(&here);
    }
    // What changes a queue tells the host process, starting it where
    // none answers.
    let serve = || host_process::ask::serve(&here);
    match command {
        Command::Submit {
            branch,
            after,
            priority,
            no_wait,
            subject,
            drive,
            check,
            head,
            match_head_commit,
            status,
            worktree,
            json,
            confirm,
            confirm_landing,
            launch,
        } => {
            let ask = host_process::protocol::SubmitAsk {
                branch,
                after,
                priority,
                no_wait,
                subject,
                drive,
                head,
                match_head_commit,
                status,
                worktree,
                json,
                confirm,
                confirm_landing,
                launch,
            };
            match submit_command(&here, pushers, ask, check, trace, out)? {
                Submitted::Done(code) => Ok(code),
                // The wait follows `sluice host`, which takes its steps.
                Submitted::Wait { ask, queued } => follow_wait(
                    host.host_process(),
                    Some(&here),
                    caller::folder()?,
                    ask,
                    queued.then_some(State::Queued),
                    None,
                    clock,
                    pause,
                    out,
                ),
            }
        }
        Command::Wait {
            target,
            timeout,
            worktree,
            json,
            confirm,
            confirm_landing,
            branch,
            pull_request,
        } => {
            let deadline = timeout.map(|t| {
                clock.now() + chrono::Duration::from_std(t).unwrap_or(chrono::Duration::MAX)
            });
            // The wait follows `sluice host`, which takes each of its steps,
            // a pull request's among them.
            let ask = host_process::protocol::WaitAsk {
                target,
                branch,
                pull_request,
                worktree: Some(worktree),
                json,
                confirm,
                confirm_landing,
                ..Default::default()
            };
            follow_wait(
                host.host_process(),
                Some(&here),
                caller::folder()?,
                ask,
                None,
                deadline,
                clock,
                pause,
                out,
            )
        }
        Command::Inbox {
            worktree,
            json,
            confirm,
            new,
        } => inbox(&s, &worktree, json, confirm, new, out),
        Command::Outcomes { drive, after, json } => {
            outcomes(&s, drive.as_deref(), after.as_deref(), json, out)
        }
        Command::Confirm {
            keys,
            who,
            worktree,
            json,
        } => confirm(&s, &keys, who.is_some(), &worktree, json, out),
        Command::Job { .. } => unreachable!("a job is run before the instance"),
        // A setup command runs in `sluice host`, in its caller's folder
        // (`a-setup-command-runs-in-sluice-host-with-the-callers-token-and-aws-profile`).
        Command::Init {
            command: InitCommand::Actions { worktree, force },
        } => init::actions(&caller::path(&worktree), force, out),
        Command::Step { branch, json } => {
            // The host process's round of the branch, between its passes,
            // printed as a step prints it.
            let stepped = host.host_process().step(&here, &branch)?;
            say_step(&stepped, json, out)
        }
        Command::Run { rounds } => {
            // Kept so a host's unit that runs it keeps working, as a
            // follower of the host process, which moves every repository on
            // the host; it runs no round itself.
            let mut following = Following::new(rounds);
            following.start()?;
            let folder = std::env::current_dir()?;
            let tick = following.tick();
            let mut runner =
                subscriber::Runner::new(host.host_process(), Some(&here), folder, tick);
            loop {
                if let Driven::Ended(code) = following.next(&mut runner, clock, pause, out)? {
                    return Ok(code);
                }
            }
        }
        Command::Status {
            target: None,
            branch: Some(_),
            ..
        } => {
            writeln!(
                out,
                "sluice status: --branch names the branch of a submission's number; give the \
                 number with it"
            )?;
            Ok(USAGE)
        }
        Command::Status {
            target: None, json, ..
        } => {
            let places = s.session_places()?;
            let held = s.held()?;
            // The host's room, as the overview has it.
            let (room, process) = overview::room_and_process(&s, host, clock)?;
            let warning = host.no_account_home();
            if json {
                let mut doc = serde_json::json!({
                    "worktrees": sessions_json(&places, &held),
                    "room": room,
                    "host_process": process,
                });
                if let Some(w) = warning {
                    doc["warnings"] = serde_json::json!([w]);
                }
                writeln!(out, "{}", crate::json::pretty(&doc)?)?;
            } else {
                if let Some(w) = warning {
                    writeln!(out, "warning: {w}")?;
                }
                write_worktrees(&places, out)?;
                write_held(&held, out)?;
                if let Some(line) = overview::room_line(&room) {
                    writeln!(out, "{line}")?;
                }
                for line in overview::lines_of_combinations(&room) {
                    writeln!(out, "{line}")?;
                }
                for line in overview::line_of_runs(&room) {
                    writeln!(out, "{line}")?;
                }
            }
            Ok(0)
        }
        Command::Status {
            target: Some(target),
            branch: Some(_),
            ..
        } if target.parse::<u64>().is_err() => {
            writeln!(out, "sluice status: {}", branch_goes_with_a_number(&target))?;
            Ok(USAGE)
        }
        Command::Status {
            target: Some(target),
            all,
            json,
            branch,
        } => match target.parse::<u64>() {
            Ok(id) => match lookup_here(&s, &cli.worktree, id, branch.as_deref())? {
                (Lookup::Unfound(unread), branch) if unread.is_empty() => {
                    let (text, next) = no_such(id, branch.as_deref());
                    let copies = copies_of(&s, host, branch.as_deref())?;
                    let (text, next) = words::found_none(&text, &copies, next);
                    told::tell(out, json, Kind::NotFound, &text, &next)?;
                    Ok(1)
                }
                (Lookup::Unfound(unread), _) => unfound(id, &unread, json, out),
                (Lookup::Several(several), _) => {
                    refuse_several(id, "sluice status", &several, json, 2, out)
                }
                (Lookup::Found(sub), _) if json => {
                    let mut doc = with_waiting(&s, &sub, decided_document(&s, &sub, None)?);
                    // A decided submission's delivery.
                    if let Some(d) = s.delivery_of(&sub)? {
                        doc["delivery"] = d.to_json();
                    }
                    with_checks(&s, &sub, &mut doc);
                    writeln!(out, "{}", crate::json::pretty(&doc)?)?;
                    Ok(0)
                }
                (Lookup::Found(sub), _) => {
                    let branch = sub.branch.clone();
                    let pusher = pushers.pusher(&branch)?;
                    let room = s.room(host.reserved())?;
                    let mut status = s.status(&branch)?;
                    status.warnings.extend(host.no_account_home());
                    // Of the queue's faults, those it waits for, under its
                    // own line.
                    let faults = faults_of(&s, &sub);
                    status.start_failures.clear();
                    let names = status_names(&status, std::slice::from_ref(&sub));
                    let testing =
                        progress::lines(&s, &branch, Some(sub.id), clock.now(), Some(&names))?;
                    // No session of its own moves a submission by name on
                    // (`a-submission-by-name-is-the-branchs-own-work`), so its
                    // status names its way on.
                    let ways = if sub.from.by_name() {
                        ways_on(&s, &sub, &branch)?
                    } else {
                        Vec::new()
                    };
                    // A blamed submission's, where what failed printed is
                    // kept, as a wait names it.
                    let mut logs = Vec::new();
                    if sub.state == State::Failed {
                        write_logs(&sub, &mut logs)?;
                    }
                    let of_checks: Vec<String> = settings_lines(&sub)
                        .into_iter()
                        .chain(not_asked_lines(&s, &sub))
                        .chain(quarantine_lines(&s, &sub))
                        .collect();
                    write_status(
                        &status,
                        pusher.as_ref(),
                        &testing,
                        &[sub],
                        &names,
                        Some(&room),
                        out,
                    )?;
                    for fault in &faults {
                        writeln!(out, "{}", words::start_failed(&branch, fault))?;
                    }
                    out.write_all(&logs)?;
                    for line in of_checks {
                        writeln!(out, "{line}")?;
                    }
                    for w in ways {
                        writeln!(out, "{w}")?;
                    }
                    Ok(0)
                }
            },
            Err(_) => {
                let mut status = s.status(&target)?;
                status.warnings.extend(host.no_account_home());
                if status.is_unknown() {
                    let known: Vec<String> =
                        s.overview(None)?.into_iter().map(|b| b.branch).collect();
                    let text = match known.as_slice() {
                        [] => format!("no branch {target}, and no branch has records here"),
                        _ => format!(
                            "no branch {target}; branches with records: {}",
                            known.join(", ")
                        ),
                    };
                    let next: Vec<String> = known
                        .iter()
                        .map(|b| format!("sluice status {b}"))
                        .chain(["sluice overview".to_string()])
                        .collect();
                    let copies = copies_of(&s, host, Some(&target))?;
                    let (text, next) = words::found_none(&text, &copies, next);
                    told::tell(out, json, Kind::NotFound, &text, &next)?;
                    return Ok(FAILED);
                }
                // The queue by default; its history, read from the finished
                // records too, only when asked
                // (`live-reads-take-the-live-records-and-the-index-alone`).
                let shown: Vec<Submission> = if all {
                    s.explained_history(&target)?
                } else {
                    in_queue(&status.submissions).cloned().collect()
                };
                // The pull requests this host follows that another host
                // takes in, as that host shows them; one that cannot be read
                // is warned of, and the queue still shown. They are as the
                // host last kept them; the host process's reading reads each
                // one that falls due.
                let across = pulls
                    .kept_across(s.seams(), clock, &target)
                    .unwrap_or_else(|e| {
                        telemetry::warn(&format!("sluice: warning: {e:#}"));
                        None
                    });
                // What the branch's readers are owed, shown after its queue.
                let owed = s.owed_on_branch(&target)?;
                if json {
                    let mut doc = status_json(&s, &status, &shown)?;
                    // What each combination waits for.
                    doc["waiting"] = progress::waiting_json(&s.branch_view_of(&target)?);
                    doc["owed"] = owed_json(&owed);
                    if let Some(a) = &across {
                        doc["taken_in_by"] = serde_json::to_value(&a.taken_in_by)?;
                        doc["pull_requests"] = serde_json::to_value(&a.pull_requests)?;
                    }
                    writeln!(out, "{}", crate::json::pretty(&doc)?)?;
                } else {
                    let pusher = pushers.pusher(&target)?;
                    let room = s.room(host.reserved())?;
                    let names = status_names(&status, &shown);
                    let testing = progress::lines(&s, &target, None, clock.now(), Some(&names))?;
                    write_status(
                        &status,
                        pusher.as_ref(),
                        &testing,
                        &shown,
                        &names,
                        Some(&room),
                        out,
                    )?;
                    let earlier =
                        (status.submissions.len() + status.finished).saturating_sub(shown.len());
                    if shown.is_empty() {
                        let copies = copies_of(&s, host, Some(&target))?;
                        let (text, _) =
                            words::found_none("nothing in the queue", &copies, Vec::new());
                        writeln!(out, "{text}")?;
                    }
                    if earlier > 0 {
                        writeln!(
                            out,
                            "{earlier} no longer in the queue: sluice status {target} --all"
                        )?;
                    }
                    if let Some(after) = &status.after_merge {
                        check::write_after_merge(after, out)?;
                    }
                    if let Some(a) = &across {
                        writeln!(out, "{}", a.heading(&target))?;
                        for row in &a.pull_requests {
                            writeln!(out, "  {}", a.line(row))?;
                        }
                    }
                    write_owed(&owed, out)?;
                }
                Ok(0)
            }
        },
        // A watch follows `sluice host` on a subscription of its folder.
        Command::Overview { watch: true, .. } => {
            let folder = std::env::current_dir()?;
            subscriber::watch(host.host_process(), Some(&here), folder, clock, pause, out)
        }
        Command::Overview { json, .. } => overview::run(&s, host, clock, pulls, json, out),
        Command::Amend {
            id,
            after,
            priority,
            by,
            json,
            mut branch,
        } => {
            if let Some(why) = priority.and_then(|p| priority_refused("amend", p)) {
                writeln!(out, "{why}")?;
                return Ok(USAGE);
            }
            let amend = |b: Option<&str>| match b {
                Some(b) => s.amend_on(b, id, &requester(&by), after.clone(), priority),
                None => s.amend(id, &requester(&by), after.clone(), priority),
            };
            // A number more than one branch holds, asked in the worktree that
            // made one of them, amends that one
            // (`a-number-two-branches-hold-names-neither-alone`).
            let amended = match (amend(branch.as_deref())?, &branch) {
                (Err(AmendRefusal::Several(several)), None) => {
                    match submitted_here(&s, &cli.worktree, id, &several)? {
                        Some(b) => {
                            let amended = amend(Some(&b))?;
                            branch = Some(b);
                            amended
                        }
                        None => Err(AmendRefusal::Several(several)),
                    }
                }
                (amended, _) => amended,
            };
            let amended = match amended {
                Err(AmendRefusal::NotYours) => {
                    let own = named_there(&s, seams, clock, pulls, &cli.worktree, &by, id, &branch);
                    match own? {
                        Some((b, own)) => s.amend_on(&b, id, &own, after.clone(), priority)?,
                        None => Err(AmendRefusal::NotYours),
                    }
                }
                amended => amended,
            };
            match amended {
                Ok(()) if json => {
                    serve();
                    // Another branch may take the number between the amend
                    // and this read, which then finds none. What was asked
                    // stands once the branch's lead answers it.
                    let doc = match state(&s, id, branch.as_deref())? {
                        Some(sub) => serde_json::json!({
                            "id": id,
                            "after": after.clone().unwrap_or(sub.after),
                            "priority": priority.unwrap_or(sub.priority),
                        }),
                        None => serde_json::json!({ "id": id }),
                    };
                    writeln!(out, "{}", crate::json::line(&doc))?;
                    Ok(0)
                }
                Ok(()) => {
                    serve();
                    writeln!(out, "amended #{id}")?;
                    Ok(0)
                }
                Err(AmendRefusal::NoSuchSubmission(unread)) if !unread.is_empty() => {
                    unfound(id, &unread, json, out)
                }
                Err(AmendRefusal::Several(several)) => {
                    refuse_several(id, "sluice amend", &several, json, 2, out)
                }
                Err(r) => {
                    let (why, next) = match r {
                        AmendRefusal::NoSuchSubmission(_) | AmendRefusal::Several(_) => {
                            no_submission(id, branch.as_deref())
                        }
                        AmendRefusal::NotYours => (
                            format!(
                                "#{id} is not {by}'s to change: {}",
                                owner(&s, id, branch.as_deref())?
                            ),
                            owner_next(
                                &s,
                                id,
                                branch.as_deref(),
                                &asked("sluice amend", id, branch.as_deref()),
                            )?,
                        ),
                        AmendRefusal::UnderTest => {
                            let status = asked("sluice status", id, branch.as_deref());
                            let withdraw = asked("sluice withdraw", id, branch.as_deref());
                            (
                                format!(
                                "#{id} is under test; its order is fixed: {status} follows it, \
                                 or {withdraw} takes it out"
                            ),
                                vec![status, withdraw],
                            )
                        }
                        AmendRefusal::NotQueued(st) => {
                            let status = asked("sluice status", id, branch.as_deref());
                            (
                                format!("#{id} is {}, past changing: {status}", st.word()),
                                vec![status],
                            )
                        }
                        AmendRefusal::UnknownAfter(ids) => {
                            let queue = match state(&s, id, branch.as_deref())? {
                                Some(sub) => format!("sluice status {}", sub.branch),
                                None => "sluice overview".into(),
                            };
                            let text = format!(
                                "--after names no queued submission: {}; {queue} lists the queue",
                                hashes(&ids, None, &mut BTreeSet::new())
                            );
                            (text, vec![queue])
                        }
                    };
                    told::tell(out, json, Kind::Refused, &format!("refused: {why}"), &next)?;
                    Ok(2)
                }
            }
        }
        Command::Withdraw {
            id,
            by,
            json,
            mut branch,
        } => {
            let withdraw = |b: Option<&str>| match b {
                Some(b) => s.withdraw_on(b, id, &requester(&by)),
                None => s.withdraw(id, &requester(&by)),
            };
            // A number more than one branch holds, asked in the worktree that
            // made one of them, withdraws that one
            // (`a-number-two-branches-hold-names-neither-alone`).
            let withdrew = match (withdraw(branch.as_deref())?, &branch) {
                (Err(WithdrawRefusal::Several(several)), None) => {
                    match submitted_here(&s, &cli.worktree, id, &several)? {
                        Some(b) => {
                            let withdrew = withdraw(Some(&b))?;
                            branch = Some(b);
                            withdrew
                        }
                        None => Err(WithdrawRefusal::Several(several)),
                    }
                }
                (withdrew, _) => withdrew,
            };
            let withdrew = match withdrew {
                Err(WithdrawRefusal::NotYours) => {
                    let own = named_there(&s, seams, clock, pulls, &cli.worktree, &by, id, &branch);
                    match own? {
                        Some((b, own)) => s.withdraw_on(&b, id, &own)?,
                        None => Err(WithdrawRefusal::NotYours),
                    }
                }
                withdrew => withdrew,
            };
            match withdrew {
                Ok(withdrew) => {
                    serve();
                    let (state, beside) = match &withdrew {
                        Withdrew::Now => (State::Withdrawn, None),
                        Withdrew::Already => (State::Withdrawn, Some("already")),
                        Withdrew::Asked { state, .. } => (*state, Some("asked")),
                    };
                    if json {
                        let mut doc = serde_json::json!({ "id": id, "state": state.word() });
                        if let Some(beside) = beside {
                            doc[beside] = true.into();
                        }
                        writeln!(out, "{}", crate::json::line(&doc))?;
                        return Ok(0);
                    }
                    match withdrew {
                        Withdrew::Already => writeln!(out, "#{id} was already withdrawn")?,
                        Withdrew::Now => writeln!(out, "withdrew #{id}")?,
                        Withdrew::Asked {
                            branch: of,
                            state,
                            lead,
                        } => {
                            let why = words::asked_out(id, &of, state, lead.as_deref());
                            let wait = asked("sluice wait", id, branch.as_deref());
                            writeln!(out, "{why}\n{wait}")?;
                        }
                    }
                    Ok(0)
                }
                Err(WithdrawRefusal::NoSuchSubmission(unread)) if !unread.is_empty() => {
                    unfound(id, &unread, json, out)
                }
                Err(WithdrawRefusal::Several(several)) => {
                    refuse_several(id, "sluice withdraw", &several, json, 2, out)
                }
                Err(r) => {
                    let (why, next) = match r {
                        WithdrawRefusal::NoSuchSubmission(_) | WithdrawRefusal::Several(_) => {
                            no_submission(id, branch.as_deref())
                        }
                        WithdrawRefusal::NotYours => (
                            format!(
                                "#{id} is not {by}'s to withdraw: {}",
                                owner(&s, id, branch.as_deref())?
                            ),
                            owner_next(
                                &s,
                                id,
                                branch.as_deref(),
                                &asked("sluice withdraw", id, branch.as_deref()),
                            )?,
                        ),
                        WithdrawRefusal::Final(st) => {
                            let status = asked("sluice status", id, branch.as_deref());
                            (
                                format!(
                                    "#{id} is {}, out of the queue already: {status}",
                                    st.word()
                                ),
                                vec![status],
                            )
                        }
                    };
                    told::tell(out, json, Kind::Refused, &format!("refused: {why}"), &next)?;
                    Ok(2)
                }
            }
        }
        Command::Exec {
            branch,
            command,
            worktree,
            json,
            release,
            carried,
        } => exec::Exec {
            branch,
            worktree,
            command,
            json,
            release,
            host,
            pushers,
            clock,
            pause,
        }
        .run(&s, carried.map(|c| *c), out),
        Command::Equip { branch, at, json } => equip::Equip {
            branch,
            at,
            json,
            host,
            pushers,
        }
        .run(&s, out),
        Command::Costs { branch, json } => costs::Costs {
            branch,
            json,
            host,
            pushers,
        }
        .run(&s, &here, out),
        Command::Preview {
            branch,
            revision,
            drive,
            wait,
            json,
        } => preview::Ask {
            branch,
            revision,
            drive,
            asked: None,
            wait,
            json,
            host,
            clock,
            pause,
        }
        .run(&s, out),
        Command::Previews { json } => preview::list(&s, host, json, out),
        Command::Check {
            revision,
            checks,
            branch,
            wait,
            timeout,
            status,
            again,
            json,
        } => {
            if checks.is_empty() {
                return check::unnamed(out);
            }
            let ask = host_process::protocol::CheckAsk {
                revision,
                checks,
                branch,
                wait,
                json,
                again,
            };
            if status {
                return check::status(&s, host, &ask, out);
            }
            let deadline = deadline(clock, timeout);
            let asked = match check::read(&s, host, &ask)? {
                Ok(asked) => asked,
                Err(refused) => return refused.say(json, out),
            };
            if !wait {
                let code = check::write(&s, &asked, &ask, out)?;
                serve();
                return Ok(code);
            }
            let answer = s.ask_checks(&asked)?;
            let asked = answer.asked();
            serve();
            let waits = check::Waits {
                deadline,
                clock,
                pause,
            };
            let mut step = || s.answer(&asked);
            check::follow(&ask, answer, &waits, &mut step, &mut telemetry::say, out)
        }
        Command::Release {
            name: Some(name),
            accept_failure,
            json,
            ..
        } if name.starts_with(CHECKOUT) => {
            let code = release_checkout(&s, &name, accept_failure, json, out);
            serve();
            code
        }
        Command::Release {
            name: Some(name),
            accept_failure,
            json,
            ..
        } => {
            let code = preview::release(&s, host, &name, accept_failure, json, out);
            serve();
            code
        }
        Command::Release {
            name: None,
            worktree,
            accept_failure,
            json,
        } => {
            let released = exec::release(&s, host, &worktree, accept_failure, json, out)?;
            // Only a release that freed something can move a queue, so one
            // that freed nothing, or failed, tells no host process and starts
            // none, and a release with nothing to free makes nothing
            // (`a-worktrees-release-that-frees-nothing-writes-nothing-and-starts-no-host-process`).
            if released.released {
                serve();
            }
            if json {
                let mut doc = serde_json::json!({
                    "worktree": released.worktree,
                    "released": released.released,
                });
                if accept_failure {
                    doc["accepted"] = released.accepted.into();
                }
                if let Some(f) = &released.failed {
                    doc["failed"] = f.clone().into();
                }
                writeln!(out, "{}", crate::json::line(&doc))?;
            }
            Ok(if released.failed.is_some() {
                FAILED
            } else {
                LANDED
            })
        }
        Command::Supervise { dir } => {
            runs::supervise(&dir)?;
            Ok(0)
        }
        Command::Host { stop: true } => {
            host_process::client::Client::host()?.stop()?;
            Ok(0)
        }
        Command::Host { stop: false } => {
            host_process::run(telemetry::Choices::default(), Default::default())
        }
        Command::Daemon => host_process::daemon(telemetry::Choices::default(), Default::default()),
        // main answers each before any repository is read.
        Command::HandOver | Command::Drain { .. } | Command::Undrain { .. } => Ok(0),
        Command::Protect { remove, json, .. } => {
            let dir = caller::folder()?;
            if remove {
                let removed = protect::remove(&dir)?;
                if json {
                    writeln!(
                        out,
                        "{}",
                        crate::json::line(
                            &serde_json::json!({ "protection": "removed", "changed": removed })
                        )
                    )?;
                } else {
                    writeln!(out, "branch protection removed")?;
                }
            } else {
                let program = std::fs::canonicalize(std::env::current_exe()?)?;
                let installed = protect::install(&dir, &protect::Service::here(&program)?)?;
                // The hook guards the branch; a worktree holding it is
                // only said, never moved
                // (`a-worktree-on-a-branch-sluice-lands-on-is-reported-and-never-moved`).
                let held = s.held();
                if json {
                    let held = match held {
                        Ok(held) => held,
                        Err(e) => {
                            telemetry::warn(&format!(
                                "warning: the worktrees could not be read: {e:#}"
                            ));
                            Vec::new()
                        }
                    };
                    let held: Vec<serde_json::Value> = held
                        .iter()
                        .map(|h| serde_json::json!({ "worktree": h.worktree, "branch": h.branch }))
                        .collect();
                    writeln!(
                        out,
                        "{}",
                        crate::json::line(&serde_json::json!({
                            "protection": "installed", "changed": installed, "held": held,
                        }))
                    )?;
                    return Ok(0);
                }
                writeln!(out, "branch protection installed")?;
                match held {
                    Ok(held) => write_held(&held, out)?,
                    Err(e) => writeln!(out, "warning: the worktrees could not be read: {e:#}")?,
                }
            }
            Ok(0)
        }
        Command::Branch { command } => {
            // A branch made, accepted, moved or removed changes what the host
            // process reads of the repository.
            let changes = matches!(
                command,
                BranchCommand::Create { .. }
                    | BranchCommand::Accept { .. }
                    | BranchCommand::Delete { .. }
                    | BranchCommand::SetAside { .. }
                    | BranchCommand::Lead { from: Some(_), .. }
            );
            let code = branch::run(&s, command, out)?;
            if changes && code == 0 {
                serve();
            }
            Ok(code)
        }
        Command::Pool {
            command: PoolCommand::Check { branch },
        } => pool::check(&s, host.aws()?.as_deref(), &branch, out),
        Command::Forge {
            command: ForgeCommand::Check { branch, json },
        } => profiles::forge_check(
            &caller::folder()?,
            branch.as_deref(),
            json,
            out,
            std::sync::Arc::new(retry::Policy::command()),
            &host.programs()?,
        ),
        Command::Credential { operation } => {
            identity::helper(&operation, &mut std::io::stdin().lock(), out)?;
            Ok(0)
        }
        Command::MarkEarlier { remotes } => {
            earlier::mark(&caller::folder()?, &remotes, &host.programs()?, out)
        }
        // The hook binds no repository: it asks `sluice host`
        // (`the-git-hook-asks-sluice-host`).
        Command::Hook { name, .. } => anyhow::bail!("sluice's {name} hook binds no repository"),
        // The guard binds no repository: it asks `sluice host`
        // (`the-guards-judgment-runs-in-sluice-host`).
        Command::Guard => anyhow::bail!("sluice guard binds no repository"),
        // A refresh binds no repository: sluice host, the one fetcher of
        // each repository on the host, makes it
        // (`sluice-host-alone-fetches-and-only-when-an-act-asks@8b34f363a28c`).
        Command::Refresh { .. } => anyhow::bail!("sluice refresh binds no repository"),
    }
}

/// A submit's, a preview's or an outcomes' `--drive`, held to a drive's
/// form as weir's store holds it, so sluice and the store agree on it;
/// refused with weir's words, which name the drive, before anything is
/// read. After weir's form, it refuses `host` in weir's words too, naming
/// `sluice_host`, since that is sluice's store of the host and each store
/// id names one object
/// (`a-store-of-a-drive-is-named-by-its-store-and-its-drive@6595f01b25ab`).
fn drive_id(drive: &str) -> std::result::Result<String, String> {
    let id = weir_resident::store::DriveId::new(drive).map_err(|refused| refused.to_string())?;
    if id.as_str() == sluice_store::drive::HOST {
        return Err(format!(
            "the drive `{}` is not a drive's id: `{}_{}` is sluice's store of the host, \
             which belongs to no drive",
            sluice_store::drive::HOST,
            sluice_store::drive::STORE,
            sluice_store::drive::HOST,
        ));
    }
    Ok(id.as_str().to_owned())
}

/// A commit by its id, whole or shortened as git shortens one. A name such as
/// `HEAD` says nothing of which commit its caller saw, so it is none.
fn commit_id(given: &str) -> std::result::Result<String, String> {
    match (4..=64).contains(&given.len()) && given.bytes().all(|b| b.is_ascii_hexdigit()) {
        true => Ok(given.to_ascii_lowercase()),
        false => Err("give a commit by its id, four characters of it or more".into()),
    }
}

/// `sluice submit`, as `sluice host` makes it: the submission written, its
/// pull request opened where its branch takes them, and what it says; then,
/// for a waiting submit, the wait it follows, which its command follows.
/// With `check`, the forecast, which writes nothing.
pub fn submit_command(
    here: &host_process::Here<'_, '_>,
    pushers: &dyn Pushers,
    ask: host_process::protocol::SubmitAsk,
    check: bool,
    trace: Option<String>,
    out: &mut dyn Write,
) -> Result<Submitted> {
    let (s, host, pulls, clock) = (here.s, here.host, here.pulls, here.clock);
    let host_process::protocol::SubmitAsk {
        branch,
        after,
        priority,
        no_wait,
        subject,
        drive,
        head,
        match_head_commit: expects,
        status,
        worktree,
        json,
        confirm,
        confirm_landing,
        launch,
    } = ask;
    let confirms = Confirms::of(confirm, confirm_landing);
    if let Some(why) = priority_refused("submit", priority) {
        writeln!(out, "{why}")?;
        return Ok(Submitted::Done(USAGE));
    }
    let launch = match launch.map(host_process::protocol::LaunchAsk::read) {
        Some(Err(why)) => {
            writeln!(out, "sluice submit: {why}")?;
            return Ok(Submitted::Done(USAGE));
        }
        Some(Ok(_)) if worktree.len() > 1 => {
            writeln!(
                out,
                "sluice submit: a launch names one submission; give one worktree with it"
            )?;
            return Ok(Submitted::Done(USAGE));
        }
        launch => launch.transpose().unwrap_or_default(),
    };
    // A submit by name reads no worktree, and has no last submission of
    // one to report (`a-submission-by-name-is-the-branchs-own-work`).
    if head.is_some() && !check {
        let why = if !worktree.is_empty() {
            Some(
                "--head names what is submitted, from anywhere in the repository; give no \
                 --worktree with it",
            )
        } else if status {
            Some(
                "--status reads a worktree's last submission; a branch's are in sluice status \
                 <target> --all",
            )
        } else if subject.len() > 1 {
            Some("--head submits one branch; give one --subject with it, or none")
        } else {
            None
        };
        if let Some(why) = why {
            writeln!(out, "sluice submit: {why}")?;
            return Ok(Submitted::Done(USAGE));
        }
    }
    let worktree = if worktree.is_empty() {
        vec![".".to_string()]
    } else {
        worktree
    };
    // Several worktrees are one act, which neither forecasts nor reports
    // one worktree's last submission.
    if worktree.len() > 1 && (check || status) {
        let flag = if check { "--check" } else { "--status" };
        writeln!(
            out,
            "sluice submit: {flag} takes one worktree; give --worktree once with it"
        )?;
        return Ok(Submitted::Done(USAGE));
    }
    // A subject is one line; a group gives one per worktree, in their
    // order, or none.
    let why = if subject.iter().any(|s| s.trim().is_empty()) {
        Some("--subject is empty; a subject is one line saying what lands".to_string())
    } else if subject.iter().any(|s| s.contains(['\n', '\r'])) {
        Some("a subject is one line; --subject holds a line break".to_string())
    } else if !subject.is_empty() && subject.len() != worktree.len() {
        let given = |n: usize, what: &str| format!("{n} {what}{}", if n == 1 { "" } else { "s" });
        Some(format!(
            "{} for {}; give one --subject per --worktree, in their order, or none",
            given(subject.len(), "subject"),
            given(worktree.len(), "worktree")
        ))
    } else if let Some(why) = expects.iter().find_map(|c| commit_id(c).err()) {
        Some(format!("--match-head-commit: {why}"))
    } else if !expects.is_empty() && expects.len() != worktree.len() {
        Some(format!(
            "--match-head-commit is given {} times for {} heads; give it once for each, in their \
             order, or not at all",
            expects.len(),
            worktree.len()
        ))
    } else {
        None
    };
    if let Some(why) = why {
        writeln!(out, "sluice submit: {why}")?;
        return Ok(Submitted::Done(USAGE));
    }
    // A branch that takes pull requests on records each host keeps is
    // refused, before anything is pushed or opened
    // (`a-branch-in-each-hosts-own-files-takes-no-pull-requests`).
    if let Err(e) = takes_pulls(s, &branch) {
        if let Some(refused) = no_intake(&e) {
            let text = format!("refused: {refused}");
            told::tell(out, json, Kind::Refused, &text, &[])?;
            return Ok(Submitted::Done(CONFLICT));
        }
    }
    if worktree.len() > 1 {
        let req = GroupRequest {
            branch,
            heads: worktree.into_iter().map(SubmitHead::Worktree).collect(),
            after,
            priority,
            subjects: subject,
            trace,
            drive,
            launch: None,
            expects,
        };
        if takes_pulls(s, &req.branch)? {
            return submit_pull_group(s, host, pulls, clock, req, no_wait, json, out);
        }
        return submit_group(s, host, pushers, pulls, clock, req, no_wait, json, out);
    }
    let worktree = worktree.into_iter().next().unwrap_or_else(|| ".".into());
    let subject = subject.into_iter().next();
    let expects = expects.into_iter().next();
    if check {
        let code = forecast(
            here,
            pushers,
            &worktree,
            head.as_deref(),
            &branch,
            &after,
            json,
            out,
        )?;
        return Ok(Submitted::Done(code));
    }
    // A branch sluice lands on, submitted by name; to a branch that takes
    // pull requests, by the request from it.
    if let Some(named) = head {
        if takes_pulls(s, &branch)? {
            let mode = PullMode::Open {
                no_wait,
                subject: subject.as_deref(),
                priority,
                expects: expects.as_deref(),
            };
            let named = SubmitHead::Branch(named);
            return submit_pull(
                s, host, pulls, clock, &named, &branch, mode, json, confirms, out,
            );
        }
        return submit(
            s,
            host,
            pushers,
            pulls,
            clock,
            SubmitRequest {
                head: SubmitHead::Branch(named),
                branch,
                after,
                priority,
                subject,
                trace,
                drive,
            },
            launch,
            expects,
            no_wait,
            json,
            confirms,
            out,
        );
    }
    // `--status` of the commit that a submit would send, or the refusal that
    // the submit would get.
    if let (true, Some(given)) = (status, &expects) {
        let session = s.seams().driver.session(&worktree)?;
        let sends = s.submitted_head(&session)?.head;
        let at = SubmitHead::Worktree(worktree.clone());
        if let Some(other) = s.other_head(&at, given, &sends)? {
            let r = SubmitRefusal::OtherHead(other);
            let text = refusal(&r, &worktree, &head_name(s, &at), &branch, pushers)?;
            tell_refusal(out, json, &r, &text, &branch)?;
            return Ok(Submitted::Done(CONFLICT));
        }
    }
    if takes_pulls(s, &branch)? {
        let mode = if status {
            PullMode::Status
        } else {
            PullMode::Open {
                no_wait,
                subject: subject.as_deref(),
                priority,
                expects: expects.as_deref(),
            }
        };
        let worktree = SubmitHead::Worktree(worktree);
        return submit_pull(
            s, host, pulls, clock, &worktree, &branch, mode, json, confirms, out,
        );
    }
    if status {
        return Ok(Submitted::Done(submitted(
            s, host, clock, &worktree, &branch, json, out,
        )?));
    }
    submit(
        s,
        host,
        pushers,
        pulls,
        clock,
        SubmitRequest {
            head: SubmitHead::Worktree(worktree),
            branch,
            after,
            priority,
            subject,
            trace,
            drive,
        },
        launch,
        expects,
        no_wait,
        json,
        confirms,
        out,
    )
}

/// A branch whose landing the forge refused, held with the forge's words,
/// and the ways out
/// (`a-landing-the-forge-refused-is-held-with-its-words-for-its-submitters`).
pub(crate) fn refused_landing_line(
    branch: &str,
    ids: &[u64],
    refused: &sluice_core::records::LandingRefused,
) -> String {
    let ids: Vec<String> = ids.iter().map(|i| format!("#{i}")).collect();
    format!(
        "held: the forge refused the landing of {} on {branch} at {}: {}; withdraw one of \
         them or submit again from its place; each round pushes it again",
        ids.join(", "),
        refused.at,
        refused.words
    )
}

/// An event that the store refused, as a status says it.
fn store_refused_line(refused: &sluice_seams::StoreRefused) -> String {
    format!(
        "the store refuses the event {} since {}: {}; it is tried again later",
        refused.event, refused.tries.since, refused.words
    )
}

/// The pushes of a landing that had no answer, as a status says them.
fn unanswered_line(pushes: &sluice_seams::Tries) -> String {
    let (times, since) = (pushes.times, &pushes.since);
    format!("the last {times} pushes of the landing had no answer, since {since}; the next waits")
}

/// A decision that waits for the store's order, as a status says it.
pub(crate) fn waits_line(waits: &sluice_seams::Waits) -> String {
    format!("{} waits for the cloud since {}", waits.what, waits.since)
}

/// A branch held because the revision it is read at lacks its last
/// landing, with both revisions and the two ways out
/// (`a-round-forms-nothing-on-a-revision-that-lacks-the-last-landing`).
pub(crate) fn held_line(branch: &str, hold: &BranchHold) -> String {
    let (read, lacks) = (hold.read.short(), hold.lacks.short());
    format!(
        "held: {branch} reads {read}, which lacks the landing {lacks}; \
         put the landing back on {branch}, or run sluice branch accept {branch} {read}"
    )
}

/// Say `branch`'s hold once: when it begins, and again for another
/// revision read lacking the landing. `said` is what was said last.
fn tell_hold(
    out: &mut dyn Write,
    branch: &str,
    hold: Option<&BranchHold>,
    said: &mut Option<(Rev, Rev)>,
) -> Result<()> {
    let now = hold.map(|h| (h.read.clone(), h.lacks.clone()));
    if now != *said {
        if let Some(h) = hold {
            writeln!(out, "{}", held_line(branch, h))?;
        }
        *said = now;
    }
    Ok(())
}

/// Say each of `faults`, the queue's faults that the submission a wait
/// follows waits for, once: when they begin, and again once one of them,
/// its step, its words or its next try changes. `said` holds them as last
/// said; more runs of a fault alone say nothing, nor does a wait that is
/// over, whose try is under way.
fn tell_faults(
    out: &mut dyn Write,
    branch: &str,
    faults: Vec<StartFailureView>,
    said: &mut Vec<StartFailureView>,
) -> Result<()> {
    let same = |now: &StartFailureView, before: &StartFailureView| {
        let next_at = now.next_at.clone().or_else(|| before.next_at.clone());
        let now = StartFailureView {
            next_at,
            runs: before.runs,
            ..now.clone()
        };
        now == *before
    };
    if faults.len() != said.len() || !faults.iter().zip(&*said).all(|(f, s)| same(f, s)) {
        for fault in &faults {
            writeln!(out, "{}", words::start_failed(branch, fault))?;
        }
    }
    *said = faults;
    Ok(())
}

/// The queue's faults that `sub` waits for, as its branch's view gives
/// them. They decide nothing, so a read that fails gives none.
fn faults_of(s: &Sluice<'_>, sub: &Submission) -> Vec<StartFailureView> {
    let view = s.branch_view_of(&sub.branch).ok();
    view.map(|v| v.faults_of(sub.id)).unwrap_or_default()
}

/// `doc`, a submission's document, with the queue's faults that it waits
/// for under `start_failures`, where there are any.
fn with_faults(doc: &mut serde_json::Value, faults: &[StartFailureView]) {
    if !faults.is_empty() {
        doc["start_failures"] = serde_json::json!(faults);
    }
}

/// Say that `sluice run` passed `branch` by, its status read or round
/// failing with `words`, once while those words stand: when it begins,
/// and again for other words. `said` holds the words each branch was last
/// passed by with; a branch that reads leaves it, so a refusal after a
/// pass that read it is said again. One branch passed by stops no other
/// (`a-branch-that-cannot-be-read-is-refused-alone`).
fn tell_passed(
    out: &mut dyn Write,
    branch: &str,
    words: &str,
    said: &mut BTreeMap<String, String>,
) -> Result<()> {
    if said.get(branch).map(String::as_str) != Some(words) {
        writeln!(out, "{branch} could not be read, passed by: {words}")?;
        said.insert(branch.to_string(), words.to_string());
    }
    Ok(())
}

/// The hold as `--json` carries it.
pub(crate) fn held_json(hold: &BranchHold) -> serde_json::Value {
    serde_json::json!({ "read": hold.read, "lacks": hold.lacks, "since": hold.since })
}

/// Each submission's name as a view's lines show it, by its number: its
/// subject, or the branch it was submitted from, on one line
/// (`an-entry-is-shown-by-its-number-and-its-subject`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Names(BTreeMap<u64, String>);

impl Names {
    /// Each of `subs` by its own name.
    pub fn of<'a>(subs: impl IntoIterator<Item = &'a Submission>) -> Names {
        let mut names = Names::default();
        for s in subs {
            names.insert(s.id, s.name());
        }
        names
    }

    /// Names `id` by `name`, as a line shows it; a name that shows as
    /// nothing leaves `id` to its number.
    pub fn insert(&mut self, id: u64, name: &str) {
        let shown = sluice_core::text::shown(name);
        if !shown.is_empty() {
            self.0.insert(id, shown);
        }
    }

    pub fn get(&self, id: u64) -> Option<&str> {
        self.0.get(&id).map(String::as_str)
    }
}

/// Each of `ids` as one line names it: `#12 Batch review cards` the
/// first time the line shows it, where `names` has a name for it, and
/// `#12` after, or with no name; `said` holds what the line has named.
pub(crate) fn named(ids: &[u64], names: Option<&Names>, said: &mut BTreeSet<u64>) -> Vec<String> {
    ids.iter()
        .map(|&id| match names.and_then(|n| n.get(id)) {
            Some(name) if said.insert(id) => format!("#{id} {name}"),
            _ => format!("#{id}"),
        })
        .collect()
}

/// `#12 Batch review cards, #13 unit/forecast`, or `#12, #13` with no
/// `names`.
pub(crate) fn hashes(ids: &[u64], names: Option<&Names>, said: &mut BTreeSet<u64>) -> String {
    named(ids, names, said).join(", ")
}

/// `bolt/x + #12 Batch review cards + #13 unit/forecast`, or `bolt/x + #12
/// + #13` with no `names`.
fn combination(
    branch: &str,
    ids: &[u64],
    names: Option<&Names>,
    said: &mut BTreeSet<u64>,
) -> String {
    let mut s = branch.to_string();
    for n in named(ids, names, said) {
        s.push_str(&format!(" + {n}"));
    }
    s
}

/// A branch's revision could not be read: on its remote, when its policy
/// names one, which is where it must be made.
pub(crate) fn no_branch(branch: &str, pushers: &dyn Pushers) -> Result<String> {
    Ok(match pushers.pusher(branch)? {
        Some(p) => format!(
            "refused: {branch} is not on {r}; make it with sluice branch create {branch} --from main",
            r = p.remote
        ),
        None => format!("refused: no branch {branch}"),
    })
}

/// The branch the driver reads for `worktree`, by which a way on names
/// the agent working there; the worktree as given when it reads none.
fn worktree_name(s: &Sluice<'_>, worktree: &str) -> String {
    match s.seams().driver.session(worktree) {
        Ok(x) if !x.from.worktree.is_empty() => x.from.worktree,
        _ => worktree.to_string(),
    }
}

/// What a refusal names `head` by: a place as [`worktree_name`] names
/// it; a branch named as it was given, since no worktree is read for it.
fn head_name(s: &Sluice<'_>, head: &SubmitHead) -> String {
    match head {
        SubmitHead::Worktree(w) => worktree_name(s, w),
        SubmitHead::Branch(b) => b.clone(),
    }
}

/// `named` is `worktree` as [`worktree_name`] names it.
fn refusal(
    r: &SubmitRefusal,
    worktree: &str,
    named: &str,
    branch: &str,
    pushers: &dyn Pushers,
) -> Result<String> {
    Ok(match r {
        SubmitRefusal::Dirty(paths) => {
            let mut s = format!("refused: {worktree} holds changes beyond its commits:");
            for p in paths {
                s.push_str(&format!("\n  {p}"));
            }
            s.push_str(&format!(
                "\n{} commits or removes them and submits again",
                words::agent_in(named)
            ));
            s
        }
        SubmitRefusal::Workflows(files) => words::workflows_refusal(named, files),
        SubmitRefusal::Detached => {
            format!(
                "refused: {worktree} is detached: the agent working in it submits from a branch"
            )
        }
        SubmitRefusal::NoBranch => return no_branch(branch, pushers),
        SubmitRefusal::LongName => format!(
            "refused: the name of the branch {branch} has {} characters, and a branch that sluice \
             lands on has at most {}",
            branch.chars().count(),
            sluice_core::ops::BRANCH_NAME
        ),
        SubmitRefusal::Unfit(why) | SubmitRefusal::NeverApproved(why) => {
            format!("refused: {why}")
        }
        SubmitRefusal::NotManaged => {
            format!("refused: no [branches] table in .config/sluice.toml on {branch} names it")
        }
        SubmitRefusal::KeptMoving => {
            format!("refused: {branch} moved each time that it was read for this submit")
        }
        SubmitRefusal::UnknownAfter(ids) => {
            format!(
                "refused: --after names no submission to {branch}: {}",
                hashes(ids, None, &mut BTreeSet::new())
            )
        }
        SubmitRefusal::NoHead(from) => format!("refused: no branch {from} to submit"),
        SubmitRefusal::ToItself => format!("refused: {worktree} is not submitted to itself"),
        SubmitRefusal::NotLandedOn => format!(
            "refused: {worktree} is no branch sluice lands on: a branch of a worktree's own is \
             submitted from that worktree"
        ),
        SubmitRefusal::NamedTwice(earlier) if earlier == worktree => {
            format!("refused: {worktree} is named twice")
        }
        SubmitRefusal::NamedTwice(earlier) => {
            format!("refused: {worktree} is {earlier}'s worktree, named twice")
        }
        SubmitRefusal::OtherHead(other) => words::other_head_refusal(named, other),
        SubmitRefusal::LacksHead {
            held,
            missing,
            first,
        } => words::lacks_head_refusal(named, held, *missing, first),
        SubmitRefusal::KeptOut(kept) => words::kept_out_refusal(branch, named, kept),
        SubmitRefusal::Settings { refusals, behind } => {
            words::settings_refusal(branch, named, refusals, *behind)
        }
        SubmitRefusal::TakeOpen {
            branch: work,
            base,
            takes,
        } => words::take_open_refusal(work, base, takes),
        SubmitRefusal::Over { branch, base } => words::over_refusal(branch, base),
        SubmitRefusal::Led(holder) => format!(
            "refused: {host} leads {branch}, and its store does not sync with this one: submit \
             there, or move the lead here: sluice branch lead {branch} --from {host}",
            host = holder.host
        ),
    })
}

/// Say a refused submit's `text`, or with `json` its document, which holds
/// each thing the settings check refused under `settings`, each take under
/// test that it was refused for under `takes`, and a head that is not the
/// commit that the submit names under `heads`.
fn tell_refusal(
    out: &mut dyn Write,
    json: bool,
    r: &SubmitRefusal,
    text: &str,
    branch: &str,
) -> Result<()> {
    let next = refusal_next(r, branch);
    match r {
        SubmitRefusal::Settings { refusals, .. } if json => {
            let mut doc = told::document(Kind::Refused, text, &next);
            doc["error"]["settings"] = serde_json::json!(refusals);
            Ok(writeln!(out, "{}", crate::json::line(&doc))?)
        }
        SubmitRefusal::TakeOpen { takes, .. } if json => {
            let mut doc = told::document(Kind::Refused, text, &next);
            doc["error"]["takes"] = takes.iter().map(take_json).collect();
            Ok(writeln!(out, "{}", crate::json::line(&doc))?)
        }
        SubmitRefusal::OtherHead(other) if json => {
            let mut doc = told::document(Kind::Refused, text, &next);
            doc["error"]["heads"] = serde_json::json!([other_head_json(other)]);
            Ok(writeln!(out, "{}", crate::json::line(&doc))?)
        }
        _ => told::tell(out, json, Kind::Refused, text, &next),
    }
}

/// A head that is not the commit that its submit names, as the error document
/// gives it. No other refusal gives one, so a program reads from it that the
/// head moved.
fn other_head_json(other: &OtherHead) -> serde_json::Value {
    let expected = match &other.expected {
        Named::Commit(rev) => Some(rev),
        _ => None,
    };
    let mut doc = serde_json::json!({
        "given": other.given,
        "expected_revision": expected,
        "head_revision": other.head,
    });
    if let Some(id) = other.submission {
        doc["submission"] = id.into();
    }
    doc
}

/// A take under test as the error document gives it: its number, and its
/// state in the word that `sluice status` gives it. No other refusal gives
/// one, so a program reads from it that the same submit is taken later
/// (`a-branchs-submission-to-its-base-and-a-take-into-it-never-run-at-once@f166d61f3617`).
fn take_json(take: &sluice_core::takes::OpenTake) -> serde_json::Value {
    serde_json::json!({ "number": take.id, "state": take.state.word() })
}

/// The commands that move a refused submit on.
fn refusal_next(r: &SubmitRefusal, branch: &str) -> Vec<String> {
    match r {
        SubmitRefusal::Dirty(_)
        | SubmitRefusal::Settings { .. }
        | SubmitRefusal::LacksHead { .. } => {
            vec![format!("sluice submit {branch}")]
        }
        // With no commit in it: whoever read the new one names it.
        SubmitRefusal::OtherHead(other) => match (&other.expected, other.submission) {
            (_, Some(id)) => vec![wait_command(id, branch)],
            (Named::Commit(_), None) => vec![match &other.by_name {
                Some(name) => format!("sluice submit {branch} --head {name}"),
                None => format!("sluice submit {branch}"),
            }],
            _ => vec![],
        },
        SubmitRefusal::Workflows(_) => vec![],
        SubmitRefusal::Detached | SubmitRefusal::LongName | SubmitRefusal::Unfit(_) => vec![],
        SubmitRefusal::NoBranch => vec![
            format!("sluice branch create {branch} --from main"),
            "sluice overview".into(),
        ],
        SubmitRefusal::NotManaged => vec!["sluice overview".into()],
        SubmitRefusal::KeptMoving => vec![format!("sluice status {branch}")],
        SubmitRefusal::UnknownAfter(_) => vec![format!("sluice status {branch}")],
        SubmitRefusal::NoHead(_) => vec!["sluice overview".into()],
        SubmitRefusal::ToItself => vec![],
        SubmitRefusal::NotLandedOn => vec!["sluice overview".into()],
        SubmitRefusal::NamedTwice(_) => vec![],
        SubmitRefusal::KeptOut(_) | SubmitRefusal::NeverApproved(_) => {
            vec![format!("sluice status {branch}")]
        }
        SubmitRefusal::Led(holder) => {
            vec![format!(
                "sluice branch lead {branch} --from {}",
                holder.host
            )]
        }
        SubmitRefusal::Over { base, .. } => vec![words::new_branch(base)],
        // The newest take is decided last, and a wait on it follows any
        // take that replaces it.
        SubmitRefusal::TakeOpen {
            branch: work,
            takes,
            ..
        } => takes
            .last()
            .map(|t| format!("sluice wait {} --branch {work}", t.id))
            .into_iter()
            .chain([format!("sluice status {work}")])
            .collect(),
    }
}

/// `sluice submit --check`: formed on the branch and its
/// queue as the host's live reader last read them, asking the remote
/// nothing, where that reader keeps its tick and its read holds all the
/// forecast forms from. Otherwise the forecast forms on every branch as the
/// host holds it since the host process's reading, fetching nothing; where
/// the host lacks a branch it forms on, or its forecast left out a
/// submission whose head the host lacks, it asks a reading afresh once and
/// forms again. A branch that current reading still brings no revision of
/// is no branch, refused as one (exit 2); a branch lacking where the
/// reading was not current or a remote refused it is a read it could not
/// make, exit 3; a head still lacking is left out, and named.
#[allow(clippy::too_many_arguments)]
fn forecast(
    here: &host_process::Here<'_, '_>,
    pushers: &dyn Pushers,
    worktree: &str,
    from: Option<&str>,
    branch: &str,
    after: &[u64],
    json: bool,
    out: &mut dyn Write,
) -> Result<i32> {
    let s = here.s;
    // `sluice host` forms it on the branch and its records as it holds
    // them after its current reading, fetching nothing
    // (`reads-go-through-the-resident`).
    let formed = || -> Result<Result<Forecasted, SubmitRefusal>> {
        Ok(match from {
            Some(from) => s.forecast_branch(from, branch, after)?,
            None => s.forecast(worktree, branch, after)?,
        })
    };
    let first = formed();
    // A head left out may be on the remote, which a reading afresh brings.
    let again = match &first {
        Err(e) => e.downcast_ref::<sluice_core::Unheld>().is_some(),
        Ok(Ok(f)) => !f.left_out.is_empty(),
        Ok(Err(_)) => false,
    };
    let got = match first {
        _ if again => {
            let reading = host_process::ask::read(here, true);
            let whole = reading.is_some_and(|r| r.current && r.refused.is_none());
            match formed() {
                Err(e) => match e.downcast_ref::<sluice_core::Unheld>() {
                    // Once a reading is current, a branch the host holds no
                    // revision of, at its own ref or a remote's, is none.
                    Some(sluice_core::Unheld::Branch(name)) if whole => match name == branch {
                        true => Err(SubmitRefusal::NoBranch),
                        false => Err(SubmitRefusal::NoHead(name.clone())),
                    },
                    Some(unheld) => {
                        return Err(anyhow::anyhow!(
                            "could not read what a forecast of {branch} forms from: {unheld}"
                        ))
                    }
                    None => return Err(e),
                },
                got => got?,
            }
        }
        got => got?,
    };
    let f = match got {
        Ok(f) => f,
        Err(r) => {
            let text = match &r {
                SubmitRefusal::NoHead(from) => format!("refused: no branch {from} to forecast"),
                _ => refusal(&r, worktree, &worktree_name(s, worktree), branch, pushers)?,
            };
            told::tell(out, json, Kind::Refused, &text, &refusal_next(&r, branch))?;
            return Ok(CONFLICT);
        }
    };
    if json {
        writeln!(out, "{}", crate::json::line(&forecast_json(&f)))?;
    } else {
        writeln!(out, "{}", forecast_text(&f, branch))?;
    }
    Ok(match f.forecast {
        Forecast::Clear => LANDED,
        Forecast::Conflict { .. } => CONFLICT,
    })
}

/// A forecast as `submit --check --json` and `exec --json` print it: its
/// conflict, or null, what it was formed from, and each submission it
/// left out, with the host that holds its head.
pub(crate) fn forecast_json(f: &Forecasted) -> serde_json::Value {
    let conflict = match &f.forecast {
        Forecast::Clear => serde_json::Value::Null,
        Forecast::Conflict { paths, with } => serde_json::json!({ "paths": paths, "with": with }),
    };
    let left_out: Vec<_> = f
        .left_out
        .iter()
        .map(|l| serde_json::json!({ "id": l.id, "host": l.host }))
        .collect();
    serde_json::json!({
        "conflict": conflict,
        "head": f.head,
        "onto": f.onto,
        "ahead": f.ahead,
        "left_out": left_out,
    })
}

/// A forecast as a person reads it: whether it would conflict, then a line
/// for each submission it left out.
pub(crate) fn forecast_text(f: &Forecasted, branch: &str) -> String {
    let mut lines = vec![conflict_text(&f.forecast, branch)];
    lines.extend(
        f.left_out
            .iter()
            .map(|l| words::left_out(l.id, l.host.as_deref())),
    );
    lines.join("\n")
}

fn conflict_text(f: &Forecast, branch: &str) -> String {
    match f {
        Forecast::Clear => format!("no conflict with {branch} or anything queued"),
        Forecast::Conflict { paths, with } => {
            let w: Vec<String> = with
                .iter()
                .map(|c| format!("#{} ({}, {})", c.id, c.from.agent, c.from.worktree))
                .collect();
            let with = if w.is_empty() {
                branch.to_string()
            } else {
                w.join(", ")
            };
            format!("would conflict: {} with {with}", paths.join(", "))
        }
    }
}

/// `sluice submit` to a branch with no pull requests: the subject, where
/// given, names the work its landing commit lands
/// (`a-landing-writes-one-commit-per-entry-naming-its-work-and-its-verdict`).
#[allow(clippy::too_many_arguments)]
fn submit(
    s: &Sluice<'_>,
    host: &dyn exec::Host,
    pushers: &dyn Pushers,
    pulls: &dyn PullRequests,
    clock: &dyn Clock,
    req: SubmitRequest,
    launch: Option<sluice_core::ops::Launched>,
    expects: Option<String>,
    no_wait: bool,
    json: bool,
    confirms: Confirms,
    out: &mut dyn Write,
) -> Result<Submitted> {
    let accepted = match s.submit_launched(&req, launch, expects)? {
        Ok(a) => a,
        Err(r) => {
            let named = head_name(s, &req.head);
            let text = refusal(&r, req.head.name(), &named, &req.branch, pushers)?;
            tell_refusal(out, json, &r, &text, &req.branch)?;
            return Ok(Submitted::Done(CONFLICT));
        }
    };
    let id = accepted.id;
    let copy = accepted.copy.as_ref();
    // Its entry written, the host process is told of it, and started where
    // none answers; the submit then returns or waits as asked.
    host_process::ask::serve(&host_process::Here {
        s,
        host,
        pulls,
        clock,
    });
    if json && no_wait {
        // The command that follows it from any folder, whatever other
        // branch holds its number (`a-number-two-branches-hold-names-neither-alone`).
        let mut doc = serde_json::json!({
            "id": id,
            "submission_id": accepted.submission_id,
            "head_revision": accepted.head,
            "branch": req.branch,
            "ahead": accepted.ahead,
            "wait": wait_command(id, &req.branch),
        });
        // Only a submission taken without the runner asked which required
        // checks it keeps out of CI has any
        // (`a-submit-is-refused-while-its-gate-requires-a-check-the-runner-never-runs`).
        if !accepted.warnings.is_empty() {
            doc["warnings"] = serde_json::json!(accepted.warnings);
        }
        // A head submitted already is its live entry, given back
        // (`a-submit-at-its-live-entrys-head-gives-that-entry-back`).
        if accepted.already_submitted {
            doc["already_submitted"] = true.into();
        }
        writeln!(out, "{}", crate::json::line(&with_copy(doc, copy)?))?;
        return Ok(Submitted::Done(0));
    }
    if !json {
        let ahead = queued_ahead(&accepted.ahead, |i| format!("#{i}"));
        // A branch named is said by its name.
        let from = match &req.head {
            SubmitHead::Worktree(_) => String::new(),
            SubmitHead::Branch(b) => format!(" from {b}"),
        };
        let at = accepted.head.short();
        writeln!(
            out,
            "submission {id} to {}{from} · {ahead} · commit {at}",
            req.branch
        )?;
        if accepted.already_submitted {
            writeln!(out, "{}", ALREADY_SUBMITTED)?;
        }
        if let Some(copy) = copy {
            writeln!(out, "{}", copy_differs_line(copy))?;
        }
        for w in &accepted.warnings {
            writeln!(out, "warning: {w}")?;
        }
        if no_wait {
            writeln!(out, "{} follows it", wait_command(id, &req.branch))?;
        }
    }
    if no_wait {
        return Ok(Submitted::Done(0));
    }
    // The wait follows `sluice host`, which takes each of its steps. A
    // branch named is handed over to nothing
    // (`a-submission-by-name-is-the-branchs-own-work`).
    Ok(Submitted::Wait {
        ask: host_process::protocol::WaitAsk {
            target: id.to_string(),
            worktree: match &req.head {
                SubmitHead::Worktree(w) => Some(w.clone()),
                SubmitHead::Branch(_) => None,
            },
            json,
            confirm: confirms == Confirms::Every,
            confirm_landing: confirms == Confirms::Landing,
            own: Some(host_process::protocol::Followed {
                id,
                branch: req.branch.clone(),
            }),
            copy: copy.cloned(),
            ..Default::default()
        },
        queued: true,
    })
}

/// What a submit says of a head submitted already, whose live entry it
/// gives back (`a-submit-at-its-live-entrys-head-gives-that-entry-back`).
const ALREADY_SUBMITTED: &str =
    "this head was submitted already: this is its submission, and nothing new was queued";

/// What a submission was queued behind, as a submit says it, each named
/// by `name`.
fn queued_ahead(ahead: &[u64], name: impl Fn(u64) -> String) -> String {
    match ahead.len() {
        0 => "nothing queued ahead".to_string(),
        n => {
            let named: Vec<String> = ahead.iter().map(|i| name(*i)).collect();
            format!("{n} queued ahead ({})", named.join(", "))
        }
    }
}

/// `sluice submit` of several worktrees as one act: every head in the
/// order given, all queued or none
/// (`several-heads-submitted-as-one-act-are-taken-all-or-none`). Waiting,
/// it waits on each in that order, which runs the rounds that decide the
/// rest, then reports each one's outcome in order, and exits with the
/// first, in that order, that did not land. Under `--json`, one document
/// however it ends.
#[allow(clippy::too_many_arguments)]
fn submit_group(
    s: &Sluice<'_>,
    host: &dyn exec::Host,
    pushers: &dyn Pushers,
    pulls: &dyn PullRequests,
    clock: &dyn Clock,
    req: GroupRequest,
    no_wait: bool,
    json: bool,
    out: &mut dyn Write,
) -> Result<Submitted> {
    let branch = &req.branch;
    let accepted = match s.submit_group(&req)? {
        Ok(a) => a,
        Err(refused) => {
            return Ok(Submitted::Done(refused_group(
                s, &req, &refused, pushers, json, out,
            )?))
        }
    };
    let names = req.names();
    let items: Vec<(&String, Accepted)> = names.iter().zip(accepted).collect();
    // Every entry written, the host process is told of them.
    host_process::ask::serve(&host_process::Here {
        s,
        host,
        pulls,
        clock,
    });
    if json && no_wait {
        let submissions: Vec<serde_json::Value> = items
            .iter()
            .map(|(w, a)| {
                let mut doc = serde_json::json!({
                    "id": a.id,
                    "submission_id": a.submission_id,
                    "head_revision": a.head,
                    "worktree": w,
                    "ahead": a.ahead,
                    "wait": wait_command(a.id, branch),
                });
                // Only a submission taken without the runner asked which
                // required checks it keeps out of CI has any.
                if !a.warnings.is_empty() {
                    doc["warnings"] = serde_json::json!(a.warnings);
                }
                if a.already_submitted {
                    doc["already_submitted"] = true.into();
                }
                with_copy(doc, a.copy.as_ref())
            })
            .collect::<Result<_>>()?;
        writeln!(
            out,
            "{}",
            crate::json::line(&serde_json::json!({ "branch": branch, "submissions": submissions }))
        )?;
        return Ok(Submitted::Done(0));
    }
    if !json {
        for (w, a) in &items {
            let ahead = queued_ahead(&a.ahead, |i| format!("#{i}"));
            let at = a.head.short();
            writeln!(
                out,
                "submission {} to {branch} from {w} · {ahead} · commit {at}",
                a.id
            )?;
            if a.already_submitted {
                writeln!(out, "{}", ALREADY_SUBMITTED)?;
            }
            if let Some(copy) = &a.copy {
                writeln!(out, "{}", copy_differs_line(copy))?;
            }
            for warning in &a.warnings {
                writeln!(out, "warning: {warning}")?;
            }
            if no_wait {
                writeln!(out, "{} follows it", wait_command(a.id, branch))?;
            }
        }
    }
    if no_wait {
        return Ok(Submitted::Done(0));
    }
    // The wait on each in turn, whose steps `sluice host` takes.
    Ok(Submitted::Wait {
        ask: host_process::protocol::WaitAsk {
            target: branch.clone(),
            json,
            group: Some(host_process::protocol::GroupWait {
                branch: branch.clone(),
                items: items
                    .iter()
                    .map(|(w, a)| host_process::protocol::GroupItem {
                        id: a.id,
                        worktree: w.to_string(),
                        copy: a.copy.clone(),
                        following: None,
                    })
                    .collect(),
            }),
            ..Default::default()
        },
        queued: true,
    })
}

/// How the wait on an act of several worktrees ends, once each is decided,
/// or with `stopped` where it stopped before: each one's outcome in the
/// order given, the rest as they stand, and the exit the first's, in that
/// order, that did not land. Under `--json`, one document. Each ends with
/// what carried its work, where that was another.
fn group_end(
    s: &Sluice<'_>,
    waiting: &Waiting<'_>,
    group: &host_process::protocol::GroupWait,
    stopped: Option<i32>,
    out: &mut dyn Write,
) -> Result<i32> {
    let branch = &group.branch;
    let mut ended = Vec::new();
    for item in &group.items {
        let own = record(s, item.id, branch)?;
        let (sub, by) = match resolve(
            s,
            waiting,
            &own,
            item.following.as_ref(),
            &mut std::io::sink(),
        )? {
            Resolved::Decided(sub, by) => (sub, by),
            Resolved::Request(sub, _) => (sub, None),
            Resolved::Follow(read) => {
                let by = (read.id != own.id).then_some(CarriedBy::Entry(read));
                (own, by)
            }
        };
        ended.push((item, sub, by));
    }
    if waiting.json {
        let mut submissions = Vec::new();
        let view = s.branch_view_of(branch).ok();
        for (item, sub, by) in &ended {
            let mut record = with_carried(serde_json::to_value(sub)?, by.as_ref());
            // One that still waits names the faults it waits for.
            let follows = match by {
                Some(CarriedBy::Entry(e)) => e.id,
                _ => sub.id,
            };
            if let Some(v) = &view {
                with_faults(&mut record, &v.faults_of(follows));
            }
            record["worktree"] = serde_json::json!(item.worktree);
            submissions.push(with_copy(record, item.copy.as_ref())?);
        }
        let doc = serde_json::json!({ "branch": branch, "submissions": submissions });
        writeln!(out, "{}", crate::json::pretty(&doc)?)?;
    } else {
        for (item, sub, by) in &ended {
            writeln!(out, "submission {} from {}:", sub.id, item.worktree)?;
            if sub.state.is_out() || sub.state == State::Refused {
                report(
                    s,
                    sub,
                    branch,
                    &BTreeMap::new(),
                    by.as_ref(),
                    None,
                    None,
                    false,
                    out,
                )?;
            } else {
                writeln!(out, "still waiting: sluice wait {}", sub.id)?;
            }
        }
    }
    if let Some(code) = stopped {
        return Ok(code);
    }
    Ok(ended
        .iter()
        .map(|(_, sub, _)| exit_for(sub))
        .find(|c| *c != LANDED)
        .unwrap_or(LANDED))
}

/// A refused act: each refused worktree with why, said once each, and
/// nothing submitted.
fn refused_group(
    s: &Sluice<'_>,
    req: &GroupRequest,
    refused: &[(String, SubmitRefusal)],
    pushers: &dyn Pushers,
    json: bool,
    out: &mut dyn Write,
) -> Result<i32> {
    let branch = &req.branch;
    let again = group_again(req);
    let (mut texts, mut next, mut worktrees) = (Vec::new(), Vec::new(), Vec::new());
    // What the settings check refused, each with its worktree.
    let mut settings = Vec::new();
    // The takes under test that it was refused for, each with its worktree.
    let mut takes = Vec::new();
    // The heads that are not the commits that the act names, each with its
    // worktree.
    let mut heads = Vec::new();
    for (w, r) in refused {
        let named = match req.heads.iter().find(|h| h.name() == w) {
            Some(h) => head_name(s, h),
            None => worktree_name(s, w),
        };
        let text = refusal(r, w, &named, branch, pushers)?;
        if !texts.contains(&text) {
            texts.push(text);
        }
        for n in refusal_next(r, branch) {
            let n = if n == format!("sluice submit {branch}") {
                again.clone()
            } else {
                n
            };
            if !next.contains(&n) {
                next.push(n);
            }
        }
        if !worktrees.contains(w) {
            worktrees.push(w.clone());
        }
        if let SubmitRefusal::Settings { refusals, .. } = r {
            for refusal in refusals {
                let mut one = serde_json::to_value(refusal)?;
                one["worktree"] = serde_json::json!(w);
                settings.push(one);
            }
        }
        if let SubmitRefusal::OtherHead(other) = r {
            let mut one = other_head_json(other);
            one["worktree"] = serde_json::json!(w);
            heads.push(one);
        }
        if let SubmitRefusal::TakeOpen { takes: open, .. } = r {
            for take in open {
                let mut one = take_json(take);
                one["worktree"] = serde_json::json!(w);
                takes.push(one);
            }
        }
    }
    if json {
        let message: Vec<&str> = texts
            .iter()
            .map(|t| t.strip_prefix("refused: ").unwrap_or(t))
            .collect();
        let mut doc = told::document(Kind::Refused, &message.join("\n"), &next);
        doc["error"]["worktrees"] = serde_json::json!(worktrees);
        if !settings.is_empty() {
            doc["error"]["settings"] = settings.into();
        }
        if !takes.is_empty() {
            doc["error"]["takes"] = takes.into();
        }
        if !heads.is_empty() {
            doc["error"]["heads"] = heads.into();
        }
        writeln!(out, "{}", crate::json::line(&doc))?;
    } else {
        for t in &texts {
            writeln!(out, "{t}")?;
        }
        writeln!(
            out,
            "nothing submitted: the {} worktrees are submitted together or not at all",
            req.heads.len()
        )?;
    }
    Ok(CONFLICT)
}

/// The act submitted again: `sluice submit <branch> --worktree …`.
fn group_again(req: &GroupRequest) -> String {
    format!(
        "sluice submit {} {}",
        req.branch,
        req.heads
            .iter()
            .map(|h| match h {
                SubmitHead::Worktree(w) => format!("--worktree {w}"),
                SubmitHead::Branch(b) => format!("--head {b}"),
            })
            .collect::<Vec<_>>()
            .join(" ")
    )
}

/// An act under pull requests refused for its pull requests'
/// conditions: what it pushed and opened, each pull request short of its
/// conditions with what it lacks, and that every one of the act is a
/// draft at its head, which the same act takes once each meets them.
fn short_group(
    req: &GroupRequest,
    opened: &[Opened],
    short: &[Short],
    json: bool,
    out: &mut dyn Write,
) -> Result<i32> {
    let again = group_again(req);
    let needs: Vec<String> = short
        .iter()
        .map(|x| {
            format!(
                "#{} from {} needs {}",
                x.number,
                x.worktree,
                x.lacks.join(", ")
            )
        })
        .collect();
    if json {
        let mut doc = told::document(Kind::Refused, &needs.join("\n"), &[again]);
        let worktrees: Vec<&str> = short.iter().map(|x| x.worktree.as_str()).collect();
        doc["error"]["worktrees"] = serde_json::json!(worktrees);
        writeln!(out, "{}", crate::json::line(&doc))?;
    } else {
        for o in opened {
            writeln!(out, "{}", o.said)?;
        }
        for n in &needs {
            writeln!(out, "refused: {n}")?;
        }
        let numbers: Vec<u64> = opened.iter().map(|o| o.number).collect();
        writeln!(
            out,
            "nothing submitted: {} are drafts at their heads",
            hashes(&numbers, None, &mut BTreeSet::new())
        )?;
        writeln!(
            out,
            "once each meets its conditions, the same submit takes them all: {again}"
        )?;
    }
    Ok(CONFLICT)
}

/// A submit's `--json` document, carrying `copy` where the host's
/// copy differs from the remote's revision it submitted.
fn with_copy(mut doc: serde_json::Value, copy: Option<&CopyDiffers>) -> Result<serde_json::Value> {
    if let Some(copy) = copy {
        doc["copy"] = serde_json::to_value(copy)?;
    }
    Ok(doc)
}

/// A submission's record as a `--json` document, with `copy` as
/// [`with_copy`] adds it, and `faults`, those it waits for.
fn record_json(
    sub: &Submission,
    copy: Option<&CopyDiffers>,
    faults: &[StartFailureView],
) -> Result<String> {
    if copy.is_none() && faults.is_empty() {
        return Ok(serde_json::to_string_pretty(sub)?);
    }
    let mut doc = with_copy(serde_json::to_value(sub)?, copy)?;
    with_faults(&mut doc, faults);
    Ok(crate::json::pretty(&doc)?)
}

/// How a command waits on a submission.
struct Waiting<'a> {
    clock: &'a dyn Clock,
    /// On a branch that takes pull requests: its pull requests, which carry
    /// a withdrawn submission's work on.
    pulls: Option<&'a dyn PullRequests>,
    json: bool,
    /// How the host's copy differed from what the submit waited on
    /// submitted, carried by its `--json` document.
    copy: Option<&'a CopyDiffers>,
    /// The worktree that waits, whose own outcome the wait hands over
    /// when it reports it; none for a wait that hands over nothing.
    worktree: Option<&'a str>,
    /// Whether its hand-over confirms on receipt.
    confirms: Confirms,
}

/// Whether a wait's hand-over of the outcome it reports confirms it on
/// receipt: never, unless its caller says so, for any outcome or, for
/// `wt submit`, for a landing whose worktree it removes
/// (`a-hand-over-confirms-nothing-by-itself`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Confirms {
    No,
    Every,
    Landing,
}

impl Confirms {
    fn of(confirm: bool, landing: bool) -> Confirms {
        match (confirm, landing) {
            (true, _) => Confirms::Every,
            (false, true) => Confirms::Landing,
            (false, false) => Confirms::No,
        }
    }

    /// Whether the hand-over of `sub`'s outcome confirms it.
    fn confirms(self, sub: &Submission) -> bool {
        match self {
            Confirms::No => false,
            Confirms::Every => true,
            Confirms::Landing => sub.state == State::Landed,
        }
    }
}

/// A wait's step, as `sluice host` takes it.
#[derive(Debug)]
pub enum WaitStepped {
    /// The wait ends with this exit, its report written and its hand-over
    /// recorded.
    Ended(i32),
    /// The wait follows the second, its own submission the first, or what
    /// carries its work.
    Follow(Submission, Submission),
    /// The wait follows a pull request, as this step left it.
    Pull(host_process::protocol::PullWait),
    /// The wait follows an act's pull requests, as this step left them.
    Pulls(host_process::protocol::PullGroupWait),
}

/// Where a wait on `own` stands, read from the records as the host holds
/// them: decided, with what carried its work where that was another; or
/// what it follows, its own or what carries its work; or the pull request
/// that carries its work.
enum Resolved {
    Decided(Submission, Option<CarriedBy>),
    Follow(Submission),
    Request(Submission, u64),
}

/// Where the wait on `own` stands, reading `following` where it follows
/// what carries its work: a decided submission it reads ends the wait, or
/// has it follow what carries its work on, read in turn; a branch that
/// took the work it follows ends it landed
/// (`a-wait-reports-its-own-submissions-end-and-never-anothers`). What it
/// says of what carries its work goes to `out`.
fn resolve(
    s: &Sluice<'_>,
    waiting: &Waiting<'_>,
    own: &Submission,
    following: Option<&host_process::protocol::Followed>,
    out: &mut dyn Write,
) -> Result<Resolved> {
    let mut read = match following {
        Some(f) if (f.id, f.branch.as_str()) != (own.id, own.branch.as_str()) => {
            record(s, f.id, &f.branch)?
        }
        _ => own.clone(),
    };
    // Each carrier is read once: a chain of them ends.
    let mut seen = BTreeSet::new();
    loop {
        // Held for its submitters, the forge having refused its landing:
        // its end for the wait.
        if read.state == State::Refused {
            return Ok(Resolved::Decided(read, None));
        }
        if read.state.is_out() {
            match decided(s, waiting, own, read, out)? {
                Next::End(Waited::Decided(sub, by)) => return Ok(Resolved::Decided(sub, by)),
                Next::End(Waited::Request(sub, n)) => return Ok(Resolved::Request(sub, n)),
                Next::Follow(e) if e.state.is_out() && seen.insert(e.id) => {
                    read = e;
                    continue;
                }
                Next::Follow(e) => return Ok(Resolved::Follow(e)),
            }
        }
        // The branch took the work it follows: what it follows landed, its
        // own end (`a-landing-stands-once-the-branch-holds-its-work`).
        return Ok(match landed(s, read.id, &read.branch) {
            Some(l) if l.id == own.id => Resolved::Decided(l, None),
            Some(l) => {
                let by = CarriedBy::Entry(l);
                let end = own_end(s, own.clone(), Some(&by))?;
                Resolved::Decided(end, Some(by))
            }
            None => Resolved::Follow(read),
        });
    }
}

/// One step of a wait, as `sluice host` answers `wait`: the wait's own
/// submission, found from its target where `ask` names none, and the
/// submission it follows, read from the records as the host holds them. A
/// decided submission ends the wait, its report written to `out` and its
/// outcome handed over to the waiting worktree, as `sluice wait` reported
/// and handed it over; a withdrawn one whose work goes on has the wait
/// follow what carries it. A pull request it follows is read
/// once on the forge for each step, as is each of an act's; an act of
/// several worktrees is followed one in turn. A target, a number or a
/// branch, that names nothing, is refused as `sluice wait` refused it.
pub fn wait_step(
    s: &Sluice<'_>,
    host: &dyn exec::Host,
    pulls: &dyn PullRequests,
    clock: &dyn Clock,
    ask: &host_process::protocol::WaitAsk,
    out: &mut dyn Write,
) -> Result<WaitStepped> {
    let json = ask.json;
    let named = ask.branch.as_deref();
    let worktree = ask.worktree.as_deref().unwrap_or(".");
    let confirms = Confirms::of(ask.confirm, ask.confirm_landing);
    // An act's pull requests, each read once.
    if let Some(group) = &ask.pulls {
        let mut group = (**group).clone();
        if let Some(code) = ask.stopped {
            let code = pulls_end(s, &group, Some(code), false, json, out)?;
            return Ok(WaitStepped::Ended(code));
        }
        let mut stopped = pulls_once(s, pulls, clock, &mut group, false, json, out)?;
        if stopped.is_none() {
            let open = group.items.iter().filter(|i| i.decided.is_none());
            for id in open.filter_map(|i| i.id) {
                if let Some(no_host) = s.no_host_can_run(&group.branch, id)? {
                    tell_no_host(&no_host, json, out)?;
                    stopped = Some(REFUSED);
                    break;
                }
            }
        }
        if stopped.is_some() || group.items.iter().all(|i| i.decided.is_some()) {
            let code = pulls_end(s, &group, stopped, false, json, out)?;
            return Ok(WaitStepped::Ended(code));
        }
        return Ok(WaitStepped::Pulls(group));
    }
    // A pull request it follows, read once.
    if let Some(pull) = &ask.pull {
        let pull = (**pull).clone();
        if let Some(code) = ask.stopped {
            let code = pull_still(s, &pull, ask.copy.as_ref(), json, code, out)?;
            return Ok(WaitStepped::Ended(code));
        }
        return pull_step(s, host, pulls, clock, pull, ask, out);
    }
    let branch_of = |b: &str| takes_pulls(s, b).unwrap_or(false).then_some(pulls);
    // An act of several worktrees, one in turn: the first not yet decided
    // is followed, and once each is, the act ends.
    if let Some(group) = &ask.group {
        let waiting = Waiting {
            clock,
            // A group of worktrees follows no pull request.
            pulls: None,
            json,
            copy: None,
            worktree: None,
            confirms: Confirms::No,
        };
        if let Some(code) = ask.stopped {
            let code = group_end(s, &waiting, group, Some(code), out)?;
            return Ok(WaitStepped::Ended(code));
        }
        for item in &group.items {
            let own = record(s, item.id, &group.branch)?;
            let mut said = Vec::new();
            if let Resolved::Follow(read) =
                resolve(s, &waiting, &own, item.following.as_ref(), &mut said)?
            {
                out.write_all(&said)?;
                if let Some(no_host) = s.no_host_can_run(&read.branch, read.id)? {
                    tell_no_host(&no_host, json, out)?;
                    let code = group_end(s, &waiting, group, Some(REFUSED), out)?;
                    return Ok(WaitStepped::Ended(code));
                }
                return Ok(WaitStepped::Follow(own, read));
            }
        }
        let code = group_end(s, &waiting, group, None, out)?;
        return Ok(WaitStepped::Ended(code));
    }
    let own = match &ask.own {
        Some(o) => record(s, o.id, &o.branch)?,
        None => {
            let target = ask.target.as_str();
            let number = target.parse::<u64>();
            // A pull request is into a branch, so its number goes with a
            // branch's name, never a submission's
            // (`a-pull-requests-wait-is-named-by-its-number`).
            if number.is_ok() && ask.pull_request.is_some() {
                writeln!(out, "sluice wait: {PULL_REQUEST_GOES_WITH_A_BRANCH}")?;
                return Ok(WaitStepped::Ended(USAGE));
            }
            if number.is_err() && named.is_some() {
                writeln!(out, "sluice wait: {}", branch_goes_with_a_number(target))?;
                return Ok(WaitStepped::Ended(USAGE));
            }
            match number {
                // A number more than one branch holds, asked in the
                // worktree that made one of them, follows that one
                // (`a-number-two-branches-hold-names-neither-alone`).
                Ok(id) => match lookup_here(s, worktree, id, named)?.0 {
                    Lookup::Found(sub) => sub,
                    Lookup::Unfound(unread) if unread.is_empty() => {
                        let (_, next) = no_such(id, named);
                        let text = no_such_in_drive(s, id, named)?;
                        let copies = copies_of(s, host, named)?;
                        let (text, next) = words::found_none(&text, &copies, next);
                        told::tell(out, json, Kind::NotFound, &text, &next)?;
                        return Ok(WaitStepped::Ended(FAILED));
                    }
                    Lookup::Unfound(unread) => {
                        return Ok(WaitStepped::Ended(unfound(id, &unread, json, out)?))
                    }
                    // A wait's 2 is a conflict: the refusal exits 64.
                    Lookup::Several(several) => {
                        let code = refuse_several(id, "sluice wait", &several, json, USAGE, out)?;
                        return Ok(WaitStepped::Ended(code));
                    }
                },
                // A pull request into the branch the target names, or the
                // one the worktree's branch opened.
                Err(_) if ask.pull_request.is_some() || takes_pulls(s, target)? => {
                    return match pull_of(
                        s,
                        pulls,
                        clock,
                        target,
                        ask.pull_request,
                        worktree,
                        json,
                        out,
                    )? {
                        Ok(pull) => pull_step(s, host, pulls, clock, pull, ask, out),
                        Err(code) => Ok(WaitStepped::Ended(code)),
                    };
                }
                Err(_) => match last_submitted(s, worktree, target)? {
                    Ok(sub) => sub,
                    Err(from) => {
                        let text = format!("nothing submitted from {from} to {target}");
                        let next = vec![format!("sluice submit {target}")];
                        let copies = copies_of(s, host, Some(target))?;
                        let (text, next) = words::found_none(&text, &copies, next);
                        told::tell(out, json, Kind::NotFound, &text, &next)?;
                        return Ok(WaitStepped::Ended(FAILED));
                    }
                },
            }
        }
    };
    // A policy the wait cannot read is the host process's rounds' to say:
    // the wait follows its submission all the same.
    let waiting = Waiting {
        clock,
        pulls: branch_of(&own.branch),
        json,
        copy: ask.copy.as_ref(),
        worktree: ask.worktree.as_deref(),
        confirms,
    };
    match resolve(s, &waiting, &own, ask.following.as_ref(), out)? {
        Resolved::Decided(sub, by) => {
            let branch = sub.branch.clone();
            let code = report_delivering(
                s,
                waiting.worktree,
                sub,
                &branch,
                &BTreeMap::new(),
                by.as_ref(),
                waiting.copy,
                json,
                waiting.confirms,
                out,
            )?;
            Ok(WaitStepped::Ended(code))
        }
        Resolved::Follow(read) => {
            // Said as the wait begins: the branch can have trusted this
            // computer at the submit, and trust it no more. A wait that goes
            // on from a submit had it said there.
            if ask.own.is_none() {
                warn(s.warns_untrusted(&read.branch), json, out)?;
            }
            if let Some(no_host) = s.no_host_can_run(&read.branch, read.id)? {
                tell_no_host(&no_host, json, out)?;
                if json {
                    let by = (read.id != own.id).then(|| CarriedBy::Entry(read.clone()));
                    let doc = with_copy(serde_json::to_value(&own)?, ask.copy.as_ref())?;
                    let mut doc = with_carried(doc, by.as_ref());
                    with_faults(&mut doc, &faults_of(s, &read));
                    doc["waiting"] = serde_json::json!({ &no_host.host: &no_host.why });
                    writeln!(out, "{}", crate::json::pretty(&doc)?)?;
                } else {
                    let of = |ask: &str| asked(ask, own.id, named);
                    writeln!(
                        out,
                        "submission {} stays in the queue: {} follows it once a host can, and {} \
                         takes it out",
                        own.id,
                        of("sluice wait"),
                        of("sluice withdraw")
                    )?;
                }
                return Ok(WaitStepped::Ended(REFUSED));
            }
            Ok(WaitStepped::Follow(own, read))
        }
        // Withdrawn, while its pull request carries its work: the wait
        // follows the request for it
        // (`a-wait-reports-its-own-submissions-end-and-never-anothers`).
        Resolved::Request(sub, number) => {
            let pull = host_process::protocol::PullWait {
                branch: sub.branch.clone(),
                number,
                delivered_to: ask.worktree.clone(),
                follows_for: Some(sub),
                ..Default::default()
            };
            pull_step(s, host, pulls, clock, pull, ask, out)
        }
    }
}

/// Say `no_host`, why the wait ends here; under `--json` on stderr, beside
/// its document.
fn tell_no_host(no_host: &sluice_core::NoHost, json: bool, out: &mut dyn Write) -> Result<()> {
    let said = format!(
        "held: no host can run its tests as its policy asks, and no wait ends that: {no_host}"
    );
    match json {
        true => telemetry::warn(&format!("sluice: {said}")),
        false => writeln!(out, "{said}")?,
    }
    Ok(())
}

/// One read of the pull request `pull` names, as a wait's step: its end,
/// or the request as the step left it; taken in as another than its own,
/// the wait on its own goes on as `sluice wait <id>` does.
fn pull_step(
    s: &Sluice<'_>,
    host: &dyn exec::Host,
    pulls: &dyn PullRequests,
    clock: &dyn Clock,
    mut pull: host_process::protocol::PullWait,
    ask: &host_process::protocol::WaitAsk,
    out: &mut dyn Write,
) -> Result<WaitStepped> {
    let worktree = ask.worktree.clone().unwrap_or_else(|| ".".into());
    let once = PullOnce {
        status: false,
        no_wait: false,
        worktree: &worktree,
        copy: ask.copy.as_ref(),
        json: ask.json,
        confirms: Confirms::of(ask.confirm, ask.confirm_landing),
    };
    match pull_once(s, pulls, clock, &mut pull, &once, out)? {
        Pulled::Ended(code) => Ok(WaitStepped::Ended(code)),
        Pulled::Open => {
            let no_host = match pull.taken {
                Some(id) => s.no_host_can_run(&pull.branch, id)?,
                None => None,
            };
            if let Some(no_host) = no_host {
                tell_no_host(&no_host, ask.json, out)?;
                let code = pull_still(s, &pull, ask.copy.as_ref(), ask.json, REFUSED, out)?;
                return Ok(WaitStepped::Ended(code));
            }
            Ok(WaitStepped::Pull(pull))
        }
        Pulled::Own(own) => {
            let ask = host_process::protocol::WaitAsk {
                own: Some(host_process::protocol::Followed {
                    id: own.id,
                    branch: own.branch.clone(),
                }),
                following: None,
                pull: None,
                ..ask.clone()
            };
            wait_step(s, host, pulls, clock, &ask, out)
        }
    }
}

/// What a wait does after a step of `sluice host`.
enum Stepped {
    Ended(i32),
    Follow(Submission, Submission),
    Pull(Box<host_process::protocol::PullWait>),
    Pulls(Box<host_process::protocol::PullGroupWait>),
}

/// A wait as a client of `sluice host`: it asks a step of `ask`, then
/// follows what the step names. It follows a submission on a
/// subscription of `folder` as `wait`, saying its state and its
/// combination's progress, its branch's hold and what each pass released,
/// from each document; where a document no longer holds what it follows,
/// or a round of its branch failed, it asks a step again. It follows a pull
/// request, or an act's, by asking a step at each of its ticks, which
/// `sluice host` answers by reading the forge, saying what each pass
/// released and its branch's hold between them. `sluice host` ends it,
/// with its report and its hand-over, or names what it follows next. Out
/// of time or stopped, it says what it waits on as it stands: a
/// submission as the last document held it, and a pull request or an act
/// as `sluice host` says it. It reads no record and no forge.
#[allow(clippy::too_many_arguments)]
pub fn follow_wait<'a>(
    process: &'a dyn host_process::HostProcess,
    here: Option<&'a host_process::Here<'a, 'a>>,
    folder: std::path::PathBuf,
    ask: host_process::protocol::WaitAsk,
    said_before: Option<State>,
    deadline: Option<chrono::DateTime<chrono::Utc>>,
    clock: &dyn Clock,
    pause: &dyn Pause,
    out: &mut dyn Write,
) -> Result<i32> {
    let waiter = subscriber::Waiter::new(process, here, folder.clone());
    follow_waiting(
        waiter,
        process,
        here,
        folder,
        ask,
        said_before,
        deadline,
        clock,
        pause,
        out,
    )
}

/// [`follow_wait`] on `waiter`, a subscription the wait opened already,
/// as a waiting submit opens it before it submits.
#[allow(clippy::too_many_arguments)]
pub fn follow_waiting<'a>(
    mut waiter: subscriber::Waiter<'a>,
    process: &'a dyn host_process::HostProcess,
    here: Option<&'a host_process::Here<'a, 'a>>,
    folder: std::path::PathBuf,
    mut ask: host_process::protocol::WaitAsk,
    said_before: Option<State>,
    deadline: Option<chrono::DateTime<chrono::Utc>>,
    clock: &dyn Clock,
    pause: &dyn Pause,
    out: &mut dyn Write,
) -> Result<i32> {
    ask.deadline = deadline.map(|d| d.to_rfc3339());
    // What the passes since its submit released, said before a step that
    // finds the submission decided ends the wait.
    if let Some(own) = &ask.own {
        tell_released(&waiter.came(), &own.branch, ask.json, out)?;
    }
    let mut said_before = said_before;
    // The queue's faults as last said, whatever the wait follows.
    let mut said_faults = Vec::new();
    let mut stepped = wait_ask(
        process,
        here,
        &folder,
        &mut ask,
        clock,
        Some(&mut waiter),
        out,
    )?;
    loop {
        stepped = match stepped {
            Stepped::Ended(code) => return Ok(code),
            Stepped::Pull(pull) => {
                ask.pull = Some(pull);
                ask.pulls = None;
                follow_pull(
                    process,
                    here,
                    &folder,
                    &mut ask,
                    &mut waiter,
                    &mut said_faults,
                    deadline,
                    clock,
                    pause,
                    out,
                )?
            }
            Stepped::Pulls(pulls) => {
                ask.pulls = Some(pulls);
                ask.pull = None;
                follow_pull(
                    process,
                    here,
                    &folder,
                    &mut ask,
                    &mut waiter,
                    &mut said_faults,
                    None,
                    clock,
                    pause,
                    out,
                )?
            }
            Stepped::Follow(own, follows) => {
                ask.pull = None;
                ask.pulls = None;
                follow_submission(
                    process,
                    here,
                    &folder,
                    &mut ask,
                    &mut waiter,
                    (own, follows),
                    said_before.take(),
                    &mut said_faults,
                    deadline,
                    clock,
                    pause,
                    out,
                )?
            }
        };
    }
}

/// Ask `sluice host` a step of `ask` from `folder`, and say what the step
/// said. A step that ends the wait names the last pass reported once the
/// passes in flight as it read had ended: a wait that followed before its
/// submission, on `waiter`, says what each pass up to that one released
/// before it prints the end.
fn wait_ask(
    process: &dyn host_process::HostProcess,
    here: Option<&host_process::Here<'_, '_>>,
    folder: &std::path::Path,
    ask: &mut host_process::protocol::WaitAsk,
    clock: &dyn Clock,
    waiter: Option<&mut subscriber::Waiter<'_>>,
    out: &mut dyn Write,
) -> Result<Stepped> {
    use host_process::protocol::WaitStep;
    // Each step at the wait's own time.
    ask.at = clock.now();
    Ok(match process.wait(here, folder, ask)? {
        WaitStep::Ended(o) => {
            if let (Some(waiter), Some(pass)) = (waiter, o.pass) {
                let branch = ask
                    .own
                    .as_ref()
                    .map(|own| own.branch.clone())
                    .or_else(|| ask.pull.as_ref().map(|p| p.branch.clone()))
                    .or_else(|| ask.branch.clone())
                    .unwrap_or_else(|| ask.target.clone());
                let reports = waiter.through(pass, host_process::read_for());
                tell_released(&reports, &branch, ask.json, out)?;
            }
            out.write_all(o.stdout.as_bytes())?;
            out.flush()?;
            for line in &o.stderr {
                telemetry::say(line);
            }
            Stepped::Ended(o.code)
        }
        WaitStep::Follow {
            own,
            follows,
            said,
            stderr,
        } => {
            out.write_all(said.as_bytes())?;
            stderr.iter().for_each(|l| telemetry::say(l));
            Stepped::Follow(own, follows)
        }
        WaitStep::Pull { pull, said, stderr } => {
            out.write_all(said.as_bytes())?;
            stderr.iter().for_each(|l| telemetry::say(l));
            Stepped::Pull(pull)
        }
        WaitStep::Pulls {
            pulls,
            said,
            stderr,
        } => {
            out.write_all(said.as_bytes())?;
            stderr.iter().for_each(|l| telemetry::say(l));
            Stepped::Pulls(pulls)
        }
    })
}

/// Follow the pull request, or the act's pull requests, that `ask` names,
/// one tick at a time: what each pass released and the branch's hold said
/// from the subscription, then a step, which reads the forge in
/// `sluice host`. Out of time or stopped, a last step says it as it stands.
#[allow(clippy::too_many_arguments)]
fn follow_pull(
    process: &dyn host_process::HostProcess,
    here: Option<&host_process::Here<'_, '_>>,
    folder: &std::path::Path,
    ask: &mut host_process::protocol::WaitAsk,
    waiter: &mut subscriber::Waiter<'_>,
    said_faults: &mut Vec<StartFailureView>,
    deadline: Option<chrono::DateTime<chrono::Utc>>,
    clock: &dyn Clock,
    pause: &dyn Pause,
    out: &mut dyn Write,
) -> Result<Stepped> {
    let json = ask.json;
    let branch = match (&ask.pull, &ask.pulls) {
        (Some(p), _) => p.branch.clone(),
        (_, Some(g)) => g.branch.clone(),
        _ => ask.target.clone(),
    };
    // The branch's hold as last said, so each is said once.
    let mut said_hold = None;
    let stop = |code: i32, ask: &mut host_process::protocol::WaitAsk, out: &mut dyn Write| {
        ask.stopped = Some(code);
        wait_ask(process, here, folder, ask, clock, None, out)
    };
    if INTERRUPTED.load(Ordering::SeqCst) {
        return stop(STOPPED, ask, out);
    }
    if deadline.is_some_and(|d| clock.now() >= d) {
        return stop(WAITING, ask, out);
    }
    // The host process runs the rounds; the wait follows it, says what its
    // passes released as a wait does, and says the branch's hold as its
    // reader's document has it.
    let reports = waiter.tick(clock);
    tell_released(&reports, &branch, json, out)?;
    waiter.answers()?;
    if !json {
        let view = waiter.document().and_then(|doc| branch_in(doc, &branch));
        let hold = view.as_ref().and_then(|v| v.held.as_ref());
        tell_hold(out, &branch, hold, &mut said_hold)?;
        // The faults of what the requests were taken in as.
        if let Some(view) = &view {
            let mut faults: Vec<StartFailureView> = Vec::new();
            for fault in taken_in(ask).into_iter().flat_map(|id| view.faults_of(id)) {
                if !faults.contains(&fault) {
                    faults.push(fault);
                }
            }
            tell_faults(out, &branch, faults, said_faults)?;
        }
    }
    if INTERRUPTED.load(Ordering::SeqCst) || !pause.pause() {
        return stop(STOPPED, ask, out);
    }
    wait_ask(process, here, folder, ask, clock, Some(waiter), out)
}

/// Follow the submission a step named, `followed`'s second, for its own,
/// the first, on the subscription's documents, until a step names
/// something else to follow or ends the wait.
#[allow(clippy::too_many_arguments)]
fn follow_submission(
    process: &dyn host_process::HostProcess,
    here: Option<&host_process::Here<'_, '_>>,
    folder: &std::path::Path,
    ask: &mut host_process::protocol::WaitAsk,
    waiter: &mut subscriber::Waiter<'_>,
    followed: (Submission, Submission),
    said_before: Option<State>,
    said_faults: &mut Vec<StartFailureView>,
    deadline: Option<chrono::DateTime<chrono::Utc>>,
    clock: &dyn Clock,
    pause: &dyn Pause,
    out: &mut dyn Write,
) -> Result<Stepped> {
    use host_process::protocol::Followed;
    let json = ask.json;
    let (mut own, mut follows) = followed;
    // What a step follows next is kept in the ask: the act's item's, or the
    // wait's own.
    let keep =
        |ask: &mut host_process::protocol::WaitAsk, own: &Submission, follows: &Submission| {
            let carrier = Followed {
                id: follows.id,
                branch: follows.branch.clone(),
            };
            match &mut ask.group {
                Some(group) => {
                    if let Some(item) = group.items.iter_mut().find(|i| i.id == own.id) {
                        item.following = (follows.id != own.id).then_some(carrier);
                    }
                }
                None => {
                    ask.own = Some(Followed {
                        id: own.id,
                        branch: own.branch.clone(),
                    });
                    ask.following = Some(carrier);
                }
            }
        };
    keep(ask, &own, &follows);
    let branch = own.branch.clone();
    type Moved = (State, Option<progress::Moved>);
    let mut said: Option<Moved> = said_before.map(|t| (t, None));
    let mut said_hold = None;
    let mut said_failed: Option<String> = None;
    let mut view: Option<BranchView> = None;
    let mut lacked: Option<serde_json::Value> = None;
    // The document last asked about, in which a host turned down a run.
    let mut turned_down: Option<serde_json::Value> = None;
    let mut first = true;
    // A step that names what to follow next: the same wait goes on, with
    // its act's next one said from where its submit left it.
    let next = |stepped: Stepped,
                own: &mut Submission,
                follows: &mut Submission,
                said: &mut Option<Moved>,
                ask: &mut host_process::protocol::WaitAsk|
     -> Option<Stepped> {
        match stepped {
            Stepped::Follow(o, f) => {
                if ask.group.is_some() && o.id != own.id {
                    *said = Some((State::Queued, None));
                }
                *own = o;
                *follows = f;
                keep(ask, own, follows);
                None
            }
            other => Some(other),
        }
    };
    // What each pass before the first document released is said first, so
    // a document that ends the wait ends it after them.
    tell_released(&waiter.look(), &branch, json, out)?;
    waiter.answers()?;
    loop {
        let mut asks = false;
        // The document: the submission it follows as it holds it, or a
        // step where it holds it no longer.
        if let Some(doc) = waiter
            .document()
            .filter(|d| d["branches"].is_array())
            .cloned()
        {
            view = branch_in(&doc, &branch);
            let held = view
                .as_ref()
                .and_then(|v| v.submissions.iter().find(|x| x.id == follows.id))
                // A document may hold another store's queue, which gives
                // the number to other work.
                .filter(|x| sluice_core::same_work(x, &follows))
                .cloned();
            // One held after the forge refused its landing is, as a
            // decided one, a step's to end.
            let decided = held
                .as_ref()
                .is_some_and(|x| x.state == State::Refused || x.state.is_out());
            match held {
                Some(x) if !decided => {
                    if (x.id, &x.branch) == (own.id, &own.branch) {
                        own = x.clone();
                    }
                    follows = x;
                    // Whether any host can still take the run is for a step
                    // to say, which looks at the host again.
                    let waits = view
                        .as_ref()
                        .is_some_and(|v| progress::waits_for_a_host(v, follows.id));
                    if waits && turned_down.as_ref() != Some(&doc) {
                        turned_down = Some(doc);
                        asks = true;
                    }
                }
                _ if lacked.as_ref() != Some(&doc) => {
                    lacked = Some(doc);
                    let stepped = wait_ask(process, here, folder, ask, clock, Some(waiter), out)?;
                    if let Some(other) = next(stepped, &mut own, &mut follows, &mut said, ask) {
                        return Ok(other);
                    }
                    continue;
                }
                _ => {}
            }
        }
        let by = (follows.id != own.id).then(|| CarriedBy::Entry(follows.clone()));
        let id = follows.id;
        if !json {
            let combination = view.as_ref().and_then(|v| progress::own(v, id));
            let now: Moved = (follows.state, combination.map(progress::moved));
            if said.as_ref() != Some(&now) {
                match combination {
                    Some(c) => {
                        let line = progress::testing_line(&branch, c, clock.now(), None);
                        writeln!(out, "{line}")?;
                    }
                    None => match detail(&branch, &follows, None, None, &mut BTreeSet::new()) {
                        d if d.is_empty() => writeln!(out, "#{id} {}", follows.state.word())?,
                        d => writeln!(out, "#{id} {} · {d}", follows.state.word())?,
                    },
                }
                said = Some(now);
            }
            if let Some(v) = &view {
                tell_hold(out, &branch, v.held.as_ref(), &mut said_hold)?;
                tell_faults(out, &branch, v.faults_of(id), said_faults)?;
            }
        }
        if asks {
            let stepped = wait_ask(process, here, folder, ask, clock, Some(waiter), out)?;
            if let Some(other) = next(stepped, &mut own, &mut follows, &mut said, ask) {
                return Ok(other);
            }
            if follows.id != id {
                continue;
            }
        }
        // As it stands when its time ran out or it was stopped: its own
        // record as the last document held it; an act as `sluice host`
        // says it.
        let undecided = |code: i32,
                         ask: &mut host_process::protocol::WaitAsk,
                         out: &mut dyn Write|
         -> Result<Stepped> {
            if ask.group.is_some() {
                ask.stopped = Some(code);
                return wait_ask(process, here, folder, ask, clock, None, out);
            }
            if json {
                let doc = with_copy(serde_json::to_value(&own)?, ask.copy.as_ref())?;
                let mut doc = with_carried(doc, by.as_ref());
                if let Some(c) = view.as_ref().and_then(|v| progress::own(v, id)) {
                    under_test(&mut doc, c);
                }
                if let Some(v) = &view {
                    with_faults(&mut doc, &v.faults_of(id));
                }
                writeln!(out, "{}", crate::json::pretty(&doc)?)?;
            } else {
                let again = asked("sluice wait", own.id, ask.branch.as_deref());
                writeln!(out, "still waiting: {again}")?;
            }
            Ok(Stepped::Ended(code))
        };
        // Its first pass is the host process's whatever its deadline.
        if !first {
            if deadline.is_some_and(|d| clock.now() >= d) {
                return undecided(WAITING, ask, out);
            }
            if !pause.pause() {
                return undecided(STOPPED, ask, out);
            }
        }
        let reports = match first {
            true => waiter.first(clock, host_process::read_for()),
            false => waiter.tick(clock),
        };
        first = false;
        tell_released(&reports, &branch, json, out)?;
        waiter.answers()?;
        if INTERRUPTED.load(Ordering::SeqCst) {
            return undecided(STOPPED, ask, out);
        }
        let failed = reports
            .into_iter()
            .filter_map(|r| r.failed.get(&branch).cloned())
            .next_back();
        if let Some(words) = failed {
            // The branch may have taken the work it follows, and what
            // failed came after: a step says.
            let stepped = wait_ask(process, here, folder, ask, clock, Some(waiter), out)?;
            if let Some(other) = next(stepped, &mut own, &mut follows, &mut said, ask) {
                return Ok(other);
            }
            if said_failed.as_deref() != Some(words.as_str()) {
                telemetry::warn(&format!("sluice: {branch}: {words}"));
                said_failed = Some(words);
            }
        }
    }
}

/// A submission's document, its record as it is, with, for one
/// landed, failed or conflicting, its `notice`: the words the round pushes
/// into its session and `sluice inbox` gives it, from `decided` where the
/// round's outbox item names its outcome, else from the record's own. One
/// whose landing the forge refused has `refused`, the forge's `words` and
/// when (`at`), read from the branch's held landing, and the notice of
/// that refusal, which decides no outcome. A withdrawn,
/// queued or testing one has none. The one document `sluice inbox
/// --json`, `sluice status <branch> [--all] --json`, `sluice status <n>
/// --json`, `sluice wait --json` and a waiting submit give a submission: a
/// contract a caller reads, which only gains fields.
fn decided_document(
    s: &Sluice<'_>,
    sub: &Submission,
    decided: Option<&Decided>,
) -> Result<serde_json::Value> {
    let refusal = match sub.state {
        State::Refused => landing_refusal(s, &sub.branch, sub.id)?,
        _ => None,
    };
    document(sub, decided, refusal.as_ref())
}

/// [`decided_document`], `refusal` the forge's refusal of the landing that
/// holds `sub`, as its branch's records keep it.
fn document(
    sub: &Submission,
    decided: Option<&Decided>,
    refusal: Option<&sluice_core::records::LandingRefused>,
) -> Result<serde_json::Value> {
    let mut doc = serde_json::to_value(sub)?;
    let refused = refusal.map(|r| Decided::Refused {
        words: r.words.clone(),
    });
    if let Some(r) = refusal {
        doc["refused"] = serde_json::json!({ "words": r.words, "at": r.at });
    }
    let own = sub.decided().or(refused);
    if let Some(d) = decided.or(own.as_ref()) {
        doc["notice"] = sluice_core::notice(sub.id, &sub.branch, d).into();
    }
    Ok(doc)
}

/// `doc`, a submission's document as it is handed over: its `notice` ends
/// with what each failed check of `decided` printed last, where this
/// computer keeps it.
fn with_printed(doc: &mut serde_json::Value, decided: Option<&Decided>) {
    if let (Some(notice), Some(decided)) = (doc["notice"].as_str(), decided) {
        doc["notice"] =
            failed_output::after(notice.to_string(), decided, scrub::Scrub::here).into();
    }
}

/// `doc`, `sub`'s record, with `checks`, a row for
/// each required check of the combination it was last tested in, as its
/// report gives them, read from the results of that combination alone. It
/// decides nothing, so a read that fails adds nothing, and says so.
fn with_checks(s: &Sluice<'_>, sub: &Submission, doc: &mut serde_json::Value) {
    match s.verdict_of(&sub.branch, sub.id) {
        Ok(Some(v)) => {
            if !v.rows.is_empty() {
                doc["checks"] = serde_json::json!(v.rows);
            }
            // Each check's `quarantined` is on its row; why the list could
            // not be read is the report's.
            if let Some(why) = &v.quarantine_unread {
                doc["quarantine_unread"] = serde_json::json!(why);
            }
        }
        Ok(None) => {}
        Err(e) => telemetry::warn(&format!(
            "sluice: warning: could not read #{}'s checks: {e:#}",
            sub.id
        )),
    }
}

/// What `sub`'s report says of the list of quarantined tests, read from the
/// records alone: each check the gate passed over failures of its
/// quarantined tests, with those tests, and why the list could not be read,
/// where it could not and a check failed. It decides nothing, so a report
/// that cannot be read says nothing of it.
fn quarantine_said(
    s: &Sluice<'_>,
    sub: &Submission,
) -> (Vec<(String, Vec<String>)>, Option<String>) {
    let Ok(Some(v)) = s.verdict_of(&sub.branch, sub.id) else {
        return (Vec::new(), None);
    };
    let mut passed_over: Vec<(String, Vec<String>)> = Vec::new();
    for row in v.rows.iter().filter(|r| !r.quarantined.is_empty()) {
        if !passed_over.iter().any(|(task, _)| *task == row.task) {
            passed_over.push((row.task.clone(), row.quarantined.clone()));
        }
    }
    (passed_over, v.quarantine_unread)
}

/// The lines [`quarantine_said`] gives, as `sluice wait` and `sluice status
/// <n>` say them.
fn quarantine_lines(s: &Sluice<'_>, sub: &Submission) -> Vec<String> {
    let (passed_over, unread) = quarantine_said(s, sub);
    passed_over
        .iter()
        .map(|(task, tests)| words::quarantined_check(task, tests))
        .chain(unread.iter().map(|why| words::quarantine_unread(why)))
        .collect()
}

/// What the settings check refused of `sub`'s combination, each with its
/// file, its line, its gate, its entry and why, under the check's name; none
/// for a submission not blamed for it.
fn settings_lines(sub: &Submission) -> Vec<String> {
    let mut lines = Vec::new();
    for f in sub.failed.iter().filter(|f| !f.settings.is_empty()) {
        lines.push(format!("failed: {}", f.task));
        lines.extend(f.settings.iter().map(|refusal| format!("  {refusal}")));
    }
    lines
}

/// Each required check that `sub`'s combination drops with its task, and so
/// was asked for no result, from its report; a report that cannot be read
/// says nothing of it.
fn not_asked_lines(s: &Sluice<'_>, sub: &Submission) -> Vec<String> {
    use sluice_core::verdict_view::RowResult;
    let Ok(Some(v)) = s.verdict_of(&sub.branch, sub.id) else {
        return Vec::new();
    };
    v.rows
        .iter()
        .filter(|r| r.result == RowResult::NotAsked)
        .map(|r| words::not_asked(&r.task))
        .collect()
}

/// `doc`, `sub`'s record, with what its combination under test waits for
/// and why its last run had no outcome, as [`under_test`] gives them, and
/// the queue's faults that it waits for. It decides nothing, so a read that
/// fails adds nothing.
fn with_waiting(s: &Sluice<'_>, sub: &Submission, mut doc: serde_json::Value) -> serde_json::Value {
    let Ok(view) = s.branch_view_of(&sub.branch) else {
        return doc;
    };
    if let Some(c) = progress::own(&view, sub.id) {
        under_test(&mut doc, c);
    }
    with_faults(&mut doc, &view.faults_of(sub.id));
    doc
}

/// What `doc`, a submission's document, gives of `c`, its combination
/// under test: under `waiting`, the hosts that turned its run down each
/// with why, where any did; under `lost`, each run whose last run had no
/// outcome, its host, its system where the policy names one and each check
/// it left not run with why, whatever the cause, until that run's next result.
fn under_test(doc: &mut serde_json::Value, c: &CandidateView) {
    if !c.waiting.is_empty() {
        doc["waiting"] = serde_json::json!(c.waiting);
    }
    if !c.lost.is_empty() {
        doc["lost"] = serde_json::json!(c.lost);
    }
}

/// Report `sub`, decided, as [`report`] does, its document giving its
/// `delivery`; when it is owed to the waiting `worktree`'s reader, it is
/// recorded handed over by `wait` once the report is written and flushed,
/// confirmed with it where `confirms` says, and the document gives it as
/// that leaves it. A hand-over that fails to be recorded is said and leaves
/// the outcome owed for `sluice inbox`. Only `sub` is handed over, the
/// submission the wait reports as its own, never `by`, what carried its
/// work, whose outcome stays owed for its own carriers
/// (`a-wait-reports-its-own-submissions-end-and-never-anothers`).
#[allow(clippy::too_many_arguments)]
fn report_delivering(
    s: &Sluice<'_>,
    worktree: Option<&str>,
    sub: Submission,
    branch: &str,
    names: &BTreeMap<u64, String>,
    by: Option<&CarriedBy>,
    copy: Option<&CopyDiffers>,
    json: bool,
    confirms: Confirms,
    out: &mut dyn Write,
) -> Result<i32> {
    let delivering = worktree.and_then(|w| delivering(s, w, &sub));
    let confirm = confirms.confirms(&sub);
    let delivery = match &delivering {
        Some((owed, _)) => owed
            .outcomes
            .first()
            .map(|o| o.left("wait", &owed.at, confirm)),
        None if json => s.delivery_of(&sub).unwrap_or_else(|e| {
            telemetry::warn(&format!(
                "sluice: warning: could not read #{}'s delivery: {e:#}",
                sub.id
            ));
            None
        }),
        None => None,
    };
    let delivery = delivery.map(|d| d.to_json());
    let code = report(s, &sub, branch, names, by, copy, delivery, json, out)?;
    out.flush()?;
    if let Some((owed, to)) = delivering {
        if let Err(e) = owed.hand("wait", &to, confirm) {
            telemetry::error(&format!(
                "sluice: could not record #{}'s hand-over, so sluice inbox hands it over: {e:#}",
                sub.id
            ));
        }
    }
    Ok(code)
}

/// How a wait ended: always with the submission it waits on, its own,
/// and, where it followed what carried its work in its stead, that, as
/// it stands.
enum Waited {
    /// Landed, failed, conflict or withdrawn: whatever the host process's
    /// round failed after a landing, it is landed
    /// (`a-landing-stands-once-the-branch-holds-its-work`).
    Decided(Submission, Option<CarriedBy>),
    /// Withdrawn, while pull request `n`, on a head that carries its work,
    /// is still to be taken in or is taken in on another host: the wait
    /// follows the request.
    Request(Submission, u64),
}

/// What a wait does next with the submission it read decided, its own or
/// what it follows.
enum Next {
    /// End, as this says.
    End(Waited),
    /// Follow this submission, which carries its work, in its stead.
    Follow(Submission),
}

/// What a wait on `own` does with `read`, decided: `own`
/// itself, or the submission it follows. What carries `read`'s work on is
/// followed; otherwise the wait ends with `own`, as decided where `read`
/// is `own`, and as [`own_end`] has it where `read` carried its work.
fn decided(
    s: &Sluice<'_>,
    waiting: &Waiting<'_>,
    own: &Submission,
    read: Submission,
    out: &mut dyn Write,
) -> Result<Next> {
    Ok(match carried(s, waiting, read, out)? {
        WorkGoes::Entry(e) => Next::Follow(e),
        WorkGoes::Request(n) => Next::End(Waited::Request(own.clone(), n)),
        // Landed by what carried its work: named, where `read` is its own,
        // and its own's end where `read` is what it followed.
        WorkGoes::Landed(o, e) => {
            let by = CarriedBy::Entry(e);
            let end = match o.id == own.id {
                true => o,
                false => own_end(s, own.clone(), Some(&by))?,
            };
            Next::End(Waited::Decided(end, Some(by)))
        }
        WorkGoes::Outcome(o, _) if o.id == own.id => Next::End(Waited::Decided(o, None)),
        // What carried its work ended as its request closed: the request.
        WorkGoes::Outcome(_, Some(n)) => {
            let by = CarriedBy::Request(n, RequestEnd::Closed);
            let end = own_end(s, own.clone(), Some(&by))?;
            Next::End(Waited::Decided(end, Some(by)))
        }
        WorkGoes::Outcome(o, None) => {
            let by = CarriedBy::Entry(o);
            let end = own_end(s, own.clone(), Some(&by))?;
            Next::End(Waited::Decided(end, Some(by)))
        }
    })
}

/// What a wait does with a submission it read decided.
enum WorkGoes {
    /// Its outcome, to report, with the number of its pull request where
    /// that was read closed, which ended its work.
    Outcome(Submission, Option<u64>),
    /// Landed by the landing of what carried its work, a later submission
    /// from its place: its record as that landing landed it, and that submission.
    Landed(Submission, Submission),
    /// A later submission from its place that carries its work, to follow
    /// in its stead.
    Entry(Submission),
    /// Its pull request, to follow.
    Request(u64),
}

/// A submission withdrawn whose work goes on is never reported withdrawn
/// (`a-wait-reports-its-own-submissions-end-and-never-anothers`). Its
/// branch holds its head: it landed, as the commit that landed it,
/// whichever landing that was; where a later submission from its place
/// that holds its head landed, by that one's landing, which names it,
/// however long ago it landed (a branch landing by fast-forward would
/// otherwise give its own head as the commit that landed it). A later
/// submission from its place holds its head: the wait follows that one.
/// Its pull request is open, no draft, on a head that holds its head: the
/// wait follows the request, taken in again here or on another host, or
/// the submission it was taken in as. Any other outcome, and a withdrawal
/// no work goes on from, is reported as it stands.
fn carried(
    s: &Sluice<'_>,
    waiting: &Waiting<'_>,
    sub: Submission,
    out: &mut dyn Write,
) -> Result<WorkGoes> {
    if sub.state != State::Withdrawn {
        return Ok(WorkGoes::Outcome(sub, None));
    }
    let branch = s.seams().branch;
    // What cannot be read leaves the outcome as the records hold it, and
    // is said.
    let unread = |what: &str, e: anyhow::Error| {
        telemetry::warn(&format!(
            "sluice: could not read whether #{}'s work went on, from {what}: {e:#}",
            sub.id
        ))
    };
    // A head that is this one's, or holds it.
    let carries =
        |head: &Rev| *head == sub.head || branch.contains(head, &sub.head).unwrap_or(false);
    let landed = branch.fetch(&sub.branch).and_then(|tip| match tip {
        Some(tip) => branch.landed_by(&tip, &sub.head),
        None => Ok(None),
    });
    match landed {
        Ok(Some(to)) => {
            let by = landed_carrier(s, &sub, &carries).unwrap_or_else(|e| {
                unread(&format!("{}'s records", sub.branch), e);
                None
            });
            let to = by.as_ref().and_then(|e| e.landed_as.clone()).unwrap_or(to);
            let landed = Submission {
                state: State::Landed,
                landed_as: Some(to),
                landed_elsewhere: true,
                ..sub
            };
            return Ok(match by {
                Some(e) => WorkGoes::Landed(landed, e),
                None => WorkGoes::Outcome(landed, None),
            });
        }
        Ok(None) => {}
        Err(e) => unread(&sub.branch, e),
    }
    // A hand-over's withdrawal says the host it handed over to.
    let left = left(&sub);
    let follows = |what: String, out: &mut dyn Write| -> Result<()> {
        if !waiting.json {
            writeln!(
                out,
                "#{} {left}: {what} carries its work, so this wait follows it",
                sub.id
            )?;
        }
        Ok(())
    };
    let later = s
        .status(&sub.branch)?
        .submissions
        .into_iter()
        .rfind(|e| e.id > sub.id && e.from.worktree == sub.from.worktree && carries(&e.head));
    if let Some(e) = later {
        follows(format!("#{}", e.id), out)?;
        return Ok(WorkGoes::Entry(e));
    }
    let (Some(pulls), Some(n)) = (
        waiting.pulls,
        waiting.pulls.and_then(|p| p.request_of(&sub.from.worktree)),
    ) else {
        return Ok(WorkGoes::Outcome(sub, None));
    };
    let followed = match pulls.follow(s.seams(), waiting.clock, &sub.branch, n) {
        Ok(f) => f,
        Err(e) => {
            unread(&format!("pull request #{n}"), e);
            return Ok(WorkGoes::Outcome(sub, None));
        }
    };
    let closed = matches!(followed, Followed::Closed).then_some(n);
    // Its request open on the head it had carries on only where another
    // host takes it in: a withdrawal by its submitter, its planner or the
    // operator rests it there.
    let goes_on = match followed {
        Followed::Done(e, _)
        | Followed::Open {
            submission: Some(e),
            ..
        } => (e.id != sub.id && carries(&e.head)).then_some(Some(e)),
        Followed::Open {
            submission: None,
            draft: false,
            head: Some(h),
            ..
        } => {
            let moved_on = h != sub.head.0 && carries(&Rev::new(h));
            (moved_on || pulls.handed_over(&sub)).then_some(None)
        }
        Followed::Landed { .. } | Followed::SentBack { .. } => Some(None),
        Followed::Open { .. } | Followed::Closed => None,
    };
    Ok(match goes_on {
        Some(Some(e)) => {
            follows(format!("#{}", e.id), out)?;
            WorkGoes::Entry(e)
        }
        Some(None) => {
            follows(format!("its pull request #{n}"), out)?;
            WorkGoes::Request(n)
        }
        None => WorkGoes::Outcome(sub, closed),
    })
}

/// The later submission from `sub`'s place, a worktree's or a pull
/// request's, that `carries` its head and landed, whose landing is the one
/// that took `sub`'s work: the first such in the branch's live records,
/// else its place's latest, which the finished index names once it has
/// left them (`live-reads-take-the-live-records-and-the-index-alone`).
/// `None` where none landed, as where another queue's landing took it.
fn landed_carrier(
    s: &Sluice<'_>,
    sub: &Submission,
    carries: &dyn Fn(&Rev) -> bool,
) -> Result<Option<Submission>> {
    let place = &sub.from.worktree;
    let landed_it = |e: &Submission| {
        e.id > sub.id && e.from.worktree == *place && e.state == State::Landed && carries(&e.head)
    };
    let live = s.status(&sub.branch)?.submissions;
    if let Some(e) = live.into_iter().find(|e| landed_it(e)) {
        return Ok(Some(e));
    }
    let latest = s
        .latest_of(&sub.branch, std::slice::from_ref(place))?
        .remove(place);
    Ok(latest.filter(|e| landed_it(e)))
}

/// Whether `e` is a spent allowance of GitHub's calls the retry policy
/// waited out to its end, a wait's deadline: the wait's time is up.
fn waited_out(e: &anyhow::Error) -> bool {
    retry::limited(e).is_some() && e.downcast_ref::<retry::Spent>().is_some()
}

/// `e`, a wait's read or round that failed, when it failed as a forge
/// could not answer for as long as the retry policy tried, which ends the
/// wait as it could not read
/// (`every-call-to-a-remote-runs-under-one-retry-policy`); any other
/// failure is the wait's own.
fn unread(e: anyhow::Error) -> Result<anyhow::Error> {
    if sluice_seams::unanswered(&e) {
        Ok(e)
    } else {
        Err(e)
    }
}

/// A wait that could not read `what` (`e`, the forge's last answer once
/// the retry policy stopped): said on stderr, on its own line beginning
/// `sluice: could not read`, with how long it was tried, and apart from
/// any outcome, which only the records give; exit [`INTERNAL`], with
/// `again` to wait once more. Under `--json`, the error document in place
/// of the record.
fn could_not_read(
    e: &anyhow::Error,
    what: &str,
    again: &str,
    json: bool,
    out: &mut dyn Write,
) -> Result<i32> {
    let lasted = retry::lasted(e).as_secs() as i64;
    let text = format!(
        "could not read {what} for {}, so whether it landed is not known: {}",
        progress::duration(lasted),
        retry::unspent(e)
    );
    telemetry::error(&format!("sluice: {text}"));
    if json {
        told::tell(out, true, Kind::Internal, &text, &[again.to_string()])?;
    } else {
        writeln!(out, "could not read {what}: {again}")?;
    }
    Ok(INTERNAL)
}

/// What the host process's passes in `reports` freed, and what
/// their rounds of `branch` released, as a waiting command's own rounds
/// said them: beside its lines, or on stderr under `--json`.
fn tell_released(
    reports: &[host_process::pass::Report],
    branch: &str,
    json: bool,
    out: &mut dyn Write,
) -> Result<()> {
    for r in reports {
        let lines = r
            .freed
            .iter()
            .chain(r.released.get(branch).into_iter().flatten());
        for line in lines {
            if json {
                telemetry::say(line);
            } else {
                writeln!(out, "{line}")?;
            }
        }
    }
    Ok(())
}

/// The submissions that the pull request `ask` follows, or the act's, were
/// last read taken in as and still wait.
fn taken_in(ask: &host_process::protocol::WaitAsk) -> Vec<u64> {
    let one = ask.pull.iter().filter_map(|p| p.taken);
    let act = ask.pulls.iter().flat_map(|g| &g.items);
    one.chain(act.filter(|i| i.decided.is_none()).filter_map(|i| i.id))
        .collect()
}

/// Submission `id`'s record, from the records of `branch` alone, whatever
/// other branch holds its number or cannot be read
/// (`a-number-two-branches-hold-names-neither-alone`).
fn record(s: &Sluice<'_>, id: u64, branch: &str) -> Result<Submission> {
    match s.lookup_on(branch, id)? {
        Lookup::Found(sub) => Ok(sub),
        Lookup::Unfound(unread) if unread.is_empty() => {
            Err(anyhow::anyhow!(no_such_in_drive(s, id, Some(branch))?))
        }
        Lookup::Unfound(unread) => {
            Err(anyhow::anyhow!("{}", unfound_lines(id, &unread).join("; ")))
        }
        Lookup::Several(several) => Err(anyhow::anyhow!(
            "{}",
            several_lines(id, "sluice wait", &several).join("; ")
        )),
    }
}

/// `branch`'s part of an overview document; `None` when it has none, or
/// when the reader could not read it.
fn branch_in(doc: &serde_json::Value, branch: &str) -> Option<BranchView> {
    let b = doc["branches"]
        .as_array()?
        .iter()
        .find(|b| b["branch"] == branch)?;
    serde_json::from_value::<BranchView>(b.clone())
        .ok()
        .filter(|b| b.unread.is_none())
}

/// `branch`'s submission `id` as landed, when its work is on the branch
/// (`a-landing-stands-once-the-branch-holds-its-work`): its record, or the
/// record the next round writes when the round that moved the branch
/// stopped before writing it. `None` when it is not, or when the records
/// cannot be read, which leaves the round's own error the outcome.
/// `branch` alone is read, whatever other branch holds the number.
fn landed(s: &Sluice<'_>, id: u64, branch: &str) -> Option<Submission> {
    let to = s.landed_as_on(branch, id).ok()??;
    let mut sub = s.state_on(branch, id).ok()??;
    sub.state = State::Landed;
    sub.landed_as = Some(to);
    Some(sub)
}

/// A submission's outcome, as a waiting submit ends with it; `by`, what
/// carried its work, where the wait followed one in its stead.
#[allow(clippy::too_many_arguments)]
fn report(
    s: &Sluice<'_>,
    sub: &Submission,
    branch: &str,
    names: &BTreeMap<u64, String>,
    by: Option<&CarriedBy>,
    copy: Option<&CopyDiffers>,
    delivery: Option<serde_json::Value>,
    json: bool,
    out: &mut dyn Write,
) -> Result<i32> {
    let id = sub.id;
    let name = |i: u64| names.get(&i).cloned().unwrap_or_else(|| format!("#{i}"));
    let combination = |ids: &[u64]| {
        let mut s = branch.to_string();
        for i in ids {
            s.push_str(&format!(" + {}", name(*i)));
        }
        s
    };
    // Held, with the forge's refusal.
    let refusal = match sub.state {
        State::Refused => landing_refusal(s, branch, id)?,
        _ => None,
    };
    if json {
        // The submission's record as `sluice status <n> --json` gives it,
        // its notice and its refusal among it.
        let doc = document(sub, None, refusal.as_ref())?;
        let mut doc = with_carried(with_copy(doc, copy)?, by);
        with_printed(&mut doc, sub.decided().as_ref());
        // A decided submission's delivery, where it has one.
        if let Some(delivery) = delivery {
            doc["delivery"] = delivery;
        }
        // Each check passed over its quarantined tests, and why the list
        // could not be read, where there are.
        let (passed_over, unread) = quarantine_said(s, sub);
        if !passed_over.is_empty() {
            doc["quarantined"] = serde_json::json!(passed_over
                .iter()
                .map(|(task, tests)| serde_json::json!({"task": task, "tests": tests}))
                .collect::<Vec<_>>());
        }
        if let Some(why) = unread {
            doc["quarantine_unread"] = serde_json::json!(why);
        }
        writeln!(out, "{}", crate::json::pretty(&doc)?)?;
        return Ok(exit_for(sub));
    }
    let log = sluice_core::line::Line::read_log(&sluice_seams::State::read(s_state(s), branch)?)?;
    // A combination whose tree failed the settings check was not tested.
    let tested = sub.tested.as_ref();
    if let Some(t) = tested.filter(|_| settings_lines(sub).is_empty()) {
        // Only its last test: the same head on the same revision is
        // the same combination, tested again on a resubmission.
        let last = log.iter().rposition(|l| {
            matches!(&l.event, Event::Testing { combination, .. } if *combination == t.combination)
        });
        let (mut ran, mut replayed) = (0, 0);
        for l in &log[last.unwrap_or(0)..] {
            match &l.event {
                Event::Ran { combination, .. } if *combination == t.combination => ran += 1,
                Event::Replayed { combination, .. } if *combination == t.combination => {
                    replayed += 1
                }
                _ => {}
            }
        }
        writeln!(
            out,
            "testing {} · {ran} tasks to run, {replayed} replayed",
            combination(&t.submissions)
        )?;
        for line in not_asked_lines(s, sub) {
            writeln!(out, "{line}")?;
        }
    }
    match sub.state {
        State::Landed => {
            let to = sub.landed_as.clone().expect("a landed submission");
            match sub.beside {
                // By the landing of what carried its work.
                _ if sub.landed_elsewhere && by.is_some_and(CarriedBy::landed) => {
                    let by = by.expect("what carried its work").name();
                    writeln!(out, "{}", words::landed_carried(branch, &to, &by))?
                }
                // No verdict of its own landed it.
                _ if sub.landed_elsewhere => {
                    writeln!(out, "{}", words::landed_elsewhere(branch, &to))?
                }
                // Nothing was run, so nothing passed.
                Some(Beside::Landed) => writeln!(out, "{}", words::landed_beside(&to))?,
                _ => {
                    for line in quarantine_lines(s, sub) {
                        writeln!(out, "{line}")?;
                    }
                    writeln!(out, "passed · landed as {}", to.short())?
                }
            }
        }
        State::Failed => {
            let t = sub.tested.clone().expect("a blamed submission was tested");
            let Failure {
                ran,
                failed_by,
                timed_out,
                cut,
                not_run,
                flaky,
                could_not,
                unsigned,
                settings,
            } = Failure::of(sub);
            if timed_out && cut.is_empty() {
                writeln!(out, "timed out")?;
            } else if timed_out {
                writeln!(out, "{}", words::cut_off(&cut))?;
            }
            if !ran.is_empty() {
                let named: Vec<String> = ran.iter().map(|f| failed_name(f)).collect();
                writeln!(out, "failed: {}", named.join(", "))?;
            }
            for line in settings_lines(sub) {
                writeln!(out, "{line}")?;
            }
            // A check passed over its quarantined tests beside the fail, and
            // a list not read, so each failure counted.
            for line in quarantine_lines(s, sub) {
                writeln!(out, "{line}")?;
            }
            // A check whose key the combination's tree does not bear out,
            // and why (`a-key-the-tree-does-not-bear-out-holds-the-branch`).
            for f in &ran {
                if let Some(why) = &f.unsigned {
                    writeln!(out, "  {}", words::not_borne_out(&f.task, why))?;
                }
            }
            for f in &failed_by {
                let (by, more) = (&f.failed_by, f.failed_by_left_out);
                writeln!(out, "  {}", words::failed_by(&failed_name(f), by, more))?;
            }
            if !not_run.is_empty() {
                writeln!(out, "not run: {}", not_run.join(", "))?;
            }
            // A required check its task runner keeps out of CI.
            let combination_log: Vec<_> = log
                .iter()
                .filter(|l| matches!(&l.event, Event::Detail { combination, .. } if *combination == t.combination))
                .cloned()
                .collect();
            for task in sluice_core::ops::kept_out(&combination_log) {
                if not_run.contains(&task.as_str()) {
                    writeln!(
                        out,
                        "  {}",
                        sluice_core::ops::kept_out_warning(branch, &task)
                    )?;
                }
            }
            // What the sandbox refused a run of it, beside the fails, which
            // stand (`a-fail-stands-whatever-the-sandbox-refused`), and a
            // run whose executor could not read it, read as refused nothing.
            let mut said: Vec<String> = Vec::new();
            for l in &combination_log {
                if let Event::Detail {
                    refusals_unread,
                    refused,
                    ..
                } = &l.event
                {
                    let lines = refused.iter().cloned().chain(
                        refusals_unread
                            .iter()
                            .map(|why| words::refusals_unread(why)),
                    );
                    for line in lines {
                        if !said.contains(&line) {
                            said.push(line);
                        }
                    }
                }
            }
            for line in said {
                writeln!(out, "  {line}")?;
            }
            // A test that could not run, and why.
            for f in &could_not {
                let why = f.not_run.as_deref().unwrap_or_default();
                writeln!(out, "  {}", words::could_not_run(&f.task, why))?;
            }
            // A pass no signed result bears out, and why.
            if !unsigned.is_empty() {
                let named: Vec<&str> = unsigned.iter().map(|f| f.task.as_str()).collect();
                writeln!(out, "not signed: {}", named.join(", "))?;
                for f in &unsigned {
                    let why = f.unsigned_pass.as_deref().unwrap_or_default();
                    writeln!(out, "  {}", words::unsigned_pass(&f.task, why))?;
                }
            }
            writeln!(
                out,
                "  on {} ({})",
                combination(&t.submissions),
                t.combination.short()
            )?;
            let ahead: Vec<u64> = t.submissions.iter().copied().filter(|i| *i != id).collect();
            match ahead.len() {
                0 => {}
                // Its tree was read before any check ran.
                _ if !settings.is_empty() => {}
                1 => writeln!(
                    out,
                    "  {} passed on its own, so the failure is from this submission",
                    name(ahead[0])
                )?,
                _ => writeln!(
                    out,
                    "  {} passed ahead of it, so the failure is from this submission",
                    ahead
                        .iter()
                        .map(|i| name(*i))
                        .collect::<Vec<_>>()
                        .join(", ")
                )?,
            }
            write_logs(sub, out)?;
            if !flaky.is_empty() {
                writeln!(
                    out,
                    "  {branch} reads a test that passed and failed on the same inputs as failed \
                     (flaky = \"fail\")"
                )?;
            }
            for w in ways_on(s, sub, branch)? {
                writeln!(out, "{w}")?;
            }
            if let Some(printed) = sub
                .decided()
                .and_then(|d| failed_output::of(&d, scrub::Scrub::here))
            {
                writeln!(out, "{printed}")?;
            }
        }
        State::Conflict => {
            let c = sub.conflict.clone().expect("a conflicting submission");
            match c.paths.is_empty() && c.with.is_empty() {
                true => writeln!(out, "conflict: it shares no commit with {branch}")?,
                false => writeln!(out, "conflict: {}", c.paths.join(", "))?,
            }
            for w in &c.with {
                writeln!(
                    out,
                    "  conflicts with {} ({}, {})",
                    name(w.id),
                    w.from.agent,
                    w.from.worktree
                )?;
            }
            for w in ways_on(s, sub, branch)? {
                writeln!(out, "{w}")?;
            }
        }
        // What carried its work stopped short, said as what carried it,
        // with where to read it.
        State::Withdrawn if by.is_some() => {
            let by = by.expect("what carried its work");
            writeln!(
                out,
                "{}",
                words::carrier_stopped(id, &left(sub), &by.name(), &by.how())
            )?;
            if let CarriedBy::Entry(e) = by {
                writeln!(out, "sluice status {}", e.id)?;
            }
        }
        // Held, with the forge's words.
        State::Refused => {
            let words = refusal.map(|r| r.words).unwrap_or_default();
            writeln!(out, "held: the forge refused its landing: {words}")?;
        }
        _ => writeln!(out, "{}", sub.state.word())?,
    }
    Ok(exit_for(sub))
}

/// What a wait followed in its own submission's stead, a later submission
/// of this host's or the pull request, and how it stands, which the wait's
/// document names as `carried_by`.
#[derive(Clone, Debug)]
enum CarriedBy {
    /// A later submission that carries its work.
    Entry(Submission),
    /// Its pull request, with no submission of it on this host that the
    /// wait follows.
    Request(u64, RequestEnd),
}

/// How a pull request a wait follows stands, in its `carried_by`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RequestEnd {
    Open,
    Landed,
    Failed,
    Conflict,
    Closed,
}

impl CarriedBy {
    /// Its `carried_by`: `{"id","state"}` for a submission, and
    /// `{"pull_request","state"}` for a request.
    fn json(&self) -> serde_json::Value {
        match self {
            CarriedBy::Entry(e) => serde_json::json!({ "id": e.id, "state": e.state }),
            CarriedBy::Request(n, end) => {
                let state = match end {
                    RequestEnd::Open => "open",
                    RequestEnd::Landed => "landed",
                    RequestEnd::Failed => "failed",
                    RequestEnd::Conflict => "conflict",
                    RequestEnd::Closed => "closed",
                };
                serde_json::json!({ "pull_request": n, "state": state })
            }
        }
    }

    /// What it is called: `#<b>`, or `pull request #<n>`.
    fn name(&self) -> String {
        match self {
            CarriedBy::Entry(e) => format!("#{}", e.id),
            CarriedBy::Request(n, _) => format!("pull request #{n}"),
        }
    }

    /// Whether it landed.
    fn landed(&self) -> bool {
        match self {
            CarriedBy::Entry(e) => e.state == State::Landed,
            CarriedBy::Request(_, end) => *end == RequestEnd::Landed,
        }
    }

    /// How it stopped short, in words.
    fn how(&self) -> String {
        match self {
            CarriedBy::Entry(e) => match e.state {
                State::Failed => "failed".into(),
                State::Conflict => "is in conflict".into(),
                State::Withdrawn => format!("was {}", left(e)),
                state => format!("is {}", state.word()),
            },
            CarriedBy::Request(_, RequestEnd::Closed) => "was closed without landing".into(),
            CarriedBy::Request(_, RequestEnd::Failed | RequestEnd::Conflict) => {
                "was sent back".into()
            }
            CarriedBy::Request(_, RequestEnd::Landed) => "landed".into(),
            CarriedBy::Request(_, RequestEnd::Open) => "is open".into(),
        }
    }
}

/// `doc`, a wait's document, with `carried_by` where it followed what
/// carried its work.
fn with_carried(mut doc: serde_json::Value, by: Option<&CarriedBy>) -> serde_json::Value {
    if let Some(by) = by {
        doc["carried_by"] = by.json();
    }
    doc
}

/// How `sub` left the queue, in a wait's words: `withdrawn by <who>`, or,
/// for a hand-over's withdrawal, `handed over to <host>`.
fn left(sub: &Submission) -> String {
    match sub.withdrawn.as_ref() {
        Some(w) => match &w.handed_over_to {
            Some(host) => format!("handed over to {host}"),
            None => format!("withdrawn by {}", w.by),
        },
        None => "withdrawn by its submitter".to_string(),
    }
}

/// The wait's own submission `own`'s end, once `by`, what carried its
/// work, is decided: landed, as the commit that landed its head, where its
/// branch, read as a round reads it, holds that head, whichever landing
/// took it; otherwise as its record stands, withdrawn, even where what
/// carried its work landed, never a landing the branch does not show
/// (`a-wait-reports-its-own-submissions-end-and-never-anothers`). The
/// commit that landed it is the landing of `by` where `by` is a submission
/// that landed, by the carrier's landing, which a branch landing by
/// fast-forward would otherwise give as `own`'s head itself; else the
/// oldest of the branch's first-parent history holding its head. Its
/// record kept is never changed.
fn own_end(s: &Sluice<'_>, own: Submission, by: Option<&CarriedBy>) -> Result<Submission> {
    if own.state == State::Landed {
        return Ok(own);
    }
    let branch = s.seams().branch;
    let to = match branch.fetch(&own.branch)? {
        Some(tip) => branch.landed_by(&tip, &own.head)?,
        None => None,
    };
    let carrier = match by {
        Some(CarriedBy::Entry(e)) if e.state == State::Landed => e.landed_as.clone(),
        _ => None,
    };
    Ok(match to.map(|to| carrier.unwrap_or(to)) {
        Some(to) => Submission {
            state: State::Landed,
            landed_as: Some(to),
            landed_elsewhere: true,
            ..own
        },
        None => own,
    })
}

/// What a blamed submission's record says failed, as its report and its
/// ways on read it.
struct Failure<'a> {
    /// The checks that ran and failed, each with its key.
    ran: Vec<&'a FailedTask>,
    /// The checks failed by the tasks they depend on, with no key of their
    /// own and never run: said after the tasks that failed them, never as
    /// not run or cut off
    /// (`a-task-that-failed-a-check-fails-it-under-its-own-key`).
    failed_by: Vec<&'a FailedTask>,
    /// Its run's time limit ended it.
    timed_out: bool,
    /// The checks the time limit cut off: with no key, and able to run.
    cut: Vec<&'a str>,
    /// The checks left without a result, not cut off: not run, most
    /// often behind a check that failed.
    not_run: Vec<&'a str>,
    /// Read as failed for its key holding a pass and a fail.
    flaky: Vec<&'a str>,
    /// The checks the host could not run.
    could_not: Vec<&'a FailedTask>,
    /// The checks whose passes no signed result the gate counts bears
    /// out, each with why, which nothing runs again
    /// (`a-landing-reads-its-verdict-again-from-the-signed-runs`).
    unsigned: Vec<&'a FailedTask>,
    /// What the settings check refused of the combination's tree, none of
    /// whose checks ran.
    settings: Vec<sluice_seams::SettingsRefusal>,
}

impl<'a> Failure<'a> {
    fn of(sub: &'a Submission) -> Failure<'a> {
        let ran: Vec<&FailedTask> = sub.failed.iter().filter(|f| !f.hash.is_empty()).collect();
        let failed_by: Vec<&FailedTask> = sub
            .failed
            .iter()
            .filter(|f| !f.failed_by.is_empty())
            .collect();
        let timed_out = sub.result.as_deref() == Some("timed out");
        let keyless = |f: &&FailedTask| {
            f.hash.is_empty()
                && f.failed_by.is_empty()
                && f.unsigned_pass.is_none()
                && f.settings.is_empty()
        };
        let cut: Vec<&str> = sub
            .failed
            .iter()
            .filter(|f| timed_out && keyless(f) && f.not_run.is_none())
            .map(|f| f.task.as_str())
            .collect();
        let not_run: Vec<&str> = sub
            .failed
            .iter()
            .filter(keyless)
            .map(|f| f.task.as_str())
            .filter(|t| !cut.contains(t))
            .collect();
        let flaky: Vec<&str> = ran
            .iter()
            .filter(|f| f.flaky.is_some())
            .map(|f| f.task.as_str())
            .collect();
        let could_not: Vec<&FailedTask> =
            sub.failed.iter().filter(|f| f.not_run.is_some()).collect();
        let unsigned: Vec<&FailedTask> = sub
            .failed
            .iter()
            .filter(|f| f.unsigned_pass.is_some())
            .collect();
        Failure {
            ran,
            failed_by,
            timed_out,
            cut,
            not_run,
            flaky,
            could_not,
            unsigned,
            settings: sub.failed.iter().flat_map(|f| f.settings.clone()).collect(),
        }
    }
}

/// The ways on of a failed or conflicting submission to `branch`, in the
/// order its report gives them, for whoever moves it on: the agent working
/// in the worktree it came from, or, for a branch submitted by name, its
/// caller, who lands a fix on the branch and submits it by name again. A
/// fix by name to a conflict merges `branch` at the revision the
/// submission was tested on, or at the branch's own where it was not.
/// None for any other state.
fn ways_on(s: &Sluice<'_>, sub: &Submission, branch: &str) -> Result<Vec<String>> {
    let mover = words::Mover::of(&sub.from, branch);
    let mut ways = Vec::new();
    match sub.state {
        State::Failed => {
            let f = Failure::of(sub);
            if !f.could_not.is_empty() {
                let tasks: Vec<&str> = f.could_not.iter().map(|f| f.task.as_str()).collect();
                ways.push(words::could_not_run_way_on(mover, &tasks));
            }
            if !f.settings.is_empty() {
                ways.push(words::settings_way_on(mover, &f.settings));
            }
            if f.timed_out {
                ways.push(words::timed_out_way_on(mover, &f.cut));
            }
            if !f.unsigned.is_empty() {
                ways.push(words::unsigned_way_on(mover));
            }
            if f.not_run.len() > f.could_not.len() || f.ran.len() > f.flaky.len() {
                ways.push(words::fix_way_on(mover));
            }
            if !f.flaky.is_empty() {
                ways.push(words::flaky_way_on(&f.flaky));
            }
        }
        State::Conflict => {
            let at = match (&mover, &sub.tested) {
                (words::Mover::Agent(_), _) => None,
                (_, Some(t)) => Some(t.on.clone()),
                (_, None) => s.seams().branch.held(branch)?,
            };
            ways.push(words::conflict_way_on(mover, branch, at.as_ref()));
        }
        _ => {}
    }
    Ok(ways)
}

/// `sluice inbox`: hand over every outcome still owed to the
/// readers of `worktree`, or with `new` only those no way has handed over
/// yet: print each in the notice the round pushes and what `sluice wait
/// <id>` prints, then, unless `confirms`, the line naming the key to
/// confirm it by, and record each handed over by `inbox` to it, confirmed
/// with it where `confirms`. What it prints is written before it records,
/// so a collect stopped between them hands it over again; each branch it
/// collects from is locked meanwhile, so no round pushes the same outcome
/// (`the-round-pushes-an-outcome-at-most-once`).
fn inbox(
    s: &Sluice<'_>,
    worktree: &str,
    json: bool,
    confirms: bool,
    new: bool,
    out: &mut dyn Write,
) -> Result<i32> {
    let Some((me, to)) = recipient(s, worktree)? else {
        if json {
            writeln!(
                out,
                "{}",
                crate::json::line(&serde_json::json!({ "outcomes": [] }))
            )?;
        }
        return Ok(0);
    };
    let collect = if new { Collect::New } else { Collect::All };
    let owed = s.owed(&me, collect)?;
    for u in &owed.unread {
        telemetry::error(&format!(
            "sluice: could not read {}'s records: {}",
            u.branch, u.error
        ));
    }
    for u in &owed.unread_stores {
        telemetry::error(&format!("sluice: could not read {}: {}", u.store, u.error));
    }
    if json {
        // Each element is the record with the notice the round pushes for
        // it, and its delivery as this run leaves it.
        let outcomes = owed
            .outcomes
            .iter()
            .map(|o| {
                let mut doc = decided_document(s, &o.submission, Some(&o.decided))?;
                with_printed(&mut doc, Some(&o.decided));
                doc["delivery"] = o.left("inbox", &owed.at, confirms).to_json();
                Ok(doc)
            })
            .collect::<Result<Vec<_>>>()?;
        let mut doc = serde_json::json!({ "outcomes": outcomes });
        let unread = unread_json(&owed.unread, &owed.unread_stores);
        if !unread.is_empty() {
            doc["unread"] = serde_json::Value::Array(unread);
        }
        writeln!(out, "{}", crate::json::pretty(&doc)?)?;
    } else {
        let names = BTreeMap::new();
        for (i, o) in owed.outcomes.iter().enumerate() {
            let sub = &o.submission;
            if i > 0 {
                writeln!(out)?;
            }
            writeln!(
                out,
                "{}",
                sluice_core::notice(sub.id, &o.branch, &o.decided)
            )?;
            report(s, sub, &o.branch, &names, None, None, None, false, out)?;
            if !confirms {
                writeln!(out, "{}", words::confirm_line(o))?;
            }
        }
    }
    out.flush()?;
    let unread = !owed.unread.is_empty() || !owed.unread_stores.is_empty();
    owed.hand("inbox", &to, confirms)?;
    Ok(if unread { INTERNAL } else { 0 })
}

/// `sluice-outcomes-reads-every-delivery-after-a-position`: `sluice
/// outcomes [--drive <id>] [--after <number>]`, every outcome of this
/// repository in the store of the drive `<id>`, `local` where none is
/// given, past the number, in the store's order, and the position at the
/// end of what it read: one number of that store's order. It takes no
/// hold, records no hand-over and no confirmation, and holds no position
/// (`a-reader-keeps-its-own-position`). Under `--json`, one document:
/// `outcomes`, each the submission's record as `sluice wait <id> --json`
/// prints it, with its `notice` and its `delivery`, and `position`;
/// otherwise each notice, then `position:` and the number. A `--after`
/// that is not a whole number, or a `--drive` that is no drive, is
/// refused, exit 2, nothing read. A branch it could not read keeps the
/// position before its first outcome there, and a store it could not read
/// keeps the position given; each is named under `unread` and on stderr,
/// and the command exits 3 (`a-branch-that-cannot-be-read-is-refused-alone`).
fn outcomes(
    s: &Sluice<'_>,
    drive: Option<&str>,
    after: Option<&str>,
    json: bool,
    out: &mut dyn Write,
) -> Result<i32> {
    let refuse = |out: &mut dyn Write, text: String| -> Result<i32> {
        told::tell(
            out,
            json,
            Kind::Refused,
            &text,
            &["sluice outcomes --json".to_string()],
        )?;
        Ok(CONFLICT)
    };
    let drive = match drive.map(drive_id).transpose() {
        Ok(drive) => drive.unwrap_or_else(|| sluice_core::deliveries::LOCAL.to_string()),
        Err(why) => return refuse(out, format!("--drive: {why}")),
    };
    let given = match after.map(|text| {
        text.parse::<u64>()
            .map_err(|_| format!("`{text}` is not a whole number"))
    }) {
        None => 0,
        Some(Ok(number)) => number,
        Some(Err(why)) => {
            return refuse(
                out,
                format!("--after: {why}: it takes the position a read gave, as 41"),
            )
        }
    };
    let read = s.outcomes_after(&drive, given)?;
    for u in &read.unread {
        telemetry::error(&format!(
            "sluice: could not read {}'s records: {}",
            u.branch, u.error
        ));
    }
    for u in &read.unread_stores {
        telemetry::error(&format!("sluice: could not read {}: {}", u.store, u.error));
    }
    if json {
        let outcomes = read
            .outcomes
            .iter()
            .map(|o| {
                let mut doc = decided_document(s, &o.submission, o.decided.as_ref())?;
                doc["notice"] = o.notice.clone().into();
                doc["delivery"] = o.delivery.to_json();
                Ok(doc)
            })
            .collect::<Result<Vec<_>>>()?;
        let mut doc = serde_json::json!({ "outcomes": outcomes, "position": read.position });
        let unread = unread_json(&read.unread, &read.unread_stores);
        if !unread.is_empty() {
            doc["unread"] = serde_json::Value::Array(unread);
        }
        writeln!(out, "{}", crate::json::pretty(&doc)?)?;
    } else {
        for o in &read.outcomes {
            writeln!(out, "{}", o.notice)?;
        }
        writeln!(out, "position: {}", read.position)?;
    }
    out.flush()?;
    let unread = !read.unread.is_empty() || !read.unread_stores.is_empty();
    Ok(if unread { INTERNAL } else { 0 })
}

/// The `unread` of a document: each branch whose records could not be
/// read, with its words, then each store that could not be read, with its
/// own.
fn unread_json(
    branches: &[sluice_core::Unread],
    stores: &[sluice_core::UnreadStore],
) -> Vec<serde_json::Value> {
    branches
        .iter()
        .map(|u| serde_json::json!({ "branch": u.branch, "error": u.error }))
        .chain(
            stores
                .iter()
                .map(|u| serde_json::json!({ "store": u.store, "error": u.error })),
        )
        .collect()
}

/// `sluice confirm <key>...`: confirm each key for the readers `worktree`
/// reads as, or, `as_operator`, for each outcome's own reader, and say
/// each: confirmed, at or before its reader's position and where that
/// position stands, not found, or owed to another reader, in the order
/// given. An outcome stays owed until its reader confirms it
/// (`an-outcome-is-owed-to-the-entrys-work-until-its-reader-confirms`).
/// The exit is the worst of the keys', 3 over 2 over 1: a key not found
/// while a branch could not be read is 3, since that branch may hold it
/// (`a-branch-that-cannot-be-read-is-refused-alone`). Under `--json`, one
/// document of the keys confirmed, or the error document of the worst refusal.
fn confirm(
    s: &Sluice<'_>,
    keys: &[String],
    as_operator: bool,
    worktree: &str,
    json: bool,
    out: &mut dyn Write,
) -> Result<i32> {
    let who = if as_operator {
        sluice_core::ConfirmAs::Operator
    } else {
        match recipient(s, worktree)? {
            Some((me, _)) => sluice_core::ConfirmAs::Folder(me),
            None => {
                let text = "this folder is on no branch, so it is owed nothing to confirm";
                let next = [
                    "sluice inbox".to_string(),
                    "sluice confirm <key> --as operator".to_string(),
                ];
                told::tell(out, json, Kind::Refused, text, &next)?;
                return Ok(CONFLICT);
            }
        }
    };
    let got = s.confirm(keys, &who)?;
    let unread = !got.unread.is_empty() || !got.unread_stores.is_empty();
    for u in &got.unread {
        telemetry::error(&format!(
            "sluice: could not read {}'s records: {}",
            u.branch, u.error
        ));
    }
    for u in &got.unread_stores {
        telemetry::error(&format!("sluice: could not read {}: {}", u.store, u.error));
    }
    let mut code = 0;
    let mut worst: Option<(Kind, String, Vec<String>)> = None;
    let mut confirmed = Vec::new();
    for answer in &got.answers {
        use sluice_core::Confirmation as C;
        match answer {
            C::Confirmed {
                key,
                branch,
                id,
                reader,
                at,
            } => {
                confirmed.push(serde_json::json!({
                    "key": key, "branch": branch, "reader": reader, "at": at, "first": true,
                }));
                if !json {
                    writeln!(out, "{}", words::confirmed(key, *id, branch))?;
                }
            }
            // A key at or before the reader's position adds nothing, and
            // says where the position stands
            // (a-reader-keeps-its-own-position).
            C::Before {
                key,
                branch,
                reader,
                at,
                position,
                position_branch,
                number,
                ..
            } => {
                confirmed.push(serde_json::json!({
                    "key": key, "branch": branch, "reader": reader, "at": at, "first": false,
                    "position": { "key": position, "branch": position_branch, "number": number },
                }));
                if !json {
                    writeln!(
                        out,
                        "{key} adds nothing: {reader}'s position stands at {position} on \
                         {position_branch}, number {number}, since {at}"
                    )?;
                }
            }
            C::NotFound { key } if unread => {
                code = code.max(INTERNAL);
                let text = format!(
                    "no store read holds an outcome under {key}, and a store could not be read"
                );
                worst = Some((Kind::Internal, text, vec![format!("sluice confirm {key}")]));
            }
            C::NotFound { key } => {
                let text = format!("no outcome is owed under {key}: sluice inbox gives the keys");
                if code < FAILED {
                    worst = Some((Kind::NotFound, text.clone(), vec!["sluice inbox".into()]));
                }
                code = code.max(FAILED);
                if !json {
                    writeln!(out, "{text}")?;
                }
            }
            C::Another {
                key,
                branch,
                readers,
            } => {
                let text = format!(
                    "refused: {key} on {branch} is owed to {}, not this worktree: sluice \
                     confirm {key} --as operator confirms it for them",
                    readers.join(", ")
                );
                if code < CONFLICT {
                    worst = Some((
                        Kind::Refused,
                        text.clone(),
                        vec![format!("sluice confirm {key} --as operator")],
                    ));
                }
                code = code.max(CONFLICT);
                if !json {
                    writeln!(out, "{text}")?;
                }
            }
        }
    }
    if json {
        match &worst {
            Some((kind, text, next)) => told::tell(out, true, *kind, text, next)?,
            None => writeln!(
                out,
                "{}",
                crate::json::pretty(&serde_json::json!({ "confirmed": confirmed }))?
            )?,
        }
    } else if let Some((Kind::Internal, text, _)) = &worst {
        writeln!(out, "{text}")?;
    }
    Ok(code)
}

/// Who works in `worktree`, and the name an outcome is delivered to
/// there: the session as its driver names it, else the worktree's path,
/// else, where no files are checked out, the agent. None where its `HEAD`
/// names no branch, a place that submitted nothing. A folder with no files
/// checked out is the worktree on the branch its `HEAD` names, read with
/// neither its files nor its `HEAD`'s commit
/// (`a-delivery-read-with-no-files-checked-out-reads-as-a-worktree-on-its-branch`).
fn recipient(s: &Sluice<'_>, worktree: &str) -> Result<Option<(Submitter, String)>> {
    let Some(me) = s.seams().driver.recipient(worktree)? else {
        return Ok(None);
    };
    let to = me
        .session
        .clone()
        .or_else(|| me.path.clone())
        .unwrap_or_else(|| me.agent.clone());
    Ok(Some((me, to)))
}

/// `sub`, decided, locked and ready to mark delivered with the name to
/// mark, when it is `worktree`'s own and pending; None otherwise, saying
/// nothing, as for another worktree's, wherever it is read, and when what
/// it needs could not be read, which is said and leaves it pending for the
/// next carrier.
fn delivering<'s, 'a>(
    s: &'s Sluice<'a>,
    worktree: &str,
    sub: &Submission,
) -> Option<(Owed<'s, 'a>, String)> {
    let one = || Collect::One {
        branch: sub.branch.clone(),
        id: sub.id,
    };
    let found = recipient(s, worktree)
        .and_then(|r| r.map(|(me, to)| Ok((s.owed(&me, one())?, to))).transpose());
    match found {
        Ok(Some((pending, to))) if !pending.outcomes.is_empty() => Some((pending, to)),
        Ok(_) => None,
        Err(e) => {
            telemetry::error(&format!(
                "sluice: could not read whether #{} is owed here, so sluice inbox hands it over: {e:#}",
                sub.id
            ));
            None
        }
    }
}

/// The refusal of a branch that takes pull requests on records each host
/// keeps, where `e` is one
/// (`a-branch-in-each-hosts-own-files-takes-no-pull-requests`).
fn no_intake(e: &anyhow::Error) -> Option<&sluice_core::policy::NoIntake> {
    e.chain()
        .find_map(|c| c.downcast_ref::<sluice_core::policy::NoIntake>())
}

fn takes_pulls(s: &Sluice<'_>, branch: &str) -> Result<bool> {
    // A sluice that reads each branch as the host holds it, as a one-shot
    // read does, fetches nothing for it.
    let Some(tip) = s.branch_read(branch)? else {
        return Ok(false);
    };
    Ok(s.rules_in_force(branch, &tip)?
        .is_some_and(|r| r.pull_requests.is_some()))
}

/// `sluice submit --status`: where `worktree`'s last submission to
/// `branch` stands.
/// A refusal's words for a number that names no submission, on the
/// branch the command was given, or on any, and the command that moves
/// its reader on.
fn no_submission(id: u64, branch: Option<&str>) -> (String, Vec<String>) {
    match branch {
        Some(b) => (
            format!("no submission {id} on {b}: sluice status {b} lists its queue"),
            vec![format!("sluice status {b}")],
        ),
        None => (
            format!("no submission {id}: sluice overview lists the queues"),
            vec!["sluice overview".into()],
        ),
    }
}

/// The copies that a read of `branch` that finds no submission read: that
/// of the branch's remote, or none for a branch kept on this host alone;
/// each copy, where no branch is named or this host cannot tell which of
/// them holds it, as for a name that no copy knows.
fn copies_of(
    s: &Sluice<'_>,
    host: &dyn exec::Host,
    branch: Option<&str>,
) -> Result<Vec<profiles::fetches::CopyAge>> {
    let copies = host.copies()?;
    let Some(branch) = branch else {
        return Ok(copies);
    };
    if s.seams().branch.held(branch)?.is_none() {
        return Ok(copies);
    }
    let Ok(remote) = s.remote_of(branch) else {
        return Ok(copies);
    };
    Ok(copies
        .into_iter()
        .filter(|copy| remote.as_ref() == Some(&copy.remote))
        .collect())
}

/// What `sluice status <n>` says of a number that names no submission, on
/// the branch it was given, or on any, every branch read, and the command
/// that moves its reader, or a wait's, on.
fn no_such(id: u64, branch: Option<&str>) -> (String, Vec<String>) {
    match branch {
        Some(b) => (
            format!("no submission {id} on {b}"),
            vec![format!("sluice status {b}")],
        ),
        None => (
            format!("no submission {id}"),
            vec!["sluice overview".into()],
        ),
    }
}

/// What a wait says of a number that names no submission, on the branch it
/// was given, or on any: that the drive that holds the repository's queue
/// has none, since an older number may be another drive's, whose record did
/// not move with the repository
/// (`a-repository-moves-to-another-drive-only-with-empty-queues@4d604cbacd3e`).
fn no_such_in_drive(s: &Sluice<'_>, id: u64, branch: Option<&str>) -> Result<String> {
    let drive = s.seams().quarantine.drive()?;
    let on = branch.map_or(String::new(), |b| format!(" on {b}"));
    Ok(format!("the drive {drive} holds no submission {id}{on}"))
}

/// Submission `id` as last written, read on `branch` alone where the
/// command was given it, and on every branch where it was not
/// (`a-number-two-branches-hold-names-neither-alone`).
fn state(s: &Sluice<'_>, id: u64, branch: Option<&str>) -> Result<Option<Submission>> {
    match branch {
        Some(b) => s.state_on(b, id),
        None => s.state(id),
    }
}

/// `ask` for submission `id`, naming `branch` where the command was given
/// it, so every command a refusal or a line suggests for the submission
/// reads the one it was asked of
/// (`a-number-two-branches-hold-names-neither-alone`).
fn asked(ask: &str, id: u64, branch: Option<&str>) -> String {
    match branch {
        Some(b) => format!("{ask} {id} --branch {b}"),
        None => format!("{ask} {id}"),
    }
}

/// Submission `id`, looked up on `branch` alone where the command was
/// given it, and on every branch where it was not
/// (`a-number-two-branches-hold-names-neither-alone`).
fn lookup(s: &Sluice<'_>, id: u64, branch: Option<&str>) -> Result<Lookup> {
    match branch {
        Some(b) => s.lookup_on(b, id),
        None => s.lookup(id),
    }
}

/// Of the branches `several` names for submission `id`, the one whose
/// submission `id` the worktree at `worktree` made
/// (`a-number-two-branches-hold-names-neither-alone`), by the one reading
/// the inbox and a wait's delivery take of a worktree's own
/// (`Sluice::made`): its own by the work it names, or a pull request's
/// opened from its branch where sluice lands on that branch nowhere.
/// `None`, and the number refused as before, where any branch could not
/// be read, where the folder holds no session its driver names, or where
/// that worktree made submission `id` on no branch, or on more than one. A
/// submission by name is no worktree's
/// (`a-submission-by-name-is-the-branchs-own-work`).
fn submitted_here(
    s: &Sluice<'_>,
    worktree: &str,
    id: u64,
    several: &Several,
) -> Result<Option<String>> {
    if !several.unread.is_empty() {
        return Ok(None);
    }
    let Ok(session) = s.seams().driver.session(worktree) else {
        return Ok(None);
    };
    let here = sluice_core::overview::Here::on(&session.from.worktree);
    let mut own = Vec::new();
    for branch in &several.branches {
        if let Lookup::Found(sub) = s.lookup_on(branch, id)? {
            if s.made(&here, &sub.from) {
                own.push(branch.clone());
            }
        }
    }
    Ok(match own.len() {
        1 => own.pop(),
        _ => None,
    })
}

/// The branch of submission `id`, and who asks for it there, where `by` is
/// the agent of the session in `worktree` and the submission is its own
/// pull request's, submitted under a name that no pull request may name:
/// the submission then has another's name, its request's author's.
#[allow(clippy::too_many_arguments)]
fn named_there(
    s: &Sluice<'_>,
    seams: Seams<'_>,
    clock: &dyn Clock,
    pulls: &dyn PullRequests,
    worktree: &str,
    by: &str,
    id: u64,
    branch: &Option<String>,
) -> Result<Option<(String, Requester)>> {
    let Ok(session) = s.seams().driver.session(worktree) else {
        return Ok(None);
    };
    let Some(sub) = state(s, id, branch.as_deref())? else {
        return Ok(None);
    };
    let own = session.from.agent == by && pulls.unnamed_own(seams, clock, &sub, &session)?;
    Ok(own.then(|| (sub.branch.clone(), Requester::Session(sub.from.agent))))
}

/// Submission `id`, looked up as [`lookup`] does, and where more than one
/// branch holds the number and the command named none, on the one branch
/// whose submission `id` the worktree at `worktree` made
/// ([`submitted_here`]); with the branch it was read on alone, `branch`
/// or that one.
fn lookup_here(
    s: &Sluice<'_>,
    worktree: &str,
    id: u64,
    branch: Option<&str>,
) -> Result<(Lookup, Option<String>)> {
    let found = lookup(s, id, branch)?;
    if let (Lookup::Several(several), None) = (&found, branch) {
        if let Some(b) = submitted_here(s, worktree, id, several)? {
            return Ok((s.lookup_on(&b, id)?, Some(b)));
        }
    }
    Ok((found, branch.map(str::to_string)))
}

/// The command that follows submission `id` on `branch` from any folder,
/// as a submit's answer gives it.
fn wait_command(id: u64, branch: &str) -> String {
    format!("sluice wait {id} --branch {branch}")
}

/// Why `--pull-request` given a submission's number is a command line
/// sluice cannot read: it names a pull request into a branch
/// (`a-pull-requests-wait-is-named-by-its-number`).
const PULL_REQUEST_GOES_WITH_A_BRANCH: &str =
    "--pull-request names a pull request into a branch, as sluice wait <branch> --pull-request <n>";

fn branch_goes_with_a_number(target: &str) -> String {
    format!("--branch names the branch of a submission's number; {target} is a branch")
}

/// The words for submission `id` on none of the branches sluice could
/// read, while those `unread` could not be: that line, then each branch
/// with the words it was refused with, whole, as the overview words a
/// branch it could not read.
fn unfound_lines(id: u64, unread: &[Unread]) -> Vec<String> {
    std::iter::once(format!(
        "submission {id} is on none of the branches sluice could read"
    ))
    .chain(
        unread
            .iter()
            .map(|u| format!("{} could not be read: {}", u.branch, u.error)),
    )
    .collect()
}

/// Say that submission `id` is on none of the branches sluice could read,
/// naming each it could not, and never that there is no such submission,
/// since whether there is one is not known
/// (`a-branch-that-cannot-be-read-is-refused-alone`);
/// exit [`INTERNAL`]. Under `--json`, the internal error document, its
/// message the lines joined by `; `, next `sluice overview`.
fn unfound(id: u64, unread: &[Unread], json: bool, out: &mut dyn Write) -> Result<i32> {
    let lines = unfound_lines(id, unread);
    let text = lines.join(if json { "; " } else { "\n" });
    let next = ["sluice overview".to_string()];
    told::tell(out, json, Kind::Internal, &text, &next)?;
    Ok(INTERNAL)
}

/// The words for submission `id` on more than one branch, which names
/// none of them alone (`a-number-two-branches-hold-names-neither-alone`):
/// the refusal naming each branch that holds it, in the records' order,
/// and the command `ask` with `--branch` for the first, then each branch
/// that could not be read with the words it was refused with, as
/// [`unfound_lines`] words them.
fn several_lines(id: u64, ask: &str, several: &Several) -> Vec<String> {
    let first = several.branches.first().map_or("", String::as_str);
    std::iter::once(format!(
        "refused: submission {id} is on more than one branch: {}; name one with --branch, \
         as {ask} {id} --branch {first}",
        several.branches.join(", ")
    ))
    .chain(
        several
            .unread
            .iter()
            .map(|u| format!("{} could not be read: {}", u.branch, u.error)),
    )
    .collect()
}

/// Refuse submission `id`, which more than one branch holds, naming each
/// and each branch that could not be read; exit `code`, `2` as every
/// refusal of `status`, `amend` and `withdraw`, and [`USAGE`] for a wait,
/// whose `2` is a conflict. Under `--json`, the refused document, its
/// message the lines joined by `; `, and next `ask` with `--branch` once
/// for each branch that holds it.
fn refuse_several(
    id: u64,
    ask: &str,
    several: &Several,
    json: bool,
    code: i32,
    out: &mut dyn Write,
) -> Result<i32> {
    let lines = several_lines(id, ask, several);
    let text = lines.join(if json { "; " } else { "\n" });
    let next: Vec<String> = several
        .branches
        .iter()
        .map(|b| format!("{ask} {id} --branch {b}"))
        .collect();
    told::tell(out, json, Kind::Refused, &text, &next)?;
    Ok(code)
}

/// The commands a refusal for another's submission `id` moves on with:
/// `ask` again as its agent, or as the operator. Read on `branch` alone
/// where the command was given it.
fn owner_next(s: &Sluice<'_>, id: u64, branch: Option<&str>, ask: &str) -> Result<Vec<String>> {
    let agent = match state(s, id, branch)? {
        Some(sub) => sub.from.agent,
        None => "<agent>".into(),
    };
    Ok(vec![
        format!("{ask} --as {agent}"),
        format!("{ask} --as operator"),
    ])
}

/// Who may ask for submission `id`'s change, for a refusal to say, read
/// on `branch` alone where the command was given it.
fn owner(s: &Sluice<'_>, id: u64, branch: Option<&str>) -> Result<String> {
    Ok(match state(s, id, branch)? {
        Some(sub) => format!("ask --as {}, its agent, or --as operator", sub.from.agent),
        None => "ask --as its agent, or --as operator".into(),
    })
}

/// This worktree's last submission to `branch`, as `submit --status` and
/// `sluice wait <branch>` find it: from the live records first, the
/// branch's history only when they hold nothing from it. `Err` with the
/// worktree's branch when it submitted nothing there.
fn last_submitted(
    s: &Sluice<'_>,
    worktree: &str,
    branch: &str,
) -> Result<std::result::Result<Submission, String>> {
    let from = s.seams().driver.session(worktree)?.from;
    let latest = |subs: &[Submission]| {
        subs.iter()
            .rev()
            .find(|x| x.from.worktree == from.worktree)
            .cloned()
    };
    let found = match latest(&s.status(branch)?.submissions) {
        Some(sub) => Some(sub),
        None => latest(&s.history(branch)?),
    };
    Ok(found.ok_or(from.worktree))
}

/// `doc` with `sends`: the revision a submit from `worktree` would send
/// now, as the core decides it, so a driver reading `--status --json` can
/// tell whether the submission stands at it without deciding that itself.
fn with_sends(
    mut doc: serde_json::Value,
    s: &Sluice<'_>,
    worktree: &str,
) -> Result<serde_json::Value> {
    let session = s.seams().driver.session(worktree)?;
    doc["sends"] = serde_json::to_value(s.submitted_head(&session)?.head)?;
    Ok(doc)
}

fn submitted(
    s: &Sluice<'_>,
    host: &dyn exec::Host,
    clock: &dyn Clock,
    worktree: &str,
    branch: &str,
    json: bool,
    out: &mut dyn Write,
) -> Result<i32> {
    let sub = match last_submitted(s, worktree, branch)? {
        Ok(sub) => sub,
        Err(from) => {
            let text = format!("nothing submitted from {from} to {branch}");
            let next = vec![format!("sluice submit {branch}")];
            let copies = copies_of(s, host, Some(branch))?;
            let (text, next) = words::found_none(&text, &copies, next);
            told::tell(out, json, Kind::NotFound, &text, &next)?;
            return Ok(1);
        }
    };
    let status = s.status(branch)?;
    if json {
        let doc = with_sends(serde_json::to_value(&sub)?, s, worktree)?;
        writeln!(out, "{}", crate::json::pretty(&doc)?)?;
    } else {
        let names = status_names(&status, std::slice::from_ref(&sub));
        let testing = progress::lines(s, branch, Some(sub.id), clock.now(), Some(&names))?;
        write_status(&status, None, &testing, &[sub], &names, None, out)?;
    }
    Ok(0)
}

/// What `submit_pull` does with a worktree's pull request.
#[derive(Clone, Copy)]
enum PullMode<'a> {
    /// Open or update it, titled by `subject` where given, then follow it
    /// to its outcome unless `no_wait`.
    Open {
        no_wait: bool,
        subject: Option<&'a str>,
        priority: i64,
        /// The commit that the head must be.
        expects: Option<&'a str>,
    },
    /// Only say where it stands.
    Status,
}

/// The wait that follows pull request `n` into `branch` from any folder of
/// the repository, on any host: the one handle a request's work keeps
/// from the submit to its landing
/// (`a-pull-requests-wait-is-named-by-its-number`).
fn pull_wait(branch: &str, n: u64) -> String {
    format!("sluice wait {branch} --pull-request {n}")
}

/// What a submit made, as `sluice host` answers it: its exit where it
/// ends, or, for a waiting submit, the wait it follows next.
pub enum Submitted {
    /// It ends with this exit.
    Done(i32),
    /// It waits as `ask` says; `queued` where it said its submission
    /// queued already.
    Wait {
        ask: host_process::protocol::WaitAsk,
        queued: bool,
    },
}

/// What a submit that opened pull requests into `branch` warns of the
/// branch, once for the act; under `--json` on stderr.
fn warn_of_branch(s: &Sluice<'_>, branch: &str, json: bool, out: &mut dyn Write) -> Result<()> {
    let untrusted = s.warns_untrusted(branch);
    warn(
        s.names_no_push(branch).into_iter().chain(untrusted),
        json,
        out,
    )
}

/// Say each of `warnings`; under `--json` on stderr.
fn warn(warnings: impl IntoIterator<Item = String>, json: bool, out: &mut dyn Write) -> Result<()> {
    for w in warnings {
        match json {
            true => telemetry::warn(&format!("sluice: warning: {w}")),
            false => writeln!(out, "warning: {w}")?,
        }
    }
    Ok(())
}

/// `sluice submit` to a branch with pull requests: push the worktree's
/// branch and open or update its pull request, which waits for its
/// conditions, and take it in, as the submit's own first pass; then,
/// unless it does not wait, the wait that follows it, whose steps
/// `sluice host` takes. [`PullMode::Status`] only says where it stands. A
/// branch named as the head opens the request from that branch, reading
/// no worktree, and its outcome is handed over to none: the request
/// carries it (`a-submission-by-name-is-the-branchs-own-work`). A waiting
/// submit takes as its own the first submission of the request it reads;
/// once the request is taken in as another, it waits on its own as
/// `sluice wait <id>` does
/// (`a-wait-reports-its-own-submissions-end-and-never-anothers`).
#[allow(clippy::too_many_arguments)]
fn submit_pull(
    s: &Sluice<'_>,
    host: &dyn exec::Host,
    pulls: &dyn PullRequests,
    clock: &dyn Clock,
    head: &SubmitHead,
    branch: &str,
    mode: PullMode<'_>,
    json: bool,
    confirms: Confirms,
    out: &mut dyn Write,
) -> Result<Submitted> {
    let seams = s.seams();
    // The place the request is found by, and the outcome delivered to: a
    // worktree's; none for a branch named, whose way is the request's.
    let worktree = head.name();
    let delivered_to = match head {
        SubmitHead::Worktree(w) => Some(w.clone()),
        SubmitHead::Branch(_) => None,
    };
    let status = matches!(mode, PullMode::Status);
    let no_wait = matches!(mode, PullMode::Open { no_wait: true, .. });
    // How the host's copy differed from what the submit opened.
    let mut copy = None;
    // The commit that the submit offers.
    let mut offered = None;
    let number = match mode {
        PullMode::Status => match pulls.find(seams, clock, branch, worktree)? {
            Some(n) => n,
            None => {
                let text = format!("no pull request from {worktree} into {branch}");
                let next = [format!("sluice submit {branch}")];
                told::tell(out, json, Kind::NotFound, &text, &next)?;
                return Ok(Submitted::Done(1));
            }
        },
        PullMode::Open {
            subject,
            priority,
            expects,
            ..
        } => match pulls.open(seams, clock, head, branch, subject, priority, expects)? {
            Ok(o) => {
                if !json {
                    writeln!(out, "{}", o.said)?;
                }
                warn_of_branch(s, branch, json, out)?;
                copy = o.copy;
                offered = Some(o.head);
                o.number
            }
            Err(r) => {
                let named = head_name(s, head);
                let text = refusal(&r, worktree, &named, branch, &())?;
                tell_refusal(out, json, &r, &text, branch)?;
                return Ok(Submitted::Done(CONFLICT));
            }
        },
    };
    // The first pass's intake is a submit's own, and `--status`'s: the
    // answer names what it took in. Every other is sluice's host
    // process's. The user, 2026-10-28: a submit that does not wait fails at
    // once on a spent allowance, naming when it ends.
    let intaken = intake(pulls, s, clock, branch, json, out);
    intaken.say(branch);
    if let (Some(e), true) = (intaken.limited, no_wait) {
        return Err(e);
    }
    // The host process is told of the request it takes in.
    if !status {
        host_process::ask::serve(&host_process::Here {
            s,
            host,
            pulls,
            clock,
        });
    }
    let mut pull = host_process::protocol::PullWait {
        branch: branch.to_string(),
        number,
        delivered_to,
        takes_own: !status && !no_wait,
        head: offered,
        ..Default::default()
    };
    let once = PullOnce {
        status,
        no_wait,
        worktree,
        copy: copy.as_ref(),
        json,
        confirms,
    };
    let wait = |pull: host_process::protocol::PullWait| host_process::protocol::WaitAsk {
        target: branch.to_string(),
        worktree: pull.delivered_to.clone(),
        json,
        confirm: confirms == Confirms::Every,
        confirm_landing: confirms == Confirms::Landing,
        copy: copy.clone(),
        pull: Some(Box::new(pull)),
        ..Default::default()
    };
    Ok(match pull_once(s, pulls, clock, &mut pull, &once, out)? {
        Pulled::Ended(code) => Submitted::Done(code),
        Pulled::Open => Submitted::Wait {
            ask: wait(pull),
            queued: false,
        },
        Pulled::Own(own) => Submitted::Wait {
            ask: host_process::protocol::WaitAsk {
                own: Some(host_process::protocol::Followed {
                    id: own.id,
                    branch: own.branch.clone(),
                }),
                pull: None,
                ..wait(pull)
            },
            queued: false,
        },
    })
}

/// `doc` of a pull request with the commit `head` in it, where there is one:
/// the one that was decided, or while none is, the one that the submit offered.
fn with_head(mut doc: serde_json::Value, head: Option<&Rev>) -> serde_json::Value {
    if let Some(head) = head {
        doc["head_revision"] = serde_json::json!(head);
    }
    doc
}

/// The commit that `f` decided, which is not the one that a submit offered
/// where the request moved on since; `None` where `f` decides none.
fn decided_head(f: &Followed) -> Option<Rev> {
    match f {
        Followed::Done(sub, _) => Some(sub.head.clone()),
        Followed::Landed { head, .. } | Followed::SentBack { head, .. } => {
            Some(Rev::new(head.clone()))
        }
        Followed::Open { .. } | Followed::Closed => None,
    }
}

/// How the state of a pull request that waits for something begins.
const WAITING_FOR: &str = "waiting: needs ";

/// The state of a pull request that sluice holds until its head is offered.
const HELD: &str = "waiting: the next submit";

/// How the state of a pull request begins whose submission left the queue,
/// and which waits for a new submit or approval of its head.
const LEFT: [&str; 2] = ["waiting: withdrawn by ", HELD];

/// The state of a pull request that lacks nothing and that `host`, where its
/// name is known, has not taken in yet.
fn to_be_taken_in(host: Option<&str>) -> String {
    match host {
        Some(host) => format!("waiting to be taken in by {host}"),
        None => "waiting to be taken in".into(),
    }
}

/// `title`, the state of a pull request that waits, with the word its head
/// lacks as it is now: `act`, or none where somebody offered it, whatever
/// the title says of it.
fn with_its_word(title: String, act: Option<&str>, host: Option<&str>) -> String {
    let Some(needs) = title.strip_prefix(WAITING_FOR) else {
        return act.map_or(title, |act| format!("{WAITING_FOR}{act}"));
    };
    // The longer of the two first, since it begins with the other.
    let word = ["a submit or an approval", "a submit"]
        .iter()
        .find_map(|w| needs.strip_prefix(w));
    let others = word.map_or(needs, |rest| rest.strip_prefix(", ").unwrap_or(rest));
    match (act, others) {
        (Some(act), "") => format!("{WAITING_FOR}{act}"),
        (Some(act), others) => format!("{WAITING_FOR}{act}, {others}"),
        (None, "") => to_be_taken_in(host),
        (None, others) => format!("{WAITING_FOR}{others}"),
    }
}

/// How a step of a pull request reads it, beside its state.
struct PullOnce<'a> {
    /// `--status`: only say where it stands.
    status: bool,
    /// A submit that does not wait: say where it stands, once.
    no_wait: bool,
    /// The worktree, or the branch named, the request is from.
    worktree: &'a str,
    copy: Option<&'a CopyDiffers>,
    json: bool,
    confirms: Confirms,
}

/// What one read of a pull request a wait follows came to.
enum Pulled {
    /// The wait ends with this exit, its report written.
    Ended(i32),
    /// It stands open and undecided: the wait follows it on.
    Open,
    /// It was taken in as another submission than its own: the wait follows
    /// its own as `sluice wait <id>` does
    /// (`a-wait-reports-its-own-submissions-end-and-never-anothers`).
    Own(Submission),
}

/// One read of the pull request `pull` names, as a step of the wait that
/// follows it, its state kept in `pull` for the next: each state it
/// reaches is said, once, and an outcome is reported, handed over to the
/// worktree whose branch opened it, as [`await_submission`] hands one
/// over. A read the forge could not answer for the retry policy's time
/// ends the wait as it could not read.
fn pull_once(
    s: &Sluice<'_>,
    pulls: &dyn PullRequests,
    clock: &dyn Clock,
    pull: &mut host_process::protocol::PullWait,
    once: &PullOnce<'_>,
    out: &mut dyn Write,
) -> Result<Pulled> {
    let seams = s.seams();
    let json = once.json;
    let (status, no_wait) = (once.status, once.no_wait);
    let copy = once.copy;
    let worktree = once.worktree;
    let branch = pull.branch.clone();
    let branch = branch.as_str();
    let number = pull.number;
    let delivered_to = pull.delivered_to.clone();
    let delivered_to = delivered_to.as_deref();
    let follows_for = pull.follows_for.clone();
    let follows_for = follows_for.as_ref();
    let what = format!("#{number}");
    // The wait that follows it by its number, from any folder
    // (`a-pull-requests-wait-is-named-by-its-number`); `sluice wait <id>`
    // for a wait that follows it for submission `<id>`.
    let again = match follows_for {
        Some(own) => format!("sluice wait {}", own.id),
        None => pull_wait(branch, number),
    };
    let followed = match pulls.follow(seams, clock, branch, number) {
        Ok(f) => f,
        Err(e) if no_wait || status => return Err(e),
        Err(e) if waited_out(&e) => return Ok(Pulled::Ended(WAITING)),
        Err(e) => {
            let code = could_not_read(&unread(e)?, &what, &again, json, out)?;
            return Ok(Pulled::Ended(code));
        }
    };
    match followed {
        Followed::Done(sub, names) => {
            if status && json {
                let doc = with_sends(serde_json::to_value(&sub)?, s, worktree)?;
                writeln!(out, "{}", crate::json::pretty(&doc)?)?;
                return Ok(Pulled::Ended(0));
            }
            if status {
                let status = s.status(branch)?;
                let names = status_names(&status, std::slice::from_ref(&sub));
                let testing = progress::lines(s, branch, Some(sub.id), clock.now(), Some(&names))?;
                write_status(
                    &status,
                    None,
                    &testing,
                    std::slice::from_ref(&sub),
                    &names,
                    None,
                    out,
                )?;
                return Ok(Pulled::Ended(0));
            }
            // A wait that follows the request for its own ends with its
            // own, the submission decided what carried its work, or the
            // request where it is its own
            // (`a-wait-reports-its-own-submissions-end-and-never-anothers`).
            if let Some(own) = follows_for {
                let (end, by) = match sub.id == own.id {
                    true => {
                        let end = match sub.state {
                            State::Landed => RequestEnd::Landed,
                            State::Conflict => RequestEnd::Conflict,
                            _ => RequestEnd::Failed,
                        };
                        (sub, CarriedBy::Request(number, end))
                    }
                    false => {
                        let by = CarriedBy::Entry(sub);
                        (own_end(s, own.clone(), Some(&by))?, by)
                    }
                };
                let code = report_delivering(
                    s,
                    delivered_to,
                    end,
                    branch,
                    &names,
                    Some(&by),
                    copy,
                    json,
                    once.confirms,
                    out,
                )?;
                return Ok(Pulled::Ended(code));
            }
            match &pull.own {
                Some(own) if pull.takes_own && own.id != sub.id => {
                    return Ok(Pulled::Own(own.clone()));
                }
                _ => {}
            }
            // The request was opened from this worktree's branch, so the
            // outcome a waiting submit reports is its own; a branch
            // named's is no one's
            // (`a-submission-by-name-is-the-branchs-own-work`).
            let code = report_delivering(
                s,
                delivered_to,
                sub,
                branch,
                &names,
                None,
                copy,
                json,
                once.confirms,
                out,
            )?;
            return Ok(Pulled::Ended(code));
        }
        // `--status` says where it stands, and exits 0, as it does where
        // this host takes the request in; a wait and a waiting submit
        // report the outcome with its exit.
        f @ (Followed::Landed { .. } | Followed::SentBack { .. }) if status => {
            let code = across_status(s, worktree, number, branch, &f, copy, json, out)?;
            return Ok(Pulled::Ended(code));
        }
        // A wait that follows the request for its own ends with its own,
        // landed where the branch holds its head.
        f @ (Followed::Landed { .. } | Followed::SentBack { .. } | Followed::Closed)
            if follows_for.is_some() =>
        {
            let own = follows_for.expect("the submission it follows for");
            let end = match f {
                Followed::Landed { .. } => RequestEnd::Landed,
                Followed::SentBack { conflict: true, .. } => RequestEnd::Conflict,
                Followed::SentBack { .. } => RequestEnd::Failed,
                _ => RequestEnd::Closed,
            };
            let by = CarriedBy::Request(number, end);
            let own = own_end(s, own.clone(), Some(&by))?;
            let code = report_delivering(
                s,
                delivered_to,
                own,
                branch,
                &BTreeMap::new(),
                Some(&by),
                copy,
                json,
                once.confirms,
                out,
            )?;
            return Ok(Pulled::Ended(code));
        }
        f @ (Followed::Landed { .. } | Followed::SentBack { .. }) => {
            let code = across(number, branch, &f, copy, json, out)?;
            return Ok(Pulled::Ended(code));
        }
        Followed::Closed => {
            if json {
                let doc = serde_json::json!({
                    "pull_request": number, "branch": branch, "state": "closed",
                });
                let doc = with_head(doc, pull.head.as_ref());
                writeln!(out, "{}", crate::json::line(&with_copy(doc, copy)?))?;
            } else {
                writeln!(out, "#{number} was closed without landing")?;
            }
            return Ok(Pulled::Ended(FAILED));
        }
        Followed::Open {
            title,
            lines,
            taken_in_by,
            queue,
            submission,
            names,
            head,
            draft,
        } => {
            // Where another host takes it in, the host the mark names and
            // the queue its check carries, said again only when it changes.
            pull.there = pulls
                .elsewhere(branch)
                .then_some(There { taken_in_by, queue });
            if let (false, Some(t)) = (json, &pull.there) {
                let line = t.line(number, branch);
                if pull.said_there.as_ref() != Some(&line) {
                    writeln!(out, "{line}")?;
                    pull.said_there = Some(line);
                }
            }
            // Taken in on the head just pushed: the submission is the
            // answer, as a no-wait submit's on any branch, with the pull
            // request beside it.
            if let (true, Some(sub)) = (no_wait, &submission) {
                let ahead: Vec<u64> = s
                    .status(branch)?
                    .submissions
                    .iter()
                    .filter(|x| x.id < sub.id && !x.state.is_out())
                    .map(|x| x.id)
                    .collect();
                if json {
                    // The wait that follows the request from any folder,
                    // beside the submission.
                    let doc = serde_json::json!({
                        "id": sub.id, "head_revision": sub.head, "branch": branch,
                        "ahead": ahead, "pull_request": number, "wait": pull_wait(branch, number),
                    });
                    writeln!(out, "{}", crate::json::line(&with_copy(doc, copy)?))?;
                } else {
                    let name = |i: u64| names.get(&i).cloned().unwrap_or_else(|| format!("#{i}"));
                    let ahead = queued_ahead(&ahead, name);
                    writeln!(
                        out,
                        "submission {} to {branch} from #{number} · {ahead}",
                        sub.id
                    )?;
                    writeln!(out, "wait: {}", pull_wait(branch, number))?;
                }
                return Ok(Pulled::Ended(0));
            }
            // Its own is the first submission of the request it reads;
            // taken in as another, it waits on its own.
            if let (true, Some(e)) = (pull.takes_own, &submission) {
                match &pull.own {
                    None => pull.own = Some(e.clone()),
                    Some(own) if own.id != e.id => return Ok(Pulled::Own(own.clone())),
                    Some(_) => {}
                }
            }
            // Sluice's check is as the host that leads the branch last
            // posted it, or is not posted yet, so whether anybody offered
            // the head, which decides whether a run again submits it or
            // follows it, is read now.
            let title = if status && json && !draft && submission.is_none() {
                let host = pull.there.as_ref().and_then(|t| t.taken_in_by.as_ref());
                let host = host.map(|t| t.host.as_str());
                if title == "waiting" || title.starts_with(WAITING_FOR) {
                    let act = pulls.unoffered(seams, clock, branch, number)?;
                    with_its_word(title, act, host)
                } else if title == to_be_taken_in(host) {
                    // Held by the host that leads, and out of draft: by a
                    // submit's ready mark, or by one that offers nothing.
                    match pulls.unoffered(seams, clock, branch, number)? {
                        Some(_) => HELD.into(),
                        None => title,
                    }
                } else if LEFT.iter().any(|w| title.starts_with(w))
                    && pulls.offered_again(seams, clock, branch, number)?
                {
                    to_be_taken_in(host)
                } else {
                    title
                }
            } else {
                title
            };
            let now = (title, lines);
            if pull.last.as_ref() != Some(&now) {
                if json && status {
                    // Its head and draft mark, for a driver to tell
                    // whether it stands at what the worktree would send.
                    let doc = serde_json::json!({
                        "pull_request": number, "branch": branch, "state": now.0,
                        "head": head, "draft": draft, "wait": pull_wait(branch, number),
                    });
                    let doc = with_sends(There::with(doc, pull.there.as_ref())?, s, worktree)?;
                    writeln!(out, "{}", crate::json::line(&with_copy(doc, copy)?))?;
                } else if json && no_wait {
                    let doc = serde_json::json!({
                        "pull_request": number, "branch": branch, "state": now.0,
                        "wait": pull_wait(branch, number),
                    });
                    let doc = with_head(doc, pull.head.as_ref());
                    let doc = There::with(doc, pull.there.as_ref())?;
                    writeln!(out, "{}", crate::json::line(&with_copy(doc, copy)?))?;
                } else if !json {
                    writeln!(out, "{}", now.0)?;
                    for l in &now.1 {
                        writeln!(out, "  {l}")?;
                    }
                }
                pull.last = Some(now);
            }
            pull.taken = submission.map(|x| x.id);
        }
    }
    if no_wait || status {
        // The request still open and undecided, the wait that follows
        // it, on a line of its own after its state.
        if !json {
            writeln!(out, "wait: {}", pull_wait(branch, number))?;
        }
        return Ok(Pulled::Ended(0));
    }
    Ok(Pulled::Open)
}

/// A wait on the pull request `pull` names that stops with `code`, out of
/// time or stopped: taken in, its submission's record as it stands now,
/// as `sluice wait <id>` ends; otherwise the document `--status` prints,
/// or where to read it again. A wait that follows the request for its own
/// ends with its own record, and what carries its work as it stands.
fn pull_still(
    s: &Sluice<'_>,
    pull: &host_process::protocol::PullWait,
    copy: Option<&CopyDiffers>,
    json: bool,
    code: i32,
    out: &mut dyn Write,
) -> Result<i32> {
    let (branch, number) = (pull.branch.as_str(), pull.number);
    let sub = match pull.taken {
        Some(id) => s.state_on(branch, id)?,
        None => None,
    };
    if let Some(own) = &pull.follows_for {
        let by = match sub {
            Some(e) => CarriedBy::Entry(e),
            None => CarriedBy::Request(number, RequestEnd::Open),
        };
        if json {
            let doc = with_copy(serde_json::to_value(own)?, copy)?;
            let doc = with_carried(doc, Some(&by));
            writeln!(out, "{}", crate::json::pretty(&doc)?)?;
        } else {
            writeln!(out, "still waiting: sluice wait {}", own.id)?;
        }
        return Ok(code);
    }
    if let Some(sub) = sub {
        if json {
            writeln!(out, "{}", record_json(&sub, copy, &faults_of(s, &sub))?)?;
        } else {
            writeln!(out, "still waiting: sluice wait {}", sub.id)?;
        }
    } else if json {
        let state = pull.last.as_ref().map_or("waiting", |l| l.0.as_str());
        let doc = serde_json::json!({
            "pull_request": number, "branch": branch, "state": state,
            "wait": pull_wait(branch, number),
        });
        let doc = with_head(doc, pull.head.as_ref());
        let doc = There::with(doc, pull.there.as_ref())?;
        writeln!(out, "{}", crate::json::line(&with_copy(doc, copy)?))?;
    } else {
        writeln!(out, "still open: #{number}; {}", pull_wait(branch, number))?;
    }
    Ok(code)
}

/// The pull request a wait on `target` follows where it names no
/// submission: pull request `number` where the wait names one, from any
/// folder, its outcome still handed over to the worktree the wait runs
/// for; else the one the worktree's branch opened. `Err` with the wait's
/// exit, its words written, where it follows none.
fn pull_of(
    s: &Sluice<'_>,
    pulls: &dyn PullRequests,
    clock: &dyn Clock,
    target: &str,
    number: Option<u64>,
    worktree: &str,
    json: bool,
    out: &mut dyn Write,
) -> Result<std::result::Result<host_process::protocol::PullWait, i32>> {
    let found = match number {
        // A branch that takes no pull requests, or a forge that holds no
        // such one into it, follows nothing.
        Some(n) => match takes_pulls(s, target)? {
            false => Ok(None),
            true => pulls
                .holds(s.seams(), clock, target, n)
                .map(|held| held.then_some(n)),
        },
        None => pulls.find(s.seams(), clock, target, worktree),
    };
    let found = match found {
        Ok(found) => found,
        Err(e) => {
            if waited_out(&e) {
                return Ok(Err(WAITING));
            }
            let (what, again) = match number {
                Some(n) => (format!("#{n}"), pull_wait(target, n)),
                None => (
                    format!("the pull request from {worktree} into {target}"),
                    format!("sluice wait {target}"),
                ),
            };
            return Ok(Err(could_not_read(&unread(e)?, &what, &again, json, out)?));
        }
    };
    let Some(n) = found else {
        let (text, next) = match number {
            Some(n) => (format!("no pull request #{n} into {target}"), vec![]),
            None => (
                format!("no pull request from {worktree} into {target}"),
                vec![format!("sluice submit {target}")],
            ),
        };
        told::tell(out, json, Kind::NotFound, &text, &next)?;
        return Ok(Err(FAILED));
    };
    Ok(Ok(host_process::protocol::PullWait {
        branch: target.to_string(),
        number: n,
        delivered_to: Some(worktree.to_string()),
        takes_own: true,
        ..Default::default()
    }))
}

/// `sluice submit` of several worktrees to a branch with pull requests:
/// every worktree's branch pushed and its pull request opened or updated,
/// each marked one of the group, or none when any worktree is refused;
/// then every pull request marked ready and queued, each submission said
/// after its pull request, or none when any falls short of its conditions,
/// each such named (`several-heads-submitted-as-one-act-are-taken-all-or-none`).
/// It takes them in, as its own first pass, and says where each stands;
/// then, unless `no_wait`, the wait that follows each, whose steps
/// `sluice host` takes until every one is decided, and which reports each
/// one's outcome in the order given.
#[allow(clippy::too_many_arguments)]
fn submit_pull_group(
    s: &Sluice<'_>,
    host: &dyn exec::Host,
    pulls: &dyn PullRequests,
    clock: &dyn Clock,
    req: GroupRequest,
    no_wait: bool,
    json: bool,
    out: &mut dyn Write,
) -> Result<Submitted> {
    let seams = s.seams();
    let branch = &req.branch;
    let names = req.names();
    let opened = match pulls.open_group(
        seams,
        clock,
        &names,
        &req.subjects,
        branch,
        req.priority,
        &req.expects,
    )? {
        Ok(o) => o,
        Err(GroupRefused::Worktrees(refused)) => {
            return Ok(Submitted::Done(refused_group(
                s,
                &req,
                &refused,
                &(),
                json,
                out,
            )?))
        }
        Err(GroupRefused::Short { opened, short }) => {
            let code = short_group(&req, &opened, &short, json, out)?;
            warn_of_branch(s, branch, json, out)?;
            return Ok(Submitted::Done(code));
        }
    };
    if !json {
        // What is queued ahead is named as on a pull request: the act's
        // own by their pull requests, the rest as intake last read them.
        let ours: BTreeMap<u64, u64> = opened
            .iter()
            .filter_map(|o| Some((o.submission.as_ref()?.id, o.number)))
            .collect();
        let others = opened
            .iter()
            .filter_map(|o| o.submission.as_ref())
            .any(|a| a.ahead.iter().any(|i| !ours.contains_key(i)));
        let names = match others.then(|| pulls.follow(seams, clock, branch, opened[0].number)) {
            Some(Ok(Followed::Open { names, .. } | Followed::Done(_, names))) => names,
            _ => BTreeMap::new(),
        };
        let name = |i: u64| match ours.get(&i) {
            Some(n) => format!("#{n}"),
            None => names.get(&i).cloned().unwrap_or_else(|| format!("#{i}")),
        };
        for o in &opened {
            writeln!(out, "{}", o.said)?;
            if let Some(a) = &o.submission {
                let ahead = queued_ahead(&a.ahead, name);
                writeln!(
                    out,
                    "submission {} to {branch} from #{} · {ahead}",
                    a.id, o.number
                )?;
            }
        }
    }
    warn_of_branch(s, branch, json, out)?;
    let mut group = host_process::protocol::PullGroupWait {
        branch: branch.clone(),
        told: None,
        items: names
            .iter()
            .zip(&opened)
            .map(|(w, o)| host_process::protocol::PullItem {
                number: o.number,
                worktree: w.clone(),
                copy: o.copy.clone(),
                head: Some(o.head.clone()),
                id: o.submission.as_ref().map(|a| a.id),
                ahead: o
                    .submission
                    .as_ref()
                    .map(|a| a.ahead.clone())
                    .unwrap_or_default(),
                decided: None,
                last: None,
                there: None,
                said_there: None,
            })
            .collect(),
    };
    // As `submit_pull`, the first pass's intake the submit's own, every
    // other sluice's host process's.
    let intaken = intake(pulls, s, clock, branch, json, out);
    intaken.say(branch);
    if let (Some(e), true) = (intaken.limited, no_wait) {
        return Err(e);
    }
    // The host process is told of the requests it takes in.
    host_process::ask::serve(&host_process::Here {
        s,
        host,
        pulls,
        clock,
    });
    let stopped = pulls_once(s, pulls, clock, &mut group, no_wait, json, out)?;
    if no_wait || stopped.is_some() || group.items.iter().all(|i| i.decided.is_some()) {
        return Ok(Submitted::Done(pulls_end(
            s, &group, stopped, no_wait, json, out,
        )?));
    }
    Ok(Submitted::Wait {
        ask: host_process::protocol::WaitAsk {
            target: branch.clone(),
            json,
            pulls: Some(Box::new(group)),
            ..Default::default()
        },
        queued: false,
    })
}

/// One read of each pull request of `group` not yet decided, as a step of
/// the wait that follows them: each state it reaches said once, and each
/// decided kept. `Some` with the wait's exit where a read the forge could
/// not answer for the retry policy's time stops it, said on stderr.
fn pulls_once(
    s: &Sluice<'_>,
    pulls: &dyn PullRequests,
    clock: &dyn Clock,
    group: &mut host_process::protocol::PullGroupWait,
    no_wait: bool,
    json: bool,
    out: &mut dyn Write,
) -> Result<Option<i32>> {
    let seams = s.seams();
    let branch = group.branch.clone();
    let branch = branch.as_str();
    let what = hashes(
        &group.items.iter().map(|o| o.number).collect::<Vec<_>>(),
        None,
        &mut BTreeSet::new(),
    );
    let again = format!("sluice wait {branch}");
    for o in group.items.iter_mut() {
        if o.decided.is_some() {
            continue;
        }
        let followed = match pulls.follow(seams, clock, branch, o.number) {
            Ok(f) => f,
            Err(e) if no_wait => return Err(e),
            Err(e) => {
                let e = unread(e)?;
                let code = could_not_read(&e, &what, &again, false, &mut std::io::sink())?;
                return Ok(Some(code));
            }
        };
        match followed {
            Followed::Open {
                title,
                lines,
                taken_in_by,
                queue,
                ..
            } => {
                // Where another host takes it in, as `submit_pull`'s.
                o.there = pulls
                    .elsewhere(branch)
                    .then_some(There { taken_in_by, queue });
                if let (false, Some(t)) = (json, &o.there) {
                    let line = t.line(o.number, branch);
                    if o.said_there.as_ref() != Some(&line) {
                        writeln!(out, "{line}")?;
                        o.said_there = Some(line);
                    }
                }
                let now = (title, lines);
                if o.last.as_ref() != Some(&now) {
                    if !json {
                        writeln!(out, "#{} {}", o.number, now.0)?;
                        for l in &now.1 {
                            writeln!(out, "  {l}")?;
                        }
                    }
                    o.last = Some(now);
                }
                // Still open and undecided, the wait that follows it, after
                // its state.
                if no_wait && !json {
                    writeln!(out, "wait: {}", pull_wait(branch, o.number))?;
                }
            }
            followed => o.decided = Some(followed),
        }
    }
    Ok(None)
}

/// How the wait on `group` ends, with `stopped` where it stopped before
/// every one was decided: under `--json`, one document of every pull
/// request as it stands; then, unless the submit does not wait, each one's
/// outcome in the order given, the exit the first's, in that order, that
/// did not land.
fn pulls_end(
    s: &Sluice<'_>,
    group: &host_process::protocol::PullGroupWait,
    stopped: Option<i32>,
    no_wait: bool,
    json: bool,
    out: &mut dyn Write,
) -> Result<i32> {
    let branch = group.branch.as_str();
    let state = |o: &host_process::protocol::PullItem| {
        o.last
            .as_ref()
            .map_or("waiting".to_string(), |l| l.0.clone())
    };
    if json {
        let mut items = Vec::new();
        for o in &group.items {
            let mut item = match &o.decided {
                Some(Followed::Done(sub, _)) => serde_json::to_value(sub)?,
                Some(Followed::Closed) => serde_json::json!({ "state": "closed" }),
                Some(f @ (Followed::Landed { .. } | Followed::SentBack { .. })) => across_json(f),
                _ => There::with(serde_json::json!({ "state": state(o) }), o.there.as_ref())?,
            };
            let decided = o.decided.as_ref().and_then(decided_head);
            item = with_head(item, decided.as_ref().or(o.head.as_ref()));
            item["worktree"] = serde_json::json!(o.worktree);
            item["pull_request"] = serde_json::json!(o.number);
            if o.decided.is_none() {
                item["wait"] = serde_json::json!(pull_wait(branch, o.number));
            }
            if let (true, Some(id)) = (no_wait, o.id) {
                item["id"] = serde_json::json!(id);
                item["ahead"] = serde_json::json!(o.ahead);
            }
            items.push(with_copy(item, o.copy.as_ref())?);
        }
        let doc = serde_json::json!({ "branch": branch, "submissions": items });
        writeln!(out, "{}", crate::json::pretty(&doc)?)?;
    }
    if no_wait {
        return Ok(0);
    }
    // Each one's outcome in the order given; the exit is the first's, in
    // that order, that did not land.
    let mut code = LANDED;
    for o in &group.items {
        let n = o.number;
        if !json {
            writeln!(out, "#{n} from {}:", o.worktree)?;
        }
        let this = match &o.decided {
            Some(Followed::Done(sub, _)) if json => exit_for(sub),
            Some(Followed::Done(sub, names)) => {
                report(s, sub, branch, names, None, None, None, false, out)?
            }
            Some(f @ (Followed::Landed { .. } | Followed::SentBack { .. })) if json => {
                across_exit(f)
            }
            Some(f @ (Followed::Landed { .. } | Followed::SentBack { .. })) => {
                across_lines(f, out)?;
                across_exit(f)
            }
            Some(Followed::Closed) => {
                if !json {
                    writeln!(out, "#{n} was closed without landing")?;
                }
                FAILED
            }
            _ => {
                // The wait that follows it by its number.
                if !json {
                    writeln!(out, "still open: #{n}; {}", pull_wait(branch, n))?;
                }
                LANDED
            }
        };
        if code == LANDED {
            code = this;
        }
    }
    Ok(stopped.unwrap_or(code))
}

/// Where a pull request another host takes in stands, as a wait last read
/// it: the host that keeps its branch, as the branch's records name it,
/// and the queue sluice's check on its head carries.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct There {
    taken_in_by: Option<TakenInBy>,
    queue: Option<Queue>,
}

impl There {
    /// Pull request `n` into `branch` in words: the submission the check
    /// names on the host that posted it, taken in by the host that keeps
    /// the branch; or that it waits to be taken in by that host.
    fn line(&self, n: u64, branch: &str) -> String {
        let held = self
            .queue
            .as_ref()
            .filter(|q| q.taken_in)
            .and_then(|q| Some((q.submission?, &q.host)));
        let by = self.taken_in_by.as_ref().map(|t| t.host.clone());
        let none = format!("no host keeps {branch} yet");
        match (held, by) {
            (Some((id, host)), Some(by)) => {
                format!("#{n} is submission {id} on {host}, taken in by {by}")
            }
            (Some((id, host)), None) => format!("#{n} is submission {id} on {host}; {none}"),
            (None, Some(by)) => format!("#{n} waits to be taken in by {by}"),
            (None, None) => format!("#{n} waits to be taken in; {none}"),
        }
    }

    /// `doc` with `taken_in_by` and `queue`, `null` where neither reads,
    /// for a pull request another host takes in; `doc` as it is otherwise.
    fn with(mut doc: serde_json::Value, there: Option<&There>) -> Result<serde_json::Value> {
        if let Some(t) = there {
            doc["taken_in_by"] = serde_json::to_value(&t.taken_in_by)?;
            doc["queue"] = serde_json::to_value(&t.queue)?;
        }
        Ok(doc)
    }
}

/// The outcome GitHub shows of pull request `number`, which another
/// host took in: said with the words a submission's report gives for the
/// same outcome, as sluice's check on its head names it, and its exit.
fn across(
    number: u64,
    branch: &str,
    f: &Followed,
    copy: Option<&CopyDiffers>,
    json: bool,
    out: &mut dyn Write,
) -> Result<i32> {
    if json {
        let mut doc = with_head(across_json(f), decided_head(f).as_ref());
        doc["pull_request"] = serde_json::json!(number);
        doc["branch"] = serde_json::json!(branch);
        writeln!(out, "{}", crate::json::line(&with_copy(doc, copy)?))?;
    } else {
        across_lines(f, out)?;
    }
    Ok(across_exit(f))
}

/// `--status` of pull request `number`, which another host landed or sent
/// back: under `json`, [`across_json`]'s document with the check's
/// summary, the head and draft mark the forge holds, and `sends`, the
/// revision a submit from `worktree` would send now, so a driver reads it
/// as it reads a decided submission's record, landed standing at `sends`
/// and sent back standing nowhere; otherwise the check's title and summary
/// in words. It exits 0, as `--status` does wherever it finds the
/// worktree's pull request.
#[allow(clippy::too_many_arguments)]
fn across_status(
    s: &Sluice<'_>,
    worktree: &str,
    number: u64,
    branch: &str,
    f: &Followed,
    copy: Option<&CopyDiffers>,
    json: bool,
    out: &mut dyn Write,
) -> Result<i32> {
    let (summary, head, draft) = match f {
        Followed::Landed {
            summary,
            head,
            draft,
            ..
        }
        | Followed::SentBack {
            summary,
            head,
            draft,
            ..
        } => (summary, head, *draft),
        _ => return Ok(0),
    };
    if json {
        let mut doc = across_json(f);
        doc["summary"] = serde_json::json!(summary);
        doc["pull_request"] = serde_json::json!(number);
        doc["branch"] = serde_json::json!(branch);
        doc["head"] = serde_json::json!(head);
        doc["draft"] = serde_json::json!(draft);
        let doc = with_sends(doc, s, worktree)?;
        writeln!(out, "{}", crate::json::line(&with_copy(doc, copy)?))?;
        return Ok(0);
    }
    across_lines(f, out)?;
    if let Followed::Landed { summary, .. } = f {
        for l in summary.lines().filter(|l| !l.trim().is_empty()) {
            writeln!(out, "  {l}")?;
        }
    }
    Ok(0)
}

/// [`across`]'s words: `passed · landed as …` for a landing, and
/// sluice's check's title and summary for a pull request sent back.
fn across_lines(f: &Followed, out: &mut dyn Write) -> Result<()> {
    match f {
        Followed::Landed { title, .. } => writeln!(out, "passed · {title}")?,
        Followed::SentBack { title, summary, .. } => {
            writeln!(out, "{title}")?;
            for l in summary.lines().filter(|l| !l.trim().is_empty()) {
                writeln!(out, "  {l}")?;
            }
        }
        _ => {}
    }
    Ok(())
}

/// [`across`]'s document: the state, and sluice's check's title.
fn across_json(f: &Followed) -> serde_json::Value {
    match f {
        Followed::Landed { title, .. } => serde_json::json!({ "state": "landed", "title": title }),
        Followed::SentBack {
            conflict,
            title,
            summary,
            ..
        } => serde_json::json!({
            "state": if *conflict { "conflict" } else { "failed" },
            "title": title,
            "summary": summary,
        }),
        _ => serde_json::json!({}),
    }
}

/// [`across`]'s exit, a submission's for the same outcome.
fn across_exit(f: &Followed) -> i32 {
    match f {
        Followed::Landed { .. } => LANDED,
        Followed::SentBack { conflict: true, .. } => CONFLICT,
        _ => FAILED,
    }
}

/// The records seam of a sluice, for reading the log.
fn s_state<'a>(s: &'a Sluice<'a>) -> &'a dyn sluice_seams::State {
    s.seams().state
}

/// The forge's refusal of the landing that holds `branch`'s submission
/// `id`, as the branch's records keep it, or, once the landing has gone
/// from them, as its `forge_refused` line logged it.
fn landing_refusal(
    s: &Sluice<'_>,
    branch: &str,
    id: u64,
) -> Result<Option<sluice_core::records::LandingRefused>> {
    let snap = sluice_seams::State::read(s_state(s), branch)?;
    let log = sluice_core::line::Line::read_log(&snap)?;
    let line = sluice_core::line::Line::load(branch, snap)?;
    if let Some(r) = line.refusal_of(id) {
        return Ok(Some(r.clone()));
    }
    Ok(log.iter().rev().find_map(|l| match &l.event {
        Event::ForgeRefused { ids, words } if ids.contains(&id) => {
            Some(sluice_core::records::LandingRefused {
                words: words.clone(),
                at: l.at.clone(),
            })
        }
        _ => None,
    }))
}

fn exit_for(sub: &Submission) -> i32 {
    match sub.state {
        State::Landed => LANDED,
        State::Conflict => CONFLICT,
        State::Withdrawn => WITHDRAWN,
        State::Refused => REFUSED,
        _ => FAILED,
    }
}

/// A failed task as a person reads it: its system where the policy names
/// one, and `(flaky)` when its key holds both outcomes.
/// Where what each failed test of a blamed submission printed is kept,
/// and for one read as flaky the run it contradicts and where that is
/// kept; then where what each failed run printed is kept, or that it was
/// gone before sluice read it
/// (`a-failed-checks-output-is-kept-for-the-last-twenty-failed-combinations`).
/// The rows a wait and `sluice status <id>` both print.
fn write_logs(sub: &Submission, out: &mut dyn Write) -> Result<()> {
    for f in &sub.failed {
        let Some(k) = &f.flaky else {
            if let Some(at) = &f.log {
                writeln!(out, "  log of {}: {at}", failed_name(f))?;
            }
            continue;
        };
        let word = words::outcome;
        writeln!(out, "  {}", words::flaky(&f.task, k))?;
        if let Some(at) = &f.log {
            writeln!(out, "  log of this run: {at}")?;
        }
        if let Some(at) = &k.other.log {
            writeln!(out, "  log of the run that {}: {at}", word(k.other.outcome))?;
        }
    }
    for r in &sub.run_logs {
        let line = match &r.log {
            Some(at) => words::run_log(r.system.as_deref(), at),
            None => words::no_run_log(r.system.as_deref()),
        };
        writeln!(out, "  {line}")?;
    }
    Ok(())
}

fn failed_name(f: &sluice_core::records::FailedTask) -> String {
    let mut name = f.task.clone();
    if let Some(s) = &f.system {
        name.push_str(&format!(" ({s})"));
    }
    if f.flaky.is_some() {
        name.push_str(" (flaky)");
    } else if f.not_run.is_some() {
        name.push_str(" (could not run)");
    }
    name
}

/// A branch's landing the forge refused, held: its submissions and the
/// forge's refusal
/// (`a-landing-the-forge-refused-is-held-with-its-words-for-its-submitters`).
type HeldLanding = (Vec<u64>, sluice_core::records::LandingRefused);

/// What a row says of `s` after its columns, naming the submissions it
/// names as `names` and `said` do; `held`, the branch's landing the forge
/// refused, where the reader read it.
fn detail(
    branch: &str,
    s: &Submission,
    held: Option<&HeldLanding>,
    names: Option<&Names>,
    said: &mut BTreeSet<u64>,
) -> String {
    let shown = detail_of_state(branch, s, held, names, said);
    // What work no check reads at the branch's revision waits behind,
    // until it lands (`work-no-required-check-reads-lands-beside-the-chain`).
    match &s.beside {
        Some(Beside::Behind { behind, why }) if !s.state.is_out() => {
            let waits = words::waits_beside(*behind, *why);
            match shown.is_empty() {
                true => waits,
                false => format!("{shown} · {waits}"),
            }
        }
        _ => shown,
    }
}

/// What `detail` says of a submission in its state alone.
fn detail_of_state(
    branch: &str,
    s: &Submission,
    held: Option<&HeldLanding>,
    names: Option<&Names>,
    said: &mut BTreeSet<u64>,
) -> String {
    match s.state {
        State::Failed => {
            // As a waiting submit names it.
            let tasks: Vec<String> = s.failed.iter().map(failed_name).collect();
            let what = if tasks.is_empty() {
                s.result.clone().unwrap_or_default()
            } else {
                tasks.join(", ")
            };
            match &s.tested {
                Some(t) => format!("{what} on {}", t.combination.short()),
                None => what,
            }
        }
        State::Testing | State::Passed => {
            let tested = s
                .tested
                .as_ref()
                .map(|t| combination(branch, &t.submissions, names, said))
                .unwrap_or_default();
            // What a held submission waits for, and until when
            // (`a-passed-candidate-waits-for-a-deeper-one-no-longer-than-the-hold`).
            match &s.held {
                Some(h) => format!(
                    "{tested}, held for {} until {}",
                    combination(branch, &h.by, names, said),
                    h.until
                ),
                None => tested,
            }
        }
        State::Conflict => s
            .conflict
            .as_ref()
            .map(|c| {
                let ids: Vec<u64> = c.with.iter().map(|w| w.id).collect();
                format!("{} with {}", c.paths.join(", "), hashes(&ids, names, said))
            })
            .unwrap_or_default(),
        State::Waiting => {
            let after =
                (!s.after.is_empty()).then(|| format!("after {}", hashes(&s.after, names, said)));
            // What it waits behind while the branch's landing the forge
            // refused is held.
            let behind = held
                .filter(|(ids, _)| !ids.contains(&s.id))
                .map(|(ids, _)| {
                    format!(
                        "waits behind the landing the forge refused of {}",
                        hashes(ids, names, said)
                    )
                });
            [after, behind]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" · ")
        }
        // Held, with the forge's words.
        State::Refused => match held {
            Some((_, refused)) => format!("held: the forge refused its landing: {}", refused.words),
            None => "held: the forge refused its landing".to_string(),
        },
        // Withdrawn at a hand-over of intake, which holds no request: the
        // host it went to.
        State::Withdrawn => s
            .withdrawn
            .as_ref()
            .and_then(|w| w.handed_over_to.as_deref())
            .map(|host| format!("handed over to {host}"))
            .unwrap_or_default(),
        _ => String::new(),
    }
}

/// Each submission a branch's status may name: those in its live
/// records, those moved to its finished records, and the rows it shows,
/// which carry their own.
fn status_names(status: &Status, subs: &[Submission]) -> Names {
    let mut names = Names::default();
    for (id, name) in &status.named {
        names.insert(*id, name);
    }
    for s in status.submissions.iter().chain(subs) {
        names.insert(s.id, s.name());
    }
    names
}

/// A branch's status as text: its counts, where it is pushed, its
/// warnings, `testing`, a line per combination under test that is to be
/// shown, and a row per submission in `subs`, each beginning with its
/// number and its name (`an-entry-is-shown-by-its-number-and-its-subject`).
fn write_status(
    status: &Status,
    pusher: Option<&Pusher>,
    testing: &[String],
    subs: &[Submission],
    names: &Names,
    room: Option<&sluice_core::overview::Room>,
    out: &mut dyn Write,
) -> Result<()> {
    let at = status.at.as_ref().map_or("nothing", |r| r.short());
    let up_to = status
        .parallel
        .map_or(String::new(), |p| format!(" (up to {p})"));
    let queued = status
        .submissions
        .iter()
        .filter(|s| s.state == sluice_core::records::State::Queued)
        .count();
    let held = overview::held_clause(room, queued, status.testing, status.window);
    if status.gone {
        // A removed branch: its records stay and are read; nothing is
        // formed on it.
        writeln!(
            out,
            "{}",
            overview::gone_line(&status.branch, status.at.as_ref())
        )?;
    } else {
        writeln!(
            out,
            "{} at {at} · {} in the queue · testing {} at once{up_to}{held}",
            status.branch,
            status.depth(),
            status.testing
        )?;
    }
    // Where its queue lives, and its move
    // (`a-queues-home-is-read-from-its-records-and-moves-in-written-steps`).
    if let Some(home) = &status.home {
        writeln!(out, "its queue is {}", home.line())?;
    }
    match pusher {
        None => {}
        Some(Pusher {
            remote,
            identity: Some(who),
        }) => writeln!(out, "pushed to {remote} as {who}")?,
        Some(Pusher {
            remote,
            identity: None,
        }) => writeln!(
            out,
            "pushed to {remote} with this host's own git credentials: \
             sluice has no identity of its own there"
        )?,
    }
    for w in &status.warnings {
        writeln!(out, "warning: {w}")?;
    }
    if let Some(remote) = &status.stale {
        writeln!(
            out,
            "{remote} could not be reached: this is the state last fetched from it"
        )?;
    }
    if let Some(waits) = &status.waits {
        writeln!(out, "{}", waits_line(waits))?;
    }
    for refused in &status.store_refused {
        writeln!(out, "{}", store_refused_line(refused))?;
    }
    if let Some(pushes) = &status.pushes_unanswered {
        writeln!(out, "{}", unanswered_line(pushes))?;
    }
    if let Some(hold) = &status.held {
        writeln!(out, "{}", held_line(&status.branch, hold))?;
    }
    // The decision `a-key-the-tree-does-not-bear-out-holds-the-branch`.
    if let Some(hold) = &status.key_held {
        writeln!(out, "{}", words::key_held(&status.branch, hold))?;
    }
    if let Some(hold) = &status.gate_held {
        writeln!(out, "{}", words::gate_held(hold))?;
    }
    // The queue's own fault: runs that could not start, each host's or
    // pool's, with its next try.
    for failure in &status.start_failures {
        writeln!(out, "{}", words::start_failed(&status.branch, failure))?;
    }
    // A manual branch's waits for an approval, and approvals it could not
    // read (design.md D6).
    if let Some(why) = &status.approvals_unread {
        writeln!(out, "{}", words::approvals_unread(why))?;
    }
    for wait in &status.awaiting_approval {
        writeln!(out, "{}", words::awaiting_approval(wait))?;
    }
    // The repository's list of quarantined tests, where the branch's policy
    // has a `[quarantine]` table: each test on it, each that waits for an
    // approval, and a list with no gate or not read.
    if let Some(q) = &status.quarantine {
        for line in quarantine_status_lines(q) {
            writeln!(out, "{line}")?;
        }
    }
    // The landing the forge refused, held.
    if let Some((ids, refused)) = &status.landing_refused {
        writeln!(
            out,
            "{}",
            refused_landing_line(&status.branch, ids, refused)
        )?;
    }
    write_failed_releases(&status.failed_releases, out)?;
    if let Some(copy) = &status.copy {
        writeln!(out, "{}", copy_behind_line(&status.branch, copy))?;
    }
    if let Some(refused) = &status.refused {
        writeln!(out, "{}", refused_lines(refused))?;
    }
    if let Some(refused) = &status.intake_refused {
        writeln!(out, "{}", intake_refused_lines(&status.branch, refused))?;
    }
    write_refused_writes(status, out)?;
    for t in testing {
        writeln!(out, "  {t}")?;
    }
    let aw = subs.iter().map(|s| s.from.agent.len()).max().unwrap_or(0);
    let ww = subs
        .iter()
        .map(|s| s.from.worktree.len())
        .max()
        .unwrap_or(0);
    let iw = subs
        .iter()
        .map(|s| s.id.to_string().len())
        .max()
        .unwrap_or(0);
    let name = |s: &Submission| names.get(s.id).unwrap_or_default();
    let nw = subs
        .iter()
        .map(|s| name(s).chars().count())
        .max()
        .unwrap_or(0);
    for s in subs {
        // A row's own number stands alone in its detail.
        let mut said = BTreeSet::from([s.id]);
        let mut shown = detail(
            &status.branch,
            s,
            status.landing_refused.as_ref(),
            Some(names),
            &mut said,
        );
        // A head only its host holds, which this host waits for it to push
        // (`a-submission-reaches-its-outcome-with-its-submitters-host-off`).
        if let Some(host) = status.waits_for_head.get(&s.id) {
            let waits = words::waits_for_head(host);
            shown = match shown.is_empty() {
                true => waits,
                false => format!("{shown} · {waits}"),
            };
        }
        if let Some(untrusted) = status.untrusted.as_ref().filter(|_| !s.state.is_out()) {
            let waits = untrusted.row();
            shown = match shown.is_empty() {
                true => waits,
                false => format!("{shown} · {waits}"),
            };
        }
        let line = format!(
            "  #{:<iw$} {:<nw$}  {:<8}  {:<aw$}  {:<ww$}   {}",
            s.id,
            name(s),
            s.state.word(),
            s.from.agent,
            s.from.worktree,
            shown,
        );
        writeln!(out, "{}", line.trim_end())?;
    }
    Ok(())
}

/// A branch's `owed`: each reader owed something, whether any reader has
/// confirmed under its name, and its deliveries.
fn owed_json(owed: &[sluice_core::ReaderView]) -> serde_json::Value {
    owed.iter()
        .map(|r| {
            let deliveries: Vec<_> = r
                .deliveries
                .iter()
                .map(|d| {
                    serde_json::json!({
                        "key": d.key,
                        "id": d.id,
                        "state": if d.expired { "expired" } else { "owed" },
                        "expires_at": d.expires_at,
                        "handed": d
                            .handed
                            .iter()
                            .map(|(by, at)| serde_json::json!({ "by": by, "at": at }))
                            .collect::<Vec<_>>(),
                    })
                })
                .collect();
            serde_json::json!({
                "reader": r.reader,
                "known": r.known,
                "deliveries": deliveries,
            })
        })
        .collect()
}

/// The branch's `OWED` section, after its queue: each reader owed
/// something, marked `never confirmed` where no reader has confirmed under
/// its name, and under it each delivery by key and submission, owed until
/// or expired at its expiry, with each hand-over's way and time; nothing
/// where nothing is owed. An expired delivery is still shown
/// (`an-expired-outcome-stays-shown-until-its-reader-confirms`).
fn write_owed(owed: &[sluice_core::ReaderView], out: &mut dyn Write) -> Result<()> {
    if owed.is_empty() {
        return Ok(());
    }
    writeln!(out, "OWED")?;
    for r in owed {
        match r.known {
            true => writeln!(out, "  {}", r.reader)?,
            false => writeln!(out, "  {} · never confirmed", r.reader)?,
        }
        for d in &r.deliveries {
            let id = d.id.map_or(String::new(), |id| format!(" #{id}"));
            let when = match d.expired {
                true => format!("expired at {}", d.expires_at),
                false => format!("owed until {}", d.expires_at),
            };
            let handed = match d.handed.as_slice() {
                [] => "handed over by nothing".to_string(),
                handed => {
                    let each: Vec<String> = handed
                        .iter()
                        .map(|(by, at)| format!("{by} at {at}"))
                        .collect();
                    format!("handed over by {}", each.join(", "))
                }
            };
            writeln!(out, "    {}{id}  {when} · {handed}", d.key)?;
        }
    }
    writeln!(
        out,
        "confirm one with: sluice confirm <key>, in its worktree, or sluice confirm <key> --as operator"
    )?;
    Ok(())
}

/// The branch's checkouts whose release failed, each with how many tries
/// and what failed, and how to release one or give up on it.
fn write_failed_releases(
    failed: &[sluice_core::records::FailedRelease],
    out: &mut dyn Write,
) -> Result<()> {
    if failed.is_empty() {
        return Ok(());
    }
    writeln!(out, "held checkouts, whose release failed:")?;
    let w = failed.iter().map(|f| f.place.len()).max().unwrap_or(0);
    for f in failed {
        let tries = match f.tries {
            1 => "1 try".to_string(),
            n => format!("{n} tries"),
        };
        let now = match f.stopped {
            true => "held",
            false => "tried again by the next round",
        };
        let host = f
            .host
            .as_ref()
            .map_or(String::new(), |h| format!(", on {h}"));
        writeln!(
            out,
            "  {:<w$}  {tries}, {now}{host}, last at {}",
            f.place, f.at
        )?;
        for line in f.failed.trim_end().lines() {
            writeln!(out, "    | {line}")?;
        }
    }
    writeln!(
        out,
        "release one with: sluice release <checkout>, or without its release command: \
         sluice release <checkout> --accept-failure"
    )?;
    Ok(())
}

fn status_json(
    s: &Sluice<'_>,
    status: &Status,
    submissions: &[Submission],
) -> Result<serde_json::Value> {
    let submissions = submissions
        .iter()
        .map(|sub| decided_document(s, sub, None))
        .collect::<Result<Vec<_>>>()?;
    let held_checkouts: Vec<serde_json::Value> = status
        .failed_releases
        .iter()
        .map(|f| {
            serde_json::json!({
                "place": f.place,
                "failed": f.failed,
                "tries": f.tries,
                "at": f.at,
                "stopped": f.stopped,
                "host": f.host,
            })
        })
        .collect();
    let mut json = serde_json::json!({
        "branch": status.branch,
        "at": status.at,
        "gone": status.gone,
        "depth": status.depth(),
        "testing": status.testing,
        "window": status.window,
        "parallel": status.parallel,
        "submissions": submissions,
        "warnings": status.warnings,
        "stale": status.stale,
        "waits": status.waits,
        "store_refused": status.store_refused,
        "pushes_unanswered": status.pushes_unanswered,
        "held": status.held.as_ref().map(held_json),
        "key_held": status.key_held,
        "gate_held": status.gate_held,
        "start_failures": status.start_failures,
        "held_checkouts": held_checkouts,
        "copy": status.copy,
        "refused_writes": status.refused_writes,
        "home": status.home,
        "after_merge": status.after_merge,
    });
    if let Some(refused) = &status.refused {
        json["refused"] = serde_json::json!(refused);
    }
    // This host's standing refusal of the intake.
    if let Some(refused) = &status.intake_refused {
        json["intake_refused"] = serde_json::json!(refused);
    }
    // A manual branch's waits for an approval, and the words of a read of
    // its approvals that failed; an auto branch's status says nothing of
    // approvals (design.md D6).
    if !status.awaiting_approval.is_empty() {
        json["awaiting_approval"] = serde_json::json!(status.awaiting_approval);
    }
    if let Some(why) = &status.approvals_unread {
        json["approvals_unread"] = serde_json::json!(why);
    }
    // The repository's list, where the branch's policy has a table.
    if let Some(q) = &status.quarantine {
        json["quarantine"] = serde_json::json!(q);
    }
    // The base the branch follows, where it follows one
    // (`sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`).
    if let Some(base) = &status.follows {
        json["follows"] = serde_json::json!(base);
    }
    Ok(json)
}

/// What `sluice status` says of the repository's list: each test on it,
/// `quarantine: <task> <test> <state>`, each that waits for an approval of
/// its quarantine, and a list with no gate, or one not read.
fn quarantine_status_lines(q: &sluice_core::ops::QuarantineView) -> Vec<String> {
    use sluice_seams::QuarantineState as S;
    if let Some(why) = &q.unread {
        return vec![words::quarantine_unread(why)];
    }
    let mut lines: Vec<String> = q
        .tests
        .iter()
        .map(|t| {
            let state = match t.state {
                S::Flaky => "found flaky",
                S::Quarantined => "quarantined",
                S::Released => "released",
            };
            format!("quarantine: {} {} {state}", t.task, t.test)
        })
        .collect();
    lines.extend(q.waits.iter().map(words::quarantine_wait));
    if !q.gate {
        lines.push(words::quarantine_has_no_gate(q.default_branch.as_deref()));
    }
    lines
}

/// Who lets a checkout go with `sluice release`, as `sluice withdraw` names
/// whoever runs it by hand.
pub(crate) const BY_HAND: &str = "operator";

/// The names of a combination's checkout begin so: `sluice/try/<branch>/<id>`,
/// `<id>` of its run.
const CHECKOUT: &str = "sluice/try/";

/// `sluice release sluice/try/<branch>/<id>`: the held checkout of that
/// name on this host, its release run once more under its branch's lock,
/// or with `accept` freed with nothing run. Exits 1, saying what failed,
/// when its release fails again
/// (`a-failed-release-holds-its-place-and-never-its-branch`).
fn release_checkout(
    s: &Sluice<'_>,
    name: &str,
    accept: bool,
    json: bool,
    out: &mut dyn Write,
) -> Result<i32> {
    use sluice_core::release::Releasing;
    let branch = name
        .strip_prefix(CHECKOUT)
        .and_then(|rest| rest.rsplit_once('/'))
        .filter(|(b, n)| !b.is_empty() && !n.is_empty() && n.bytes().all(|c| c.is_ascii_hexdigit()))
        .map(|(b, _)| b);
    let outcome = match branch {
        Some(b) => {
            let _lock = s.seams().state.wait_lock(b)?;
            s.release_held(b, name, accept, BY_HAND)?
        }
        None => None,
    };
    let how = outcome.map(|o| o.how);
    let failed = match &how {
        Some(Releasing::Failed { failed, .. } | Releasing::Held { failed, .. }) => {
            Some(failed.clone())
        }
        _ => None,
    };
    let text = match &how {
        None => "nothing to release".to_string(),
        Some(Releasing::Released | Releasing::NothingRun) => {
            format!("released {name}: the release command run, its checkout removed, its ports free")
        }
        Some(Releasing::Gone { ran, failed }) => format!(
            "freed {name}: it no longer exists; {}; its runs ended, its ports free",
            exec::gone_release(*ran, failed.as_deref())
        ),
        Some(Releasing::Accepted(_)) => format!(
            "freed {name} without its release command: its runs ended, its checkout removed, its ports free"
        ),
        Some(Releasing::Failed { failed, .. } | Releasing::Held { failed, .. }) => format!(
            "could not release {name}: {failed}\n\
             `sluice release {name}` runs it again; `sluice release {name} --accept-failure` frees it without"
        ),
    };
    if json {
        crate::telemetry::say(&text);
        writeln!(
            out,
            "{}",
            crate::json::line(&serde_json::json!({
                "place": name,
                "released": how.as_ref().is_some_and(Releasing::freed),
                "accepted": matches!(how, Some(Releasing::Accepted(_))),
                "failed": failed,
            }))
        )?;
    } else {
        writeln!(out, "{text}")?;
    }
    Ok(if failed.is_some() { FAILED } else { LANDED })
}

/// The worktree's head, this host's copy of a branch sluice lands on,
/// where it differs from the remote's revision submitted
/// (`a-remote-branchs-host-ref-is-a-copy-sluice-levels-and-never-reads`).
pub(crate) fn copy_differs_line(copy: &CopyDiffers) -> String {
    format!(
        "this host's {} is at {}, {} {}'s {}; submitted {}",
        copy.branch,
        copy.copy.short(),
        copy.how.words(),
        copy.remote,
        copy.at.short(),
        copy.at.short()
    )
}

/// This host's refusal of the branch's remote, git's words on as many
/// lines as git gave them.
fn refused_lines(refused: &sluice_core::Refused) -> String {
    let rounds = match refused.rounds {
        1 => "1 round".to_string(),
        n => format!("{n} rounds"),
    };
    let mut said = refused.said.lines();
    let mut text = format!(
        "this host could not read {} from {} since {}, {rounds}: {}",
        refused.asked,
        refused.remote,
        refused.since,
        said.next().unwrap_or_default()
    );
    for line in said {
        text.push_str(&format!("\n  {line}"));
    }
    text
}

/// This host's refusal of `branch`'s intake, the forge's words on as many
/// lines as it gave them.
fn intake_refused_lines(branch: &str, refused: &sluice_core::Refused) -> String {
    let rounds = match refused.rounds {
        1 => "1 round".to_string(),
        n => format!("{n} rounds"),
    };
    let mut said = refused.said.lines();
    let mut text = format!(
        "this host could not take in {branch}'s pull requests since {}, {rounds}: {}: {}",
        refused.since,
        refused.asked,
        said.next().unwrap_or_default()
    );
    for line in said {
        text.push_str(&format!("\n  {line}"));
    }
    text
}

/// The writes sluice's protection refused on the branch whose causes
/// stand, newest first, each by what wrote and the kind of rule that refused it, in
/// the host process's words, and then by its host, count,
/// first, last and last revisions; then what to do, in the words of the
/// copy's refusal where the branch is kept on a remote and of the refusal
/// itself where it is not. A cause is shown once, with its count
/// (`a-refused-write-is-logged-once-per-cause-and-counted-in-the-live-records`).
fn write_refused_writes(status: &Status, out: &mut dyn Write) -> Result<()> {
    if status.refused_writes.is_empty() {
        return Ok(());
    }
    let branch = &status.branch;
    writeln!(
        out,
        "sluice refused writes to {branch} in the last day, by programs that are not sluice:"
    )?;
    for c in &status.refused_writes {
        let times = match c.times {
            1 => "1 time".to_string(),
            n => format!("{n} times"),
        };
        let to = match &c.to {
            Some(to) if sluice_core::refused_writes::is_unheld(to) => {
                " to a commit this host does not hold".to_string()
            }
            Some(to) => format!(" to {}", to.short()),
            None => ", deleting it".to_string(),
        };
        writeln!(out, "  {}", overview::command_line(&c.command))?;
        writeln!(
            out,
            "    on {}: {times}, first {}, last {}, from {}{to}",
            c.host,
            c.first,
            c.last,
            c.from.short()
        )?;
    }
    if status.on_remote {
        writeln!(
            out,
            "sluice sets each host's {branch} to each landing itself: stop what writes it"
        )?;
    } else {
        writeln!(
            out,
            "only sluice moves {branch}: submit the change to sluice instead"
        )?;
    }
    Ok(())
}

/// This host's copy of `branch` left behind its landing, and why.
fn copy_behind_line(branch: &str, copy: &CopyBehind) -> String {
    let at = copy.at.as_ref().map_or("nothing", |r| r.short());
    format!(
        "this host's {branch} is at {at}, behind the landing {}: {}",
        copy.lacks.short(),
        copy.why
    )
}

/// Every worktree sluice holds ports or runs for, for a person or a tool
/// to release.
fn write_worktrees(places: &[SessionPlace], out: &mut dyn Write) -> Result<()> {
    if places.is_empty() {
        writeln!(out, "no worktree holds ports or runs here")?;
        return Ok(());
    }
    writeln!(out, "worktrees held until released:")?;
    let ww = places
        .iter()
        .map(|p| p.worktree.to_string_lossy().len())
        .max()
        .unwrap_or(0);
    let bw = places.iter().map(|p| p.branch.len()).max().unwrap_or(0);
    for p in places {
        let ports: Vec<String> = p.ports.iter().map(|(k, v)| format!("{k}={v}")).collect();
        let last = p.last_run.as_deref().unwrap_or("never");
        let result = p
            .last_result
            .as_ref()
            .map(|r| format!("  last result {}", last_result_text(r)))
            .unwrap_or_default();
        let mut line = format!(
            "  {:<ww$}  {:<bw$}  last run {last}{result}  {}",
            p.worktree.to_string_lossy(),
            p.branch,
            ports.join(" "),
        );
        if let Some(conflict) = p.base_check.as_ref().and_then(base_check_text) {
            line = format!("{}  {conflict}", line.trim_end());
        }
        if p.gone {
            line = format!(
                "{}  (removed: the next run or round runs its stored release once and frees it)",
                line.trim_end()
            );
        }
        writeln!(out, "{}", line.trim_end())?;
        // Held until its release runs again, or its failure is accepted.
        if let Some(f) = &p.release_failed {
            writeln!(
                out,
                "    its release failed ({}): sluice release runs it again, sluice release --accept-failure frees it without",
                match f.tries {
                    1 => "1 try".to_string(),
                    n => format!("{n} tries"),
                }
            )?;
            for l in f.failed.trim_end().lines() {
                writeln!(out, "    | {l}")?;
            }
        }
    }
    writeln!(
        out,
        "release one with: sluice release --worktree <worktree>"
    )?;
    Ok(())
}

/// Each worktree that has checked out a branch sluice lands on, which
/// sluice moves under it: warned of, and never moved
/// (`a-worktree-on-a-branch-sluice-lands-on-is-reported-and-never-moved`).
fn write_held(held: &[Held], out: &mut dyn Write) -> Result<()> {
    for h in held {
        writeln!(
            out,
            "warning: {} has {} checked out: sluice moves {} under it and leaves its files behind; \
             look at it from a worktree switched with git switch --detach",
            h.worktree.display(),
            h.branch,
            h.branch,
        )?;
    }
    Ok(())
}

/// The worktrees `sluice status --json` and `sluice overview --json`
/// list: every one sluice holds, and every one that has checked out a
/// branch sluice lands on, which names it as `holds_queued_branch`.
fn sessions_json(places: &[SessionPlace], held: &[Held]) -> Vec<serde_json::Value> {
    let mut out: Vec<serde_json::Value> = places
        .iter()
        .map(|p| {
            let mut v = worktree_json(p);
            if let Some(h) = held.iter().find(|h| h.worktree == p.worktree) {
                v["holds_queued_branch"] = h.branch.clone().into();
            }
            v
        })
        .collect();
    for h in held {
        if !places.iter().any(|p| p.worktree == h.worktree) {
            out.push(serde_json::json!({
                "worktree": h.worktree,
                "branch": h.branch,
                "holds_queued_branch": h.branch,
            }));
        }
    }
    out
}

/// How a worktree's last run ended, as `sluice status` says it: `passed
/// on 1a2b3c4, recorded`, or a command's `command passed on 1a2b3c4`
/// (`a-sessions-place-keeps-its-last-runs-result`).
fn last_result_text(r: &sluice_seams::LastResult) -> String {
    use sluice_seams::{RunOutcome, SessionRunKind};
    let how = match r.outcome {
        RunOutcome::Pass => "passed",
        RunOutcome::Fail => "failed",
        RunOutcome::TimedOut => "timed out",
        RunOutcome::Lost => "lost",
        RunOutcome::Stopped => "stopped",
        RunOutcome::NotRun => "could not run",
    };
    let head = r.head.short();
    match (r.kind, r.recorded) {
        (SessionRunKind::Command, _) => format!("command {how} on {head}"),
        (SessionRunKind::Checks, true) => format!("{how} on {head}, recorded"),
        (SessionRunKind::Checks, false) => format!("{how} on {head}, not recorded"),
    }
}

/// One worktree sluice holds, as `sluice status --json` lists it; its
/// `last_result` only once a run has ended there, and its `base_check`
/// only once the early check found one.
fn worktree_json(p: &SessionPlace) -> serde_json::Value {
    let mut v = serde_json::json!({
        "worktree": p.worktree,
        "branch": p.branch,
        "ports": p.ports,
        "last_run": p.last_run,
        "removed": p.gone,
    });
    if let Some(r) = &p.last_result {
        v["last_result"] = serde_json::json!(r);
    }
    if let Some(f) = &p.release_failed {
        v["release_failed"] = serde_json::json!(f);
    }
    if let Some(c) = &p.base_check {
        v["base_check"] = serde_json::json!(c);
    }
    v
}

/// What `sluice status` says on a worktree's line where the early check
/// found its head no longer merges with its branch: `no longer merges
/// with main at 1a2b3c4: src/lib.rs, by 5d6e7f8, 9a0b1c2 and 2 more`, the
/// commits that contest the files in short form and the count of those it
/// does not name; nothing where it merges, or was not checked.
fn base_check_text(c: &sluice_seams::BaseCheck) -> Option<String> {
    (!c.merges).then(|| {
        let mut text = format!(
            "no longer merges with {} at {}: {}",
            c.branch,
            c.onto.short(),
            c.paths.join(", ")
        );
        if !c.commits.is_empty() {
            let short: Vec<&str> = c.commits.iter().map(|k| k.revision.short()).collect();
            text.push_str(&format!(", by {}", short.join(", ")));
        }
        if c.more_commits > 0 {
            text.push_str(&format!(" and {} more", c.more_commits));
        }
        text
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A worktree `name` at a head with work, held by `sluice exec main`,
    /// whose last run passed and whose early check found that it no
    /// longer merges with `main` at `onto`, contesting `src/lib.rs` by
    /// `onto`'s own commit: the fakes, and the finding.
    fn checked_worktree(name: &str) -> (sluice_fakes::Fakes, sluice_seams::BaseCheck) {
        use sluice_seams::Checkout as _;
        let f = sluice_fakes::Fakes::new();
        let tip = f.world.init("main", &[("src/lib.rs", "1\n")]);
        let head = f.world.work(&tip, &[("src/lib.rs", Some("2\n"))]);
        let onto = f.world.work(&tip, &[("src/lib.rs", Some("3\n"))]);
        f.world.session(name, "agent", &head);
        let place = format!("session/{name}");
        f.checkout
            .adopt(name, "main", &Default::default(), "2026-12-12T09:00:00Z")
            .unwrap();
        f.checkout
            .ran(
                &place,
                &sluice_seams::LastResult {
                    at: "2026-12-12T09:01:00Z".into(),
                    head: head.clone(),
                    kind: sluice_seams::SessionRunKind::Checks,
                    outcome: sluice_seams::RunOutcome::Pass,
                    recorded: true,
                    tasks: Vec::new(),
                    reused: None,
                },
            )
            .unwrap();
        let contesting = sluice_seams::ContestingCommit {
            subject: f.world.message(&onto),
            revision: onto.clone(),
        };
        let check = sluice_seams::BaseCheck {
            at: "2026-12-12T09:05:00Z".into(),
            branch: "main".into(),
            onto,
            head,
            merges: false,
            paths: vec!["src/lib.rs".into()],
            commits: vec![contesting],
            more_commits: 0,
        };
        f.checkout.checked(&place, Some(&check)).unwrap();
        (f, check)
    }

    /// conflict-check's "The overview and status agree": the worktrees
    /// `sluice status --json` and `sluice overview --json` list, read from
    /// the repository's places, carry the same `base_check` beside
    /// `last_result`, `last_run`, `ports` and `removed`; a worktree never
    /// checked carries none.
    #[test]
    fn the_listings_carry_the_base_check() {
        let (f, check) = checked_worktree("unit/a");
        f.world.session("unit/b", "agent", &check.onto);
        sluice_seams::Checkout::adopt(&f.checkout, "unit/b", "main", &Default::default(), "t")
            .unwrap();
        let s = sluice_core::Sluice::new(f.seams(), &f.clock);
        let listed = sessions_json(&s.session_places().unwrap(), &s.held().unwrap());
        let a = listed
            .iter()
            .find(|w| w["worktree"] == "unit/a")
            .expect("unit/a");
        assert_eq!(a["base_check"], serde_json::json!(check), "{a}");
        assert_eq!(a["base_check"]["merges"], false);
        assert_eq!(a["base_check"]["paths"], serde_json::json!(["src/lib.rs"]));
        assert_eq!(a["base_check"]["onto"], check.onto.0);
        let commits = serde_json::json!([{
            "revision": check.onto.0,
            "subject": check.commits[0].subject,
        }]);
        assert_eq!(a["base_check"]["commits"], commits, "{a}");
        assert!(a["base_check"].get("more_commits").is_none(), "{a}");
        assert_eq!(a["last_result"]["outcome"], "pass", "{a}");
        assert!(a["last_run"].is_string() && a["ports"].is_object(), "{a}");
        assert_eq!(a["removed"], false, "{a}");
        let b = listed
            .iter()
            .find(|w| w["worktree"] == "unit/b")
            .expect("unit/b");
        assert!(b.get("base_check").is_none(), "{b}");
        let merged = sluice_seams::BaseCheck {
            merges: true,
            paths: Vec::new(),
            commits: Vec::new(),
            ..check
        };
        let shown = serde_json::json!(merged);
        assert!(shown.get("paths").is_none(), "{shown}");
        assert!(shown.get("commits").is_none(), "{shown}");
    }

    /// conflict-check's "The text line": `sluice status` says on the
    /// worktree's line that it no longer merges with `main` at `onto`'s
    /// short form, naming `src/lib.rs` and the commit that contests it in
    /// short form; a worktree whose head merges says nothing of it.
    #[test]
    fn a_worktree_line_says_it_no_longer_merges() {
        let (f, check) = checked_worktree("unit/a");
        let s = sluice_core::Sluice::new(f.seams(), &f.clock);
        let mut out = Vec::new();
        write_worktrees(&s.session_places().unwrap(), &mut out).unwrap();
        let out = String::from_utf8(out).unwrap();
        let line = out
            .lines()
            .find(|l| l.contains("unit/a"))
            .expect("unit/a's line");
        assert!(
            line.contains(&format!(
                "no longer merges with main at {}: src/lib.rs, by {}",
                check.onto.short(),
                check.commits[0].revision.short()
            )),
            "{out}"
        );
        assert!(!line.contains("more"), "{out}");
        sluice_seams::Checkout::checked(
            &f.checkout,
            "session/unit/a",
            Some(&sluice_seams::BaseCheck {
                merges: true,
                paths: Vec::new(),
                commits: Vec::new(),
                ..check
            }),
        )
        .unwrap();
        let mut out = Vec::new();
        write_worktrees(&s.session_places().unwrap(), &mut out).unwrap();
        let out = String::from_utf8(out).unwrap();
        assert!(!out.contains("no longer merges"), "{out}");
    }

    /// conflict-check's "More commits than the finding lists": a finding
    /// of ten commits and `more_commits` 2 shows the ten short forms on the
    /// worktree's line, newest first, and that 2 more contest the files.
    #[test]
    fn a_worktree_line_counts_the_commits_it_does_not_name() {
        let (f, check) = checked_worktree("unit/a");
        let commits: Vec<sluice_seams::ContestingCommit> = (0..10)
            .map(|n| sluice_seams::ContestingCommit {
                revision: sluice_seams::Rev::new(format!("{n:x}{}", "0".repeat(39))),
                subject: format!("change {n}"),
            })
            .collect();
        let shorts: Vec<String> = commits
            .iter()
            .map(|c| c.revision.short().to_string())
            .collect();
        sluice_seams::Checkout::checked(
            &f.checkout,
            "session/unit/a",
            Some(&sluice_seams::BaseCheck {
                commits,
                more_commits: 2,
                ..check
            }),
        )
        .unwrap();
        let s = sluice_core::Sluice::new(f.seams(), &f.clock);
        let mut out = Vec::new();
        write_worktrees(&s.session_places().unwrap(), &mut out).unwrap();
        let out = String::from_utf8(out).unwrap();
        let line = out
            .lines()
            .find(|l| l.contains("unit/a"))
            .expect("unit/a's line");
        assert!(
            line.contains(&format!("src/lib.rs, by {} and 2 more", shorts.join(", "))),
            "{out}"
        );
    }

    /// `--version` names the revision the binary was built from and the
    /// build that made it, and no version
    /// (`a-build-names-its-revision-and-takes-nothing-from-outside-its-tree`).
    #[test]
    fn the_version_line_names_the_revision_and_the_build() {
        let error = Cli::try_parse_from(["sluice", "--version"]).unwrap_err();
        assert_eq!(error.kind(), clap::error::ErrorKind::DisplayVersion);
        assert_eq!(
            error.to_string(),
            format!("sluice revision {REVISION}, built by {BUILD}\n")
        );
        assert!(
            REVISION == "unknown"
                || (REVISION.len() == 40 && REVISION.chars().all(|c| c.is_ascii_hexdigit())),
            "the revision is a commit or unknown: {REVISION}"
        );
        let (_, target) = BUILD
            .rsplit_once(" for ")
            .expect("the build names its target after ` for `");
        let os = match std::env::consts::OS {
            "macos" => "darwin",
            os => os,
        };
        assert!(
            target.starts_with(std::env::consts::ARCH) && target.contains(os),
            "the build's target {target} is this build's"
        );
    }

    /// A build of a checkout names the commit HEAD is at, and runs its
    /// script again when HEAD or the branch it names moves
    /// (`timbers-binary-names-its-revision-and-its-build`). The git it
    /// starts reads none of the user's configuration and no credential.
    #[test]
    fn a_build_names_the_revision_its_checkout_is_at() {
        fn git() -> std::process::Command {
            let mut command = std::process::Command::new("git");
            for name in [
                "GIT_DIR",
                "GIT_WORK_TREE",
                "GIT_INDEX_FILE",
                "GIT_COMMON_DIR",
                "GIT_OBJECT_DIRECTORY",
                "GIT_ALTERNATE_OBJECT_DIRECTORIES",
                "GIT_ASKPASS",
                "SSH_ASKPASS",
            ] {
                command.env_remove(name);
            }
            command
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .env("GIT_CONFIG_SYSTEM", "/dev/null")
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .env("GIT_TERMINAL_PROMPT", "0")
                .args(["-c", "credential.helper="]);
            command
        }

        use crate::build_revision as revision;

        let scratch = tempfile::tempdir().unwrap();
        let dir = std::fs::canonicalize(scratch.path()).unwrap();
        let run = |args: &[&str]| {
            let out = git()
                .arg("-C")
                .arg(&dir)
                .args([
                    "-c",
                    "user.name=sluice",
                    "-c",
                    "user.email=sluice@localhost",
                ])
                .args(args)
                .output()
                .unwrap();
            assert!(out.status.success(), "git {args:?}: {out:?}");
        };
        let commit = |message: &str| {
            run(&["commit", "-q", "--allow-empty", "-m", message]);
            revision::head(git, &dir).expect("the checkout is at a commit")
        };
        run(&["init", "-q", "-b", "main"]);

        let c = commit("C");
        assert_eq!(c.len(), 40, "a commit: {c}");
        let d = commit("D");
        assert_ne!(c, d);
        assert_eq!(revision::head(git, &dir), Some(d.clone()));

        let git_dir = dir.join(".git");
        assert_eq!(
            revision::watched(git, &dir),
            vec![git_dir.join("HEAD"), git_dir.join("refs/heads/main")]
        );

        run(&["checkout", "-q", "--detach", &c]);
        assert_eq!(revision::head(git, &dir), Some(c));
        assert_eq!(revision::watched(git, &dir), vec![git_dir.join("HEAD")]);
    }

    /// `--otel` takes no value, on, or a boolean, `--otel=false` off for the
    /// command, and never the word after it for its value; with neither it
    /// nor `SLUICE_OTEL` it chooses nothing
    /// (`sluices-telemetry-is-the-hosts-own-setting`). A command's flags
    /// follow its name, and `--otel` alone is the home view's.
    #[test]
    fn otel_takes_no_value_or_a_boolean() {
        std::env::remove_var("SLUICE_OTEL");
        for (line, otel) in [
            (&["sluice", "status", "--otel", "main"][..], Some(true)),
            (
                &["sluice", "status", "--otel=false", "main"][..],
                Some(false),
            ),
            (&["sluice", "status", "main"][..], None),
        ] {
            let cli = Cli::try_parse_from(line).unwrap();
            assert_eq!(cli.choices().otel, otel, "{line:?}");
            assert!(
                matches!(&cli.command, Some(Command::Status { target: Some(t), .. }) if t == "main"),
                "{line:?}: {:?}",
                cli.command
            );
        }
        let home = Cli::try_parse_from(["sluice", "--otel"]).unwrap();
        assert_eq!(
            (home.choices().otel, home.command.is_none()),
            (Some(true), true)
        );
    }

    fn names() -> Names {
        let mut names = Names::default();
        names.insert(12, "Batch review cards");
        names.insert(13, "unit/forecast");
        names
    }

    /// A line names a submission with its name the first time it shows it,
    /// and by its number alone after
    /// (`an-entry-is-shown-by-its-number-and-its-subject`).
    #[test]
    fn a_line_names_each_submission_once() {
        let names = names();
        let mut said = BTreeSet::new();
        assert_eq!(
            hashes(&[12, 13], Some(&names), &mut said),
            "#12 Batch review cards, #13 unit/forecast"
        );
        assert_eq!(hashes(&[12, 14], Some(&names), &mut said), "#12, #14");
        let mut said = BTreeSet::from([12]);
        assert_eq!(
            combination("main", &[12, 13], Some(&names), &mut said),
            "main + #12 + #13 unit/forecast"
        );
        assert_eq!(
            combination("main", &[12, 13], None, &mut BTreeSet::new()),
            "main + #12 + #13"
        );
    }

    /// A name is kept as a line shows it, on one line; one that shows as
    /// nothing leaves its submission to its number.
    #[test]
    fn a_name_is_kept_as_shown() {
        let mut names = Names::default();
        names.insert(12, "Batch review\ncards");
        names.insert(13, "\n");
        assert_eq!(
            hashes(&[12, 13], Some(&names), &mut BTreeSet::new()),
            "#12 Batch review cards, #13"
        );
    }

    /// The rows' heading names the host that keeps the branch, which takes
    /// its pull requests in, or that none keeps it yet; a row and a wait's
    /// words name that host as the one a request waits to be taken in by.
    #[test]
    fn the_rows_heading_names_the_host_that_keeps_the_branch() {
        let row = AcrossRow {
            pull_request: 41,
            title: "Add the export".into(),
            from: "export".into(),
            head: "h".into(),
            draft: false,
            state: "waiting".into(),
            queue: None,
            read_at: None,
        };
        let kept = Across {
            taken_in_by: Some(TakenInBy { host: "b".into() }),
            pull_requests: vec![row.clone()],
        };
        assert_eq!(kept.heading("main"), "pull requests b takes in:");
        assert_eq!(
            kept.line(&row),
            "#41 Add the export · waiting to be taken in by b"
        );
        let unkept = Across {
            taken_in_by: None,
            ..kept.clone()
        };
        assert_eq!(
            unkept.heading("main"),
            "pull requests this host follows; no host keeps main yet:"
        );
        assert_eq!(
            unkept.line(&row),
            "#41 Add the export · waiting to be taken in"
        );
        let there = There {
            taken_in_by: Some(TakenInBy { host: "b".into() }),
            queue: None,
        };
        assert_eq!(there.line(41, "main"), "#41 waits to be taken in by b");
        let nowhere = There {
            taken_in_by: None,
            queue: None,
        };
        assert_eq!(
            nowhere.line(41, "main"),
            "#41 waits to be taken in; no host keeps main yet"
        );
        assert_eq!(
            serde_json::to_value(&kept.taken_in_by).unwrap(),
            serde_json::json!({"host": "b"})
        );
    }

    /// `sluice status` on a branch whose remote is GitHub's says who pushes
    /// it: with no `[forge]`, that sluice has no identity of its own there;
    /// with one, the app. Neither asks GitHub anything, so a status gets no
    /// token of its own.
    #[test]
    fn status_says_who_pushes_the_branch() {
        crate::in_kit(|kit, programs| {
            use crate::profiles::github::fake::api::testing::{skipping, KEY};
            use crate::profiles::github::fake::Answering;
            let repo = crate::scratch_repo::ScratchRepo::new(kit.state(), "status-pusher");
            let policy = "[branches.main]\nremote = \"origin\"\n";
            let main = repo.commit(&[], &[(sluice_core::policy::POLICY_PATH, policy)]);
            repo.set_ref("refs/heads/main", &main);
            repo.config("[remote \"origin\"]\n\turl = https://github.com/o/r.git\n");
            let api =
                crate::profiles::github::fake::api::Api::start(|_| (500, vec![], String::new()));
            let app = crate::profiles::github::App::new(
                4242,
                KEY,
                api.url(),
                Box::new(crate::kit_clock(&kit)),
                skipping(),
            )
            .unwrap()
            .answered_by(api.answerer());
            let status = Status {
                branch: "main".into(),
                ..Status::default()
            };
            let said =
                |identity: Option<(std::sync::Arc<dyn crate::identity::Identity>, PathBuf)>| {
                    let branches = crate::profiles::branches::Branches::open_as(
                        repo.path(),
                        identity,
                        skipping(),
                        programs.clone(),
                    )
                    .unwrap();
                    let pusher = branches.pusher("main").unwrap();
                    let mut out = Vec::new();
                    let names = status_names(&status, &[]);
                    write_status(&status, pusher.as_ref(), &[], &[], &names, None, &mut out)
                        .unwrap();
                    String::from_utf8(out).unwrap()
                };
            let without = said(None);
            assert!(
                without.contains(
                    "pushed to origin with this host's own git credentials: \
                     sluice has no identity of its own there"
                ),
                "{without}"
            );
            let with = said(Some((
                std::sync::Arc::new(app),
                PathBuf::from("/bin/sluice"),
            )));
            assert!(
                with.contains("pushed to origin as GitHub app 4242"),
                "{with}"
            );
            assert!(api.requests().is_empty(), "{:?}", api.requests());
        })
    }

    /// A forecast's text names each submission it left out with the host
    /// that holds its head, after whether it would conflict, and its
    /// `--json` carries them as `left_out`, each its `id` and `host`
    /// (`a-forecast-forms-what-a-submit-would-and-changes-nothing`).
    #[test]
    fn a_forecast_names_what_it_left_out() {
        let f = Forecasted {
            head: Rev::new("h"),
            onto: Rev::new("o"),
            ahead: vec![3],
            forecast: Forecast::Clear,
            left_out: vec![
                sluice_core::LeftOut {
                    id: 4,
                    host: Some("deneb".into()),
                },
                sluice_core::LeftOut { id: 6, host: None },
            ],
        };
        assert_eq!(
            forecast_text(&f, "main"),
            "no conflict with main or anything queued\n\
             left out #4: its head is on deneb\n\
             left out #6: its head is on another host"
        );
        let json = forecast_json(&f);
        assert_eq!(json["ahead"], serde_json::json!([3]));
        assert_eq!(
            json["left_out"],
            serde_json::json!([{"id": 4, "host": "deneb"}, {"id": 6, "host": null}])
        );
        let none = Forecasted {
            left_out: Vec::new(),
            ..f
        };
        assert_eq!(
            forecast_text(&none, "main"),
            "no conflict with main or anything queued"
        );
        assert_eq!(forecast_json(&none)["left_out"], serde_json::json!([]));
    }

    /// `sluice status` of a branch, on a host that lacks the head of a
    /// submission another host made and that no combination holds, says it
    /// waits for its head from that host; the host that holds it says
    /// nothing of it
    /// (`a-submission-reaches-its-outcome-with-its-submitters-host-off`).
    #[test]
    fn a_submission_waiting_for_its_head_names_its_host() {
        use sluice_conformance::{policy, Harness, Rig, BRANCH};
        let p = policy(false, "fail", 4).replace(
            "trust = [\"open\", \"sandbox\", \"container\"]\n",
            "trust = [\"box\"]\nremote = \"origin\"\n",
        ) + "\n[signers.box]\nssh = \"box ssh-ed25519 AAAA\"\n";
        let h = Harness::new(&p);
        h.w().signs_as("box");
        h.w().hosts_apart(true);
        let on = |host: &str| {
            h.w().be_host(host);
            h.sluice().as_peer(sluice_core::Peer {
                name: host.into(),
                signer: Some("box".into()),
                ..sluice_core::Peer::default()
            })
        };
        h.w().be_host("a");
        h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
        h.w().from_host("unit/a", "a");
        let id = on("a")
            .submit(&sluice_core::SubmitRequest {
                head: sluice_core::SubmitHead::Worktree(h.place("unit/a")),
                branch: BRANCH.into(),
                after: Vec::new(),
                priority: 0,
                subject: None,
                trace: None,
                drive: None,
            })
            .unwrap()
            .expect("accepted")
            .id;
        assert!(h.w().remote_heads().is_empty(), "a's head stays on a");
        assert!(on("b").keeps(BRANCH).unwrap());
        let status = on("b").status(BRANCH).unwrap();
        assert_eq!(
            status.waits_for_head,
            BTreeMap::from([(id, "a".to_string())])
        );
        let names = status_names(&status, &[]);
        let mut out = Vec::new();
        write_status(
            &status,
            None,
            &[],
            &status.submissions,
            &names,
            None,
            &mut out,
        )
        .unwrap();
        let said = String::from_utf8(out).unwrap();
        let row = said
            .lines()
            .find(|l| l.contains(&format!("#{id}")))
            .unwrap_or_else(|| panic!("no row of #{id}: {said}"));
        assert!(row.contains("waits for its head from a"), "{row}");
        assert!(on("a").status(BRANCH).unwrap().waits_for_head.is_empty());
    }

    /// A branch whose revision cannot be read is refused, saying how to
    /// make it on its remote where its policy names one, and that there is
    /// no such branch where it names none.
    #[test]
    fn a_branch_not_on_its_remote_is_refused_saying_how_to_make_it() {
        struct OnOrigin;
        impl Pushers for OnOrigin {
            fn pusher(&self, _: &str) -> Result<Option<Pusher>> {
                Ok(Some(Pusher {
                    remote: "origin".into(),
                    identity: None,
                }))
            }
        }
        assert_eq!(
            no_branch("bolt/x", &OnOrigin).unwrap(),
            "refused: bolt/x is not on origin; make it with sluice branch create bolt/x --from main"
        );
        assert_eq!(
            no_branch("bolt/x", &()).unwrap(),
            "refused: no branch bolt/x"
        );
    }
}
