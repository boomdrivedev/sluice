//! The push of the files that a run's checks made, with the run's signed
//! result beside them: one way on every machine, `sluice host` and a pool's
//! sign job (`a-run-takes-the-same-steps-on-every-machine@3b672e481dce`).
//!
//! ```text
//! <folder>/
//!   <key>.tar.gz         each file that the signed result names, by the key
//!                        of the check that made it
//!   signed-result.json   the signed result, in its stored form
//! ```
//!
//! The policy's `[cache] push` gets the folder, and is run once, after the
//! signing and before the run is recorded. This module names no registry:
//! it knows a folder and a command.

use std::collections::BTreeMap;
use std::fs;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{bail, Context, Result};
use sluice_core::records::{to_line, Made, ResultKind, ResultLine};
use sluice_seams::too_large::{result_too_large, ResultTooLarge};
use sluice_seams::{Ending, Outcome, Place, SignedRun};
use weir_resident::children::{Call, Halt};
use weir_resident::tasks::Tasks;

use crate::programs::Programs;
use crate::scrub::{Scrub, NOT_SHOWN};
use crate::signing::runs;
use crate::Locked as _;

/// The signed result in the folder that a push gets.
pub const SIGNED_RESULT: &str = "signed-result.json";

/// The most bytes that the files of one run may have to be pushed.
pub const MOST: u64 = 2 << 30;

/// How long the push of one run may take.
pub const WITHIN: Duration = Duration::from_secs(15 * 60);

/// The most characters kept of what a push that failed said.
const SAID_MOST: usize = 4_000;

/// Make `into`, a new folder, what the push of `signed` gets: each file that
/// it names, taken from `from` and held to the digest that it gives the file,
/// and the signed result itself, as [`SIGNED_RESULT`] in the form that each
/// host gives it ([`runs::stored`]). How many files it names. A file that is
/// not there, is no regular file or has another digest is refused by its
/// name, and more than `most` bytes of files before any is copied.
pub fn folder(from: &Path, signed: &SignedRun, into: &Path, most: u64) -> Result<usize> {
    let files = runs::files_of(signed)?;
    let named: Vec<PathBuf> = files.keys().map(|name| from.join(name)).collect();
    fits(&named, most)?;
    fs::create_dir_all(into).with_context(|| format!("making {}", into.display()))?;
    for (name, sha256) in &files {
        let copied = into.join(name);
        fs::copy(from.join(name), &copied).with_context(|| format!("copying {name}"))?;
        // Held to its digest in the folder that is pushed, so that what is
        // checked is what goes.
        let held = sha256_of(&copied)?;
        if held != *sha256 {
            bail!("{name} has the digest {held}, and the signed result names it as {sha256}");
        }
    }
    let result = into.join(SIGNED_RESULT);
    fs::write(&result, runs::stored(signed)?)
        .with_context(|| format!("writing {}", result.display()))?;
    Ok(files.len())
}

/// Refuse `files`, by name, where one is not there or is no regular file, and
/// all of them where they have more than `most` bytes. Only their sizes are
/// read.
pub fn fits(files: &[PathBuf], most: u64) -> Result<()> {
    let mut bytes = 0;
    for at in files {
        let name = at.file_name().unwrap_or_default().to_string_lossy();
        let held = fs::symlink_metadata(at)
            .with_context(|| format!("reading {name}, a file of the run"))?;
        if !held.is_file() {
            bail!("{name}, a file of the run, is no regular file");
        }
        bytes += held.len();
    }
    if bytes > most {
        bail!(
            "the run's files are {}, and a push takes at most {}",
            crate::words::size(bytes),
            crate::words::size(most)
        );
    }
    Ok(())
}

/// How a push ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pushed {
    Done,
    /// It exited with another status than 0, took longer than it may, or
    /// could not start, in its words.
    Failed(String),
    /// Its caller stopped it, so nothing is known of it.
    Stopped,
}

/// Run `command`, the policy's push, through `programs` once, `{folder}` in
/// it replaced with `folder`, in `checkout` and with its environment, for
/// `within` at most, or until `halt`.
pub fn push(
    programs: &Programs,
    command: &str,
    folder: &Path,
    checkout: &Place,
    within: Duration,
    halt: &Halt,
) -> Pushed {
    let mut shell = programs.command("/bin/sh");
    shell
        .arg("-c")
        .arg(command.replace("{folder}", &shell_word(folder)))
        .current_dir(&checkout.path)
        .envs(&checkout.env);
    ended(programs, command, shell, within, halt)
}

/// Refuses `command` where a shell would read more in it than words between
/// spaces: the push of a pool whose machine starts it with none.
pub fn no_shell(command: &str) -> Result<&str> {
    let plain = |c: char| c.is_ascii_alphanumeric() || " {}-_./:=@,+%".contains(c);
    if command.trim().is_empty()
        || command.starts_with(['-', '/', '.'])
        || !command.chars().all(plain)
    {
        bail!(
            "{command:?} is not a program of the image and its words, with no quote and no sign \
             of a shell"
        );
    }
    Ok(command)
}

/// Run `command`, a pool's own push that [`no_shell`] took, as [`push`]
/// does, but with no shell: its words are what stands between its spaces,
/// `{folder}` within a word is `folder`, and the program is the one on
/// `path`, the image's own `PATH`, whatever the checkout holds. It gets the
/// variables `own`, which the pool's machine fixes, beside this process's.
pub fn push_with_no_shell(
    programs: &Programs,
    command: &str,
    folder: &Path,
    checkout: &Path,
    path: &std::ffi::OsStr,
    own: &[(&str, &str)],
    halt: &Halt,
) -> Pushed {
    let folder = folder.display().to_string();
    let mut words = command.split_whitespace();
    let name = words.next().unwrap_or_default();
    let mut on_path = std::env::split_paths(path).filter(|p| p.is_absolute());
    let Some(program) = on_path.find_map(|p| Some(p.join(name)).filter(|p| p.is_file())) else {
        return Pushed::Failed(format!("{name} is no program on the PATH of this image"));
    };
    let mut started = programs.command(program);
    started
        .args(words.map(|word| word.replace("{folder}", &folder)))
        .envs(own.iter().copied())
        .current_dir(checkout);
    ended(programs, command, started, WITHIN, halt)
}

/// `started`, the push `command`, run to its end.
fn ended(
    programs: &Programs,
    command: &str,
    started: std::process::Command,
    within: Duration,
    halt: &Halt,
) -> Pushed {
    let call = Call::new("the push of the run's files", started, within);
    let ended = match programs.ended_unless(call, halt) {
        Ok(ended) => ended,
        Err(e) => return Pushed::Failed(format!("{command} could not start: {e}")),
    };
    if halt.halted() {
        return Pushed::Stopped;
    }
    let said = said(&ended.stderr, &ended.stdout);
    match (ended.status, ended.stopped) {
        (Some(status), None) if status.success() => Pushed::Done,
        (Some(status), None) => Pushed::Failed(format!("{command}, {status}: {said}")),
        (_, Some(_)) => {
            let took = match within.as_secs() {
                s if s >= 60 => format!("{} minutes", s / 60),
                s => format!("{s} seconds"),
            };
            Pushed::Failed(format!("{command} took longer than {took}: {said}"))
        }
        (None, None) => Pushed::Failed(format!("{command} ended with no exit: {said}")),
    }
}

/// What a push said on its error stream, or on its output where it said
/// nothing there: the end of it. It goes into the run's record and a pool
/// job's log, so it is cleaned of the secrets this computer holds before it
/// is cut (`no-tool-repeats-a-secret-or-a-private-name@05fee066a88b`).
fn said(errors: &[u8], output: &[u8]) -> String {
    said_by(errors, output, Scrub::here())
}

/// As [`said`], cleaned by `scrub`; none of it where that does not read.
fn said_by(errors: &[u8], output: &[u8], scrub: Result<Scrub>) -> String {
    let Ok(scrub) = scrub else {
        return NOT_SHOWN.into();
    };
    let errors = String::from_utf8_lossy(errors);
    let output = String::from_utf8_lossy(output);
    let said = match errors.trim() {
        "" => output.trim(),
        errors => errors,
    };
    let said = scrub.scrub(said);
    let past = said.chars().count().saturating_sub(SAID_MOST);
    match said.char_indices().nth(past).filter(|_| past > 0) {
        Some((at, _)) => format!("…{}", &said[at..]),
        None => said,
    }
}

/// `path` as one word of a shell's command.
fn shell_word(path: &Path) -> String {
    let path = path.display().to_string();
    let plain = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'.' | b'_' | b'-');
    match path.bytes().all(plain) {
        true => path,
        false => format!("'{}'", path.replace('\'', "'\\''")),
    }
}

/// The SHA-256 of the file at `path`, in hex, read a part at a time.
pub fn sha256_of(path: &Path) -> Result<String> {
    use sha2::{Digest, Sha256};
    let mut hash = Sha256::new();
    let mut bytes = vec![0u8; 64 * 1024];
    let mut file = fs::File::open(path).with_context(|| format!("reading {}", path.display()))?;
    loop {
        let n = file
            .read(&mut bytes)
            .with_context(|| format!("reading {}", path.display()))?;
        if n == 0 {
            break;
        }
        hash.update(&bytes[..n]);
    }
    Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// `files`, each a file that a runner names by its check's key and an ending,
/// by that key, each with its name and its digest, which `sha256` gives.
pub fn digests(
    files: &[PathBuf],
    sha256: impl Fn(&Path) -> Result<String>,
) -> Result<BTreeMap<String, BTreeMap<String, String>>> {
    let mut of: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    for at in files {
        let name = at.file_name().unwrap_or_default().to_string_lossy();
        let key = name.split('.').next().unwrap_or_default().to_string();
        let named = of.entry(key).or_default();
        named.insert(name.clone().into_owned(), sha256(at)?);
    }
    Ok(of)
}

/// The file in a run's folder that holds its signed results once its files
/// are pushed.
const PUSHED: &str = "pushed.json";

/// The signed results of the run whose folder is `run`, where its files are
/// pushed.
pub fn pushed(run: &Path) -> Result<Option<Vec<SignedRun>>> {
    let at = run.join(PUSHED);
    match fs::read(&at) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map(Some)
            .with_context(|| format!("reading {}", at.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e).with_context(|| format!("reading {}", at.display())),
    }
}

/// The end of one run of `sluice host` whose files are pushed. A host that
/// stops before [`PUSHED`] is written finds none, and does it all again.
pub struct End {
    /// The run's folder.
    pub run: PathBuf,
    /// What this end writes meanwhile, and removes once it is done.
    pub into: PathBuf,
    /// Where the files are taken to.
    pub files: PathBuf,
    /// What the push gets.
    pub folder: PathBuf,
    pub branch: String,
    /// The results to sign, none of which names a file yet.
    pub lines: Vec<ResultLine>,
    /// The policy's push, as written.
    pub push: String,
    /// The checkout of the branch's current revision.
    pub checkout: Place,
}

impl End {
    /// Take the files by `take`, sign the results by `sign`, each with its
    /// files named, push, and keep what was signed in the run's folder. How
    /// it failed, `None` where it is done or `halt` stopped it.
    pub fn work(
        mut self,
        programs: &Programs,
        take: &dyn Fn(&Halt) -> Result<()>,
        sign: &dyn Fn(&str, &[u8]) -> Result<Vec<SignedRun>>,
        halt: &Halt,
    ) -> Option<At> {
        let failed = |e: anyhow::Error| match result_too_large(&e) {
            Some(large) => At::TooLarge(large.0.clone()),
            None => At::Failed(format!("{e:#}")),
        };
        let done = self.signed(take, sign, halt).and_then(|signed| {
            let first = signed.first().context("nothing of the run was signed")?;
            folder(&self.files, first, &self.folder, MOST)?;
            Ok(signed)
        });
        let signed = match done {
            _ if halt.halted() => return None,
            Ok(signed) => signed,
            Err(e) => return Some(failed(e)),
        };
        let (folder, checkout) = (&self.folder, &self.checkout);
        match push(programs, &self.push, folder, checkout, WITHIN, halt) {
            Pushed::Done => {}
            Pushed::Stopped => return None,
            Pushed::Failed(words) => return Some(At::Failed(words)),
        }
        // The files are in the push's own registry; a folder that stays is
        // removed with the run's.
        let _ = fs::remove_dir_all(&self.into);
        self.keep(&signed).err().map(failed)
    }

    /// The signed results, the first of which names each file taken.
    fn signed(
        &mut self,
        take: &dyn Fn(&Halt) -> Result<()>,
        sign: &dyn Fn(&str, &[u8]) -> Result<Vec<SignedRun>>,
        halt: &Halt,
    ) -> Result<Vec<SignedRun>> {
        take(halt)?;
        let taken = fs::read_dir(&self.files)
            .and_then(|all| {
                all.map(|e| Ok(e?.path()))
                    .collect::<std::io::Result<Vec<_>>>()
            })
            .with_context(|| format!("reading {}", self.files.display()))?;
        let mut digests = digests(&taken, sha256_of)?;
        let ran = |l: &&mut ResultLine| l.kind == ResultKind::Ran && l.outcome == Outcome::Pass;
        for line in self.lines.iter_mut().filter(ran) {
            line.made = digests.remove(&line.hash).map(|files| Made {
                files,
                ..Made::default()
            });
        }
        let lines: Vec<u8> = self.lines.iter().flat_map(to_line).collect();
        sign(&self.branch, &lines)
    }

    /// Write [`PUSHED`], whole or not at all.
    fn keep(&self, signed: &[SignedRun]) -> Result<()> {
        let at = self.run.join(PUSHED);
        let new = self.run.join("pushed.json.new");
        fs::write(&new, serde_json::to_vec(signed)?)
            .and_then(|()| fs::rename(&new, &at))
            .with_context(|| format!("writing {}", at.display()))
    }
}

/// How far the end of a run is, by what this process knows of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum At {
    Going,
    /// It failed, in its words.
    Failed(String),
    /// A result of it is larger than a record holds.
    TooLarge(String),
}

impl At {
    pub fn ending(self) -> Result<Ending> {
        match self {
            At::Going => Ok(Ending::Going),
            At::Failed(words) => Ok(Ending::Failed(words)),
            At::TooLarge(words) => Err(ResultTooLarge(words).into()),
        }
    }
}

/// The work of one run's end.
pub type Work = Box<dyn FnOnce(&Halt) + Send>;

/// What does the work of runs' ends.
pub trait Workers: Send + Sync {
    /// Do `work`, the end of the run whose folder is `run`.
    fn start(&self, run: &Path, work: Work);
}

/// The caller does the work itself, where no host process goes on beside it.
struct Caller;

impl Workers for Caller {
    fn start(&self, _: &Path, work: Work) {
        work(&Halt::default());
    }
}

type Table = Arc<Mutex<BTreeMap<PathBuf, At>>>;

/// The ends of runs that go or failed, by the run's folder.
pub struct Ends {
    workers: Arc<dyn Workers>,
    table: Table,
}

impl Default for Ends {
    fn default() -> Ends {
        Ends::by(Arc::new(Caller))
    }
}

impl Ends {
    pub fn by(workers: Arc<dyn Workers>) -> Ends {
        Ends {
            workers,
            table: Table::default(),
        }
    }

    /// How far the end of the run whose folder is `run` is; none where none
    /// goes and none failed.
    pub fn at(&self, run: &Path) -> Option<At> {
        self.table.locked().get(run).cloned()
    }

    /// Start `work`, the end of the run whose folder is `run`. What it gives
    /// is kept, and where it gives none, or panics, no end goes.
    pub fn start(&self, run: &Path, work: impl FnOnce(&Halt) -> Option<At> + Send + 'static) {
        let mut table = self.table.locked();
        table.retain(|run, at| *at == At::Going || run.exists());
        table.insert(run.to_path_buf(), At::Going);
        drop(table);
        let ended = Ended {
            table: self.table.clone(),
            run: run.to_path_buf(),
            at: None,
        };
        let work = move |halt: &Halt| {
            // The whole of it, so that a panic in the work drops it too.
            let mut ended = ended;
            ended.at = work(halt);
        };
        self.workers.start(run, Box::new(work));
    }
}

/// Writes how an end went once its work is dropped, however that ended.
struct Ended {
    table: Table,
    run: PathBuf,
    at: Option<At>,
}

impl Drop for Ended {
    fn drop(&mut self) {
        let mut table = self.table.locked();
        match self.at.take() {
            Some(at) => table.insert(self.run.clone(), at),
            None => table.remove(&self.run),
        };
    }
}

/// The workers of `sluice host`: each end is a call of its own on the
/// runtime's pool for blocking work, so no round waits for one
/// (`a-call-that-can-wait-never-holds-a-queue`), and the run's scheduler is
/// told as it ends.
pub struct EdgeWorkers {
    resident: Tasks,
    /// Stopped where the host process leaves its image, and made again where
    /// it stays.
    scope: Mutex<Tasks>,
    told: Arc<dyn Fn(&Path) + Send + Sync>,
}

impl EdgeWorkers {
    pub fn new(resident: &Tasks, told: Arc<dyn Fn(&Path) + Send + Sync>) -> EdgeWorkers {
        EdgeWorkers {
            resident: resident.clone(),
            scope: Mutex::new(resident.scope()),
            told,
        }
    }

    /// Stops each end that goes, within `within`.
    pub async fn leave(&self, within: Duration) {
        let scope = self.scope.locked().clone();
        let _ = scope.stop(within).await;
    }

    /// The host process goes on in its image: ends start again.
    pub fn stay(&self) {
        *self.scope.locked() = self.resident.scope();
    }
}

impl Workers for EdgeWorkers {
    fn start(&self, run: &Path, work: Work) {
        let scope = self.scope.locked().clone();
        let (calls, told, run) = (scope.clone(), self.told.clone(), run.to_path_buf());
        scope.spawn(move |_| async move {
            if let Err(panicked) = calls.core_caught(move |halt| work(halt)).await {
                tracing::error!("the end of {} panicked: {panicked}", run.display());
            }
            told(&run);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::signing::statement;

    /// A signed result that names `files`, of one check that ran and passed.
    fn signed(files: &[(&str, &str)]) -> SignedRun {
        let mut run = statement::tests::run();
        run.results.truncate(1);
        let result = &mut run.results[0];
        result.key = "aa11".into();
        result.replayed = false;
        result.outcome = sluice_seams::Outcome::Pass;
        result.files = files
            .iter()
            .map(|(name, text)| {
                (
                    name.to_string(),
                    crate::signing::sha256_hex(text.as_bytes()),
                )
            })
            .collect();
        let statement = statement::Statement::of(&run).unwrap();
        let mut envelope = statement.envelope().unwrap();
        envelope.sign_with("box", "", b"sig");
        runs::signed_runs(envelope).remove(0)
    }

    fn at(dir: &Path) -> Place {
        Place {
            name: "p/push".into(),
            path: dir.to_path_buf(),
            tmp: dir.to_path_buf(),
            env: [("OF".to_string(), "the checkout".to_string())].into(),
        }
    }

    /// What a push that failed said holds no secret the host gives its runs,
    /// one that the cut falls inside among them, and none of it is given
    /// where the host's settings do not read.
    #[test]
    fn a_failed_pushs_words_hold_no_secret() {
        let made = "made-up-by-this-test";
        let scrub = || {
            let given = [("CACHE_PASSWORD".to_string(), made.to_string())];
            Ok(Scrub::with(std::iter::empty(), given.into_iter()))
        };
        let refused = format!("refused {made}\n");
        let clean = "refused [redacted]";
        assert_eq!(said_by(refused.as_bytes(), b"", scrub()), clean);
        assert_eq!(said_by(b"", refused.as_bytes(), scrub()), clean);
        let long = format!("{made}{}", "x".repeat(SAID_MOST - 5));
        let said = said_by(long.as_bytes(), b"", scrub());
        assert!(!said.contains("test"), "{said}");
        let unread = said_by(refused.as_bytes(), b"", Err(anyhow::anyhow!("unread")));
        assert_eq!(unread, NOT_SHOWN);
    }

    /// satisfies: `a-run-takes-the-same-steps-on-every-machine@3b672e481dce`:
    /// a push gets one folder of the files that the signed result names, each
    /// with the digest that it gives, and the signed result in its stored
    /// form. It is run once, in the checkout. A file with another digest, a
    /// link and more bytes than a push takes are refused with nothing run,
    /// and the last before a byte is copied. A command that exits with
    /// another status or takes too long has failed, in its words.
    #[test]
    fn a_run_push_writes_the_files_and_the_signed_result() {
        crate::in_kit(|kit, _| {
            let programs = Programs::of_command().unwrap();
            let dir = kit.state().join("run push");
            let from = dir.join("files");
            fs::create_dir_all(&from).unwrap();
            fs::write(from.join("aa11.tar.gz"), "one").unwrap();
            fs::write(from.join("bb22.tar.gz"), "of no result").unwrap();
            let run = signed(&[("aa11.tar.gz", "one")]);

            let into = dir.join("it's pushed");
            assert_eq!(folder(&from, &run, &into, 3).unwrap(), 1);
            let mut held: Vec<_> = fs::read_dir(&into)
                .unwrap()
                .map(|e| e.unwrap().file_name().into_string().unwrap())
                .collect();
            held.sort();
            assert_eq!(held, ["aa11.tar.gz", SIGNED_RESULT]);
            assert_eq!(
                fs::read(into.join(SIGNED_RESULT)).unwrap(),
                runs::stored(&run).unwrap()
            );

            let run_push = |command: &str, within| {
                let halt = Halt::default();
                push(&programs, command, &into, &at(&dir), within, &halt)
            };
            let minute = Duration::from_secs(60);
            let command = "cat {folder}/aa11.tar.gz >> ran && echo \" for $OF\" >> ran";
            assert_eq!(run_push(command, minute), Pushed::Done);
            let ran = fs::read_to_string(dir.join("ran")).unwrap();
            assert_eq!(ran, "one for the checkout\n", "once, in the checkout");
            let failed = |pushed| match pushed {
                Pushed::Failed(words) => words,
                other => panic!("{other:?}"),
            };
            let words = failed(run_push(
                "echo 'quota exceeded' >&2; exit 1 #{folder}",
                minute,
            ));
            assert!(words.contains("exit status: 1: quota exceeded"), "{words}");
            let words = failed(run_push("sleep 60 #{folder}", Duration::from_millis(50)));
            assert!(words.contains("took longer than"), "{words}");

            let refused = |run: &SignedRun, most| {
                let into = dir.join("refused");
                let words = format!("{:#}", folder(&from, run, &into, most).unwrap_err());
                (words, into.exists())
            };
            let (words, made) = refused(&run, 2);
            assert!(words.contains("at most"), "{words}");
            assert!(!made, "nothing is copied of files past the bound");
            let (words, _) = refused(&signed(&[("aa11.tar.gz", "another")]), 3);
            assert!(words.contains("aa11.tar.gz has the digest"), "{words}");
            std::os::unix::fs::symlink("/etc/hosts", from.join("aa11.link")).unwrap();
            let (words, _) = refused(&signed(&[("aa11.link", "x")]), 1 << 20);
            assert!(words.contains("no regular file"), "{words}");
        })
    }

    /// A pool's own push starts with no shell: each word is one argument, the
    /// folder within its word, and the program is the image's, though the
    /// checkout holds one of its name. A command that a shell would read more
    /// in is refused.
    #[test]
    fn the_sign_build_runs_the_pools_push_command_alone() {
        use std::os::unix::fs::PermissionsExt as _;
        crate::in_kit(|kit, _| {
            let programs = Programs::of_command().unwrap();
            let dir = kit.state().join("pool push");
            let (bin, checkout) = (dir.join("bin"), dir.join("checkout"));
            let program = |dir: &Path, says: &str| {
                fs::create_dir_all(dir).unwrap();
                let at = dir.join("timber");
                let text =
                    format!("#!/bin/sh\nfor w in \"$@\"; do echo \"{says} $w\"; done >> ran\necho \"to $POOL_REGISTRY\" >> ran\n");
                fs::write(&at, text).unwrap();
                fs::set_permissions(&at, fs::Permissions::from_mode(0o755)).unwrap();
            };
            program(&bin, "the image's");
            program(&checkout, "the checkout's");
            let path = std::env::join_paths([Path::new("."), &bin, &checkout]).unwrap();
            let run = |command: &str| {
                let halt = Halt::default();
                let folder = Path::new("/tmp/my run;$(touch y)");
                let own = [("POOL_REGISTRY", "registry.example.com/acme")];
                push_with_no_shell(&programs, command, folder, &checkout, &path, &own, &halt)
            };
            let command = no_shell("timber push --from={folder} x").unwrap();
            assert_eq!(run(command), Pushed::Done);
            assert_eq!(
                fs::read_to_string(checkout.join("ran")).unwrap(),
                "the image's push\nthe image's --from=/tmp/my run;$(touch y)\nthe image's x\n\
                 to registry.example.com/acme\n"
            );
            assert!(!checkout.join("y").exists());
            let Pushed::Failed(words) = run("absent push {folder}") else {
                panic!("no program of that name is there");
            };
            assert!(words.contains("absent is no program"), "{words}");

            for command in [
                "",
                "timber push '{folder}'",
                "timber push \"{folder}\"",
                "timber push {folder}; true",
                "timber push {folder} && true",
                "timber push {folder} > x",
                "timber push $HOME",
                "timber push `id`",
                "timber push *",
                "timber\npush",
                "./timber push {folder}",
                "/bin/timber push {folder}",
                "-timber push",
            ] {
                assert!(no_shell(command).is_err(), "{command}");
            }
        })
    }

    /// The folder of a run's files is one word of the push command, whatever
    /// its path holds.
    #[test]
    fn a_folder_is_one_word_of_the_push_command() {
        for (path, word) in [
            ("/tmp/run-1/files", "/tmp/run-1/files"),
            ("/tmp/my run/files", "'/tmp/my run/files'"),
            ("/tmp/it's/$(x)", "'/tmp/it'\\''s/$(x)'"),
        ] {
            assert_eq!(shell_word(Path::new(path)), word);
        }
    }
}
