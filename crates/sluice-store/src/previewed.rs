//! The checkout seam that commits each act of a preview to the store of the
//! preview's drive, around the one that keeps the previews' records
//! (`sluices-store-records-a-preview-by-its-start-its-up-and-its-end`).
//!
//! A preview decides nothing, and no branch's log holds it: its record is
//! the checkout seam's. So this binding asks the seam it wraps, and once the
//! seam's record took a preview's act, commits that act's event to the store of the drive
//! the preview's caller named, or to `local` where it named none
//! (`a-previews-drive-is-the-one-its-caller-names`):
//!
//! | The seam's call | Event |
//! |---|---|
//! | `preview_run`, which keeps the command's run on the record | `v8.PreviewStarted` |
//! | `preview_up` that recorded the preview up | `v8.PreviewReady` |
//! | `release_preview` that released it | `v8.PreviewEnded`, for the reason that it was given |
//! | `release` of a preview, which a person lets go | `v8.PreviewEnded`, `stopped` |
//! | `release_gone` of a preview, which frees it | `v8.PreviewEnded`, `checkout_missing` |
//! | `free` of a preview | `v8.PreviewEnded`, `cleanup_waived` |
//!
//! The preview's record says why it ends before anything of it is let go,
//! and stays, holding nothing, until the store holds the end. So an event
//! that the store refused, or that the host stopped before, is not lost:
//! each pass writes what the store lacks of each record, a standing
//! preview's and an ended one's, whoever asked for the preview
//! ([`Checkout::write_events`]). Each event is written once, and nothing
//! after the end. A record with no id, which an earlier sluice made, has no
//! event. An end is written only for a preview whose command started. A call
//! that fails ends nothing. Each time is the stores' clock when it commits. A
//! commit that fails is said on the host's log, naming the store and the
//! preview, and the call's answer stands. No event of a preview needs the
//! lead of its branch.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::Result;
use sluice_core::preview::PREVIEW;
use sluice_seams::{
    Adopted, Asked, CheckedOut, Checkout, GoneRelease, LastResult, Place, PreviewEnd, PreviewPlace,
    ReleasePolicy, Released, Rev, RunHandle, SessionPlace, Settings,
};

use crate::drive::{Drive, Known, Stores};
use sluice_events::v8::PreviewEndedReason as Reason;

/// What every event of a preview says beside its own fields and its id.
pub(crate) struct Says {
    pub at: String,
    pub branch: String,
    pub branch_has_remote: bool,
    pub cause: Option<String>,
    pub host: String,
    pub preview_id: String,
    pub repository: String,
}

/// What an event says of a preview.
pub(crate) enum Act<'a> {
    Started(&'a PreviewPlace),
    Ready,
    Ended(&'a PreviewEnd),
}

/// The preview that events are of.
pub(crate) struct OfPreview<'a> {
    pub drive: &'a Drive,
    pub id: &'a str,
    pub branch: &'a str,
    pub repository: &'a str,
    /// Its record, where its command started.
    pub started: Option<&'a PreviewPlace>,
    /// Why it ended, once nothing of it is held.
    pub end: Option<&'a PreviewEnd>,
}

/// What `known` lacks of the preview `of`, in its order: each thing that its
/// record says and no event does, and nothing after its end.
pub(crate) fn lacking<'a>(of: &OfPreview<'a>, known: &Known) -> Vec<Act<'a>> {
    if known.ended_at.is_some() {
        return Vec::new();
    }
    let started = of.started.filter(|_| known.started_at.is_none());
    let ready = of
        .started
        .filter(|p| p.up.is_some() && known.ready_at.is_none());
    let acts = [
        started.map(Act::Started),
        ready.map(|_| Act::Ready),
        of.end.map(Act::Ended),
    ];
    acts.into_iter().flatten().collect()
}

/// The reason that the event of `end` gives.
pub(crate) fn reason(end: &PreviewEnd) -> Reason {
    match end {
        PreviewEnd::Released | PreviewEnd::StopRequested => Reason::Stopped,
        PreviewEnd::Expired => Reason::Expired,
        PreviewEnd::HostRestarted(_) => Reason::HostRestarted,
        PreviewEnd::CommandFailed { .. } => Reason::CommandFailed,
        PreviewEnd::CheckoutMissing => Reason::CheckoutMissing,
        PreviewEnd::CleanupWaived => Reason::CleanupWaived,
    }
}

/// `$name` of version 8, with what `$says` says and these fields.
macro_rules! say {
    ($says:expr, $name:ident { $($field:ident $(: $value:expr)?),* $(,)? }) => {{
        let says = $says;
        sluice_events::v8::$name {
            $($field $(: $value)?,)*
            event_id: sluice_core::machine::new_id(&says.host, &says.branch),
            at: says.at,
            branch: says.branch,
            branch_has_remote: says.branch_has_remote,
            cause: says.cause,
            host: says.host,
            preview_id: says.preview_id,
            repository: says.repository,
        }
    }};
}
pub(crate) use say;

/// A checkout seam, `checkout`, whose previews' acts are committed to the
/// store of each preview's drive; or, with no store, the seam alone.
pub struct Previewed<C> {
    checkout: C,
    store: Option<Store>,
}

/// Whether a branch of the repository is on a remote.
pub type OnARemote = Arc<dyn Fn(&str) -> Result<bool> + Send + Sync>;

/// The stores a repository's previews' events are committed to.
struct Store {
    repository: String,
    stores: Arc<Stores>,
    on_a_remote: OnARemote,
}

impl<C: Checkout> Previewed<C> {
    /// `checkout`, of the repository `repository` as sluice names it, each
    /// of its previews' acts committed to the store among `stores` of the
    /// preview's drive.
    pub fn new(
        checkout: C,
        repository: &str,
        stores: Arc<Stores>,
        on_a_remote: OnARemote,
    ) -> Previewed<C> {
        Previewed {
            checkout,
            store: Some(Store {
                repository: repository.to_owned(),
                stores,
                on_a_remote,
            }),
        }
    }

    /// `checkout` alone, committing to no store: a binding made outside the
    /// host process.
    pub fn alone(checkout: C) -> Previewed<C> {
        Previewed {
            checkout,
            store: None,
        }
    }

    /// The checkout seam it holds.
    pub fn checkout(&self) -> &C {
        &self.checkout
    }

    /// The record of the preview `name` before a call that may let it go,
    /// where there is a store to commit to and `name` is a preview's; none
    /// otherwise. A record that cannot be read is said, and the call goes
    /// on with no event.
    fn before(&self, name: &str) -> Option<(&Store, PreviewPlace)> {
        let store = self.store.as_ref()?;
        if !name.starts_with(PREVIEW) {
            return None;
        }
        match self.checkout.previews() {
            Ok(previews) => previews
                .into_iter()
                .find(|p| p.name == name)
                .map(|p| (store, p)),
            Err(error) => {
                store.stores.say(&format!(
                    "no store holds the events of {}'s preview {name}, whose record could not be \
                     read: {error:#}",
                    store.repository,
                ));
                None
            }
        }
    }

    /// Lets go of the preview `name` by `act`, given why: `end`, noted on its
    /// record before anything goes, so that a host that stops in between
    /// leaves the reason. What the host then finds of such a preview ends it
    /// for the reason noted. The checkout takes the note back where its
    /// release command or the end of its containers failed. A preview
    /// whose command never started has no end, but for a member's that a
    /// person lets go, whose ask would start it again; and one that failed
    /// has had it.
    fn let_go<T>(
        &self,
        name: &str,
        end: PreviewEnd,
        act: impl FnOnce(PreviewEnd) -> Result<T>,
    ) -> Result<T> {
        let by_name = matches!(end, PreviewEnd::Released | PreviewEnd::CleanupWaived);
        let Some((store, p)) = self
            .before(name)
            .filter(|(_, p)| p.id.is_some() && p.failed.is_none())
            .filter(|(_, p)| p.run.is_some() || (p.lease.is_some() && by_name))
        else {
            return act(end);
        };
        let end = match p.end {
            Some(noted) if end.found() => noted,
            _ => end,
        };
        let _releasing = store.stores.releasing(p.id.as_deref().unwrap_or_default());
        self.checkout.note_end(name, Some(end.clone()))?;
        let done = act(end);
        if let Err(error) = self.write_ended(store, true) {
            store.unread(&error);
        }
        done
    }

    /// Writes the end of each preview that ended, with what else the store
    /// lacks of it, and lets its record go once the store holds it.
    fn write_ended(&self, store: &Store, always: bool) -> Result<()> {
        for p in self.checkout.ended_previews()? {
            if let (true, Some(id)) = (store.write(&p, p.end.as_ref(), always), &p.id) {
                self.checkout.forget_ended(id)?;
            }
        }
        Ok(())
    }
}

impl Store {
    /// The preview `p`, of the id `id` and the drive `drive`, which ended for
    /// `end`, or stands.
    fn of<'a>(
        &'a self,
        p: &'a PreviewPlace,
        id: &'a str,
        drive: &'a Drive,
        end: Option<&'a PreviewEnd>,
    ) -> OfPreview<'a> {
        OfPreview {
            drive,
            id,
            branch: &p.branch,
            repository: &self.repository,
            started: Some(p).filter(|p| p.run.is_some()),
            end,
        }
    }

    /// Commits what the store of its drive lacks of the preview `p`, which
    /// ended for `end`, or stands; or says why it could not, naming the store
    /// and the preview: `always`, or where the same was not said before. It
    /// gives whether nothing was refused. But for `always`, one that was
    /// refused waits its time first. A record with no id has no event.
    fn write(&self, p: &PreviewPlace, end: Option<&PreviewEnd>, always: bool) -> bool {
        let Some(id) = &p.id else {
            return true;
        };
        if !always && self.stores.waits(id) {
            return false;
        }
        let drive = drive_of(p);
        let of = self.of(p, id, &drive, end);
        let written = self
            .stores
            .write_preview(&of, || (self.on_a_remote)(&p.branch));
        match &written {
            Ok(()) => self.stores.answered(id, true),
            // An act's own write is no further try of a store that refused
            // the pass's: the wait grows by the tries of the passes.
            Err(_) if always && self.stores.refuses(id) => {}
            Err(_) => self.stores.answered(id, false),
        }
        if let Err(error) = &written {
            let line = format!(
                "the store {} holds no event of {}'s preview {}, which stands: {error:#}",
                drive.store(),
                self.repository,
                p.name,
            );
            if self.stores.first(&line) || always {
                self.stores.say(&line);
            }
        }
        written.is_ok()
    }

    /// Whether the store of its drive lacks an event of the preview `p`, or
    /// does not read.
    fn owes(&self, p: &PreviewPlace) -> bool {
        let Some(id) = &p.id else {
            return false;
        };
        if self.stores.waits(id) {
            return false;
        }
        let drive = drive_of(p);
        let owes = self.stores.owes(&self.of(p, id, &drive, None));
        owes.unwrap_or(true)
    }

    /// Says that the records of the previews did not read.
    fn unread(&self, error: &anyhow::Error) {
        self.stores.say(&format!(
            "the records of {}'s previews could not be read: {error:#}",
            self.repository,
        ));
    }
}

/// The drive of the preview `p`.
fn drive_of(p: &PreviewPlace) -> Drive {
    p.drive.as_deref().map_or_else(Drive::local, Drive::named)
}

impl<C> std::ops::Deref for Previewed<C> {
    type Target = C;

    fn deref(&self) -> &C {
        &self.checkout
    }
}

impl<C: Checkout> Checkout for Previewed<C> {
    fn materialize(&self, name: &str, rev: &Rev, checkout: &Settings) -> Result<Place> {
        self.checkout.materialize(name, rev, checkout)
    }

    fn release(&self, name: &str) -> Result<()> {
        self.release_ran(name).map(|_| ())
    }

    /// A preview released through it, as the places profile releases one,
    /// ends `stopped`.
    fn release_ran(&self, name: &str) -> Result<bool> {
        self.let_go(name, PreviewEnd::Released, |_| {
            self.checkout.release_ran(name)
        })
    }

    fn ended_within(&self, name: &str, within: std::time::Duration) -> Result<bool> {
        self.checkout.ended_within(name, within)
    }

    fn ending(&self) -> Result<Vec<String>> {
        self.checkout.ending()
    }

    fn gone(&self, name: &str) -> Result<bool> {
        self.checkout.gone(name)
    }

    fn path(&self, name: &str) -> Result<Option<PathBuf>> {
        self.checkout.path(name)
    }

    fn free(&self, name: &str) -> Result<()> {
        self.let_go(name, PreviewEnd::CleanupWaived, |_| {
            self.checkout.free(name)
        })
    }

    fn release_gone(&self, name: &str) -> Result<GoneRelease> {
        self.let_go(name, PreviewEnd::CheckoutMissing, |_| {
            self.checkout.release_gone(name)
        })
    }

    fn remove_unnamed_scratch(&self) -> Result<Vec<PathBuf>> {
        self.checkout.remove_unnamed_scratch()
    }

    fn made(&self) -> Result<Vec<String>> {
        self.checkout.made()
    }

    fn adopt(&self, worktree: &str, branch: &str, checkout: &Settings, at: &str) -> Result<Place> {
        self.checkout.adopt(worktree, branch, checkout, at)
    }

    fn adopted(&self, worktree: &str) -> Result<Option<Adopted>> {
        self.checkout.adopted(worktree)
    }

    fn release_session(&self, name: &str, policy: Option<&ReleasePolicy>) -> Result<Released> {
        self.checkout.release_session(name, policy)
    }

    fn session_places(&self) -> Result<Vec<SessionPlace>> {
        self.checkout.session_places()
    }

    fn ran(&self, name: &str, last: &LastResult) -> Result<()> {
        self.checkout.ran(name, last)
    }

    fn checked(&self, name: &str, check: Option<&sluice_seams::BaseCheck>) -> Result<()> {
        self.checkout.checked(name, check)
    }

    fn checked_out(&self) -> Result<Vec<CheckedOut>> {
        self.checkout.checked_out()
    }

    fn preview(
        &self,
        name: &str,
        rev: &Rev,
        branch: &str,
        drive: Option<&str>,
        asked: Option<&Asked>,
        checkout: &Settings,
        addresses: &BTreeMap<String, String>,
        at: &str,
    ) -> Result<(Place, PreviewPlace)> {
        self.checkout
            .preview(name, rev, branch, drive, asked, checkout, addresses, at)
    }

    /// The preview's command started: `v8.PreviewStarted`, where the store
    /// holds none of it.
    fn preview_run(&self, name: &str, run: &RunHandle) -> Result<()> {
        self.checkout.preview_run(name, run)?;
        if let Some((store, p)) = self.before(name) {
            store.write(&p, None, true);
        }
        Ok(())
    }

    /// The preview read up and recorded so: `v8.PreviewReady`.
    fn preview_up(&self, name: &str, at: &str) -> Result<bool> {
        let recorded = self.checkout.preview_up(name, at)?;
        if let Some((store, p)) = self.before(name).filter(|_| recorded) {
            store.write(&p, None, true);
        }
        Ok(recorded)
    }

    fn previews(&self) -> Result<Vec<PreviewPlace>> {
        let mut previews = self.checkout.previews()?;
        if let Some(store) = &self.store {
            for p in &mut previews {
                p.releasing = p.id.as_ref().is_some_and(|id| store.stores.releases(id));
            }
        }
        Ok(previews)
    }

    fn note_end(&self, name: &str, end: Option<PreviewEnd>) -> Result<()> {
        self.checkout.note_end(name, end)
    }

    fn ended_previews(&self) -> Result<Vec<PreviewPlace>> {
        self.checkout.ended_previews()
    }

    fn forget_ended(&self, id: &str) -> Result<()> {
        self.checkout.forget_ended(id)
    }

    fn owes_events(&self) -> Result<bool> {
        let Some(store) = &self.store else {
            return Ok(false);
        };
        let due = |p: &PreviewPlace| !p.id.as_ref().is_some_and(|id| store.stores.waits(id));
        Ok(self.checkout.ended_previews()?.iter().any(due)
            || self.checkout.previews()?.iter().any(|p| store.owes(p)))
    }

    fn write_events(&self) -> Result<()> {
        let Some(store) = &self.store else {
            return Ok(());
        };
        self.write_ended(store, false)?;
        for p in self.checkout.previews()? {
            store.write(&p, None, false);
        }
        Ok(())
    }

    /// The preview released: `v8.PreviewEnded`, for the reason that `end`
    /// gives.
    fn release_preview(&self, name: &str, end: PreviewEnd, retries: u32) -> Result<bool> {
        self.let_go(name, end, |end| {
            self.checkout.release_preview(name, end, retries)
        })
    }
}
