//! The clients of a subscription to `sluice host`: a watch of one folder,
//! a watch of the folders on its input, and `sluice run`
//! (`reads-go-through-the-resident@69134e5825d7`).
//!
//! A client reads what `sluice host` sends and prints it. It reads no
//! record and builds no runtime: on the socket it reads lines on std's
//! `UnixStream`. Where `sluice host` passes only when asked, the client
//! asks a pass at each of its ticks. A watch is a read: it starts no
//! `sluice host`, and one that finds none answering at its start says so
//! and fails (`a-read-of-sluice-changes-nothing`). A watch whose
//! `sluice host` ended reaches one again at its next tick where one
//! answers, said once, and keeps the last document that it got meanwhile;
//! `sluice run` and a wait start one where none answers.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::time::Duration;

use anyhow::Result;
use sluice_core::Clock;

use crate::host_process::client::{NoLine, NoneRuns};
use crate::host_process::protocol::{Added, FollowKind, SubscriptionLine};
use crate::host_process::{Here, HostProcess, Subscription};
use crate::overview::{no_sluice, untimed};
use crate::{telemetry, Pause, INTERRUPTED, STOPPED};

/// How long a client waits for a line before it looks at its own state
/// again: a watch's tick.
const LINE_WAIT: Duration = Duration::from_millis(100);

/// A subscription that is reached again at a tick after it ended.
struct Reached<'a> {
    process: &'a dyn HostProcess,
    here: Option<&'a Here<'a, 'a>>,
    folders: Vec<Added>,
    open: Option<Box<dyn Subscription + 'a>>,
    /// Whether the host process's absence was said since the subscription
    /// was last open: said once, not at each tick.
    said: bool,
    /// Why the subscription was let go, where the host process gave no line
    /// within the client's bound: it hangs, and what follows it ends.
    hangs: Option<anyhow::Error>,
}

impl<'a> Reached<'a> {
    fn new(
        process: &'a dyn HostProcess,
        here: Option<&'a Here<'a, 'a>>,
        folders: Vec<Added>,
    ) -> Reached<'a> {
        Reached {
            process,
            here,
            folders,
            open: None,
            said: false,
            hangs: None,
        }
    }

    /// The subscription, opened now where a host process answers; where
    /// none runs, why, which ends a watch at its start
    /// (`a-read-of-sluice-changes-nothing`). A host process that could not
    /// be reached for another reason is said, and asked again at the next
    /// tick.
    fn opened(&mut self) -> Result<()> {
        if self.open.is_some() {
            return Ok(());
        }
        match self.process.subscribe(self.here, self.folders.clone()) {
            Ok(s) => self.open = Some(s),
            Err(e) if e.downcast_ref::<NoneRuns>().is_some() => return Err(e),
            Err(e) => {
                self.said = true;
                telemetry::warn(&format!(
                    "sluice: warning: sluice's host process could not be reached; tried again at each tick: {e:#}"
                ));
            }
        }
        Ok(())
    }

    /// The subscription, opened again where it ended; `None` where the
    /// host process could not be reached, said on stderr once until it is
    /// open again.
    fn open(&mut self) -> Option<&mut Box<dyn Subscription + 'a>> {
        if self.open.is_none() {
            match self.process.subscribe(self.here, self.folders.clone()) {
                Ok(s) => {
                    self.open = Some(s);
                    self.said = false;
                }
                Err(e) if !self.said => {
                    self.said = true;
                    telemetry::warn(&format!(
                        "sluice: warning: sluice's host process could not be reached; tried again at each tick: {e:#}"
                    ));
                }
                Err(_) => {}
            }
        }
        self.open.as_mut()
    }

    /// Whether the host process passes only when asked, as its subscription
    /// said, else as this command's own setting says.
    fn asked_only(&self) -> bool {
        self.open
            .as_ref()
            .map_or_else(crate::host_process::asked_only, |s| s.asked_only())
    }

    /// Fails where the host process hangs: it gave no line within the
    /// client's bound for one since this was last asked.
    fn answers(&mut self) -> Result<()> {
        self.hangs.take().map_or(Ok(()), Err)
    }

    /// Each line that came, waiting `wait` for the first; the subscription
    /// let go where the host process ended under it, or hangs
    /// ([`Reached::answers`]).
    fn lines(&mut self, wait: Duration) -> Vec<SubscriptionLine> {
        let mut lines = Vec::new();
        let Some(open) = self.open() else {
            return lines;
        };
        let mut wait = wait;
        loop {
            match open.next(wait) {
                Ok(Some(line)) => lines.push(line),
                Ok(None) => break,
                Err(e) => {
                    self.open = None;
                    if e.is::<NoLine>() {
                        self.hangs = Some(e);
                    }
                    break;
                }
            }
            wait = Duration::from_millis(1);
        }
        lines
    }

    /// Ask a pass of `repository` where the host process passes only when
    /// asked.
    fn ask_pass(&mut self, repository: Option<&Path>, clock: &dyn Clock) {
        let (true, Some(repository)) = (self.asked_only(), repository) else {
            return;
        };
        // Asked only of a host process that answers on an open
        // subscription, so no ask starts one
        // (`a-read-of-sluice-changes-nothing`).
        if self.open.is_none() {
            return;
        }
        if let Err(e) = self.process.pass_of(self.here, repository, clock) {
            telemetry::warn(&format!("sluice: warning: {e:#}"));
        }
    }
}

/// `sluice overview --json --watch` of `folder`: the overview
/// at the start and at each change in a part other than its time, one
/// line each, as `sluice host` sends it. It ends where the repository has
/// no sluice, after that overview, with 0; where the repository is gone,
/// with that failure; and when stopped, with 130.
pub fn watch<'a>(
    process: &'a dyn HostProcess,
    here: Option<&'a Here<'a, 'a>>,
    folder: PathBuf,
    clock: &dyn Clock,
    pause: &dyn Pause,
    out: &mut dyn Write,
) -> Result<i32> {
    let mut sub = Reached::new(
        process,
        here,
        vec![Added {
            folder,
            kind: FollowKind::Watch,
        }],
    );
    // A watch starts no host process: one that answers none at its start
    // fails, saying so (`a-read-of-sluice-changes-nothing`).
    sub.opened()?;
    let mut last: Option<serde_json::Value> = None;
    // A pass is asked of the folder: `sluice host` resolves it.
    let asked = sub.folders[0].folder.clone();
    loop {
        sub.ask_pass(Some(&asked), clock);
        for line in sub.lines(LINE_WAIT) {
            let SubscriptionLine::Document(d) = line else {
                continue;
            };
            let doc = d.overview;
            // A repository gone ends the watch as a failing overview ends,
            // with the words `sluice host` said.
            if doc["gone"] == true {
                let words = doc["error"]["message"].as_str().unwrap_or("gone");
                anyhow::bail!("{words}");
            }
            let now = untimed(&doc);
            if last.as_ref() != Some(&now) {
                writeln!(out, "{}", crate::json::line(&doc))?;
                out.flush()?;
                last = Some(now);
            }
            if no_sluice(&doc) {
                return Ok(0);
            }
        }
        sub.answers()?;
        if INTERRUPTED.load(Ordering::SeqCst) || !pause.pause() {
            return Ok(STOPPED);
        }
    }
}

/// One line of `sluice overview --json --watch --stdin`'s input: `add
/// <folder>` or `remove <folder>`, a relative folder read from `cwd`;
/// `None` for a line that is neither.
fn input_line(line: &str, cwd: &Path) -> Option<crate::host_process::protocol::SubscriptionAsk> {
    use crate::host_process::protocol::SubscriptionAsk;
    let (word, rest) = line.trim().split_once(' ')?;
    match word {
        "add" => Some(SubscriptionAsk::Add {
            add: cwd.join(rest.trim()),
            kind: None,
        }),
        "remove" => Some(SubscriptionAsk::Remove {
            remove: cwd.join(rest.trim()),
        }),
        "worktree" => Some(SubscriptionAsk::Worktree {
            worktree: cwd.join(rest.trim()),
        }),
        "forecast" => {
            let (branch, folder) = rest.trim().split_once(' ')?;
            Some(SubscriptionAsk::Forecast {
                forecast: cwd.join(folder.trim()),
                branch: branch.to_string(),
            })
        }
        _ => None,
    }
}

/// `sluice overview --json --watch --stdin`: one subscription,
/// whose folders the lines of standard input add and remove, each
/// document printed as one line with `folder` in it. The main thread reads
/// the socket; the input thread reads standard input and writes each line
/// on a second handle of the stream. At the end of its input, where no
/// folder stays, the input thread marks that the input ended and shuts the
/// stream down, and the command exits 0; where folders stay, the watch
/// goes on. Where the socket's read ends with no such mark, `sluice host`
/// ended, and the command fails (exit 3).
pub fn watch_input(cwd: &Path, out: &mut dyn Write) -> Result<i32> {
    use std::io::BufRead;
    use std::sync::atomic::AtomicBool;
    use std::sync::Arc;
    // A watch is a read: it reaches only a `sluice host` that answers,
    // through a way that makes no folder, and starts none
    // (`a-read-of-sluice-changes-nothing`).
    let Some(client) = crate::host_process::client::Client::found()? else {
        return Err(NoneRuns(crate::host_process::client::none_runs_here()).into());
    };
    let sub = client.subscribe(Vec::new())?;
    let asked_only = sub.named.asked_only;
    let mut writer = sub.stream()?;
    let ended = Arc::new(AtomicBool::new(false));
    let input_ended = ended.clone();
    let cwd = cwd.to_path_buf();
    // The input thread ends with the process: a signal ends both.
    std::thread::spawn(move || {
        let lines = std::io::stdin().lock().lines().map_while(Result::ok);
        let send = |ask: &crate::host_process::protocol::SubscriptionAsk| {
            crate::host_process::protocol::send(&mut writer, ask).is_ok()
        };
        if fed(lines, &cwd, send) {
            input_ended.store(true, Ordering::SeqCst);
            let _ = writer.shutdown(std::net::Shutdown::Both);
        }
    });
    printed(
        &mut Subscribed {
            client: &client,
            sub,
        },
        asked_only,
        &ended,
        out,
    )
}

/// The lines of a watch's input, each `add`, `remove`, `forecast` or `worktree` given
/// to `send` as its ask, a relative folder read from `cwd`; any other
/// line passed over. Whether the input ended with no folder staying, so
/// the watch's stream is to be shut down: `false` where a folder stays,
/// and where `send` failed, which ends the reading.
fn fed(
    lines: impl Iterator<Item = String>,
    cwd: &Path,
    mut send: impl FnMut(&crate::host_process::protocol::SubscriptionAsk) -> bool,
) -> bool {
    use crate::host_process::protocol::SubscriptionAsk;
    let mut folders = std::collections::BTreeSet::new();
    for line in lines {
        let Some(ask) = input_line(&line, cwd) else {
            continue;
        };
        match &ask {
            SubscriptionAsk::Add { add: folder, .. }
            | SubscriptionAsk::Worktree { worktree: folder }
            | SubscriptionAsk::State { state: folder, .. } => {
                folders.insert(folder.clone());
            }
            SubscriptionAsk::Remove { remove } => {
                folders.remove(remove);
            }
            SubscriptionAsk::Forecast { .. } => {}
        }
        if !send(&ask) {
            return false;
        }
    }
    folders.is_empty()
}

/// Where a watch of the folders on its input reads its lines: the
/// subscription's next line, and a pass asked of a repository.
trait Lines {
    /// The next line, waiting up to `wait`: `None` where none came.
    fn line(&mut self, wait: Duration) -> Result<Option<SubscriptionLine>>;

    /// A pass of `repository` asked of `sluice host`, its answer unread.
    fn pass(&self, repository: &Path);
}

/// The subscription of `sluice host` that `client` reaches.
struct Subscribed<'a> {
    client: &'a crate::host_process::client::Client,
    sub: crate::host_process::client::Connection,
}

impl Lines for Subscribed<'_> {
    fn line(&mut self, wait: Duration) -> Result<Option<SubscriptionLine>> {
        self.sub.line(Some(wait))
    }

    fn pass(&self, repository: &Path) {
        let _ = self.client.pass(repository, None);
    }
}

/// Each line `lines` gives printed as one line of JSON: a document with
/// its `folder`, a forecast with its `folder` and `branch`. Where passes
/// are taken only when asked, `asked_only`, a pass of each repository a
/// document named at each tick. Stopped by Ctrl-C at a tick, exit
/// 130. Where the lines end, exit 0 where `ended` marks that the input
/// ended; otherwise `sluice host` ended, and the watch fails, as it does
/// where `sluice host` hangs.
fn printed(
    lines: &mut dyn Lines,
    asked_only: bool,
    ended: &std::sync::atomic::AtomicBool,
    out: &mut dyn Write,
) -> Result<i32> {
    let mut repositories = std::collections::BTreeSet::new();
    loop {
        match lines.line(Duration::from_secs(1)) {
            Ok(Some(SubscriptionLine::Document(d))) => {
                if let Some(r) = d.overview["repository"].as_str() {
                    repositories.insert(PathBuf::from(r));
                }
                let mut line = serde_json::json!({ "folder": d.folder });
                if let (Some(line), Some(doc)) = (line.as_object_mut(), d.overview.as_object()) {
                    line.extend(doc.clone());
                }
                writeln!(out, "{}", crate::json::line(&line))?;
                out.flush()?;
            }
            Ok(Some(SubscriptionLine::Forecast(f))) => {
                let line = serde_json::json!({
                    "folder": f.folder,
                    "branch": f.branch,
                    "forecast": f.forecast,
                });
                writeln!(out, "{}", crate::json::line(&line))?;
                out.flush()?;
            }
            // A followed worktree's line, as `sluice host` sends it.
            Ok(Some(SubscriptionLine::Worktree(w))) => {
                let line = serde_json::json!({ "worktree": w });
                writeln!(out, "{}", crate::json::line(&line))?;
                out.flush()?;
            }
            Ok(Some(_)) => {}
            Ok(None) => {
                if INTERRUPTED.load(Ordering::SeqCst) {
                    return Ok(STOPPED);
                }
                // Where passes are taken only when asked, a pass of each
                // repository at each tick.
                if asked_only {
                    for r in &repositories {
                        lines.pass(r);
                    }
                }
            }
            Err(e) => {
                if ended.load(Ordering::SeqCst) && !e.is::<NoLine>() {
                    return Ok(0);
                }
                anyhow::bail!("sluice's host process did not answer: {e:#}");
            }
        }
    }
}

/// `sluice run`'s part in following `sluice host`: a subscription of its
/// folder as `run`, each pass's report as it comes, and a pass asked at a
/// tick that brought none, so each of its rounds is a pass; where
/// `sluice host` passes only when asked, a pass asked at each of its ticks,
/// whose report is the pass's.
pub struct Runner<'a> {
    reached: Reached<'a>,
    folder: PathBuf,
    tick: Duration,
    waiting: std::collections::VecDeque<crate::host_process::pass::Report>,
    /// Whether the last pass found nothing in play, so no pass comes at a
    /// tick of the host process's own.
    idle: bool,
}

impl<'a> Runner<'a> {
    pub fn new(
        process: &'a dyn HostProcess,
        here: Option<&'a Here<'a, 'a>>,
        folder: PathBuf,
        tick: Duration,
    ) -> Runner<'a> {
        let folders = vec![Added {
            folder: folder.clone(),
            kind: FollowKind::Run,
        }];
        Runner {
            reached: Reached::new(process, here, folders),
            folder,
            tick,
            waiting: Default::default(),
            idle: true,
        }
    }

    /// The next pass's report, waiting up to a tick for one; `None` where
    /// none came, or the host process could not be reached.
    pub fn next(&mut self, clock: &dyn Clock) -> Option<crate::host_process::pass::Report> {
        self.reached.open()?;
        if self.reached.asked_only() {
            // The passes the subscription reports are those it asked.
            self.reached.lines(Duration::from_millis(1));
            return match self
                .reached
                .process
                .pass_of(self.reached.here, &self.folder, clock)
            {
                Ok(r) => Some(r),
                Err(e) => {
                    telemetry::warn(&format!("sluice: warning: {e:#}"));
                    None
                }
            };
        }
        if self.waiting.is_empty() {
            for line in self.reached.lines(self.tick) {
                if let SubscriptionLine::Pass(p) = line {
                    self.waiting.push_back(p.report);
                }
            }
        }
        // A repository with nothing in play has no pass at a tick of its
        // own: a tick with no pass asks one, so each round is a pass. The
        // pass comes as each pass does, on the subscription.
        if self.waiting.is_empty() && self.idle && self.reached.open.is_some() {
            if let Err(e) = self
                .reached
                .process
                .pass_of(self.reached.here, &self.folder, clock)
            {
                telemetry::warn(&format!("sluice: warning: {e:#}"));
            }
            for line in self.reached.lines(self.tick) {
                if let SubscriptionLine::Pass(p) = line {
                    self.waiting.push_back(p.report);
                }
            }
        }
        // Its rounds go on: the host process is reached again at the next.
        if let Err(e) = self.reached.answers() {
            telemetry::warn(&format!("sluice: warning: {e:#}"));
        }
        let report = self.waiting.pop_front();
        if let Some(r) = &report {
            self.idle = !r.in_play;
        }
        report
    }

    /// Whether the host process passes only when asked.
    pub fn asked_only(&self) -> bool {
        self.reached.asked_only()
    }
}

/// A wait's part in following `sluice host`: a subscription of its folder
/// as `wait`, from whose documents it reads its submission, its
/// combination and its branch's hold, and whose pass reports say what each
/// pass released and where a round failed; where `sluice host` passes only
/// when asked, a pass asked at each of its ticks.
pub struct Waiter<'a> {
    reached: Reached<'a>,
    folder: PathBuf,
    document: Option<serde_json::Value>,
    /// The reports that came and no look or tick has handed on yet, so no
    /// report a wait got is lost.
    reports: Vec<crate::host_process::pass::Report>,
    /// The highest number of a pass whose report came.
    seen: u64,
    /// Whether `sluice host` held it as a follower before the wait's
    /// submission was made, so every pass that its submission starts
    /// reports to it ([`Waiter::served`]).
    served: bool,
}

impl<'a> Waiter<'a> {
    pub fn new(
        process: &'a dyn HostProcess,
        here: Option<&'a Here<'a, 'a>>,
        folder: PathBuf,
    ) -> Waiter<'a> {
        let folders = vec![Added {
            folder: folder.clone(),
            kind: FollowKind::Wait,
        }];
        Waiter {
            reached: Reached::new(process, here, folders),
            folder,
            document: None,
            reports: Vec::new(),
            seen: 0,
            served: false,
        }
    }

    /// Fails where `sluice host` hangs, in the words that say it gave no
    /// line within the client's bound: a wait bounds its wait for each line,
    /// never the whole.
    pub fn answers(&mut self) -> Result<()> {
        self.reached.answers()
    }

    /// The last document that `sluice host` sent; `None` before the first.
    pub fn document(&self) -> Option<&serde_json::Value> {
        self.document.as_ref()
    }

    /// Open the subscription and wait up to `wait` for its first document,
    /// which `sluice host` sends once it holds the follower: from then on,
    /// each pass it begins reports to this wait. A waiting submit opens it
    /// so before it submits, so the pass that its submission starts, and
    /// what that pass released, is never one that began before the wait
    /// followed. The reports of passes before the submit are
    /// no wait's: they are passed over. No pass is asked.
    pub fn served(&mut self, wait: Duration) {
        let until = std::time::Instant::now() + wait;
        while self.document.is_none() && std::time::Instant::now() < until {
            if INTERRUPTED.load(Ordering::SeqCst) || self.reached.open().is_none() {
                return;
            }
            self.take_lines(LINE_WAIT);
        }
        self.served = self.document.is_some();
        self.reports.clear();
    }

    /// The reports that came since the last look or tick, once the report
    /// of pass `pass` came, waiting up to `wait` for it where `sluice host`
    /// held this wait before its submission; otherwise as they stand, with
    /// no wait, since a follower that came during a pass gets no report of
    /// it.
    pub fn through(&mut self, pass: u64, wait: Duration) -> Vec<crate::host_process::pass::Report> {
        let until = std::time::Instant::now() + wait;
        if self.reached.open.is_some() {
            self.take_lines(Duration::from_millis(1));
        }
        while self.served && self.seen < pass && std::time::Instant::now() < until {
            if INTERRUPTED.load(Ordering::SeqCst) || self.reached.open.is_none() {
                break;
            }
            self.take_lines(LINE_WAIT);
        }
        std::mem::take(&mut self.reports)
    }

    /// Where the subscription is open, each report that came on it since
    /// the last look or tick; it opens none. A waiting submit, whose
    /// subscription opened before it submitted, says them before its
    /// first step, which may end the wait.
    pub fn came(&mut self) -> Vec<crate::host_process::pass::Report> {
        if self.reached.open.is_some() {
            self.take_lines(Duration::from_millis(1));
        }
        std::mem::take(&mut self.reports)
    }

    /// The document `sluice host` sends as the subscription opens, where it
    /// holds one, and each report that came before it, which the wait says
    /// before the document can end it: no pass is asked.
    pub fn look(&mut self) -> Vec<crate::host_process::pass::Report> {
        if self.reached.open().is_some() {
            self.take_lines(Duration::from_millis(1));
        }
        std::mem::take(&mut self.reports)
    }

    /// One tick: a pass asked first where passes are taken only when
    /// asked; the newest document, and the reports of the passes since the
    /// last tick.
    pub fn tick(&mut self, clock: &dyn Clock) -> Vec<crate::host_process::pass::Report> {
        self.take(clock, Duration::from_millis(1))
    }

    /// Its first tick: as [`Waiter::tick`], waiting up to `wait` for the
    /// first document where none came yet.
    pub fn first(
        &mut self,
        clock: &dyn Clock,
        wait: Duration,
    ) -> Vec<crate::host_process::pass::Report> {
        let until = std::time::Instant::now() + wait;
        let mut reports = self.take(clock, LINE_WAIT);
        while self.document.is_none() && std::time::Instant::now() < until {
            if INTERRUPTED.load(Ordering::SeqCst) || self.reached.open.is_none() {
                break;
            }
            self.take_lines(LINE_WAIT);
            reports.append(&mut self.reports);
        }
        reports
    }

    /// The reports since the last tick: where passes are taken only when
    /// asked, the pass it asks, whose report the subscription gives again;
    /// otherwise each that the subscription gave, the ones a look kept
    /// first.
    fn take(
        &mut self,
        clock: &dyn Clock,
        wait: Duration,
    ) -> Vec<crate::host_process::pass::Report> {
        if self.reached.open().is_none() {
            return std::mem::take(&mut self.reports);
        }
        if self.reached.asked_only() {
            let mut reports = Vec::new();
            match self
                .reached
                .process
                .pass_of(self.reached.here, &self.folder, clock)
            {
                Ok(r) => reports.push(r),
                Err(e) => telemetry::warn(&format!("sluice: warning: {e:#}")),
            }
            // The passes the subscription reports are those it asked.
            self.take_lines(wait);
            self.reports.clear();
            return reports;
        }
        self.take_lines(wait);
        std::mem::take(&mut self.reports)
    }

    /// Each line that came within `wait`: the newest document kept, and
    /// each report kept for the next tick.
    fn take_lines(&mut self, wait: Duration) {
        for line in self.reached.lines(wait) {
            match line {
                SubscriptionLine::Document(d) => self.document = Some(d.overview),
                SubscriptionLine::Pass(p) => {
                    self.seen = self.seen.max(p.report.pass);
                    self.reports.push(p.report);
                }
                SubscriptionLine::Forecast(_)
                | SubscriptionLine::Worktree(_)
                | SubscriptionLine::State(_)
                | SubscriptionLine::Alive(_)
                | SubscriptionLine::Error(_) => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::VecDeque;
    use std::sync::atomic::AtomicBool;

    use super::*;
    use crate::host_process::protocol::SubscriptionAsk;
    use crate::host_process::subscription::{Document, Forecast};

    /// A watch's lines given in order, then the stream's end; and each
    /// pass asked.
    struct Given {
        lines: VecDeque<Option<SubscriptionLine>>,
        passes: RefCell<Vec<PathBuf>>,
    }

    impl Given {
        fn new(lines: Vec<Option<SubscriptionLine>>) -> Given {
            Given {
                lines: lines.into(),
                passes: RefCell::default(),
            }
        }
    }

    impl Lines for Given {
        fn line(&mut self, _: Duration) -> Result<Option<SubscriptionLine>> {
            match self.lines.pop_front() {
                Some(line) => Ok(line),
                None => Err(anyhow::anyhow!("the stream ended")),
            }
        }

        fn pass(&self, repository: &Path) {
            self.passes.borrow_mut().push(repository.to_path_buf());
        }
    }

    /// What the watch printed of `lines`, with the input ended or not, and
    /// how it ended.
    fn watched(
        lines: &mut Given,
        asked_only: bool,
        ended: bool,
    ) -> (Result<i32>, Vec<serde_json::Value>) {
        let mut out = Vec::new();
        let code = printed(lines, asked_only, &AtomicBool::new(ended), &mut out);
        let printed = String::from_utf8(out)
            .unwrap()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        (code, printed)
    }

    /// Each line of the input is sent as its ask, a relative folder read
    /// from the folder the watch runs in, and a line that is none passed
    /// over. Where a folder stays at the end of the input, the watch goes
    /// on: its stream is not shut down; where none stays, it is.
    #[test]
    fn input_that_ends_with_a_folder_kept_keeps_the_watch() {
        let cwd = Path::new("/w");
        let mut sent = Vec::new();
        let lines = ["add a", "what", "add b", "forecast main b", "remove b"];
        let shut = fed(lines.iter().map(|l| l.to_string()), cwd, |ask| {
            sent.push(ask.clone());
            true
        });
        assert!(!shut, "a stays, so the watch goes on");
        assert_eq!(
            sent,
            [
                SubscriptionAsk::Add {
                    add: "/w/a".into(),
                    kind: None
                },
                SubscriptionAsk::Add {
                    add: "/w/b".into(),
                    kind: None
                },
                SubscriptionAsk::Forecast {
                    forecast: "/w/b".into(),
                    branch: "main".into()
                },
                SubscriptionAsk::Remove {
                    remove: "/w/b".into()
                },
            ]
        );
        let lines = ["add a", "remove a"].map(String::from);
        assert!(fed(lines.into_iter(), cwd, |_| true), "none stays");
        let lines = ["add a", "remove a"].map(String::from);
        assert!(
            !fed(lines.into_iter(), cwd, |_| false),
            "a send that failed"
        );
        // The watch goes on over its ticks, its input ended or not, until
        // its stream ends.
        let mut ticks = Given::new(vec![None, None]);
        let (code, _) = watched(&mut ticks, false, true);
        assert_eq!(code.unwrap(), 0);
        assert!(ticks.lines.is_empty(), "every tick was read");
    }

    /// Where the stream ends with no mark that the input ended,
    /// `sluice host` ended, and the watch fails in those words (exit 3);
    /// with the mark, it exits 0.
    #[test]
    fn a_stream_that_ends_unmarked_is_a_host_that_did_not_answer() {
        let (code, _) = watched(&mut Given::new(vec![]), false, false);
        let e = format!("{:#}", code.unwrap_err());
        assert!(
            e.starts_with("sluice's host process did not answer: "),
            "{e}"
        );
        let (code, _) = watched(&mut Given::new(vec![]), false, true);
        assert_eq!(code.unwrap(), 0);
    }

    /// A host process that answers each subscription, sends `lines` on it
    /// and then gives none within the client's bound.
    struct Hangs {
        lines: usize,
    }

    /// Its subscription, with the lines still to come.
    struct Hanging(usize);

    fn no_line() -> NoLine {
        NoLine {
            within: Duration::from_secs(60),
            sluice: "sluice 0.72.0".into(),
            pid: 7,
        }
    }

    impl Subscription for Hanging {
        fn asked_only(&self) -> bool {
            false
        }

        fn say(&mut self, _: &SubscriptionAsk) -> Result<()> {
            Ok(())
        }

        fn next(&mut self, _: Duration) -> Result<Option<SubscriptionLine>> {
            if self.0 == 0 {
                return Err(no_line().into());
            }
            self.0 -= 1;
            Ok(Some(SubscriptionLine::Document(Document {
                folder: "/w/a".into(),
                overview: serde_json::json!({ "repository": "/r", "branches": [] }),
            })))
        }
    }

    impl HostProcess for Hangs {
        fn asked_only(&self) -> bool {
            false
        }

        fn note(&self, _: &Here<'_, '_>) -> Result<()> {
            unreachable!("a follower notes nothing")
        }

        fn serve(&self, _: &Here<'_, '_>) -> Result<()> {
            unreachable!("a follower gives no work")
        }

        fn reach(&self, _: &Here<'_, '_>) -> Result<()> {
            unreachable!("a follower subscribes")
        }

        fn step(&self, _: &Here<'_, '_>, _: &str) -> Result<serde_json::Value> {
            unreachable!("a follower takes no round")
        }

        fn pass(&self, _: &Here<'_, '_>) -> Result<crate::host_process::pass::Report> {
            unreachable!("passes are not taken only when asked")
        }

        fn read(
            &self,
            _: &Here<'_, '_>,
            _: bool,
        ) -> Result<crate::host_process::protocol::Reading> {
            unreachable!("a follower asks no reading")
        }

        fn hold<'a>(
            &'a self,
            _: &Here<'a, '_>,
            _: &crate::host_process::protocol::PartAsk,
        ) -> Result<Box<dyn crate::host_process::Holding + 'a>> {
            unreachable!("a follower holds no room")
        }

        fn room(
            &self,
            _: &Here<'_, '_>,
        ) -> Result<
            Option<(
                crate::host_process::protocol::Named,
                crate::host_process::protocol::RoomView,
            )>,
        > {
            unreachable!("a follower reads no room")
        }

        fn subscribe<'a>(
            &'a self,
            _: Option<&'a Here<'a, 'a>>,
            _: Vec<Added>,
        ) -> Result<Box<dyn Subscription + 'a>> {
            Ok(Box::new(Hanging(self.lines)))
        }

        fn wait(
            &self,
            _: Option<&Here<'_, '_>>,
            _: &Path,
            _: &crate::host_process::protocol::WaitAsk,
        ) -> Result<crate::host_process::protocol::WaitStep> {
            unreachable!("a follower takes no step")
        }

        fn pass_of(
            &self,
            _: Option<&Here<'_, '_>>,
            _: &Path,
            _: &dyn Clock,
        ) -> Result<crate::host_process::pass::Report> {
            unreachable!("passes are not taken only when asked")
        }
    }

    /// branch-reads' "sluice host hangs": a wait whose host process gives
    /// no line within the bound ends, saying so, with the lines that came
    /// before it read; and a watch of the input's folders fails so too,
    /// its input ended or not.
    #[test]
    fn a_host_that_hangs_ends_what_follows_it() {
        let hangs = Hangs { lines: 1 };
        let mut waiter = Waiter::new(&hangs, None, "/w/a".into());
        waiter.answers().unwrap();
        waiter.look();
        assert!(waiter.document().is_some(), "what came is read");
        let said = waiter.answers().unwrap_err().to_string();
        assert_eq!(
            said,
            "sluice's host process, sluice 0.72.0 (pid 7), gave no line within 60s"
        );
        waiter.answers().expect("said once for each");

        struct Silent;
        impl Lines for Silent {
            fn line(&mut self, _: Duration) -> Result<Option<SubscriptionLine>> {
                Err(no_line().into())
            }

            fn pass(&self, _: &Path) {}
        }
        for ended in [false, true] {
            let mut out = Vec::new();
            let code = printed(&mut Silent, false, &AtomicBool::new(ended), &mut out);
            let e = format!("{:#}", code.unwrap_err());
            assert!(e.contains("gave no line within 60s"), "{ended}: {e}");
        }
    }

    /// A forecast is printed as one line naming its folder and branch
    /// beside the forecast.
    #[test]
    fn a_forecast_line_names_its_folder_and_branch() {
        let forecast = SubscriptionLine::Forecast(Forecast {
            folder: "/w/b".into(),
            branch: "main".into(),
            forecast: serde_json::json!({ "outcome": "lands" }),
        });
        let (code, printed) = watched(&mut Given::new(vec![Some(forecast)]), false, true);
        assert_eq!(code.unwrap(), 0);
        assert_eq!(
            printed,
            [serde_json::json!({
                "folder": "/w/b", "branch": "main", "forecast": { "outcome": "lands" }
            })]
        );
    }

    /// Each document is printed as one line holding its folder beside the
    /// overview; where passes are taken only when asked, a tick asks a pass
    /// of each repository a document named.
    #[test]
    fn each_document_line_carries_its_folder() {
        let document = |folder: &str| {
            SubscriptionLine::Document(Document {
                folder: folder.into(),
                overview: serde_json::json!({ "repository": "/r", "branches": [] }),
            })
        };
        let mut lines = Given::new(vec![Some(document("/w/a")), Some(document("/w/b")), None]);
        let (code, printed) = watched(&mut lines, true, true);
        assert_eq!(code.unwrap(), 0);
        assert_eq!(
            printed,
            ["/w/a", "/w/b"].map(|f| serde_json::json!({
                "folder": f, "repository": "/r", "branches": []
            }))
        );
        assert_eq!(*lines.passes.borrow(), [PathBuf::from("/r")]);
    }
}
