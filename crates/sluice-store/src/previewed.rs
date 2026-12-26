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
//! It reads the preview's record before the call, since a release removes
//! it, and commits only for a record that holds an id: one an earlier
//! sluice made has none. A start is committed only for a record that held
//! no run, and an end only for one that held a run and no failed command's
//! output, so a preview starts once and ends once. An event whose store
//! lacks the preview's start has the start committed before it. The end of an
//! ask's preview that the store refused is kept, and the ask's next pass
//! commits it ([`Stores::end_ask`]). A call that fails commits nothing. Each time is the stores' clock when it commits. A
//! commit that fails is said once on the host's log, naming the store and
//! the preview, and the call's answer stands. No event of a preview needs
//! the lead of its branch.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::Result;
use sluice_core::preview::PREVIEW;
use sluice_seams::{
    Adopted, Asked, CheckedOut, Checkout, GoneRelease, LastResult, Place, PreviewEnd, PreviewPlace,
    ReleasePolicy, Released, Rev, RunHandle, SessionPlace, Settings,
};

use crate::drive::{Drive, Stores};
use sluice_events::v8::PreviewEndedReason as Reason;

/// What every event of a preview says beside its own fields and its id.
pub(crate) struct Says {
    pub at: String,
    pub branch: String,
    pub branch_has_remote: bool,
    pub cause: String,
    pub host: String,
    pub preview_id: String,
    pub repository: String,
}

/// What an event says of a preview.
#[derive(Clone, Copy)]
pub(crate) enum Act {
    Started,
    Ready,
    Ended(End),
}

/// How a preview ended.
#[derive(Clone, Copy, Debug)]
pub(crate) enum End {
    /// A person let it go by name.
    Released,
    /// A member asked for its stop.
    StopRequested,
    Expired,
    HostRestarted,
    CommandFailed,
    CheckoutMissing,
    CleanupWaived,
}

impl End {
    /// The reason that its event gives.
    pub fn reason(self) -> Reason {
        match self {
            End::Released | End::StopRequested => Reason::Stopped,
            End::Expired => Reason::Expired,
            End::HostRestarted => Reason::HostRestarted,
            End::CommandFailed => Reason::CommandFailed,
            End::CheckoutMissing => Reason::CheckoutMissing,
            End::CleanupWaived => Reason::CleanupWaived,
        }
    }
}

/// The preview that an event is of.
pub(crate) struct OfPreview<'a> {
    pub drive: &'a Drive,
    pub id: &'a str,
    pub branch: &'a str,
    pub repository: &'a str,
    /// Its record, where its command started.
    pub started: Option<&'a PreviewPlace>,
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

    /// The end of the preview `before` held, `end`, once a call that let it
    /// go has, where its record held a run and no failed command's output.
    fn ended(&self, before: Option<(&Store, PreviewPlace)>, end: End) {
        let Some((store, p)) = before else {
            return;
        };
        if p.run.is_some() && p.failed.is_none() && !store.write(&p, Act::Ended(end)) {
            store.stores.refused_end(end, &p);
        }
    }
}

impl Store {
    /// Commits what `act` says of the preview `p`, which has started, to the
    /// store of its drive, where its record holds an id; or says once why it
    /// could not, naming the store and the preview. It gives whether nothing
    /// was refused.
    fn write(&self, p: &PreviewPlace, act: Act) -> bool {
        let Some(id) = &p.id else {
            return true;
        };
        let drive = p.drive.as_deref().map_or_else(Drive::local, Drive::named);
        let of = OfPreview {
            drive: &drive,
            id,
            branch: &p.branch,
            repository: &self.repository,
            started: Some(p),
        };
        let written = self
            .stores
            .write_preview(&of, act, || (self.on_a_remote)(&p.branch));
        if let Err(error) = &written {
            self.stores.say(&format!(
                "the store {} holds no event of {}'s preview {}, which stands: {error:#}",
                drive.store(),
                self.repository,
                p.name,
            ));
        }
        written.is_ok()
    }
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

    /// A preview released through it, as the places profile releases one,
    /// ends `stopped`.
    fn release(&self, name: &str) -> Result<()> {
        let before = self.before(name);
        self.checkout.release(name)?;
        self.ended(before, End::Released);
        Ok(())
    }

    fn gone(&self, name: &str) -> Result<bool> {
        self.checkout.gone(name)
    }

    fn path(&self, name: &str) -> Result<Option<PathBuf>> {
        self.checkout.path(name)
    }

    fn free(&self, name: &str) -> Result<()> {
        let before = self.before(name);
        self.checkout.free(name)?;
        self.ended(before, End::CleanupWaived);
        Ok(())
    }

    fn release_gone(&self, name: &str) -> Result<GoneRelease> {
        let before = self.before(name);
        let gone = self.checkout.release_gone(name)?;
        self.ended(before, End::CheckoutMissing);
        Ok(gone)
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

    /// The preview's command started: `v8.PreviewStarted`, where its record
    /// held no run before.
    fn preview_run(&self, name: &str, run: &RunHandle) -> Result<()> {
        let before = self.before(name);
        self.checkout.preview_run(name, run)?;
        if let Some((store, p)) = before.filter(|(_, p)| p.run.is_none()) {
            store.write(&p, Act::Started);
        }
        Ok(())
    }

    /// The preview read up and recorded so: `v8.PreviewReady`.
    fn preview_up(&self, name: &str, at: &str) -> Result<bool> {
        let before = self.before(name);
        let recorded = self.checkout.preview_up(name, at)?;
        if let Some((store, p)) = before.filter(|_| recorded) {
            store.write(&p, Act::Ready);
        }
        Ok(recorded)
    }

    fn previews(&self) -> Result<Vec<PreviewPlace>> {
        self.checkout.previews()
    }

    /// The preview released: `v8.PreviewEnded`, for the reason that `end`
    /// gives.
    fn release_preview(&self, name: &str, end: PreviewEnd<'_>, retries: u32) -> Result<bool> {
        let before = self.before(name);
        let released = self.checkout.release_preview(name, end, retries)?;
        if released {
            self.ended(
                before,
                match end {
                    PreviewEnd::Released => End::Released,
                    PreviewEnd::StopRequested => End::StopRequested,
                    PreviewEnd::Expired => End::Expired,
                    PreviewEnd::HostRestarted(_) => End::HostRestarted,
                    PreviewEnd::CommandFailed(_) => End::CommandFailed,
                },
            );
        }
        Ok(released)
    }
}
