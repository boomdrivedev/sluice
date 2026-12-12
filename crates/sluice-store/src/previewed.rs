//! The checkout seam that commits each act of a preview to the store of the
//! preview's drive, around the one that keeps the previews' records
//! (`sluices-store-records-a-preview-by-its-start-its-up-and-its-end`).
//!
//! A preview decides nothing, and no branch's log holds it: its record is
//! the checkout seam's. So, as [`crate::Recorded`] does for a branch's
//! records, this binding asks the seam it wraps, and once the seam's record
//! took a preview's act, commits that act's event to the store of the drive
//! the preview's caller named, or to `local` where it named none
//! (`a-previews-drive-is-the-one-its-caller-names`):
//!
//! | The seam's call | Event |
//! |---|---|
//! | `preview_run`, which keeps the command's run on the record | `v2.PreviewStarted` |
//! | `preview_up` that recorded the preview up | `v2.PreviewUp` |
//! | `release_preview` that released it, given no output | `v2.PreviewEnded`, `released` |
//! | `release_preview` that released it, given the command's output | `v2.PreviewEnded`, `failed` |
//! | `release` of a preview, which the profile releases as `release_preview` with no output | `v2.PreviewEnded`, `released` |
//! | `release_gone` of a preview, which frees it | `v2.PreviewEnded`, `gone` |
//! | `free` of a preview | `v2.PreviewEnded`, `accepted` |
//!
//! It reads the preview's record before the call, since a release removes
//! it, and commits only for a record that holds an id: one an earlier
//! sluice made has none. A start is committed only for a record that held
//! no run, and an end only for one that held a run and no failed command's
//! output, so a preview starts once and ends once. A call that fails
//! commits nothing. Each time is the binding's clock when it commits. A
//! commit that fails is said once on the host's log, naming the store and
//! the preview, and the call's answer stands.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::Result;
use sluice_core::preview::PREVIEW;
use sluice_seams::{
    Adopted, Asked, CheckedOut, Checkout, GoneRelease, LastResult, Place, PreviewPlace,
    ReleasePolicy, Released, Rev, RunHandle, SessionPlace, Settings,
};

use crate::drive::{Drive, Stores};
use crate::events::v2;
use crate::written::Event;

/// A checkout seam, `checkout`, whose previews' acts are committed to the
/// store of each preview's drive; or, with no store, the seam alone.
pub struct Previewed<C> {
    checkout: C,
    store: Option<Store>,
}

/// The stores a repository's previews' events are committed to.
struct Store {
    repository: String,
    stores: Arc<Stores>,
}

impl<C: Checkout> Previewed<C> {
    /// `checkout`, of the repository `repository` as sluice names it, each
    /// of its previews' acts committed to the store among `stores` of the
    /// preview's drive.
    pub fn new(checkout: C, repository: &str, stores: Arc<Stores>) -> Previewed<C> {
        Previewed {
            checkout,
            store: Some(Store {
                repository: repository.to_owned(),
                stores,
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

    /// The end of the preview `before` held, `how`, once a call that let it
    /// go has, where its record held a run and no failed command's output.
    fn ended(&self, before: Option<(&Store, PreviewPlace)>, how: v2::PreviewEndedHow) {
        let Some((store, p)) = before else {
            return;
        };
        if p.run.is_none() || p.failed.is_some() {
            return;
        }
        commit(store, &p, |id, at| {
            Event::PreviewEnded(v2::PreviewEnded {
                repository: v2::Repository(store.repository.clone()),
                preview: v2::Preview(id),
                how,
                ended_at: at,
            })
        });
    }
}

/// Commits the event `event` makes of the preview `p`'s id and the time
/// now to the store of its drive, where its record holds an id; or says
/// once why it could not, naming the store and the preview.
fn commit(store: &Store, p: &PreviewPlace, event: impl FnOnce(String, String) -> Event) {
    let Some(id) = p.id.clone() else {
        return;
    };
    let drive = p.drive.as_deref().map_or_else(Drive::local, Drive::named);
    let at = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    if let Err(error) = store.stores.commit(&drive, vec![event(id, at)]) {
        store.stores.say(&format!(
            "the store {} holds no event of {}'s preview {}, which stands: {error:#}",
            drive.store(),
            store.repository,
            p.name,
        ));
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
    /// ends `released`.
    fn release(&self, name: &str) -> Result<()> {
        let before = self.before(name);
        self.checkout.release(name)?;
        self.ended(before, v2::PreviewEndedHow::Released);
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
        self.ended(before, v2::PreviewEndedHow::Accepted);
        Ok(())
    }

    fn release_gone(&self, name: &str) -> Result<GoneRelease> {
        let before = self.before(name);
        let gone = self.checkout.release_gone(name)?;
        self.ended(before, v2::PreviewEndedHow::Gone);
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

    /// The preview's command started: `v2.PreviewStarted`, where its record
    /// held no run before.
    fn preview_run(&self, name: &str, run: &RunHandle) -> Result<()> {
        let before = self.before(name);
        self.checkout.preview_run(name, run)?;
        let Some((store, p)) = before.filter(|(_, p)| p.run.is_none()) else {
            return Ok(());
        };
        commit(store, &p, |id, at| {
            Event::PreviewStarted(v2::PreviewStarted {
                repository: v2::Repository(store.repository.clone()),
                branch: v2::Branch(p.branch.clone()),
                preview: v2::Preview(id),
                revision: v2::Revision(p.revision.0.clone()),
                addresses: p.addresses.clone(),
                started_at: at,
            })
        });
        Ok(())
    }

    /// The preview read up and recorded so: `v2.PreviewUp`.
    fn preview_up(&self, name: &str, at: &str) -> Result<bool> {
        let before = self.before(name);
        let recorded = self.checkout.preview_up(name, at)?;
        if let Some((store, p)) = before.filter(|_| recorded) {
            commit(store, &p, |id, at| {
                Event::PreviewUp(v2::PreviewUp {
                    repository: v2::Repository(store.repository.clone()),
                    preview: v2::Preview(id),
                    up_at: at,
                })
            });
        }
        Ok(recorded)
    }

    fn previews(&self) -> Result<Vec<PreviewPlace>> {
        self.checkout.previews()
    }

    /// The preview released: `v2.PreviewEnded`, `failed` where its
    /// command's output is given and `released` where none is.
    fn release_preview(&self, name: &str, failed: Option<&str>, retries: u32) -> Result<bool> {
        let before = self.before(name);
        let released = self.checkout.release_preview(name, failed, retries)?;
        if released {
            let how = match failed {
                Some(_) => v2::PreviewEndedHow::Failed,
                None => v2::PreviewEndedHow::Released,
            };
            self.ended(before, how);
        }
        Ok(released)
    }
}
