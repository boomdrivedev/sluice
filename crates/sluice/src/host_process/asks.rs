//! The cloud's asks of a preview, read from the store of each drive that
//! `sluice host` serves.
//!
//! The cloud asks a host for a preview, and for its stop, by an event in
//! the store of the drive the preview belongs to; sluice starts a preview
//! for the cloud only at that asking, under the preview's own lease, and
//! stops only a preview the cloud asked for
//! (`sluice-starts-a-preview-only-at-the-clouds-asking`,
//! `a-preview-starts-from-the-drawer-of-landed-work-or-a-bolt`). The cloud
//! leads the store's schema (`the-cloud-leads-each-stores-schema`), and
//! each tool keeps its own store for each drive
//! (`each-tool-keeps-its-own-store-for-each-drive`), which syncs while a
//! `host.toml` names its drive
//! (`a-store-syncs-with-its-object-while-host-toml-names-its-drive`,
//! `a-drives-store-syncs-through-the-first-accounts-host-toml-that-names-it`).
//!
//! One task for each served drive watches the drive's open asks that name
//! this host, as the drive's `host.toml` gives its id, and wakes on each
//! commit, local or synced, and each minute
//! (`residents-learn-of-change-from-events-and-poll-once-a-minute-as-a-backstop`,
//! `a-wait-follows-one-things-rows-and-wakes-on-its-commits-and-each-minute`).
//! At each wake it finds each ask's repository among those the host serves,
//! its index's and those its drives register, read again then, by its
//! name as sluice names it, without regard to ASCII case, the first in the
//! list's order where two share it; declines at once an ask whose
//! repository the host does not serve, but for one whose preview the host
//! made before the repository left its drive; keeps each repository's open
//! asks;
//! marks each such repository's reading due; and sets a timer at the
//! earliest lease's end of a started ask not yet ended. It acts on nothing
//! else.
//!
//! A repository that leaves its drive is served no more, and what stands
//! there for an ask is ended all the same. An ask whose preview's record
//! stands in the clone, or whose call runs, is kept and marked so
//! ([`Open::left`]), found again by a host process that starts after the
//! repository left, since the record is in the clone. Each wake of such a
//! repository acts on its asks on a call of its own, never by its
//! scheduler, so no round runs there and no new work is found
//! ([`super::commands::release_left`]).
//!
//! The scheduler of a repository the host serves takes the rest, since its
//! remote, its lock and its binding are its own
//! (`each-repositorys-queues-move-apart`). An
//! open ask still to be acted on is work in play, read from the rows kept
//! here and the previews' records, with no process started
//! (`an-idle-tick-starts-no-process`), so a look becomes a pass, whose
//! remote ask brings a revision another host landed
//! (`a-remote-is-asked-once-a-tick-and-an-idle-one-once-a-minute`). After
//! a remote ask that answered, the release acts on each ask
//! ([`Asks::act`]): it takes an ask as `sluice preview` of its branch and
//! revision, on a call apart from the pass, whose wait for room takes
//! turns with sessions' runs
//! (`a-candidates-run-starts-first-and-takes-turns-with-sessions-runs`);
//! declines one that `sluice preview` refuses; ends one at its stop or at
//! its lease's end; writes the end of one whose preview is gone with no end in
//! the store, and never takes it again; and holds one whose release failed. A decline that
//! the cloud's object refuses waits on the store's copy
//! (`a-refused-push-waits-on-its-copy-and-is-shown`). What runs is kept in
//! memory alone: a host process that starts again finds each preview by
//! its record, which holds the ask's id
//! (`the-host-process-keeps-nothing-the-records-do-not-hold`), and a host
//! has no runner, so sluice syncs its own store (`a-host-has-no-runner`).
//! A preview is made only at a landed revision and decides nothing
//! (`a-preview-is-made-only-at-a-landed-revision-and-decides-nothing`).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use chrono::{DateTime, Utc};
use sluice_core::preview::AskRelease;
use sluice_core::Sluice;
use sluice_seams::{Asked, PreviewEnd, PreviewPlace};
use sluice_store::drive::{Drive, PreviewAsk, Served};
use tokio_util::sync::CancellationToken;
use weir_resident::tasks::Tasks as Resident;

use super::{log, log_again};
use crate::preview::Ran;
use crate::profiles::places::stands_for_ask;
use crate::profiles::Stores;

/// An open ask of a preview, as the store of its drive holds it, beside
/// that drive.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Open {
    pub drive: Drive,
    pub ask: PreviewAsk,
    /// The host serves its repository no longer, and what the host made
    /// for it stands there.
    pub left: bool,
}

impl Open {
    /// The ask as a preview's record keeps it: its id and its lease.
    pub fn asked(&self) -> Asked {
        Asked {
            preview: self.ask.preview.clone(),
            lease: self.ask.expires_at.clone(),
        }
    }

    /// The end of its lease; an end that does not read has passed.
    pub fn lease(&self) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(&self.ask.expires_at)
            .map(|at| at.with_timezone(&Utc))
            .unwrap_or(DateTime::<Utc>::MIN_UTC)
    }

    /// Its stop is asked.
    pub fn stopped(&self) -> bool {
        self.ask.stop_asked_at.is_some()
    }
}

/// What an open ask asks of its repository's release now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Todo {
    /// Not taken: take it as `sluice preview` of its branch and revision.
    Take,
    /// Its stop is asked, or its lease ended, and its preview's command
    /// started: release it as `sluice release` does.
    Release,
    /// Its stop is asked and its preview never started: let go any record
    /// made for it, and end the ask.
    End,
    /// Its preview started and is not on this host any more, with nothing left
    /// that says why: write the end.
    WriteEnd,
    /// Its lease ended and its preview never started: let go the record
    /// made for it, with no event.
    LetGo,
    /// Nothing now: its call runs, its preview stands, or its release
    /// failed and is held.
    Nothing,
}

/// What an open ask asks now, `record` the preview's record that holds
/// its id, where one does, at `now`, `taking` where its call runs, and
/// `ended` where its preview ended and the pass writes that end.
pub fn todo(
    open: &Open,
    record: Option<&PreviewPlace>,
    now: DateTime<Utc>,
    taking: bool,
    ended: bool,
) -> Todo {
    if ended {
        return Todo::Nothing;
    }
    let ended = now >= open.lease();
    match record {
        None if taking => Todo::Nothing,
        // A preview starts once, so one that started is never taken again.
        None if open.ask.started_at.is_some() => Todo::WriteEnd,
        None if open.stopped() => Todo::End,
        None if ended => Todo::Nothing,
        None => Todo::Take,
        // Its release goes on.
        Some(p) if p.releasing => Todo::Nothing,
        Some(p) if p.failed.is_some() => Todo::WriteEnd,
        // A stop ends only a preview made for an ask
        // (`sluice-starts-a-preview-only-at-the-clouds-asking`), and a
        // release that failed is never run again.
        Some(p) if p.lease.is_none() || p.release_failed.is_some() => Todo::Nothing,
        Some(_) if taking => Todo::Nothing,
        Some(p) if p.run.is_some() && (open.stopped() || ended) => Todo::Release,
        Some(p) if p.run.is_some() => Todo::Nothing,
        Some(_) if open.stopped() => Todo::End,
        Some(_) if ended => Todo::LetGo,
        // A preview whose call stopped while it waited is taken up.
        Some(_) => Todo::Take,
    }
}

/// How the host finds the repositories an ask names, by its name as sluice
/// names it. Each runs on the pool for blocking work.
#[derive(Clone)]
pub struct Find {
    /// The one among those the host serves.
    pub served: Arc<dyn Fn(&str) -> Option<PathBuf> + Send + Sync>,
    /// Each clone of that name under the host's clone root, served or not.
    pub cloned: Arc<dyn Fn(&str) -> Vec<PathBuf> + Send + Sync>,
}

impl Find {
    /// The repository, among `was`, where the ask was kept, and the clones
    /// of the name it names, where the preview the host made for `ask`
    /// stands, which the host serves no longer; none where none stands.
    fn standing(&self, ask: &PreviewAsk, was: Option<PathBuf>) -> anyhow::Result<Option<PathBuf>> {
        let stands = |r: &PathBuf| stands_for_ask(r, &ask.preview);
        if let Some(was) = was {
            if stands(&was)? {
                return Ok(Some(was));
            }
        }
        for clone in (self.cloned)(&ask.repository) {
            if stands(&clone)? {
                return Ok(Some(clone));
            }
        }
        Ok(None)
    }
}

/// How the host marks a repository's reading due.
pub type Wake = Arc<dyn Fn(&Path) + Send + Sync>;

/// How the host takes an ask of a repository on a call apart from its
/// passes, which answers it through [`Asks::answered`].
pub type Taker = Arc<dyn Fn(PathBuf, Open) + Send + Sync>;

/// The repository named `name` among `named`, those the host serves in its
/// order with each repository's name: the first whose name is `name`
/// without regard to ASCII case.
pub fn found(named: &[(PathBuf, String)], name: &str) -> Option<PathBuf> {
    named
        .iter()
        .find(|(_, n)| n.eq_ignore_ascii_case(name))
        .map(|(path, _)| path.clone())
}

/// The asks the host process follows, and what it keeps of them.
pub struct Asks {
    stores: Arc<Stores>,
    clock: Arc<dyn Fn() -> DateTime<Utc> + Send + Sync>,
    /// Each repository's open asks, by its common folder, each by its id.
    kept: Mutex<BTreeMap<PathBuf, BTreeMap<String, Open>>>,
    /// The ids of the asks whose call runs.
    taking: Mutex<BTreeSet<String>>,
    /// The ids of the asks whose held release was said.
    said: Mutex<BTreeSet<String>>,
    /// The repositories whose asks are acted on now on a call of their own,
    /// each with whether it was woken again since that call began.
    apart: Mutex<BTreeMap<PathBuf, bool>>,
    /// The stop of each served drive's task.
    following: Mutex<BTreeMap<Drive, CancellationToken>>,
    taker: Mutex<Option<Taker>>,
    wake: Mutex<Option<Wake>>,
}

fn locked<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Asks {
    /// The asks of `stores`, read at `clock`, the host's.
    pub fn new(
        stores: Arc<Stores>,
        clock: impl Fn() -> DateTime<Utc> + Send + Sync + 'static,
    ) -> Arc<Asks> {
        Arc::new(Asks {
            stores,
            clock: Arc::new(clock),
            kept: Mutex::default(),
            taking: Mutex::default(),
            said: Mutex::default(),
            apart: Mutex::default(),
            following: Mutex::default(),
            taker: Mutex::default(),
            wake: Mutex::default(),
        })
    }

    /// Has each ask taken by `taker`, and each repository whose ask's call
    /// answered woken by `wake`.
    pub fn taking_with(&self, taker: Taker, wake: Wake) {
        *locked(&self.taker) = Some(taker);
        *locked(&self.wake) = Some(wake);
    }

    /// The clock now.
    pub fn now(&self) -> DateTime<Utc> {
        (self.clock)()
    }

    /// The open asks of the repository `repository`, in the order they
    /// were asked.
    pub fn of(&self, repository: &Path) -> Vec<Open> {
        let mut opens: Vec<Open> = locked(&self.kept)
            .get(repository)
            .map(|asks| asks.values().cloned().collect())
            .unwrap_or_default();
        opens.sort_by(|a, b| {
            (&a.ask.asked_at, &a.ask.preview).cmp(&(&b.ask.asked_at, &b.ask.preview))
        });
        opens
    }

    /// Reads `rows`, the open asks of `drive` that name this host, as its
    /// watch gave them: finds each one's repository through `find`,
    /// declines an ask whose repository the host does not serve, and keeps
    /// the rest by their repositories in place of what it kept of the
    /// drive. An ask whose preview the host made before its repository left
    /// its drive is kept too, marked [`Open::left`]; where the clone's
    /// records cannot be read it is neither declined nor let go, and is read
    /// again at the next minute. Gives each repository with an open ask of
    /// the drive, whose reading is due. It blocks the calling thread.
    pub fn read(&self, drive: &Drive, rows: Vec<PreviewAsk>, find: &Find) -> Vec<PathBuf> {
        let mut by: BTreeMap<PathBuf, BTreeMap<String, Open>> = BTreeMap::new();
        for ask in rows {
            let (repository, left) = match (find.served)(&ask.repository) {
                Some(repository) => (Some(repository), false),
                None => match self.standing(&ask, find) {
                    Ok(repository) => (repository, true),
                    Err(e) => {
                        log_again(&format!(
                            "sluice host: whether the preview asked as {} stands in {} could not \
                             be read, and is read again within a minute: {e:#}",
                            ask.preview, ask.repository
                        ));
                        match self.kept_in(&ask.preview) {
                            Some(repository) => (Some(repository), true),
                            None => continue,
                        }
                    }
                },
            };
            match repository {
                Some(repository) => {
                    let open = Open {
                        drive: drive.clone(),
                        ask,
                        left,
                    };
                    by.entry(repository)
                        .or_default()
                        .insert(open.ask.preview.clone(), open);
                }
                // It started here, and holds nothing any more.
                None if ask.started_at.is_some() => {
                    self.stores.end_ask(drive, &ask, None);
                }
                None => {
                    let lacks = format!(
                        "no repository named {} is held with sluice on this host",
                        ask.repository
                    );
                    self.stores.decline(drive, &ask, &lacks);
                }
            }
        }
        let mut kept = locked(&self.kept);
        for asks in kept.values_mut() {
            asks.retain(|_, open| open.drive != *drive);
        }
        let woken: Vec<PathBuf> = by.keys().cloned().collect();
        for (repository, asks) in by {
            kept.entry(repository).or_default().extend(asks);
        }
        kept.retain(|_, asks| !asks.is_empty());
        woken
    }

    /// The repository that the ask `preview` is kept by.
    fn kept_in(&self, preview: &str) -> Option<PathBuf> {
        locked(&self.kept)
            .iter()
            .find(|(_, asks)| asks.contains_key(preview))
            .map(|(repository, _)| repository.clone())
    }

    /// The repository, which the host serves no longer, where what the host
    /// made for `ask` stands: where its call runs, whether or not that made
    /// its preview's record yet, or where the record is.
    fn standing(&self, ask: &PreviewAsk, find: &Find) -> anyhow::Result<Option<PathBuf>> {
        let was = self.kept_in(&ask.preview);
        // Read before the records: a call lets go of its ask only once it
        // made what it makes.
        if was.is_some() && locked(&self.taking).contains(&ask.preview) {
            return Ok(was);
        }
        find.standing(ask, was)
    }

    /// Whether an open ask of `repository` is of one the host serves no
    /// longer, so its asks are acted on by a call of their own.
    pub fn left(&self, repository: &Path) -> bool {
        locked(&self.kept)
            .get(repository)
            .is_some_and(|asks| asks.values().any(|open| open.left))
    }

    /// Whether a call apart from the passes is to act on the asks of
    /// `repository` now: not where one runs, which acts once more instead.
    pub fn begin_apart(&self, repository: &Path) -> bool {
        let mut apart = locked(&self.apart);
        match apart.get_mut(repository) {
            Some(again) => {
                *again = true;
                false
            }
            None => {
                apart.insert(repository.to_path_buf(), false);
                true
            }
        }
    }

    /// The call apart acted on the asks of `repository`: whether it acts
    /// once more, woken since it began, or is over.
    pub fn again_apart(&self, repository: &Path) -> bool {
        let mut apart = locked(&self.apart);
        if apart.get_mut(repository).is_some_and(std::mem::take) {
            return true;
        }
        apart.remove(repository);
        false
    }

    /// The earliest lease's end yet to come of a started ask of `drive`
    /// not yet ended, with its repository.
    pub fn next_lease(&self, drive: &Drive) -> Option<(DateTime<Utc>, PathBuf)> {
        let now = self.now();
        locked(&self.kept)
            .iter()
            .flat_map(|(repository, asks)| asks.values().map(move |open| (repository, open)))
            .filter(|(_, open)| open.drive == *drive && open.ask.started_at.is_some())
            .map(|(repository, open)| (open.lease(), repository.clone()))
            .filter(|(lease, _)| *lease > now)
            .min()
    }

    /// Lets the ask `preview` go from what is kept: the store answered it.
    fn settle(&self, preview: &str) {
        for asks in locked(&self.kept).values_mut() {
            asks.remove(preview);
        }
    }

    /// Whether the call of the ask `preview` stops waiting: its stop is
    /// asked, its lease's end passed, or it is no longer open.
    pub fn halts(&self, preview: &str) -> bool {
        let now = self.now();
        let kept = locked(&self.kept);
        let open = kept.values().find_map(|asks| asks.get(preview));
        open.is_none_or(|open| open.stopped() || now >= open.lease())
    }

    /// What each open ask of `repository` asks of the release now, beside
    /// the ask and its preview's record, read from `s`'s previews' records
    /// alone, with no process started.
    fn todos(
        &self,
        s: &Sluice<'_>,
        repository: &Path,
    ) -> anyhow::Result<Vec<(Open, Option<PreviewPlace>, Todo)>> {
        let opens = self.of(repository);
        if opens.is_empty() {
            return Ok(Vec::new());
        }
        let records = s.seams().checkout.previews()?;
        let ended = s.seams().checkout.ended_previews()?;
        let of = |p: &PreviewPlace, open: &Open| p.id.as_ref() == Some(&open.ask.preview);
        let now = self.now();
        let taking = locked(&self.taking).clone();
        Ok(opens
            .into_iter()
            .map(|open| {
                let record = records.iter().find(|p| of(p, &open)).cloned();
                let todo = todo(
                    &open,
                    record.as_ref(),
                    now,
                    taking.contains(&open.ask.preview),
                    ended.iter().any(|p| of(p, &open)),
                );
                // What only the store can answer waits while it refuses.
                let todo = match todo {
                    Todo::Take | Todo::End | Todo::WriteEnd
                        if self.stores.waits(&open.ask.preview) =>
                    {
                        Todo::Nothing
                    }
                    todo => todo,
                };
                (open, record, todo)
            })
            .collect())
    }

    /// Whether an open ask of `repository` is still to be acted on: work in
    /// play, read with no process started. Previews that cannot be listed
    /// count.
    pub fn in_play(&self, s: &Sluice<'_>, repository: &Path) -> bool {
        match self.todos(s, repository) {
            Ok(todos) => todos.iter().any(|(_, _, todo)| *todo != Todo::Nothing),
            Err(_) => true,
        }
    }

    /// Acts on each open ask of `repository`, after a remote ask that
    /// answered, as its release: takes each ask not taken on a call apart,
    /// one call at a time for each ask; releases the preview of one whose
    /// stop is asked or whose lease ended, as `sluice release` does,
    /// leaving one whose branch a round holds; ends one whose preview never
    /// started at its stop; lets go the record of one whose lease ended
    /// before its preview started; and says once a release that failed,
    /// held.
    pub fn act(&self, s: &Sluice<'_>, repository: &Path) {
        let todos = match self.todos(s, repository) {
            Ok(todos) => todos,
            Err(e) => {
                log_again(&format!(
                    "{}: the previews asked for could not be read: {e:#}",
                    repository.display()
                ));
                return;
            }
        };
        let now = self.now();
        for (open, record, todo) in todos {
            let id = open.ask.preview.clone();
            let name = record.as_ref().map(|p| p.name.clone());
            match (todo, name) {
                // An ask can have started and ended since it was read.
                (Todo::Take, _) if !self.may_start(&open) => self.settle(&id),
                (Todo::Take, _) => {
                    let taker = locked(&self.taker).clone();
                    if let Some(taker) = taker {
                        if locked(&self.taking).insert(id) {
                            taker(repository.to_path_buf(), open);
                        }
                    }
                }
                (Todo::Release | Todo::LetGo, Some(name)) => {
                    if self.release(s, repository, &open, &name) {
                        self.settle(&id);
                    }
                }
                (Todo::End, name) => {
                    let let_go = match name {
                        Some(name) => self.release(s, repository, &open, &name),
                        None => true,
                    };
                    if let_go && self.stores.end_ask(&open.drive, &open.ask, None) {
                        self.settle(&id);
                    }
                }
                (Todo::WriteEnd, _) => {
                    let ended = self.stores.end_ask(&open.drive, &open.ask, record.as_ref());
                    if ended {
                        self.settle(&id);
                    }
                }
                (Todo::Nothing, _) => {
                    let held = record.as_ref().and_then(|p| p.release_failed.as_ref());
                    let due = open.stopped() || now >= open.lease();
                    if let (Some(failed), true) = (held, due) {
                        if locked(&self.said).insert(id.clone()) {
                            log_again(&format!(
                                "{}: the release of the preview asked as {id} failed, and it is \
                                 held until `sluice release --accept-failure` frees it: {}",
                                repository.display(),
                                failed.failed.trim_end()
                            ));
                        }
                    }
                }
                _ => {}
            }
        }
    }

    /// Whether a preview may start for `open` as the store holds it now. An
    /// ask that cannot be read again starts nothing.
    fn may_start(&self, open: &Open) -> bool {
        let id = &open.ask.preview;
        self.stores
            .may_start(&open.drive, id)
            .unwrap_or_else(|error| {
                log_again(&format!(
                    "sluice host: the ask {id} could not be read again, and is within a minute: \
                     {error:#}"
                ));
                false
            })
    }

    /// Releases the preview `name` made for `open`, as `sluice release`
    /// does: whether it is released. A release that fails is said once.
    fn release(&self, s: &Sluice<'_>, repository: &Path, open: &Open, name: &str) -> bool {
        // Its stop is why it ends, though its lease ended meanwhile.
        let end = match open.stopped() {
            true => PreviewEnd::StopRequested,
            false => PreviewEnd::Expired,
        };
        match s.release_asked(name, end) {
            Ok(AskRelease::Released) => true,
            Ok(AskRelease::Left | AskRelease::NotAsked) => false,
            Err(e) => {
                if locked(&self.said).insert(open.ask.preview.clone()) {
                    log_again(&format!(
                        "{}: the release of {name}, asked as {}, failed, and it is held until \
                         `sluice release --accept-failure` frees it: {e:#}",
                        repository.display(),
                        open.ask.preview
                    ));
                }
                false
            }
        }
    }

    /// The call that took `open`, an ask of `repository`, answered `ran`:
    /// a refusal of `sluice preview` declines the ask with its words; any
    /// other failure is said on the host's log with the ask's id, and the
    /// ask is taken again at the next pass. The repository's reading is
    /// due.
    pub fn answered(&self, repository: &Path, open: &Open, ran: Result<Ran, String>) {
        let id = &open.ask.preview;
        let failed = ran.is_err();
        match ran {
            Ok(Ran {
                refused: Some((_, words)),
                ..
            }) => {
                if self.stores.decline(&open.drive, &open.ask, &words) {
                    log(&format!(
                        "{}: declined the preview asked as {id}: {words}",
                        repository.display()
                    ));
                    self.settle(id);
                }
            }
            Ok(_) => {}
            Err(words) => log_again(&format!(
                "{}: the preview asked as {id} could not be made, and is asked again at the \
                 next pass: {words}",
                repository.display()
            )),
        }
        locked(&self.taking).remove(id);
        // A repository that left its drive has no tick to space its passes,
        // so one that failed is taken again at the asks' next minute.
        if failed && self.left(repository) && !self.halts(id) {
            return;
        }
        let wake = locked(&self.wake).clone();
        if let Some(wake) = wake {
            wake(repository);
        }
    }

    /// Follows the store of each drive of `served` that no task follows
    /// yet, on a task of `tasks` each: what `sluice host` does as it starts,
    /// at each change of the accounts folder, and each minute. A drive no
    /// longer served is followed on, and one whose store shut is followed
    /// again once it opened.
    pub fn serve(self: &Arc<Self>, served: Vec<Served>, find: Find, wake: Wake, tasks: &Resident) {
        let mut following = locked(&self.following);
        for served in served {
            if following.contains_key(&served.drive) {
                continue;
            }
            log(&format!(
                "sluice host: serves the store {} and follows the asks naming {}",
                served.drive.store(),
                served.host
            ));
            let stop = tasks.token().child_token();
            following.insert(served.drive.clone(), stop.clone());
            let (asks, find, wake, scope) =
                (self.clone(), find.clone(), wake.clone(), tasks.clone());
            tasks.spawn(move |_| async move {
                let (of, drive) = (asks.clone(), served.drive.clone());
                follow(asks, served, find, wake, scope, stop).await;
                locked(&of.following).remove(&drive);
            });
        }
    }
}

/// Follows the open asks of `served`'s store that name its host: at each
/// wake, the rows read, each repository with an open ask woken, and a
/// timer set at the earliest lease's end of a started ask, which wakes its
/// repository; until `stop`, or the store shuts.
async fn follow(
    asks: Arc<Asks>,
    served: Served,
    find: Find,
    wake: Wake,
    tasks: Resident,
    stop: CancellationToken,
) {
    let (stores, drive, host) = (
        asks.stores.clone(),
        served.drive.clone(),
        served.host.clone(),
    );
    let watched = tasks.core(move |_| stores.open_asks(&drive, &host)).await;
    let mut watch = match watched {
        Ok(watch) => watch,
        Err(e) => {
            log_again(&format!(
                "sluice host: the asks of {} are not followed: {e:#}",
                served.drive.store()
            ));
            return;
        }
    };
    let mut read = true;
    loop {
        if read {
            let rows = watch.seen();
            let (reading, drive, finding) = (asks.clone(), served.drive.clone(), find.clone());
            let woken = tasks
                .core(move |_| reading.read(&drive, rows, &finding))
                .await;
            for repository in &woken {
                wake(repository);
            }
        }
        let lease = asks.next_lease(&served.drive).map(|(at, repository)| {
            let wait = (at - asks.now()).to_std().unwrap_or_default();
            (tokio::time::Instant::now() + wait, repository)
        });
        tokio::select! {
            changed = watch.changed(&stop) => {
                if changed.is_err() {
                    break;
                }
                read = true;
            }
            () = async {
                match &lease {
                    Some((at, _)) => tokio::time::sleep_until(*at).await,
                    None => std::future::pending().await,
                }
            } => {
                // The lease's end is acted on by its repository's pass, or
                // by a call of its own where the repository left its drive.
                if let Some((_, repository)) = &lease {
                    wake(repository);
                }
                read = false;
            }
        }
    }
    let _ = tasks.core(move |_| drop(watch)).await;
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use sluice_events::v8;
    use sluice_store::Event;
    use weir_resident::kit::Kit;

    use super::super::registered::tests as registered;
    use super::*;

    const HOST: &str = "hst-21fe31dfa154a261626bf854046fd227";
    const ASKED: &str = "7c9e6679-7425-40de-944b-e07fc1f90ae7";

    /// An ask of `repository`'s `main` at a revision, naming `host`, its
    /// lease ending at `lease`.
    fn asked(repository: &str, host: &str, lease: DateTime<Utc>) -> Event {
        Event::PreviewRequested(v8::PreviewRequested {
            at: "2026-12-08T10:00:00Z".into(),
            branch: "main".into(),
            branch_has_remote: true,
            cause: Some("the cloud's request".into()),
            event_id: "0190b1c2-0060-7c3e-9e21-4f0d6b7c8a91".into(),
            expires_at: lease.to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
            host: None,
            preview_id: ASKED.into(),
            repository: repository.into(),
            requested_by_member_id: "mbr-3f2b8c1e-5d4a-4c6b-9e7f-1a2b3c4d5e6f".into(),
            requested_host_id: host.into(),
            revision: "9e8d7c6b5a4f3e2d1c0b9a8f7e6d5c4b3a2f1e0d".into(),
        })
    }

    /// The kit's asks of the drive `d1`, served for [`HOST`], whose index
    /// holds `o/r` at `/r`, and the repositories they woke.
    struct Following {
        stores: Arc<Stores>,
        asks: Arc<Asks>,
        /// As a minute serves the drive.
        serve: Box<dyn Fn()>,
        woken: Arc<Mutex<Vec<PathBuf>>>,
        clock: Arc<dyn Fn() -> DateTime<Utc> + Send + Sync>,
    }

    fn following(kit: &Kit) -> Following {
        let host = kit.state().join("host");
        std::fs::create_dir_all(&host).unwrap();
        let clock = crate::kit_clock(kit);
        let stores = Arc::new(
            Stores::new(
                &host,
                kit.tasks(),
                sluice_store::drive::SPOKEN,
                crate::store_build(),
            )
            .clocked(clock),
        );
        let asks = Asks::new(stores.clone(), clock);
        let woken: Arc<Mutex<Vec<PathBuf>>> = Arc::default();
        let held = woken.clone();
        let wake: Wake = Arc::new(move |r: &Path| held.lock().unwrap().push(r.to_path_buf()));
        let named = vec![(PathBuf::from("/r"), "o/r".to_string())];
        let find = Find {
            served: Arc::new(move |name: &str| found(&named, name)),
            cloned: Arc::new(|_: &str| Vec::new()),
        };
        let (of, tasks) = (asks.clone(), kit.tasks().clone());
        let serve = move || {
            let served = Served {
                drive: Drive::named("d1"),
                host: HOST.into(),
            };
            of.serve(vec![served], find.clone(), wake.clone(), &tasks);
        };
        serve();
        Following {
            stores,
            asks,
            serve: Box::new(serve),
            woken,
            clock: Arc::new(clock),
        }
    }

    impl Following {
        async fn commit(&self, kit: &Kit, events: Vec<Event>) {
            let stores = self.stores.clone();
            kit.tasks()
                .core(move |_| stores.commit(&Drive::named("d1"), events))
                .await
                .unwrap();
            // The watch reads the commit, and its task acts on it.
            tokio::time::sleep(Duration::from_millis(50)).await;
        }

        fn woken(&self) -> Vec<PathBuf> {
            std::mem::take(&mut *self.woken.lock().unwrap())
        }

        async fn events(&self, kit: &Kit) -> Vec<(String, serde_json::Value)> {
            let stores = self.stores.clone();
            kit.tasks()
                .core(move |_| stores.events(&Drive::named("d1")))
                .await
                .unwrap()
        }

        async fn shut(self, kit: &Kit) {
            kit.tasks().token().cancel();
            tokio::time::sleep(Duration::from_millis(10)).await;
            self.stores.shut().await;
        }

        fn later(&self, hours: i64) -> DateTime<Utc> {
            (self.clock)() + chrono::TimeDelta::hours(hours)
        }
    }

    fn names(events: &[(String, serde_json::Value)]) -> Vec<&str> {
        events.iter().map(|(name, _)| name.as_str()).collect()
    }

    /// An ask that names this host wakes the repository it names, which
    /// keeps it.
    #[test]
    fn an_ask_for_this_host_wakes_its_repository() {
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let f = following(&kit);
            tokio::time::sleep(Duration::from_millis(50)).await;
            f.woken();
            f.commit(&kit, vec![asked("o/r", HOST, f.later(2))]).await;
            assert_eq!(f.woken(), [PathBuf::from("/r")]);
            let opens = f.asks.of(Path::new("/r"));
            assert_eq!(opens.len(), 1);
            assert_eq!(opens[0].ask.preview, ASKED);
            assert_eq!(opens[0].drive, Drive::named("d1"));
            f.shut(&kit).await;
        });
    }

    /// A store that shut and is open again has its asks followed again.
    #[test]
    fn an_ask_is_heard_after_its_store_shut_and_opened_again() {
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let f = following(&kit);
            tokio::time::sleep(Duration::from_millis(50)).await;
            f.stores.shut().await;
            tokio::time::sleep(Duration::from_millis(50)).await;
            f.woken();
            (f.serve)();
            tokio::time::sleep(Duration::from_millis(50)).await;
            f.commit(&kit, vec![asked("o/r", HOST, f.later(2))]).await;
            assert_eq!(f.woken(), [PathBuf::from("/r")]);
            f.shut(&kit).await;
        });
    }

    /// An ask that names another host wakes nothing, is kept nowhere, and
    /// has nothing written after it.
    #[test]
    fn an_ask_for_another_host_is_left() {
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let f = following(&kit);
            tokio::time::sleep(Duration::from_millis(50)).await;
            f.woken();
            let other = "hst-ffffffffffffffffffffffffffffffff";
            f.commit(&kit, vec![asked("o/r", other, f.later(2))]).await;
            assert_eq!(f.woken(), Vec::<PathBuf>::new());
            assert!(f.asks.of(Path::new("/r")).is_empty());
            assert_eq!(names(&f.events(&kit).await), ["v8.PreviewRequested"]);
            f.shut(&kit).await;
        });
    }

    /// An ask of a repository the host's index does not hold is declined
    /// once, its words naming the repository, and wakes nothing.
    #[test]
    fn an_ask_of_a_repository_the_host_does_not_hold_is_declined() {
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let f = following(&kit);
            tokio::time::sleep(Duration::from_millis(50)).await;
            f.woken();
            f.commit(&kit, vec![asked("o/studio", HOST, f.later(2))])
                .await;
            assert_eq!(f.woken(), Vec::<PathBuf>::new());
            let events = f.events(&kit).await;
            assert_eq!(
                names(&events),
                ["v8.PreviewRequested", "v8.PreviewDeclined"]
            );
            let words = events[1].1["error_message"].as_str().unwrap();
            assert!(words.contains("o/studio"), "{words}");
            f.shut(&kit).await;
        });
    }

    /// An ask of `atlas`'s `main` as the watch of `d1` reads it, made under
    /// `preview`, its preview started where `started`.
    fn row(preview: &str, started: bool) -> PreviewAsk {
        PreviewAsk {
            preview: preview.into(),
            event_id: "0190b1c2-0060-7c3e-9e21-4f0d6b7c8a91".into(),
            repository: "atlas".into(),
            branch: "main".into(),
            branch_has_remote: true,
            revision: "9e8d7c6b5a4f3e2d1c0b9a8f7e6d5c4b3a2f1e0d".into(),
            host: HOST.into(),
            asked_at: "2026-12-08T10:00:00Z".into(),
            expires_at: "2099-12-08T12:00:00Z".into(),
            stop_asked_at: None,
            stop_event_id: None,
            started_at: started.then(|| "2026-12-08T10:00:05Z".into()),
        }
    }

    /// An ask whose preview this host made is neither declined nor let go
    /// as its repository leaves the drive: it is kept, marked so, by the
    /// host process that made it and by one that starts afterwards, which
    /// finds the preview's record in the clone; and so is one whose call
    /// runs, its record not made yet. An ask with nothing made for it is
    /// declined there. Registered again, the repository is served as
    /// before.
    #[test]
    fn an_ask_whose_preview_stands_is_kept_as_its_repository_leaves_the_drive() {
        crate::in_kit(|kit, _| {
            let host = registered::Host::new(&kit, "asks-left");
            let atlas = host.clone_of("acme", "atlas", registered::POLICY);
            let dir = host.state.join("host");
            std::fs::create_dir_all(&dir).unwrap();
            let folder = super::super::folder::Folder::open(&dir).unwrap();
            let index = super::super::index::Index::held(Arc::new(folder), host.registered.clone());
            let find = super::super::finding(index, host.registered.clone());
            let clock = crate::kit_clock(&kit);
            let stores = Arc::new(
                Stores::new(
                    &dir,
                    kit.tasks(),
                    sluice_store::drive::SPOKEN,
                    crate::store_build(),
                )
                .clocked(clock),
            );
            let d1 = Drive::named("d1");
            let of = |asks: &Asks| -> Vec<String> {
                let kept = asks.of(&atlas);
                kept.iter().map(|o| o.ask.preview.clone()).collect()
            };
            let served = std::slice::from_ref(&atlas);

            host.registers("acct-1", "[\"acme/atlas\"]");
            let asks = Asks::new(stores.clone(), clock);
            assert_eq!(asks.read(&d1, vec![row(ASKED, false)], &find), served);
            assert!(!asks.left(&atlas));

            // Its call runs, and made no record yet.
            locked(&asks.taking).insert(ASKED.into());
            host.registers("acct-1", "[]");
            assert_eq!(asks.read(&d1, vec![row(ASKED, false)], &find), served);
            assert!(asks.left(&atlas));
            assert!(!asks.halts(ASKED), "its call goes on");

            // Its preview stands.
            crate::profiles::places::record_for_ask(&atlas, ASKED, "2099-12-08T12:00:00Z");
            locked(&asks.taking).clear();
            assert_eq!(asks.read(&d1, vec![row(ASKED, true)], &find), served);
            assert!(asks.left(&atlas));
            assert!(asks.next_lease(&d1).is_some(), "its lease is followed");

            // A host process that starts now, which never served it.
            let asks = Asks::new(stores.clone(), clock);
            let new = "0b9a8f7e-6d5c-4b3a-9f1e-0d9e8d7c6b5a";
            let rows = vec![row(ASKED, true), row(new, false)];
            assert_eq!(asks.read(&d1, rows, &find), served);
            assert!(asks.left(&atlas));
            assert_eq!(of(&asks), [ASKED]);
            let events = stores.events(&d1).unwrap();
            assert_eq!(names(&events), ["v8.PreviewDeclined"]);
            assert_eq!(events[0].1["preview_id"], new);

            // One that started, and holds nothing any more, ends.
            let gone = "f47ac10b-58cc-4372-a567-0e02b2c3d479";
            assert_eq!(
                asks.read(&d1, vec![row(gone, true)], &find),
                [] as [PathBuf; 0]
            );
            let events = stores.events(&d1).unwrap();
            assert_eq!(names(&events), ["v8.PreviewDeclined", "v8.PreviewEnded"]);
            assert_eq!(events[1].1["preview_id"], gone);

            host.registers("acct-1", "[\"acme/atlas\"]");
            assert_eq!(asks.read(&d1, vec![row(ASKED, true)], &find), served);
            assert!(!asks.left(&atlas));
        })
    }

    /// Of the calls apart for one repository one runs at a time, and it acts
    /// once more where the repository was woken meanwhile.
    #[test]
    fn one_call_apart_acts_on_a_repositorys_asks() {
        crate::in_kit(|kit, _| {
            let clock = crate::kit_clock(&kit);
            let stores = Stores::new(
                kit.state(),
                kit.tasks(),
                sluice_store::drive::SPOKEN,
                crate::store_build(),
            );
            let asks = Asks::new(Arc::new(stores), clock);
            let r = Path::new("/r");
            assert!(asks.begin_apart(r));
            assert!(asks.begin_apart(Path::new("/other")));
            assert!(!asks.begin_apart(r));
            assert!(!asks.begin_apart(r));
            assert!(asks.again_apart(r), "woken meanwhile");
            assert!(!asks.again_apart(r));
            assert!(asks.begin_apart(r), "the last one is over");
        })
    }

    /// A repository is found by its name without regard to ASCII case, the
    /// first in the index's order where two share it.
    #[test]
    fn a_repository_is_found_without_regard_to_case() {
        let named = vec![
            (PathBuf::from("/a"), "o/Shop".to_string()),
            (PathBuf::from("/b"), "O/shop".to_string()),
            (PathBuf::from("/c"), "o/r".to_string()),
        ];
        assert_eq!(found(&named, "O/SHOP"), Some(PathBuf::from("/a")));
        assert_eq!(found(&named, "O/R"), Some(PathBuf::from("/c")));
        assert_eq!(found(&named, "o/studio"), None);
    }

    /// The lease's end of a started ask wakes its repository, on tokio's
    /// clock, with no commit.
    #[test]
    fn a_lease_timer_wakes_its_repository() {
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let f = following(&kit);
            let started = Event::V8PreviewStarted(v8::PreviewStarted {
                addresses: Vec::new(),
                at: "2026-12-08T10:00:05Z".into(),
                branch: "main".into(),
                branch_has_remote: true,
                cause: Some("0190b1c2-0060-7c3e-9e21-4f0d6b7c8a91".into()),
                event_id: "0190b1c2-0064-7c3e-9e21-4f0d6b7c8a91".into(),
                host: "studio".into(),
                preview_id: ASKED.into(),
                repository: "o/r".into(),
                revision: "9e8d7c6b5a4f3e2d1c0b9a8f7e6d5c4b3a2f1e0d".into(),
            });
            // Before the watch's minute, which wakes it too.
            let lease = (f.clock)() + chrono::TimeDelta::seconds(30);
            f.commit(&kit, vec![asked("o/r", HOST, lease), started])
                .await;
            assert_eq!(
                f.asks.next_lease(&Drive::named("d1")).map(|(at, _)| at),
                Some(lease)
            );
            f.woken();
            tokio::time::sleep(Duration::from_secs(25)).await;
            assert_eq!(f.woken(), Vec::<PathBuf>::new(), "no wake before the lease");
            tokio::time::sleep(Duration::from_secs(6)).await;
            assert_eq!(f.woken(), [PathBuf::from("/r")]);
            f.shut(&kit).await;
        });
    }
}
