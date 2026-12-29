//! Branch protection on one host: a `reference-transaction` hook refuses
//! any update to a branch the policy names that sluice did not make, and
//! reports it in the branch's records, since a session never moves a branch
//! (`a-session-submits-a-head-and-never-moves-a-branch`).
//!
//! A refusal is recorded once per cause, on this host: its first is an event
//! of the branch, and every later one of a cause that stands is counted
//! (`a-refused-write-is-logged-once-per-cause-and-counted-in-the-live-records`).
//! A record holds what the host process itself found: the ref, the two
//! commits, the kind of the rule that refused, and whether git wrote, as the kernel names
//! the process. No word of the one that asks is in it, the command among
//! them. What the caller is told of each refusal is the same, the first or
//! the thousandth, and names the command to that caller alone.
//!
//! The hook asks `sluice host`, which judges each transaction from the
//! state that it keeps and writes each refusal; the hook reads no file of
//! the repository, no record and none of the host's settings, starts a
//! `sluice host` where none answers, and refuses the write where none
//! answers within ten seconds. It asks on a socket of its own, which takes
//! its transaction and nothing else, since a run of sluice's reaches no other
//! (`a-check-never-reaches-a-credential-of-its-host@5f51beec0f93`): so a
//! check's git is judged as a person's is. The hook of an older sluice asks on
//! the other socket, which answers it outside a run; inside one it reaches
//! nothing, says so and refuses the write. A git command of `sluice host`'s own carries
//! its name, and the hook lets its transaction go with no ask, so a fetch
//! of `sluice host` whose packing runs the hook waits on nothing
//! (`the-git-hook-asks-sluice-host`).
//!
//! `sluice host` judges a write by the value the branch's ref holds on this
//! host, never by a fetch of its remote: for a branch kept on a remote that
//! ref is sluice's copy, which only sluice's rounds level
//! (`the-protection-refuses-a-change-of-a-guarded-refs-value`). A branch in
//! the host's own files is the ref itself, so its deletion, a rename's among
//! them, is refused, whether a submission needs it or not; a copy's is only
//! while one does
//! (`the-protection-refuses-a-deletion-of-a-branch-in-the-hosts-own-files@4316dea4e7dd`).
//! A write is of
//! each branch whose ref it moves: where the file system that keeps the refs
//! joins two spellings of a name, the name that git gives is judged as the
//! branch it is there. Judging fetches nothing: git's own packing, which
//! leaves every ref's value as it was, passes before any record is read, and
//! what still needs a branch is read from its records as last fetched. It judges the repository git
//! names, wherever the command ran, and lets through, said once, a
//! transaction it cannot read for a reason of its own, but refuses one that
//! came by a sandboxed run's door.
//!
//! It reads of the host's settings and the policy only what guarding needs,
//! and passes over every other field, known to it or not
//! (`the-protection-passes-what-it-cannot-read-said-once`). The hook runs
//! the sluice that installed it, by its path, and `sluice host` puts it
//! back for itself, by its own path, in each repository it binds for a
//! request, where it stands for another
//! (`the-hook-runs-the-sluice-that-installed-it`).
//!
//! sluice moves branches through gix, which runs no hooks, so its own
//! moves never reach the hook. Everything that runs git does. This guards
//! against sessions running git; it is no security boundary.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{bail, Context as _, Result};
use sluice_core::refused_writes::{unheld, GuardedBy};
use sluice_core::Sluice;
use sluice_seams::{HostCopy, Rev, Spelling};

use crate::exec::Host;
use crate::host_process::protocol::Output;

/// The line that marks a hook as sluice's.
const MARKER: &str =
    "# sluice: refuses updates to branches sluice protects (docs: branch protection). Installed by sluice.";
const HOOK: &str = "reference-transaction";
const CHAINED: &str = "reference-transaction.pre-sluice";

/// One write of a hooks folder at a time in this process. `sluice host`
/// puts back or installs the hook for each request, and for a
/// `sluice protect` beside them, on its pool for blocking work: two at once
/// would write one temporary file, which the first moves into place and the
/// second then cannot find, or both move the hook found there aside, so the
/// second moves sluice's over the hook the first kept.
static WRITING: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// This process's turn to write a hooks folder.
fn writing() -> std::sync::MutexGuard<'static, ()> {
    WRITING.lock().unwrap_or_else(|e| e.into_inner())
}

/// The repository's hook directory, as git finds it from `dir`: it
/// follows `core.hooksPath`. A hook directory inside a worktree is a
/// tracked one, which sluice will not write.
fn hookdir(dir: &Path) -> Result<PathBuf> {
    match located(dir)? {
        (hooks, None) => Ok(hooks),
        (hooks, Some(worktree)) => Err(tracked(&hooks, &worktree, &std::env::current_exe()?)),
    }
}

/// Why sluice writes no hook in `hooks`, a hooks folder inside the
/// worktree `worktree`, which git tracks: and what to add to that hook by
/// hand, for the sluice at `program`.
fn tracked(hooks: &Path, worktree: &Path, program: &Path) -> anyhow::Error {
    anyhow::anyhow!(
        "core.hooksPath is {}, inside the worktree {}: sluice will not write a tracked hook; \
         add `{} hook {HOOK} \"$1\"` to that hook yourself",
        hooks.display(),
        worktree.display(),
        program.display()
    )
}

/// The repository's hook directory, as git finds it from `dir`, and the
/// worktree it is inside, where it is a tracked one: read with gix, with no
/// git. It is `core.hooksPath`, a relative one from the folder hooks run
/// in, the worktree's top or a bare repository's git folder; else the
/// common folder's `hooks`.
fn located(dir: &Path) -> Result<(PathBuf, Option<PathBuf>)> {
    let real = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let repo = crate::profiles::git_read::open(dir)
        .with_context(|| format!("{} is in no git repository", dir.display()))?;
    let common = real(repo.common_dir());
    let configured = repo
        .config_snapshot()
        .trusted_path("core.hooksPath")
        .context("reading core.hooksPath")?;
    let hooks = match configured {
        Some(path) if path.is_absolute() => path,
        Some(path) => repo.workdir().unwrap_or(repo.git_dir()).join(path),
        None => return Ok((common.join("hooks"), None)),
    };
    let hooks = real(&hooks);
    if hooks.starts_with(&common) {
        return Ok((hooks, None));
    }
    // Each worktree of the repository, the main one where it has files
    // checked out, and the folder each linked one is at.
    let main = repo.main_repo().context("opening the main worktree")?;
    let mut worktrees: Vec<PathBuf> = main.workdir().map(real).into_iter().collect();
    for linked in main.worktrees().context("listing the worktrees")? {
        if let Ok(base) = linked.base() {
            worktrees.push(real(&base));
        }
    }
    let worktree = worktrees.into_iter().find(|w| hooks.starts_with(w));
    Ok((hooks, worktree))
}

/// The hook sluice installs for the sluice at `program`: it reads its input
/// and finds its folder with the shell's own `read` and parameter
/// expansion, starts `program` only in the `prepared` state, where git asks
/// for a decision, and only where the transaction names a branch, the one
/// kind of ref the protection judges, its folders in whatever letters a file
/// system joins with theirs, `ſ` with `s` among them; and it gives the hook
/// it chains the whole transaction in every state. git runs a hook by its path, so
/// `${0%/*}` is the hooks folder.
fn shim(program: &Path) -> String {
    let p = program.display().to_string().replace('\'', "'\\''");
    format!(
        "#!/bin/sh\n{MARKER}\ninput=\n\
         while IFS= read -r line || [ -n \"$line\" ]; do\n\
         \x20 input=\"$input$line\n\"\n\
         done\n\
         d=${{0%/*}}\n\
         case \"$1 $input\" in\n\
         prepared*\" \"[Rr][Ee][Ff][Ss]/[Hh][Ee][Aa][Dd][Ss]/* | \
         prepared*\" \"[Rr][Ee][Ff]ſ/[Hh][Ee][Aa][Dd][Ss]/* | \
         prepared*\" \"[Rr][Ee][Ff][Ss]/[Hh][Ee][Aa][Dd]ſ/* | \
         prepared*\" \"[Rr][Ee][Ff]ſ/[Hh][Ee][Aa][Dd]ſ/*)\n\
         \x20 if [ -x '{p}' ]; then\n\
         \x20   printf '%s' \"$input\" | '{p}' hook {HOOK} \"$1\" || exit $?\n\
         \x20 else\n\
         \x20   echo \"warning: sluice's branch protection is installed but {p} is missing\" >&2\n\
         \x20 fi\n\
         \x20 ;;\n\
         esac\n\
         [ -x \"$d/{CHAINED}\" ] || exit 0\n\
         printf '%s' \"$input\" | \"$d/{CHAINED}\" \"$@\"\n"
    )
}

/// The hooks folder of the repository holding `dir`, as git finds it:
/// an error where it is a tracked one, which sluice will not write, or
/// where `dir` is in no repository.
pub fn hooks_of(dir: &Path) -> Result<PathBuf> {
    hookdir(dir)
}

/// Install sluice's hook in the repository holding `dir`, for `program`,
/// keeping any hook already there by running it after sluice's. Writes
/// nothing when sluice's hook for `program` is already in place, and says
/// so with `false`.
pub fn install(dir: &Path, program: &Path) -> Result<bool> {
    install_at(&hookdir(dir)?, program)
}

/// [`install`], in the hooks folder `hooks`.
pub fn install_at(hooks: &Path, program: &Path) -> Result<bool> {
    let _turn = writing();
    std::fs::create_dir_all(hooks)?;
    let hook = hooks.join(HOOK);
    let want = shim(program);
    match std::fs::read_to_string(&hook) {
        Ok(have) if have == want => return Ok(false),
        Ok(have) if have.lines().nth(1) == Some(MARKER) => {}
        Ok(_) => {
            let chained = hooks.join(CHAINED);
            if chained.exists() {
                bail!(
                    "{} and {} both exist: sluice will not replace either",
                    hook.display(),
                    chained.display()
                );
            }
            std::fs::rename(&hook, &chained)?;
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }
    write(hooks, &want)?;
    Ok(true)
}

/// Put sluice's hook for `program` in the hooks folder `hooks` where the
/// hook in place is sluice's for another, keeping the hook it chains, so a
/// host whose sluice was upgraded is guarded by the newer one from its
/// next request in the repository. Writes nothing where there is no hook,
/// or where it is someone else's or already `program`'s: a hook is
/// installed only by `sluice protect` and the requests that run sluice's
/// work (`the-hook-runs-the-sluice-that-installed-it`). `true` when it
/// wrote the hook.
pub fn reinstall_at(hooks: &Path, program: &Path) -> Result<bool> {
    let _turn = writing();
    let hook = hooks.join(HOOK);
    let want = shim(program);
    match std::fs::read_to_string(&hook) {
        Ok(have) if have != want && have.lines().nth(1) == Some(MARKER) => {
            write(hooks, &want)?;
            Ok(true)
        }
        Ok(_) => Ok(false),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e).with_context(|| format!("reading {}", hook.display())),
    }
}

/// Write `shim` as the hook in `hooks`, in one rename.
fn write(hooks: &Path, shim: &str) -> Result<()> {
    let tmp = hooks.join(format!(".{HOOK}.sluice.{}", std::process::id()));
    std::fs::write(&tmp, shim)?;
    std::fs::set_permissions(&tmp, std::os::unix::fs::PermissionsExt::from_mode(0o755))?;
    std::fs::rename(&tmp, hooks.join(HOOK))?;
    Ok(())
}

/// Take sluice's hook out, putting back the hook it chained; `false` when
/// it was not in.
pub fn remove(dir: &Path) -> Result<bool> {
    remove_at(&hookdir(dir)?)
}

/// [`remove`], in the hooks folder `hooks`.
fn remove_at(hooks: &Path) -> Result<bool> {
    let _turn = writing();
    let hook = hooks.join(HOOK);
    match std::fs::read_to_string(&hook) {
        Ok(have) if have.lines().nth(1) == Some(MARKER) => {
            std::fs::remove_file(&hook)?;
            let chained = hooks.join(CHAINED);
            if chained.exists() {
                std::fs::rename(&chained, &hook)?;
            }
            Ok(true)
        }
        Ok(_) => bail!("{} is not sluice's hook", hook.display()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
    }
}

/// A write the hook refuses: the branch, the value it holds on this host,
/// the one the write would set or none for a deletion, the submissions
/// that still need it, and whether it is sluice's copy of a branch kept
/// on a remote.
struct Refused {
    branch: String,
    from: Rev,
    to: Option<Rev>,
    /// What the write asked to set, as it was given, where this host holds no
    /// such commit: said to the asker alone.
    asked: Option<String>,
    needing: Vec<u64>,
    copy: bool,
    /// The kind of the policy's table that guards the branch.
    rule: GuardedBy,
    /// The ref that the write named, where it is the branch's in another
    /// spelling: said to the asker alone.
    spelled: Option<String>,
}

/// What a refused update is told, on stderr, before git's own error. `by` is
/// the command as the asker gives it. It and a commit that this host does not
/// hold are said back to the asker alone: no record and no log holds these
/// words ([`told`]).
fn refusal(r: &Refused, by: &str) -> String {
    let branch = &r.branch;
    let mut said =
        format!("error: {branch} is protected by sluice; submit the change to sluice instead\n");
    match &r.to {
        Some(to) => {
            let to = match &r.asked {
                Some(asked) => format!("{asked}, which this host does not hold"),
                None => to.short().to_string(),
            };
            said.push_str(&format!(
                "  `{by}` would move it from {} to {to}\n",
                r.from.short()
            ));
        }
        None => {
            said.push_str(&format!("  `{by}` would delete it at {}", r.from.short()));
            if !r.needing.is_empty() {
                let ids: Vec<String> = r.needing.iter().map(|i| format!("#{i}")).collect();
                said.push_str(&format!(
                    "; it still holds {}: withdraw or land them first",
                    ids.join(", ")
                ));
            }
            said.push('\n');
            if !r.copy {
                said.push_str(&format!(
                    "  sluice alone deletes {branch}, once its work has landed into another \
                     branch: `sluice branch delete {branch} --into <branch>`\n"
                ));
            }
        }
    }
    if let Some(spelled) = &r.spelled {
        said.push_str(&format!(
            "  {spelled} is {branch} here: this repository's file system joins the two names\n"
        ));
    }
    if r.copy {
        said.push_str(&format!(
            "  sluice levels this host's {branch} to each landing itself\n"
        ));
    }
    said.push_str(
        "  the worktree may hold the attempted change: git merge --abort or git reset --hard",
    );
    said
}

/// What the hook says when it lets a transaction through unread
/// (`the-protection-passes-what-it-cannot-read-said-once`).
pub fn unread(why: &anyhow::Error) -> String {
    format!("warning: sluice's branch protection let this through unread: {why:#}")
}

/// What the hook says where the host process has no descriptor left to read
/// the repository with: the write is refused.
const NO_DESCRIPTOR: &str = "error: sluice's host process has as many files open as the system \
    lets it, so it cannot judge this write, and sluice's branch protection refuses it\n  \
    try again once other runs on this computer have ended";

/// What the hook says of a write at a sandboxed run's door that was not judged
/// for `why`: it is refused.
fn refused_unread(why: &anyhow::Error) -> String {
    format!(
        "error: sluice's host process cannot judge this write, so sluice's branch protection \
         refuses it in a sandboxed run: {why:#}"
    )
}

/// What the hook is told of a transaction that the host process could not
/// judge for `why`, and its exit. One at a sandboxed run's door is refused,
/// whatever the reason, since a run can bring it about; any other that cannot be
/// read passes, said once
/// (`the-protection-passes-what-it-cannot-read-said-once`). One that the host
/// process had no descriptor to read is refused on each socket, as one that it
/// does not answer is (`the-git-hook-asks-sluice-host@33bf194a52c8`): that says
/// nothing of the repository.
pub fn unjudged(why: &anyhow::Error, sandboxed: bool) -> (String, i32) {
    match (crate::descriptors::shortage(why).is_some(), sandboxed) {
        (true, _) => (NO_DESCRIPTOR.to_string(), 1),
        (false, true) => (refused_unread(why), 1),
        (false, false) => (unread(why), 0),
    }
}

/// The command that ran git: the hook is sluice's parent's child, and git
/// the shim's parent. Read from the kernel through sysinfo, never by
/// running `ps`, which a sandbox refuses to start (it is setuid on macOS).
pub fn caller() -> String {
    let shim = nix::unistd::getppid().as_raw();
    parent(shim)
        .and_then(arguments)
        .filter(|args| !args.is_empty())
        .map_or_else(|| "unknown".into(), |args| args.join(" "))
}

/// What wrote, as the kernel names it to the host process.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Writer {
    Git,
    /// Another program, whose name whoever started it may have chosen, so it
    /// is said nowhere.
    Other,
    /// The kernel named none: it had ended, or may not be read.
    Unnamed,
}

/// The program that asked by the process `hook`, sluice's hook as the kernel
/// names the other end of its connection: git started the hook's shell, and
/// the shell this process. Read through sysinfo, never by running `ps`.
fn writer(hook: Option<i32>) -> Writer {
    let name = hook.and_then(parent).and_then(parent).and_then(|pid| {
        process(pid, sysinfo::ProcessRefreshKind::nothing(), |p| {
            p.name().to_string_lossy().into_owned()
        })
    });
    named(name.as_deref())
}

/// The writer whose program the kernel names `name`: git, one of git's own
/// programs, such as `git-receive-pack`, or git behind a package's wrapper.
fn named(name: Option<&str>) -> Writer {
    match name {
        None | Some("") => Writer::Unnamed,
        Some(name) if matches!(name, "git" | ".git-wrapped") || name.starts_with("git-") => {
            Writer::Git
        }
        Some(_) => Writer::Other,
    }
}

/// Who asks about a transaction, by what the host process itself found: the
/// process at the other end of the connection, and whether it came by a
/// sandboxed run's door.
#[derive(Clone, Copy, Debug, Default)]
pub struct Asker {
    pub hook: Option<i32>,
    pub sandboxed: bool,
}

/// What a record says of a refused write beside its ref and its commits: what
/// wrote, and the kind of the rule that refused it. Each word is sluice's own:
/// the policy's own text is the branch's, which a check may have written.
fn told(writer: Writer, sandboxed: bool, rule: GuardedBy) -> String {
    let writer = match writer {
        Writer::Git => "git",
        Writer::Other => "a program that is not git",
        Writer::Unnamed => "a program that had ended",
    };
    let run = match sandboxed {
        true => " in a sandboxed run",
        false => "",
    };
    format!("{writer}{run}, under {}", rule.words())
}

/// The longest branch name, in bytes, that a record holds.
const LONGEST_NAME: usize = 255;

/// Whether git allows a branch of the name `branch`: no space, no control
/// character and nothing else that git refuses in a ref.
fn is_a_name(branch: &str) -> bool {
    gix::refs::FullName::try_from(format!("refs/heads/{branch}")).is_ok()
}

/// Whether deleting the ref `name`, at `cur`, leaves it at `cur`: git's
/// `pack-refs` writes the ref into `packed-refs` at the value it holds,
/// then prunes the loose file in a transaction that leaves `packed-refs`
/// alone. Every other deletion locks `packed-refs` before the hook runs,
/// to take the ref out of it. `common` is the repository's common git
/// directory.
fn pruned(common: &Path, name: &str, cur: &Rev) -> Result<bool> {
    if common.join("packed-refs.lock").exists() {
        return Ok(false);
    }
    Ok(packed(common, name)?.as_ref() == Some(cur))
}

/// The value that `packed-refs` in `common`, the repository's common git
/// directory, holds for the ref `name`, a name that it keeps exactly.
fn packed(common: &Path, name: &str) -> Result<Option<Rev>> {
    let packed = match std::fs::read_to_string(common.join("packed-refs")) {
        Ok(packed) => packed,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    Ok(packed
        .lines()
        .filter_map(|l| l.split_once(' '))
        .find(|(_, n)| *n == name)
        .map(|(id, _)| Rev::new(id)))
}

/// The branches in the host's own refs, by [`Spelling::key`]: read once for a
/// transaction, at its first write of a branch, and only where the file system
/// joins names.
struct There {
    spelling: Spelling,
    names: Option<BTreeMap<String, Vec<String>>>,
}

impl There {
    /// The branches whose refs a write of the ref of `written` moves: each one
    /// there that `written` is here, and `written` itself where none is.
    fn moved_by(&mut self, s: &Sluice<'_>, written: &str) -> Result<Vec<String>> {
        let itself = || vec![written.to_string()];
        if !self.spelling.joins() {
            return Ok(itself());
        }
        let names = match &mut self.names {
            Some(names) => names,
            none => {
                let mut by_key: BTreeMap<String, Vec<String>> = BTreeMap::new();
                for name in s.seams().branch.names()? {
                    by_key
                        .entry(self.spelling.key(&name))
                        .or_default()
                        .push(name);
                }
                none.insert(by_key)
            }
        };
        let found = names.get(&self.spelling.key(written));
        Ok(found.cloned().unwrap_or_else(itself))
    }
}

/// The variable that names the `sluice host` whose git commands carry it,
/// `<pid> <start>`: its pid and its start time in seconds. The hook lets a
/// transaction whose git carries the name of a live `sluice host` go with
/// no ask (`the-git-hook-asks-sluice-host`), so a fetch of `sluice host`
/// whose packing runs the hook waits on nothing.
pub const HOST_VAR: &str = "SLUICE_HOST_PROCESS";

/// How long the hook waits for `sluice host`'s answer, its start or a
/// hand-over's wait for the rounds to end among it, before it refuses the
/// transaction (`the-git-hook-asks-sluice-host`).
pub const ASK_FOR: Duration = Duration::from_secs(10);

/// How long `sluice host` waits for a branch's lock to write a refusal of a
/// write to it, within the hook's [`ASK_FOR`]: a round of the branch holds
/// its lock while it lands or starts its runs.
pub const RECORD_WAIT: Duration = Duration::from_secs(5);

/// The value of [`HOST_VAR`] for the process `pid` that started at
/// `start`.
pub fn host_name(pid: u32, start: u64) -> String {
    format!("{pid} {start}")
}

/// Whether `value`, as [`HOST_VAR`] holds it, names a `sluice host` that
/// runs: its pid runs and started at the time it names. A value an ended
/// `sluice host` gave names none, whatever runs at its pid now.
pub fn names_a_live_host(value: &str) -> bool {
    let mut parts = value.split_whitespace();
    let (Some(pid), Some(start), None) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    let (Ok(pid), Ok(start)) = (pid.parse::<i32>(), start.parse::<u64>()) else {
        return false;
    };
    pid > 0 && started(pid) == Some(start)
}

/// The start time of the process `pid`, in seconds since the epoch, where
/// it runs. No process started at the epoch.
pub fn started(pid: i32) -> Option<u64> {
    process(
        pid,
        sysinfo::ProcessRefreshKind::nothing(),
        sysinfo::Process::start_time,
    )
    .filter(|s| *s > 0)
}

/// The parent of the process `pid`, where it runs.
pub fn parent(pid: i32) -> Option<i32> {
    process(pid, sysinfo::ProcessRefreshKind::nothing(), |p| p.parent())
        .flatten()
        .and_then(|p| i32::try_from(p.as_u32()).ok())
}

/// The arguments of the process `pid`, where it runs and this process may
/// read them.
pub fn arguments(pid: i32) -> Option<Vec<String>> {
    let cmd = sysinfo::ProcessRefreshKind::nothing().with_cmd(sysinfo::UpdateKind::Always);
    process(pid, cmd, |p| {
        p.cmd()
            .iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect()
    })
}

/// What `read` takes from the process `pid`, as sysinfo reads it from the
/// system, where it runs: a zombie runs no more. Each read asks afresh,
/// so no answer is kept from an earlier read of a pid that the system gave
/// to another process.
fn process<T>(
    pid: i32,
    kind: sysinfo::ProcessRefreshKind,
    read: impl FnOnce(&sysinfo::Process) -> T,
) -> Option<T> {
    let pid = sysinfo::Pid::from_u32(u32::try_from(pid).ok()?);
    let mut system = sysinfo::System::new();
    system.refresh_processes_specifics(sysinfo::ProcessesToUpdate::Some(&[pid]), true, kind);
    system
        .process(pid)
        .filter(|p| p.status() != sysinfo::ProcessStatus::Zombie)
        .map(read)
}

/// What the hook says where `sluice host` did not judge the transaction in
/// time, or could not be reached: the write is refused
/// (`the-git-hook-asks-sluice-host`).
pub fn no_answer(why: Option<&anyhow::Error>) -> String {
    let mut said = match why {
        Some(e) => format!(
            "error: sluice's host process did not answer, so sluice's branch protection refuses this write: {e:#}\n"
        ),
        None => format!(
            "error: sluice's host process did not answer within {} seconds, so sluice's branch protection refuses this write\n",
            ASK_FOR.as_secs()
        ),
    };
    said.push_str(
        "  `sluice protect --remove` takes sluice's branch protection out of this repository",
    );
    said
}

/// `sluice hook reference-transaction prepared`, with the transaction
/// `lines` read whole from its standard input: let a transaction whose git
/// carries the name of a live `sluice host` go, and otherwise ask
/// `sluice host` whether it goes, starting one where none answers, and say
/// what it says (`the-git-hook-asks-sluice-host`). Returns the exit: 0
/// allows, 1 refuses. Where `sluice host` does not answer within
/// [`ASK_FOR`], the transaction is refused. It reads no file of the
/// repository, no record and none of the host's settings.
pub fn ask(lines: String) -> i32 {
    if std::env::var(HOST_VAR).is_ok_and(|v| names_a_live_host(&v)) {
        return 0;
    }
    let folder = match std::env::current_dir() {
        Ok(dir) => dir,
        Err(e) => {
            eprintln!("{}", no_answer(Some(&anyhow::Error::from(e))));
            return 1;
        }
    };
    let request = transaction(folder, std::env::var_os("GIT_DIR"), caller(), lines);
    let said = asked_within(
        request,
        |request| crate::host_process::client::Client::host().and_then(|c| c.judged(&request)),
        ASK_FOR,
    );
    print!("{}", said.stdout);
    for line in &said.stderr {
        eprintln!("{line}");
    }
    said.code
}

/// `sluice hook <name> <state>`, the transaction read from `input`, its
/// exit: decide nothing unless git asks for the decision, and then [`ask`]
/// it with `ask`. Whatever it decides, it reads the whole transaction
/// first: git runs it with `SIGPIPE` ignored, so a writer that met the pipe
/// closed, the shim's `printf` among them, would say so on the caller's
/// terminal. A transaction it cannot read is refused where git asks for the
/// decision; a hook sluice runs none of passes, said once, as a transaction
/// the protection cannot read does.
pub fn hook(
    name: &str,
    state: &str,
    input: &mut dyn std::io::Read,
    ask: impl FnOnce(String) -> i32,
) -> i32 {
    let mut lines = String::new();
    let read = input.read_to_string(&mut lines);
    let _ = std::io::copy(input, &mut std::io::sink());
    match (name, state, read) {
        ("reference-transaction", "prepared", Ok(_)) => ask(lines),
        ("reference-transaction", "prepared", Err(e)) => {
            eprintln!("{}", no_answer(Some(&e.into())));
            1
        }
        ("reference-transaction", _, _) => 0,
        (other, "prepared", _) => {
            eprintln!(
                "{}",
                unread(&anyhow::anyhow!("sluice runs no {other} hook"))
            );
            0
        }
        (_, _, _) => 0,
    }
}

/// The hook's request of `sluice host`: the transaction `lines`, the folder
/// git ran the hook in, git's `GIT_DIR` where it set one, and `by`, git's
/// command line, which the refusal says back.
fn transaction(
    folder: PathBuf,
    git_dir: Option<std::ffi::OsString>,
    by: String,
    lines: String,
) -> crate::host_process::protocol::Request {
    crate::host_process::protocol::Request::ReferenceTransaction {
        folder,
        git_dir: git_dir.filter(|d| !d.is_empty()).map(PathBuf::from),
        by,
        lines,
    }
}

/// What the hook says and its exit: `request` asked by `asking` on a thread
/// of its own, and its answer, where it comes within `wait`; else the write
/// is refused, saying why.
fn asked_within(
    request: crate::host_process::protocol::Request,
    asking: impl FnOnce(crate::host_process::protocol::Request) -> Result<Output> + Send + 'static,
    wait: Duration,
) -> Output {
    let (send, answered) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = send.send(asking(request));
    });
    let refused = |why: Option<&anyhow::Error>| Output {
        stdout: String::new(),
        stderr: vec![no_answer(why)],
        code: 1,
        pass: None,
    };
    match answered.recv_timeout(wait) {
        Ok(Ok(output)) => output,
        Ok(Err(e)) => refused(Some(&e)),
        Err(_) => refused(None),
    }
}

/// Judge the transaction `text`, in git's `prepared` state, that `asker` asks
/// about:
/// refuse any update to a protected branch that is not a creation, leaves
/// its value on this host as it was
/// (`the-protection-refuses-a-change-of-a-guarded-refs-value`) or deletes a
/// copy that no submission needs
/// (`the-protection-refuses-a-deletion-of-a-branch-in-the-hosts-own-files`), as
/// `sluice host` judges what the hook sends. Returns the exit: 0 allows, 1
/// refuses. A transaction it cannot read for a reason of its own passes,
/// said once, but at a sandboxed run's door or for want of a descriptor
/// ([`unjudged`]). Each refusal is said, then recorded under the branch's lock,
/// logged where its cause does not stand and otherwise counted with its
/// cause, whose words are the host process's own ([`told`]): a refusal is
/// logged once per cause
/// (`a-refused-write-is-logged-once-per-cause-and-counted-in-the-live-records`).
/// One whose lock does not come within [`RECORD_WAIT`] is said and
/// recorded nowhere.
pub fn judged(s: &Sluice<'_>, host: &dyn Host, text: &str, by: &str, asker: Asker) -> i32 {
    judged_in(s, &|| host.repository(), text, by, asker)
}

/// [`judged`], `repository` naming the repository's common git directory.
fn judged_in(
    s: &Sluice<'_>,
    repository: &dyn Fn() -> Result<String>,
    text: &str,
    by: &str,
    asker: Asker,
) -> i32 {
    let refused = match judge(s, repository, text) {
        Ok(refused) => refused,
        Err(e) => {
            let (said, code) = unjudged(&e, asker.sandboxed);
            crate::telemetry::say(&said);
            return code;
        }
    };
    if refused.is_empty() {
        return 0;
    }
    for r in &refused {
        // The asker alone is told its command; a log that telemetry sends is
        // a record, so it gets the host's words.
        crate::telemetry::say(&refusal(r, by));
    }
    let writer = writer(asker.hook);
    let seams = s.seams();
    for r in &refused {
        let by = told(writer, asker.sandboxed, r.rule);
        // A branch's records are kept and shown by its whole name, which its
        // maker chose, so one past the bound is in no record. The refusal is
        // on the log, by the name's length.
        if r.branch.len() > LONGEST_NAME {
            crate::host_process::log(&format!(
                "sluice host: refused a write to a branch whose name has {} bytes, by {by}",
                r.branch.len()
            ));
            continue;
        }
        tracing::warn!("sluice refused a write to {}, by {by}", r.branch);
        // Reported when the branch's lock comes within its wait, which a
        // round of the branch may hold meanwhile; the refusal stands
        // either way.
        let until = Instant::now() + RECORD_WAIT;
        let guard = loop {
            match seams.state.lock(&r.branch) {
                Ok(Some(g)) => break Some(g),
                Ok(None) if Instant::now() < until => {
                    std::thread::sleep(Duration::from_millis(20));
                }
                Ok(None) => break None,
                Err(e) => {
                    crate::telemetry::say(&format!(
                        "warning: locking {}'s records: {e:#}",
                        r.branch
                    ));
                    break None;
                }
            }
        };
        if guard.is_some() {
            if let Err(e) = s.record_protected(&r.branch, &r.from, r.to.as_ref(), &by) {
                crate::telemetry::say(&format!(
                    "warning: reporting the refused update to {}: {e:#}",
                    r.branch
                ));
            }
        }
    }
    1
}

/// The commit that a write names, as this host finds it: the whole object
/// name of one that it holds, or where the branch stands that the write would
/// have the ref point to. `None` for anything else that was asked for.
fn found(s: &Sluice<'_>, new: &Rev) -> Option<Rev> {
    let branches = &s.seams().branch;
    if let Some(branch) = new.as_str().strip_prefix("ref:refs/heads/") {
        return branches.held(branch).ok().flatten();
    }
    let whole = matches!(new.as_str().len(), 40 | 64)
        && new
            .as_str()
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    (whole && branches.holds(new).unwrap_or(false)).then(|| new.clone())
}

/// The writes of a transaction the hook refuses, each judged by the
/// branch's own value on this host; none fetches. `repository` names the
/// repository's common git directory, read only for a deletion, where
/// git's own packing is told apart.
///
/// A write is judged as one of each branch whose ref it moves here: under the
/// name that the branch is kept by, and under the one that its policy names it
/// by, where the file system joins them with the name written. A loose ref of
/// the name written is then the file that git reads for each of them, before
/// any packed value.
fn judge(
    s: &Sluice<'_>,
    repository: &dyn Fn() -> Result<String>,
    text: &str,
) -> Result<Vec<Refused>> {
    let seams = s.seams();
    let mut refused = Vec::new();
    let spelling = seams.branch.spelling()?;
    let mut there = There {
        spelling,
        names: None,
    };
    for line in text.lines() {
        let mut f = line.split(' ');
        let (Some(_old), Some(new), Some(name)) = (f.next(), f.next(), f.next()) else {
            continue;
        };
        let Some(written) = spelling.branch(name) else {
            continue;
        };
        // git makes and moves no such branch, so the line is none of git's,
        // and no word of it is recorded.
        if !is_a_name(written) {
            continue;
        }
        let deleting = new.bytes().all(|b| b == b'0');
        let mut moved = there.moved_by(s, written)?;
        let mut next = 0;
        while let Some(branch) = moved.get(next).cloned() {
            next += 1;
            let branch = branch.as_str();
            let kept = format!("refs/heads/{branch}");
            let itself = name == kept;
            // The caller's expected value is often all zeros; the ref as it
            // stands is still the old one while the transaction is prepared.
            let (cur, copy) = match seams.branch.copy(branch)? {
                HostCopy::At(at) => (at, true),
                HostCopy::Itself => (seams.branch.held(branch)?, false),
            };
            let Some(cur) = cur else {
                continue; // a creation
            };
            // A deletion by another name takes the loose ref away and no packed
            // one, whose value the branch then has.
            let new = match (deleting, itself) {
                (false, _) => Some(Rev::new(new)),
                (true, true) => None,
                (true, false) => {
                    let common = repository()?;
                    if pruned(Path::new(&common), name, &cur)? {
                        continue;
                    }
                    packed(Path::new(&common), &kept)?
                }
            };
            if new.as_ref() == Some(&cur) {
                continue;
            }
            let Some(rule) = s.guarded_by(branch, &cur)? else {
                // Its policy may name it in another spelling.
                if spelling.joins() {
                    let named = s.named_by_policy(branch, &cur, spelling)?;
                    moved.extend(named.filter(|n| !moved.contains(n)));
                }
                continue;
            };
            let needing = if new.is_none() {
                // git's own packing, which a fetch's maintenance runs, is let
                // through before the records are read, since it leaves the
                // branch's value as it was.
                if itself && pruned(Path::new(&repository()?), name, &cur)? {
                    continue;
                }
                match s.needing(branch) {
                    // sluice makes a copy again, so one that nothing needs
                    // may go.
                    Ok(needing) if copy && needing.is_empty() => continue,
                    Ok(needing) => needing,
                    // The ref is the branch itself, refused whatever its
                    // records hold: they are read for the words alone.
                    Err(_) if !copy => Vec::new(),
                    Err(e) => return Err(e),
                }
            } else {
                Vec::new()
            };
            let held = new.as_ref().and_then(|new| found(s, new));
            let asked = new.filter(|_| held.is_none());
            refused.push(Refused {
                branch: branch.to_string(),
                to: held.or_else(|| asked.as_ref().map(|_| unheld(&cur))),
                asked: asked.map(|new| new.as_str().to_string()),
                from: cur,
                needing,
                copy,
                rule,
                spelled: (!itself).then(|| name.to_string()),
            });
        }
    }
    Ok(refused)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Installs of one hooks folder at once, as `sluice host` makes for a
    /// subscription and a `sluice protect` beside it, each end well, and
    /// the hook that was there before is kept, chained.
    #[test]
    fn installs_at_once_each_end_and_keep_the_hook_there() {
        crate::in_kit(|kit, _| {
            let base = kit.state().join("hooks");
            let program = Path::new("/bin/sluice");
            for round in 0..20 {
                let hooks = base.join(round.to_string());
                std::fs::create_dir_all(&hooks).unwrap();
                std::fs::write(hooks.join(HOOK), "#!/bin/sh\n# the person's\n").unwrap();
                let start = std::sync::Arc::new(std::sync::Barrier::new(8));
                let installs: Vec<_> = (0..8)
                    .map(|_| {
                        let (hooks, start) = (hooks.clone(), start.clone());
                        std::thread::spawn(move || {
                            start.wait();
                            install_at(&hooks, program).map_err(|e| format!("{e:#}"))
                        })
                    })
                    .collect();
                for install in installs {
                    install.join().unwrap().unwrap();
                }
                assert_eq!(
                    std::fs::read_to_string(hooks.join(HOOK)).unwrap(),
                    shim(program)
                );
                assert_eq!(
                    std::fs::read_to_string(hooks.join(CHAINED)).unwrap(),
                    "#!/bin/sh\n# the person's\n"
                );
            }
        })
    }

    /// A hooks folder of the test's own, `what` under the kit's state
    /// folder.
    fn hooks(state: &Path, what: &str) -> PathBuf {
        let dir = state.join(what);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Installing sluice's hook again for the same sluice writes nothing
    /// and says so; for another sluice, the hook follows the binary.
    #[test]
    fn installing_is_idempotent_and_follows_the_binary() {
        crate::in_kit(|kit, _| {
            let dir = hooks(kit.state(), "idempotent");
            let (one, two) = (Path::new("/opt/one/sluice"), Path::new("/opt/two/sluice"));
            assert!(install_at(&dir, one).unwrap());
            assert!(!install_at(&dir, one).unwrap(), "nothing to write");
            assert!(install_at(&dir, two).unwrap());
            assert_eq!(std::fs::read_to_string(dir.join(HOOK)).unwrap(), shim(two));
            assert!(
                !dir.join(CHAINED).exists(),
                "sluice's own hook is no other's"
            );
        })
    }

    /// `the-hook-runs-the-sluice-that-installed-it`: the next request of a
    /// newer sluice puts its hook in place of another sluice's, keeping the
    /// hook it chains; it writes nothing where no hook is, where the hook
    /// is someone else's, or where it is already this sluice's.
    #[test]
    fn a_newer_sluice_puts_back_its_hook_and_no_other() {
        crate::in_kit(|kit, _| {
            let dir = hooks(kit.state(), "reinstall");
            let (older, newer) = (
                Path::new("/opt/older/sluice"),
                Path::new("/opt/newer/sluice"),
            );
            assert!(
                !reinstall_at(&dir, newer).unwrap(),
                "no hook, none put back"
            );
            assert!(!dir.join(HOOK).exists());
            std::fs::write(dir.join(HOOK), "#!/bin/sh\n# the person's\n").unwrap();
            assert!(!reinstall_at(&dir, newer).unwrap(), "someone else's");
            install_at(&dir, older).unwrap();
            assert!(reinstall_at(&dir, newer).unwrap());
            assert_eq!(
                std::fs::read_to_string(dir.join(HOOK)).unwrap(),
                shim(newer)
            );
            assert_eq!(
                std::fs::read_to_string(dir.join(CHAINED)).unwrap(),
                "#!/bin/sh\n# the person's\n"
            );
            assert!(
                !reinstall_at(&dir, newer).unwrap(),
                "already the newer one's"
            );
        })
    }

    /// `the-hook-runs-the-sluice-that-installed-it`: the hook runs the
    /// sluice that installed it, by its absolute path, never the first
    /// `sluice` on whatever path git's caller has.
    #[test]
    fn the_hook_runs_the_sluice_that_installed_it() {
        let hook = shim(Path::new("/opt/sluice/bin/sluice"));
        assert!(
            hook.contains("| '/opt/sluice/bin/sluice' hook reference-transaction \"$1\""),
            "{hook}"
        );
        assert!(!hook.contains("| sluice "), "{hook}");
    }

    /// The hook's script asks of a branch in each spelling of its folders.
    #[test]
    fn the_hooks_script_asks_of_a_branch_in_any_letters() {
        let hook = shim(Path::new("/opt/sluice/bin/sluice"));
        let asked = hook.lines().find(|l| l.starts_with("prepared*")).unwrap();
        for folder in [
            "[Rr][Ee][Ff][Ss]/[Hh][Ee][Aa][Dd][Ss]/",
            "[Rr][Ee][Ff]\u{17f}/[Hh][Ee][Aa][Dd][Ss]/",
            "[Rr][Ee][Ff][Ss]/[Hh][Ee][Aa][Dd]\u{17f}/",
            "[Rr][Ee][Ff]\u{17f}/[Hh][Ee][Aa][Dd]\u{17f}/",
        ] {
            assert!(
                asked.contains(&format!("prepared*\" \"{folder}*")),
                "{asked}"
            );
        }
        assert_eq!(asked.matches("prepared*").count(), 4, "{asked}");
    }

    /// `the-git-hook-asks-sluice-host`: the name a `sluice host` gives its
    /// git commands names it while it runs; one an ended `sluice host` gave
    /// names none, whatever runs at its pid now, and a value that is no
    /// name names none.
    #[test]
    fn a_host_is_named_only_while_it_runs() {
        let me = std::process::id();
        let start = started(me as i32).unwrap();
        assert!(names_a_live_host(&host_name(me, start)));
        assert!(
            !names_a_live_host(&host_name(me, start + 1)),
            "another start"
        );
        assert!(
            !names_a_live_host(&host_name(i32::MAX as u32, start)),
            "no such pid"
        );
        for garbage in ["", "12", "a b", "12 34 56", "-1 3", "0 3"] {
            assert!(!names_a_live_host(garbage), "{garbage:?}");
        }
    }

    /// `bolt/x` under a policy that protects it, and a session's head off
    /// it: the fakes, its revision and the head.
    fn protected() -> (sluice_fakes::Fakes, Rev, Rev) {
        let f = sluice_fakes::Fakes::new();
        let tip = f.world.init(
            "bolt/x",
            &[(
                ".config/sluice.toml",
                "[branches.\"bolt/*\"]\nrequire = [\"#gate\"]\n",
            )],
        );
        f.world.task("app:test", "");
        let head = f.world.work(&tip, &[("a.txt", Some("a"))]);
        f.world.session("unit/a", "agent-a", &head);
        (f, tip, head)
    }

    /// git's transaction line moving `name` from `from` to `to`.
    fn update(from: &str, to: &str, name: &str) -> String {
        format!("{from} {to} {name}\n")
    }

    const ZERO: &str = "0000000000000000000000000000000000000000";

    /// What the protection refuses of `text`, the repository's common
    /// directory `common`, its sluice guarding as `sluice host` judges
    /// a transaction.
    fn judging(f: &sluice_fakes::Fakes, common: &Path, text: &str) -> Vec<Refused> {
        let common = common.to_string_lossy().into_owned();
        judge(&f.sluice().guarding(), &|| Ok(common.clone()), text).unwrap()
    }

    /// A directory standing for the repository's common directory, with
    /// no `packed-refs`, `name` under the kit's state folder.
    struct Common(PathBuf);

    impl Common {
        fn new(state: &Path, name: &str) -> Common {
            let dir = state.join(name);
            std::fs::create_dir_all(&dir).unwrap();
            Common(dir)
        }
    }

    /// `the-protection-refuses-a-change-of-a-guarded-refs-value`: a move of
    /// a protected branch is refused, told before git's own error that the
    /// branch is protected, the command, both revisions and what the
    /// worktree may hold; a branch in this host's own refs is told no line
    /// of a copy.
    #[test]
    fn a_move_of_a_protected_branch_is_refused_saying_the_command() {
        crate::in_kit(|kit, _| {
            let (f, tip, head) = protected();
            let common = Common::new(kit.state(), "protect-move");
            let refused = judging(
                &f,
                &common.0,
                &update(tip.as_str(), head.as_str(), "refs/heads/bolt/x"),
            );
            assert_eq!(refused.len(), 1);
            let r = &refused[0];
            assert_eq!(
                (r.branch.as_str(), &r.from, r.to.as_ref()),
                ("bolt/x", &tip, Some(&head))
            );
            assert!(!r.copy && r.needing.is_empty());
            assert_eq!(r.rule, GuardedBy::Pattern);
            let by = format!("git update-ref refs/heads/bolt/x {head}");
            let said = refusal(r, &by);
            assert!(
                said.starts_with(
                    "error: bolt/x is protected by sluice; submit the change to sluice instead\n"
                ),
                "{said}"
            );
            assert!(
                said.contains(&format!(
                    "  `{by}` would move it from {} to {}\n",
                    tip.short(),
                    head.short()
                )),
                "{said}"
            );
            assert!(
                said.ends_with(
                    "the worktree may hold the attempted change: git merge --abort or git reset --hard"
                ),
                "{said}"
            );
            assert!(!said.contains("levels this host's"), "{said}");
        })
    }

    /// What moves no protected branch passes: a write that leaves it where
    /// it is, a branch's making, a branch the policy does not name, and a
    /// ref that is no branch.
    #[test]
    fn what_moves_no_protected_branch_passes() {
        crate::in_kit(|kit, _| {
            let (f, tip, head) = protected();
            f.world.set_branch("unit/a", &head);
            let common = Common::new(kit.state(), "protect-pass");
            let text = [
                update(tip.as_str(), tip.as_str(), "refs/heads/bolt/x"),
                update(ZERO, head.as_str(), "refs/heads/bolt/new"),
                update(head.as_str(), tip.as_str(), "refs/heads/unit/a"),
                update(ZERO, head.as_str(), "refs/tags/v1"),
            ]
            .concat();
            assert!(judging(&f, &common.0, &text).is_empty());
        })
    }

    /// `the-protection-refuses-a-change-of-a-guarded-refs-value`: where the
    /// file system joins large and small letters, a write by a branch's name
    /// in other letters is judged as one of that branch, loose or packed, and
    /// told both names; one that leaves the branch where it stands passes, and
    /// so does the making of a branch that none there is. Where it joins none,
    /// each name is a branch of its own.
    #[test]
    fn a_name_in_other_letters_is_judged_as_the_branch_it_is_there() {
        crate::in_kit(|kit, _| {
            let (f, tip, head) = protected();
            let common = Common::new(kit.state(), "protect-letters");
            let write = |name: &str, to: &str| judging(&f, &common.0, &update(ZERO, to, name));
            let names = [
                "refs/heads/Bolt/X",
                "refs/heads/bolt/X",
                "refs/Heads/bolt/x",
            ];
            for name in names {
                assert!(write(name, head.as_str()).is_empty(), "{name}, exact");
            }
            f.world.joins(Spelling::Letters);
            for packed in [false, true] {
                if packed {
                    f.world.pack("bolt/x");
                    std::fs::write(
                        common.0.join("packed-refs"),
                        format!("{tip} refs/heads/bolt/x\n"),
                    )
                    .unwrap();
                }
                for name in names {
                    let refused = write(name, head.as_str());
                    assert_eq!(refused.len(), 1, "{name}, packed {packed}");
                    let r = &refused[0];
                    assert_eq!(
                        (r.branch.as_str(), &r.from, r.to.as_ref()),
                        ("bolt/x", &tip, Some(&head))
                    );
                    let said = refusal(r, "git");
                    assert!(
                        said.contains(&format!("  {name} is bolt/x here: ")),
                        "{said}"
                    );
                    assert!(write(name, tip.as_str()).is_empty(), "{name} stays");
                    // The packed value stays when the other name goes.
                    let gone = write(name, ZERO);
                    assert_eq!(gone.len(), usize::from(!packed), "{name}, packed {packed}");
                }
            }
            assert!(write("refs/heads/Bolt/new", head.as_str()).is_empty());
            assert!(write("refs/tags/Bolt/X", head.as_str()).is_empty());
            let itself = write("refs/heads/bolt/x", head.as_str());
            assert_eq!(itself.len(), 1);
            assert_eq!(itself[0].spelled, None);
        })
    }

    /// A deletion by another spelling takes the loose ref alone, so it is a
    /// move to the packed value where there is one, and otherwise a deletion
    /// of the branch.
    #[test]
    fn a_deletion_by_another_spelling_is_judged_by_what_it_leaves() {
        crate::in_kit(|kit, _| {
            use sluice_core::{SubmitHead, SubmitRequest};
            let (f, tip, head) = protected();
            f.world.joins(Spelling::Letters);
            let common = Common::new(kit.state(), "protect-letters-delete");
            let delete = update(ZERO, ZERO, "refs/heads/Bolt/x");
            let refused = judging(&f, &common.0, &delete);
            assert_eq!(refused.len(), 1, "none needs it");
            assert_eq!(refused[0].branch, "bolt/x");
            assert_eq!((&refused[0].to, &refused[0].needing[..]), (&None, &[][..]));
            let request = SubmitRequest {
                head: SubmitHead::Worktree("unit/a".into()),
                branch: "bolt/x".into(),
                after: Vec::new(),
                priority: 0,
                subject: None,
                trace: None,
                drive: None,
            };
            let id = f.sluice().submit(&request).unwrap().unwrap().id;
            let refused = judging(&f, &common.0, &delete);
            assert_eq!(refused.len(), 1);
            assert_eq!(refused[0].branch, "bolt/x");
            assert_eq!(
                (&refused[0].to, &refused[0].needing[..]),
                (&None, &[id][..])
            );

            let packed = |at: &Rev| {
                let line = format!("{at} refs/heads/bolt/x\n");
                std::fs::write(common.0.join("packed-refs"), line).unwrap();
            };
            packed(&head);
            let refused = judging(&f, &common.0, &delete);
            assert_eq!(refused.len(), 1);
            assert_eq!(refused[0].to.as_ref(), Some(&head));
            packed(&tip);
            assert!(judging(&f, &common.0, &delete).is_empty());
        })
    }

    /// A branch that is kept under other letters than its policy's is the one
    /// that the policy names: by a table of its whole name, and by a pattern.
    #[test]
    fn a_branch_kept_in_other_letters_is_the_one_that_its_policy_names() {
        crate::in_kit(|kit, _| {
            let f = sluice_fakes::Fakes::new();
            let policy = "[branches.main]\n[branches.\"bolt/*\"]\n";
            let tip = f.world.init("Main", &[(".config/sluice.toml", policy)]);
            f.world.set_branch("BOLT/New", &tip);
            f.world.set_branch("Unit/a", &tip);
            let head = f.world.work(&tip, &[("a.txt", Some("a"))]);
            let common = Common::new(kit.state(), "protect-letters-policy");
            let write = |name: &str| {
                let refused = judging(&f, &common.0, &update(ZERO, head.as_str(), name));
                let said = refused.into_iter().map(|r| (r.branch, r.rule));
                said.collect::<Vec<_>>()
            };
            assert!(write("refs/heads/Main").is_empty(), "exact");
            f.world.joins(Spelling::Letters);
            for name in ["refs/heads/Main", "refs/heads/main", "refs/heads/MAIN"] {
                assert_eq!(write(name), [("main".into(), GuardedBy::Name)], "{name}");
            }
            let bolt = [("bolt/New".to_string(), GuardedBy::Pattern)];
            assert_eq!(write("refs/heads/BOLT/New"), bolt);
            assert!(write("refs/heads/unit/A").is_empty());
        })
    }

    /// The two forms in which Unicode writes a letter are one name on macOS,
    /// where a large letter may be another, and two where names are exact.
    #[test]
    fn a_name_in_another_form_of_unicode_is_judged_as_the_branch_it_is_there() {
        crate::in_kit(|kit, _| {
            let (f, tip, head) = protected();
            f.world.set_branch("bolt/caf\u{e9}", &tip);
            let common = Common::new(kit.state(), "protect-forms");
            let write = |name: &str| {
                let refused = judging(&f, &common.0, &update(ZERO, head.as_str(), name));
                refused.into_iter().map(|r| r.branch).collect::<Vec<_>>()
            };
            let (form, large) = ("refs/heads/bolt/cafe\u{301}", "refs/heads/bolt/CAFE\u{301}");
            for (spelling, of_form, of_large) in [
                (Spelling::Exact, 0, 0),
                (Spelling::Forms, 1, 0),
                (Spelling::Letters, 1, 1),
            ] {
                f.world.joins(spelling);
                let as_kept = ["bolt/caf\u{e9}".to_string()];
                assert_eq!(write(form), as_kept[..of_form], "{spelling:?}");
                assert_eq!(write(large), as_kept[..of_large], "{spelling:?}");
            }
        })
    }

    /// Over a repository's own files, on whatever file system the test runs:
    /// another name is judged as the branch exactly where the host reads the
    /// branch's file by it, and a packed branch as a loose one. What git's
    /// `core.ignorecase` says changes nothing.
    #[test]
    fn a_repositorys_own_file_system_says_which_names_are_one() {
        crate::in_kit(|kit, _| {
            use crate::profiles::local_refs::LocalRefs;
            let repo = crate::scratch_repo::ScratchRepo::new(kit.state(), "protect-files");
            let policy = (
                ".config/sluice.toml",
                "[branches.main]\n[branches.\"caf\u{e9}\"]\n",
            );
            let tip = repo.commit(&[], &[policy]);
            let head = repo.commit(&[&tip], &[policy, ("a", "1\n")]);
            repo.set_ref("refs/heads/main", &tip);
            repo.set_ref("refs/heads/caf\u{e9}", &tip);
            let common = repo.git_dir();
            let joined = |name: &str| common.join(name).exists();
            let names = [
                ("refs/heads/Main", "main"),
                ("refs/Heads/main", "main"),
                ("refs/heads/cafe\u{301}", "caf\u{e9}"),
            ]
            .map(|(name, branch)| (name, branch, joined(name)));
            let f = sluice_fakes::Fakes::new();
            let refused = |name: &str| {
                let refs = LocalRefs::open(repo.path()).unwrap();
                let seams = sluice_core::Seams {
                    branch: &refs,
                    ..f.seams()
                };
                let s = Sluice::new(seams, &sluice_core::SystemClock).guarding();
                let at = common.to_string_lossy().into_owned();
                let text = update(ZERO, head.as_str(), name);
                let refused = judge(&s, &|| Ok(at.clone()), &text).unwrap();
                refused.into_iter().map(|r| r.branch).collect::<Vec<_>>()
            };
            let judged = |what: &str| {
                assert_eq!(refused("refs/heads/main"), ["main"], "{what}");
                for (name, branch, joined) in &names {
                    let expected: &[&str] = if *joined { &[branch] } else { &[] };
                    assert_eq!(refused(name), expected, "{name}, {what}");
                }
            };
            judged("loose");
            for says in ["true", "false"] {
                repo.config(&format!("[core]\n\tignorecase = {says}\n"));
                judged(says);
            }
            std::fs::write(
                common.join("packed-refs"),
                format!("{tip} refs/heads/caf\u{e9}\n{tip} refs/heads/main\n"),
            )
            .unwrap();
            for name in ["main", "caf\u{e9}"] {
                std::fs::remove_file(common.join("refs/heads").join(name)).unwrap();
            }
            judged("packed");
        })
    }

    /// `a-branchs-gate-is-read-from-its-current-revision`: a branch whose
    /// own revision's policy does not name it is not protected, whatever
    /// another branch's policy says.
    #[test]
    fn the_branchs_own_revision_decides() {
        crate::in_kit(|kit, _| {
            let (f, tip, _) = protected();
            let bare = f.world.work(&tip, &[(".config/sluice.toml", None)]);
            f.world.set_branch("bolt/z", &bare);
            let common = Common::new(kit.state(), "protect-own");
            let text = update(bare.as_str(), tip.as_str(), "refs/heads/bolt/z");
            assert!(judging(&f, &common.0, &text).is_empty());
        })
    }

    /// `the-protection-refuses-a-deletion-of-a-branch-in-the-hosts-own-files`:
    /// a deletion of a branch in the host's own files is refused, saying who
    /// deletes it and how, and naming each submission that still needs it;
    /// git's own packing, which
    /// writes the branch into `packed-refs` at its value and prunes its
    /// loose file, passes all the same, and one beside a lock on
    /// `packed-refs`, as every other deletion takes, does not.
    #[test]
    fn a_branch_in_the_hosts_own_files_is_not_deleted_but_git_may_pack_it() {
        crate::in_kit(|kit, _| {
            use sluice_core::{Requester, SubmitHead, SubmitRequest};
            let (f, tip, _) = protected();
            let s = f.sluice();
            let id = s
                .submit(&SubmitRequest {
                    head: SubmitHead::Worktree("unit/a".into()),
                    branch: "bolt/x".into(),
                    after: Vec::new(),
                    priority: 0,
                    subject: None,
                    trace: None,
                    drive: None,
                })
                .unwrap()
                .expect("accepted")
                .id;
            let common = Common::new(kit.state(), "protect-delete");
            let delete = update(tip.as_str(), ZERO, "refs/heads/bolt/x");
            let refused = judging(&f, &common.0, &delete);
            assert_eq!(refused.len(), 1);
            assert_eq!(
                (refused[0].to.as_ref(), &refused[0].needing[..]),
                (None, &[id][..])
            );
            let said = refusal(&refused[0], "git branch -D bolt/x");
            assert!(
                said.contains(&format!(
                    "`git branch -D bolt/x` would delete it at {}; it still holds #{id}: \
                     withdraw or land them first",
                    tip.short()
                )),
                "{said}"
            );

            std::fs::write(
                common.0.join("packed-refs"),
                format!("# pack-refs with: peeled fully-peeled sorted\n{tip} refs/heads/bolt/x\n"),
            )
            .unwrap();
            assert!(judging(&f, &common.0, &delete).is_empty(), "git's packing");
            std::fs::write(common.0.join("packed-refs.lock"), "").unwrap();
            assert_eq!(judging(&f, &common.0, &delete).len(), 1);
            std::fs::remove_file(common.0.join("packed-refs.lock")).unwrap();
            std::fs::remove_file(common.0.join("packed-refs")).unwrap();

            s.withdraw(id, &Requester::Operator).unwrap().unwrap();
            s.step("bolt/x").unwrap();
            let refused = judging(&f, &common.0, &delete);
            assert_eq!(refused.len(), 1);
            assert!(refused[0].needing.is_empty() && !refused[0].copy);
            assert_eq!(
                refusal(&refused[0], "git branch -D bolt/x"),
                format!(
                    "error: bolt/x is protected by sluice; submit the change to sluice instead\n\
                     \x20 `git branch -D bolt/x` would delete it at {}\n\
                     \x20 sluice alone deletes bolt/x, once its work has landed into another \
                     branch: `sluice branch delete bolt/x --into <branch>`\n\
                     \x20 the worktree may hold the attempted change: git merge --abort or git reset --hard",
                    tip.short()
                )
            );
        })
    }

    /// `the-protection-refuses-a-deletion-of-a-branch-in-the-hosts-own-files`:
    /// this host's copy of a branch on a remote may go once no submission
    /// needs it, and its refusal until then names no deletion of sluice's.
    #[test]
    fn a_copy_that_no_submission_needs_may_go() {
        crate::in_kit(|kit, _| {
            use sluice_core::{Requester, SubmitHead, SubmitRequest};
            let (f, tip, _) = protected();
            f.world.on_remote("bolt/x");
            f.world.set_copy("bolt/x", Some(&tip));
            let common = Common::new(kit.state(), "protect-delete-copy");
            let delete = update(tip.as_str(), ZERO, "refs/heads/bolt/x");
            assert!(judging(&f, &common.0, &delete).is_empty());
            let s = f.sluice();
            let request = SubmitRequest {
                head: SubmitHead::Worktree("unit/a".into()),
                branch: "bolt/x".into(),
                after: Vec::new(),
                priority: 0,
                subject: None,
                trace: None,
                drive: None,
            };
            let id = s.submit(&request).unwrap().expect("accepted").id;
            let refused = judging(&f, &common.0, &delete);
            assert_eq!(refused.len(), 1);
            assert!(refused[0].copy);
            assert_eq!(refused[0].needing, [id]);
            let said = refusal(&refused[0], "git branch -D bolt/x");
            assert!(!said.contains("sluice branch delete"), "{said}");
            s.withdraw(id, &Requester::Operator).unwrap().unwrap();
            s.step("bolt/x").unwrap();
            assert!(judging(&f, &common.0, &delete).is_empty());
        })
    }

    /// A rename is a deletion of the one name and a making of the other: it
    /// passes for a branch that sluice does not land on, as one that a tool
    /// moves aside or tidies away, and is refused for one that it does.
    #[test]
    fn a_branch_that_sluice_does_not_land_on_is_deleted_and_renamed() {
        crate::in_kit(|kit, _| {
            let (f, tip, head) = protected();
            f.world.set_branch("fix/a", &head);
            let common = Common::new(kit.state(), "protect-rename");
            let delete = |at: &Rev, name: &str| update(at.as_str(), ZERO, name);
            let make = |at: &Rev, name: &str| update(ZERO, at.as_str(), name);
            for text in [
                delete(&head, "refs/heads/fix/a"),
                make(&head, "refs/heads/fix/a-2"),
            ] {
                assert!(judging(&f, &common.0, &text).is_empty(), "{text}");
            }
            let refused = judging(&f, &common.0, &delete(&tip, "refs/heads/bolt/x"));
            assert_eq!(refused.len(), 1);
            assert_eq!(
                (refused[0].branch.as_str(), &refused[0].to),
                ("bolt/x", &None)
            );
        })
    }

    /// `the-protection-refuses-a-change-of-a-guarded-refs-value`: on a
    /// branch kept on a remote, a write is judged by this host's own copy:
    /// one that leaves the copy where it stands passes, one that moves it
    /// is refused, told that sluice levels the copy itself.
    #[test]
    fn a_copy_is_judged_by_its_own_value() {
        crate::in_kit(|kit, _| {
            let (f, tip, head) = protected();
            f.world.on_remote("bolt/x");
            let moved = f.world.work(&tip, &[("b.txt", Some("b"))]);
            f.world.set_branch("bolt/x", &moved);
            f.world.set_copy("bolt/x", Some(&tip));
            let common = Common::new(kit.state(), "protect-copy");
            let stays = update(tip.as_str(), tip.as_str(), "refs/heads/bolt/x");
            assert!(judging(&f, &common.0, &stays).is_empty());
            let refused = judging(
                &f,
                &common.0,
                &update(tip.as_str(), head.as_str(), "refs/heads/bolt/x"),
            );
            assert_eq!(refused.len(), 1);
            assert!(refused[0].copy);
            assert_eq!(refused[0].from, tip);
            let by = format!("git reset -q --hard {head}");
            assert_eq!(
                refusal(&refused[0], &by),
                format!(
                    "error: bolt/x is protected by sluice; submit the change to sluice instead\n\
                     \x20 `{by}` would move it from {} to {}\n\
                     \x20 sluice levels this host's bolt/x to each landing itself\n\
                     \x20 the worktree may hold the attempted change: git merge --abort or git reset --hard",
                    tip.short(),
                    head.short()
                )
            );
        })
    }

    /// `the-protection-passes-what-it-cannot-read-said-once`: a policy
    /// field and table the protection does not know change nothing it
    /// guards: the move is refused.
    #[test]
    fn a_policy_field_the_protection_does_not_know_changes_nothing_it_guards() {
        crate::in_kit(|kit, _| {
            let f = sluice_fakes::Fakes::new();
            let tip = f.world.init(
                "bolt/x",
                &[(
                    ".config/sluice.toml",
                    "[branches.\"bolt/*\"]\nlater = true\nrequire = [\"#gate\"]\n\n[later]\nx = 1\n",
                )],
            );
            let head = f.world.work(&tip, &[("a.txt", Some("a"))]);
            let common = Common::new(kit.state(), "protect-later");
            let refused = judging(
                &f,
                &common.0,
                &update(tip.as_str(), head.as_str(), "refs/heads/bolt/x"),
            );
            assert_eq!(refused.len(), 1);
        })
    }

    /// `the-protection-passes-what-it-cannot-read-said-once`: a transaction
    /// the protection cannot read for a reason of its own, two branches
    /// whose policy cannot be parsed, is one error, which the hook lets
    /// through with one warning saying why.
    #[test]
    fn a_transaction_the_protection_cannot_read_is_let_through_said_once() {
        crate::in_kit(|kit, _| {
            let (f, tip, head) = protected();
            let broken = f.world.work(
                &tip,
                &[(
                    ".config/sluice.toml",
                    Some("[branches.\"bolt/*\"\nnot toml"),
                )],
            );
            f.world.set_branch("bolt/p", &broken);
            f.world.set_branch("bolt/q", &broken);
            let common = Common::new(kit.state(), "protect-unread")
                .0
                .to_string_lossy()
                .into_owned();
            let text = [
                update(broken.as_str(), head.as_str(), "refs/heads/bolt/p"),
                update(broken.as_str(), head.as_str(), "refs/heads/bolt/q"),
            ]
            .concat();
            let e = judge(&f.sluice().guarding(), &|| Ok(common.clone()), &text)
                .err()
                .expect("unread");
            let said = unread(&e);
            assert!(
                said.starts_with("warning: sluice's branch protection let this through unread: "),
                "{said}"
            );
            assert!(!said.contains("protected by sluice"), "{said}");
        })
    }

    /// `a-refused-write-is-logged-once-per-cause-and-counted-in-the-live-records`:
    /// `sluice host`'s judgment of a transaction says each refusal and
    /// records it for the branch, with the ref, both revisions, what wrote and
    /// the kind of the rule that refused it, and the host that judged it, and refuses; one that moves no protected branch is let go with nothing
    /// said or recorded; one it cannot read is let go, said once, and refused where
    /// it came by a sandboxed run's door, recorded in neither case.
    #[test]
    fn a_refusal_is_said_and_recorded_in_the_branchs_log() {
        crate::in_kit(|kit, _| {
            let (f, tip, head) = protected();
            f.world.be_host("deneb");
            let common = Common::new(kit.state(), "protect-judged");
            let repository = common.0.to_string_lossy().into_owned();
            let s = f
                .sluice()
                .as_peer(sluice_core::Peer {
                    name: "deneb".into(),
                    ..sluice_core::Peer::default()
                })
                .guarding();
            let judged = |text: &str, by: &str| {
                let asker = Asker {
                    hook: None,
                    sandboxed: true,
                };
                crate::telemetry::capturing(|| {
                    judged_in(&s, &|| Ok(repository.clone()), text, by, asker)
                })
            };
            let protected_lines = || {
                let snap = sluice_seams::State::read(&f.state, "bolt/x").unwrap();
                sluice_core::line::Line::read_log(&snap)
                    .unwrap()
                    .into_iter()
                    .filter_map(|l| match l.event {
                        sluice_core::records::Event::Protected {
                            reference,
                            from,
                            to,
                            by,
                            host,
                        } => Some((reference, from, to, by, host)),
                        _ => None,
                    })
                    .collect::<Vec<_>>()
            };

            let by = format!("git update-ref refs/heads/bolt/x {head}");
            let move_it = update(tip.as_str(), head.as_str(), "refs/heads/bolt/x");
            let (code, said) = judged(&move_it, &by);
            assert_eq!(code, 1);
            assert_eq!(said.len(), 1, "{said:?}");
            assert!(
                said[0].contains(&format!(
                    "`{by}` would move it from {} to {}",
                    tip.short(),
                    head.short()
                )),
                "{said:?}"
            );
            assert_eq!(
                protected_lines(),
                [(
                    "refs/heads/bolt/x".into(),
                    tip.clone(),
                    Some(head.clone()),
                    "a program that had ended in a sandboxed run, under a [branches] pattern"
                        .to_string(),
                    Some("deneb".to_string())
                )]
            );

            let (code, said) = judged(
                &update(ZERO, head.as_str(), "refs/heads/unit/s"),
                "git commit",
            );
            assert_eq!((code, said.len()), (0, 0), "{said:?}");
            assert_eq!(protected_lines().len(), 1);

            let broken = f.world.work(
                &tip,
                &[(
                    ".config/sluice.toml",
                    Some("[branches.\"bolt/*\"\nnot toml"),
                )],
            );
            f.world.set_branch("bolt/p", &broken);
            let move_it = update(broken.as_str(), head.as_str(), "refs/heads/bolt/p");
            let (code, said) = judged(&move_it, "git branch -f bolt/p");
            assert_eq!((code, said.len()), (1, 1), "{said:?}");
            assert!(
                said[0].starts_with("error: sluice's host process cannot judge this write"),
                "{said:?}"
            );
            // It names the policy that did not read.
            assert!(said[0].contains(".config/sluice.toml"), "{said:?}");
            let (code, said) = crate::telemetry::capturing(|| {
                let person = Asker::default();
                judged_in(&s, &|| Ok(repository.clone()), &move_it, "git", person)
            });
            assert_eq!((code, said.len()), (0, 1), "{said:?}");
            assert!(said[0]
                .starts_with("warning: sluice's branch protection let this through unread: "));
            assert_eq!(protected_lines().len(), 1);
        })
    }

    /// A transaction that the host process has no descriptor to read is refused,
    /// in words that say why, whichever part of its reading ends so and whoever
    /// asks; any other that it cannot read passes, but at a sandboxed run's door.
    #[test]
    fn a_transaction_with_no_descriptor_to_read_it_is_refused() {
        for (errno, sandboxed, code) in [
            (libc::EMFILE, false, 1),
            (libc::ENFILE, false, 1),
            (libc::EACCES, false, 0),
            (libc::EMFILE, true, 1),
            (libc::EACCES, true, 1),
        ] {
            let why = || {
                anyhow::Error::from(std::io::Error::from_raw_os_error(errno))
                    .context("reading the repository")
            };
            let (said, exit) = unjudged(&why(), sandboxed);
            assert_eq!(exit, code, "{said}");
            let want = match (errno, sandboxed) {
                (libc::EACCES, true) => refused_unread(&why()),
                (libc::EACCES, false) => unread(&why()),
                _ => NO_DESCRIPTOR.to_string(),
            };
            assert_eq!(said, want);
            // In the judgment itself, as it looks for git's own packing.
            let (f, tip, _) = protected();
            let s = f.sluice().guarding();
            let delete = update(tip.as_str(), ZERO, "refs/heads/bolt/x");
            let asker = Asker {
                hook: None,
                sandboxed,
            };
            let (exit, told) = crate::telemetry::capturing(|| {
                judged_in(&s, &|| Err(why()), &delete, "git", asker)
            });
            assert_eq!((exit, &told[..]), (code, &[said][..]));
        }
    }

    /// A refused write is recorded with the commits this host finds and with
    /// nothing else that was asked for: an object name that it does not hold,
    /// a word that is none, and a ref that is no branch here each stand as the
    /// same zeros, and a branch that the write would point to as the commit it
    /// stands at. No record holds what was asked for or the command. The asker
    /// alone is told both, as they gave them, and all of them are one cause.
    #[test]
    fn a_record_holds_no_word_of_the_one_that_asks() {
        crate::in_kit(|kit, _| {
            let (f, tip, head) = protected();
            f.world.set_branch("unit/a", &head);
            let common = Common::new(kit.state(), "protect-words");
            let repository = common.0.to_string_lossy().into_owned();
            let s = f.sluice().guarding();
            let zeros = unheld(&tip);
            let made_up = "deadbeef".repeat(5);
            let by = "git update-ref --message run-the-other";
            for (new, to, asked) in [
                (head.as_str(), &head, None),
                (made_up.as_str(), &zeros, Some(made_up.as_str())),
                ("run-this-next", &zeros, Some("run-this-next")),
                ("ref:refs/heads/unit/a", &head, Some("unit/a")),
                ("ref:refs/heads/run-this", &zeros, Some("run-this")),
                ("ref:refs/tags/run-this", &zeros, Some("run-this")),
            ] {
                let text = update(tip.as_str(), new, "refs/heads/bolt/x");
                let (code, said) = crate::telemetry::capturing(|| {
                    judged_in(&s, &|| Ok(repository.clone()), &text, by, Asker::default())
                });
                assert_eq!(code, 1, "{new}");
                let causes = f.sluice().status("bolt/x").unwrap().refused_writes;
                assert_eq!(causes.len(), 1, "{new}: {causes:?}");
                assert_eq!(causes[0].to.as_ref(), Some(to), "{new}");
                assert_eq!(causes[0].from, tip, "{new}");
                assert_eq!(
                    causes[0].command, "a program that had ended, under a [branches] pattern",
                    "{new}"
                );
                let told = match *to == zeros {
                    true => format!("{new}, which this host does not hold\n"),
                    false => format!("{}\n", head.short()),
                };
                let told = format!("`{by}` would move it from {} to {told}", tip.short());
                assert!(said[0].contains(&told), "{said:?}");
                let snap = sluice_seams::State::read(&f.state, "bolt/x").unwrap();
                let kept = format!(
                    "{causes:?} {:?}",
                    sluice_core::line::Line::read_log(&snap).unwrap()
                );
                assert!(!kept.contains("run-the-other"), "{kept}");
                assert!(asked.is_none_or(|asked| !kept.contains(asked)), "{kept}");
            }
        })
    }

    /// The policy that guards a branch is its own tip's, which whoever made
    /// the branch wrote: a refusal by it is recorded by the kind of its table,
    /// and no record holds the table's text. A branch whose name is longer
    /// than a record holds is refused too, and has no record; a name that git
    /// allows no branch is judged as none.
    #[test]
    fn a_record_holds_no_text_that_the_branchs_maker_chose() {
        crate::in_kit(|kit, _| {
            let (f, tip, head) = protected();
            let common = Common::new(kit.state(), "protect-chosen");
            let repository = common.0.to_string_lossy().into_owned();
            let s = f.sluice().guarding();
            let judged = |branch: &str, from: &Rev| {
                let text = update(
                    from.as_str(),
                    head.as_str(),
                    &format!("refs/heads/{branch}"),
                );
                crate::telemetry::capturing(|| {
                    judged_in(
                        &s,
                        &|| Ok(repository.clone()),
                        &text,
                        "git",
                        Asker::default(),
                    )
                })
            };
            let theirs = f.world.work(
                &tip,
                &[(
                    ".config/sluice.toml",
                    Some("[branches.\"made/*un-this-next\"]\nrequire = [\"#gate\"]\n"),
                )],
            );
            let made = "made/run-this-next";
            f.world.set_branch(made, &theirs);
            assert_eq!(judged(made, &theirs).0, 1);
            let causes = f.sluice().status(made).unwrap().refused_writes;
            assert_eq!(causes.len(), 1, "{causes:?}");
            assert_eq!(
                causes[0].command,
                "a program that had ended, under a [branches] pattern"
            );
            assert_eq!(causes[0].reference, format!("refs/heads/{made}"));
            let snap = sluice_seams::State::read(&f.state, made).unwrap();
            let log = format!("{:?}", sluice_core::line::Line::read_log(&snap).unwrap());
            assert!(!format!("{causes:?} {log}").contains("*un-this"), "{log}");

            for (bytes, recorded) in [(LONGEST_NAME, 1), (LONGEST_NAME + 1, 0)] {
                let long = format!("bolt/{}", "n".repeat(bytes - "bolt/".len()));
                f.world.set_branch(&long, &tip);
                let (code, said) = judged(&long, &tip);
                assert_eq!(code, 1, "{bytes}");
                assert!(said[0].contains("is protected by sluice"), "{said:?}");
                let causes = f.sluice().status(&long).unwrap().refused_writes;
                assert_eq!(causes.len(), recorded, "{bytes}");
            }

            for (name, allowed) in [
                ("bolt/x", true),
                ("made/run-this-next", true),
                ("bolt/a\u{1b}[2J", false),
                ("bolt/a\tb", false),
                ("bolt/a..b", false),
                ("bolt/x.lock", false),
                ("", false),
            ] {
                assert_eq!(is_a_name(name), allowed, "{name:?}");
            }
        })
    }

    /// What wrote is named by the kernel's name of its program, and only as
    /// git or as no git: another program's own name is said nowhere.
    #[test]
    fn a_writer_is_named_in_sluices_words() {
        for name in ["git", "git-receive-pack", ".git-wrapped"] {
            assert_eq!(named(Some(name)), Writer::Git, "{name}");
        }
        for name in ["gitlike", "run-this", "digit"] {
            assert_eq!(named(Some(name)), Writer::Other, "{name}");
        }
        assert_eq!(named(None), Writer::Unnamed);
        assert_eq!(writer(None), Writer::Unnamed);
        assert_eq!(writer(Some(i32::MAX)), Writer::Unnamed);
        assert_eq!(
            [
                told(Writer::Git, false, GuardedBy::Name),
                told(Writer::Git, true, GuardedBy::Pattern),
                told(Writer::Other, false, GuardedBy::Name),
                told(Writer::Unnamed, false, GuardedBy::Name),
            ],
            [
                "git, under a [branches] table that names the branch",
                "git in a sandboxed run, under a [branches] pattern",
                "a program that is not git, under a [branches] table that names the branch",
                "a program that had ended, under a [branches] table that names the branch",
            ]
        );
    }

    /// Removing sluice's hook puts back the hook it chained; with no hook
    /// it removes nothing, and a hook that is not sluice's it leaves,
    /// saying so.
    #[test]
    fn removing_sluices_hook_puts_back_the_one_it_chained() {
        crate::in_kit(|kit, _| {
            let dir = hooks(kit.state(), "remove");
            assert!(!remove_at(&dir).unwrap(), "no hook");
            let theirs = "#!/bin/sh\n# the person's\n";
            std::fs::write(dir.join(HOOK), theirs).unwrap();
            let e = format!("{:#}", remove_at(&dir).unwrap_err());
            assert!(e.ends_with("is not sluice's hook"), "{e}");
            install_at(&dir, Path::new("/opt/sluice")).unwrap();
            assert!(remove_at(&dir).unwrap());
            assert_eq!(std::fs::read_to_string(dir.join(HOOK)).unwrap(), theirs);
            assert!(!dir.join(CHAINED).exists());
        })
    }

    /// A hooks folder inside a worktree, as `core.hooksPath` names it, is
    /// one git tracks: sluice says it will not write it, and what to add
    /// to that hook by hand.
    #[test]
    fn a_tracked_hooks_folder_says_what_to_add_by_hand() {
        assert_eq!(
            tracked(
                Path::new("/w/app/.githooks"),
                Path::new("/w/app"),
                Path::new("/opt/sluice")
            )
            .to_string(),
            "core.hooksPath is /w/app/.githooks, inside the worktree /w/app: sluice will not \
             write a tracked hook; add `/opt/sluice hook reference-transaction \"$1\"` to that \
             hook yourself"
        );
    }

    /// The hook reads the whole transaction git hands it before it leaves,
    /// in every state, whether git asks for a decision or not, one larger
    /// than a pipe holds among them, so whatever writes it to the hook, the
    /// shim's `printf` among them, never meets a closed pipe. Only
    /// `prepared` asks; a hook sluice runs none of passes; bytes that are no
    /// text are refused where git asks, and read to their end all the same.
    #[test]
    fn the_hook_reads_its_whole_transaction_before_it_leaves() {
        let zero = "0".repeat(40);
        let one = "1".repeat(40);
        let transaction: String = (0..4096)
            .map(|n| format!("{zero} {one} refs/heads/bolt/n{n}\n"))
            .collect();
        assert!(transaction.len() > 256 * 1024);
        for (name, state, code) in [
            ("reference-transaction", "preparing", 0),
            ("reference-transaction", "committed", 0),
            ("reference-transaction", "aborted", 0),
            ("reference-transaction", "prepared", 7),
            ("post-checkout", "prepared", 0),
        ] {
            let mut input = std::io::Cursor::new(transaction.as_bytes());
            let asked = std::cell::Cell::new(false);
            let exit = hook(name, state, &mut input, |lines| {
                assert_eq!(lines, transaction);
                asked.set(true);
                7
            });
            assert_eq!(exit, code, "{name} {state}");
            assert_eq!(
                input.position() as usize,
                transaction.len(),
                "{name} {state}"
            );
            assert_eq!(asked.get(), code == 7, "{name} {state}");
        }
        let mut bytes = transaction.clone().into_bytes();
        bytes[10] = 0xff;
        let mut input = std::io::Cursor::new(&bytes[..]);
        let exit = hook("reference-transaction", "prepared", &mut input, |_| {
            unreachable!("asked")
        });
        assert_eq!(exit, 1);
        assert_eq!(input.position() as usize, bytes.len());
    }

    /// `the-git-hook-asks-sluice-host`: the hook's request names the
    /// transaction, the folder git ran it in, git's `GIT_DIR` where it set
    /// one, and git's command line.
    #[test]
    fn the_hooks_request_names_its_transaction_folder_and_command() {
        let asked = |git_dir: Option<&str>| {
            transaction(
                "/w/feat".into(),
                git_dir.map(Into::into),
                "git update-ref refs/heads/feature/y 1".into(),
                "0 1 refs/heads/feature/y\n".into(),
            )
        };
        let request =
            |git_dir: Option<&str>| crate::host_process::protocol::Request::ReferenceTransaction {
                folder: "/w/feat".into(),
                git_dir: git_dir.map(Into::into),
                by: "git update-ref refs/heads/feature/y 1".into(),
                lines: "0 1 refs/heads/feature/y\n".into(),
            };
        assert_eq!(asked(Some("absent.git")), request(Some("absent.git")));
        assert_eq!(asked(Some("")), request(None));
        assert_eq!(asked(None), request(None));
    }

    /// `the-git-hook-asks-sluice-host`: the hook says what `sluice host`
    /// answers, its output and its errors, and exits with its code.
    #[test]
    fn the_hook_says_what_sluice_host_answers() {
        let answer = Output {
            stdout: String::new(),
            stderr: vec!["error: refused by the host".into()],
            code: 1,
            pass: None,
        };
        let request = transaction("/w".into(), None, "git branch y".into(), String::new());
        let (sent, asked) = std::sync::mpsc::channel();
        let given = answer.clone();
        let said = asked_within(
            request.clone(),
            move |r| {
                sent.send(r).unwrap();
                Ok(given)
            },
            ASK_FOR,
        );
        assert_eq!(said, answer);
        assert_eq!(asked.recv().unwrap(), request);
    }

    /// `the-git-hook-asks-sluice-host`: where `sluice host` does not answer
    /// within the hook's wait, or cannot be reached, the write is refused,
    /// saying that sluice's host process did not answer and naming
    /// `sluice protect --remove`.
    #[test]
    fn a_hook_whose_sluice_host_does_not_answer_refuses() {
        let request = transaction("/w".into(), None, "git branch y".into(), String::new());
        let (held, holding) = std::sync::mpsc::channel::<()>();
        let said = asked_within(
            request.clone(),
            move |_| {
                let _ = holding.recv();
                anyhow::bail!("the test let go")
            },
            Duration::ZERO,
        );
        drop(held);
        assert_eq!(said.code, 1);
        assert_eq!(said.stderr, [no_answer(None)]);
        assert!(
            said.stderr[0].starts_with(
                "error: sluice's host process did not answer within 10 seconds, so sluice's \
                 branch protection refuses this write\n"
            ),
            "{said:?}"
        );
        assert!(said.stderr[0].ends_with(
            "`sluice protect --remove` takes sluice's branch protection out of this repository"
        ));

        let said = asked_within(request, |_| anyhow::bail!("no socket"), ASK_FOR);
        assert_eq!(said.code, 1);
        assert!(
            said.stderr[0].starts_with(
                "error: sluice's host process did not answer, so sluice's branch protection \
                 refuses this write: no socket\n"
            ),
            "{said:?}"
        );
    }
}
