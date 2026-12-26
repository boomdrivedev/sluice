//! The ref on the remote that names a branch's lead,
//! `refs/sluice/lead/<branch>`
//! (`a-ref-on-the-remote-names-a-branchs-lead@0b2ac5d04332`). The store
//! decides who leads. The ref only stops a late push: each landing moves
//! the branch and the ref in one atomic push, leased on both, so a host
//! that slept while another took the lead moves neither.
//!
//! The ref holds a commit with no parent, whose one file, [`FILE`], names
//! the lead's copy of the store, its host and the count of its take. A
//! landing's commit names the landing too, so each is a commit of its own
//! and a lease on one is a lease on that landing. Its author and its time
//! are fixed, so one lead and one landing make one commit wherever and
//! whenever they are written.
//!
//! A push is never made again here. One that the remote refused, or whose
//! answer was not read, is settled by reading both refs
//! (`a-push-is-tried-again-only-with-its-first-lease`). What a refusal
//! means is read from what the refs hold: a ref that names another host is
//! a lost lead, never a refusal of the work.
//!
//! The way to the remote is [`Remote`], which each call goes through with
//! its limit, its credentials and its retries. sluice halts no call to a
//! remote: its limit alone stops one, and a push so stopped has no answer.

use std::process::Output;

use anyhow::{anyhow, bail, Context, Result};
use serde::{Deserialize, Serialize};
use sluice_seams::{Branch as _, Holder, Landed, Over, Rev, Taken};

use super::local_refs::LocalRefs;
use super::pushed_refs::refusal;
use crate::identity::Author;

/// The file of the ref's commit that names the lead.
const FILE: &str = "lead.json";

/// The one form that [`FILE`] has.
const SCHEMA: &str = "sluice/lead@1";

/// A branch's lead ref as read: the commit that it holds, which the next
/// push is leased on, and who that commit names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lead {
    pub at: Rev,
    pub holder: Holder,
}

/// One ref of a push that moves several together: moved only from `from`,
/// or from its absence where that is `None`, to `to`, or removed where that
/// is `None`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub name: String,
    pub from: Option<Rev>,
    pub to: Option<Rev>,
}

/// Where a push by a branch's lead takes the branch.
#[derive(Clone, Copy)]
enum Goes<'a> {
    /// To this commit, its landing.
    To(&'a Rev),
    /// Away: it is removed.
    Away,
    /// To this other name, at the commit that it is at.
    Aside(&'a str),
}

/// How a push of several refs was answered.
pub enum Answer {
    /// The remote took it.
    Taken,
    /// The remote refused it, or it failed before the remote judged it:
    /// git's output.
    Refused(Output),
    /// Whether the remote took it is not known: git's output.
    Unread(Output),
}

/// The way to the remote that this module's calls go: the branch's pushed
/// refs, or a test's.
pub trait Remote {
    /// The remote's name.
    fn name(&self) -> &str;

    /// The host's repository.
    fn local(&self) -> &LocalRefs;

    /// Fetch the remote's ref `name` into the local ref `into`, which it
    /// replaces; `None` where the remote has no such ref.
    fn fetch(&self, name: &str, into: &str) -> Result<Option<Rev>>;

    /// Push `steps` with the arguments of [`line`], tried again with the
    /// same leases only where the remote never judged it or refused its
    /// credential.
    fn push_together(&self, steps: &[Step]) -> Result<Answer>;
}

/// `git push --porcelain --no-verify --atomic
/// --force-with-lease=<ref>:<expected>... <remote> <refspecs>`, after
/// `git`: every step moves or none does, and each has its lease.
pub fn line(remote: &str, steps: &[Step]) -> Vec<String> {
    let text = |rev: &Option<Rev>| rev.as_ref().map_or(String::new(), Rev::to_string);
    let mut line: Vec<String> = ["push", "--porcelain", "--no-verify", "--atomic"]
        .map(String::from)
        .into();
    line.extend(
        steps
            .iter()
            .map(|s| format!("--force-with-lease={}:{}", s.name, text(&s.from))),
    );
    line.push(remote.into());
    line.extend(steps.iter().map(|s| format!("{}:{}", text(&s.to), s.name)));
    line
}

/// The ref that names the lead of `branch`.
pub fn lead_ref(branch: &str) -> String {
    format!("refs/sluice/lead/{branch}")
}

/// The lead refs of one remote.
pub struct LeadRefs<'a> {
    remote: &'a dyn Remote,
}

impl<'a> LeadRefs<'a> {
    pub fn new(remote: &'a dyn Remote) -> LeadRefs<'a> {
        LeadRefs { remote }
    }

    /// Who the remote's lead ref of `branch` names now, fetched; `None`
    /// where the remote has no such ref. A ref whose form this sluice does
    /// not read is an error, and nothing writes over it.
    pub fn read(&self, branch: &str) -> Result<Option<Lead>> {
        let copy = self.copy(branch);
        match self.remote.fetch(&lead_ref(branch), &copy)? {
            Some(at) => self.named_by(branch, at).map(Some),
            None => {
                self.remote.local().delete_ref(&copy)?;
                Ok(None)
            }
        }
    }

    /// Who the lead ref of `branch` named when this host last read or moved
    /// it, with no fetch.
    pub fn held(&self, branch: &str) -> Result<Option<Lead>> {
        match self.remote.local().read_ref(&self.copy(branch))? {
            Some(at) => self.named_by(branch, at).map(Some),
            None => Ok(None),
        }
    }

    /// Name `by` the lead of `branch`, at a change of lead whose event
    /// stands. The ref is read, and written only where it is absent or
    /// names a holder that `over` allows, leased on what was read. One that
    /// names `by` already is done, so a take that stopped is finished by
    /// the same call.
    pub fn take(&self, branch: &str, by: &Holder, over: Over<'_>) -> Result<Taken> {
        let found = self.read(branch)?;
        if let Some(lead) = &found {
            if lead.holder == *by {
                return Ok(Taken::Named);
            }
            if !over.allows(&lead.holder, by) {
                return Ok(Taken::Held(lead.holder.clone()));
            }
            if lead.holder.take >= by.take {
                match over {
                    Over::Store(_) => return Ok(Taken::Held(lead.holder.clone())),
                    // A person's move is no lost race: its take has to
                    // count on from the one it was shown.
                    Over::Shown(_) => bail!(
                        "{} on {} names take {} of {}, and take {} of {} is not above it",
                        lead_ref(branch),
                        self.remote.name(),
                        lead.holder.take,
                        lead.holder.host,
                        by.take,
                        by.host
                    ),
                }
            }
        }
        let next = self.write(branch, by, None)?;
        let from = found.map(|lead| lead.at);
        let step = Step {
            name: lead_ref(branch),
            from: from.clone(),
            to: Some(next.clone()),
        };
        let (out, unread) = match self.remote.push_together(&[step])? {
            Answer::Taken => {
                self.remote.local().write_ref(&self.copy(branch), &next)?;
                return Ok(Taken::Named);
            }
            Answer::Refused(out) => (out, false),
            Answer::Unread(out) => (out, true),
        };
        if !unread && refusals(&out).is_empty() {
            bail!("{}", self.failed(&lead_ref(branch), &out));
        }
        let now = match self.read(branch) {
            Ok(now) => now,
            Err(e) if unread => return Ok(Taken::Unanswered(unanswered(&out, &format!("{e:#}")))),
            Err(e) => return Err(e),
        };
        match now {
            Some(lead) if lead.holder == *by => Ok(Taken::Named),
            now if now.as_ref().map(|lead| &lead.at) == from.as_ref() => match unread {
                true => Ok(Taken::Unanswered(unanswered(
                    &out,
                    "the ref is where it was",
                ))),
                false => Ok(Taken::Refused(words(&out))),
            },
            Some(lead) => Ok(Taken::Held(lead.holder)),
            None => bail!(
                "{} was removed from {} while {} took the lead",
                lead_ref(branch),
                self.remote.name(),
                by.host
            ),
        }
    }

    /// Land `to` on `branch` as `by`, its lead: the branch moved from
    /// `from`, and the lead ref from the commit that this host last knew it
    /// at, in one atomic push.
    pub fn land(&self, branch: &str, by: &Holder, from: &Rev, to: &Rev) -> Result<Landed> {
        self.shift(branch, by, from, Goes::To(to))
    }

    /// Remove `branch` from `from` as `by`, and its lead ref with it, in one
    /// atomic push, and then this host's copies of both. A branch that
    /// nobody ever led has no lead ref, and goes alone.
    pub fn remove(&self, branch: &str, by: &Holder, from: &Rev) -> Result<Landed> {
        self.shift(branch, by, from, Goes::Away)
    }

    /// Move `branch`, at `from`, to the name `name` as `by`: one atomic push
    /// makes `name` there, leased on its absence, and removes the branch and
    /// its lead ref. Then this host's copies move too, its own branch at the
    /// commit that it holds.
    pub fn set_aside(&self, branch: &str, name: &str, by: &Holder, from: &Rev) -> Result<Landed> {
        self.shift(branch, by, from, Goes::Aside(name))
    }

    fn shift(&self, branch: &str, by: &Holder, from: &Rev, goes: Goes<'_>) -> Result<Landed> {
        let to = match goes {
            Goes::To(to) => Some(to),
            Goes::Away | Goes::Aside(_) => None,
        };
        // This host moved the ref last, or lost it, which the lease finds.
        // Only a copy that does not name it is worth a fetch.
        let lead = match self.held(branch)? {
            Some(lead) if lead.holder == *by => Some(lead),
            _ => self.read(branch)?,
        };
        match &lead {
            Some(lead) if lead.holder != *by => return Ok(Landed::Lost(Some(lead.holder.clone()))),
            None if to.is_some() => return Ok(Landed::Lost(None)),
            _ => {}
        }
        let next = to.map(|to| self.write(branch, by, Some(to))).transpose()?;
        let mut steps = vec![Step {
            name: format!("refs/heads/{branch}"),
            from: Some(from.clone()),
            to: to.cloned(),
        }];
        if let Goes::Aside(name) = goes {
            steps.push(Step {
                name: format!("refs/heads/{name}"),
                from: None,
                to: Some(from.clone()),
            });
        }
        if let Some(lead) = &lead {
            steps.push(Step {
                name: lead_ref(branch),
                from: Some(lead.at.clone()),
                to: next.clone(),
            });
        }
        let (out, unread) = match self.remote.push_together(&steps)? {
            Answer::Taken => {
                self.renamed(branch, goes, from)?;
                self.moved(branch, to, next.as_ref())?;
                return Ok(Landed::Moved);
            }
            Answer::Refused(out) => (out, false),
            Answer::Unread(out) => (out, true),
        };
        // Nothing the remote judged: the landing waits for its next step.
        if !unread && refusals(&out).is_empty() {
            bail!("{}", self.failed(branch, &out));
        }
        let read = self.both(branch);
        let read = read.and_then(|(tip, now)| Ok((tip, now, self.beside(goes)?)));
        let (tip, now, beside) = match read {
            Ok(read) => read,
            Err(e) if unread => return Ok(Landed::Unanswered(unanswered(&out, &format!("{e:#}")))),
            Err(e) => return Err(e),
        };
        // The refs moved together, so either one shows the move. A branch
        // that moved on since holds the landing in its history.
        let done = match (goes, &tip) {
            (Goes::Away, tip) => tip.is_none(),
            (Goes::Aside(_), tip) => tip.is_none() && beside.as_ref() == Some(from),
            (Goes::To(_), _) if now.is_some() && now.as_ref().map(|l| &l.at) == next.as_ref() => {
                true
            }
            (Goes::To(to), Some(tip)) => tip == to || self.remote.local().contains(tip, to)?,
            (Goes::To(_), None) => false,
        };
        if done {
            if to.is_none() {
                self.renamed(branch, goes, from)?;
                self.moved(branch, None, None)?;
            }
            return Ok(Landed::Moved);
        }
        let ours = now.as_ref().is_some_and(|l| l.holder == *by);
        if !ours && (lead.is_some() || now.is_some()) {
            return Ok(Landed::Lost(now.map(|l| l.holder)));
        }
        if tip.as_ref() != Some(from) {
            return Ok(Landed::Elsewhere(tip));
        }
        if now != lead {
            bail!(
                "{} on {} names {} at another commit than this host pushed from, so the next \
                 step pushes from there",
                lead_ref(branch),
                self.remote.name(),
                by.host
            );
        }
        if let (Goes::Aside(name), Some(at)) = (goes, &beside) {
            bail!(
                "{name} was made on {} at {at} meanwhile, so {branch} stays where it was; ask again",
                self.remote.name()
            );
        }
        if unread {
            return Ok(Landed::Unanswered(unanswered(
                &out,
                "both refs are where they were",
            )));
        }
        // Both refs are where the push expected them. The forge's refusal of
        // the branch is a refusal of the work; one of the lead ref alone, or
        // git's own, is a failure that blames nobody.
        match refusals(&out).iter().any(|r| {
            r.name.starts_with("refs/heads/") && r.why.contains("[remote rejected]") && !r.follows()
        }) {
            true => Ok(Landed::Refused(words(&out))),
            false => bail!("{}", self.failed(branch, &out)),
        }
    }

    /// The branch's tip and its lead ref as the remote holds them now, each
    /// fetched into this host's copy.
    fn both(&self, branch: &str) -> Result<(Option<Rev>, Option<Lead>)> {
        let tracking = self.tracking(branch);
        let tip = self
            .remote
            .fetch(&format!("refs/heads/{branch}"), &tracking)?;
        if tip.is_none() {
            self.remote.local().delete_ref(&tracking)?;
        }
        Ok((tip, self.read(branch)?))
    }

    /// The commit of the name that a branch goes aside to, as the remote holds
    /// it now, fetched into this host's copy.
    fn beside(&self, goes: Goes<'_>) -> Result<Option<Rev>> {
        let Goes::Aside(name) = goes else {
            return Ok(None);
        };
        let tracking = self.tracking(name);
        let heads = format!("refs/heads/{name}");
        let at = self.remote.fetch(&heads, &tracking)?;
        if at.is_none() {
            self.remote.local().delete_ref(&tracking)?;
        }
        Ok(at)
    }

    /// This host's copies of a branch that went aside from `from`, made under
    /// its new name before those under the old one go. Its own branch keeps
    /// the commit that it holds, which can be another.
    fn renamed(&self, branch: &str, goes: Goes<'_>, from: &Rev) -> Result<()> {
        let Goes::Aside(name) = goes else {
            return Ok(());
        };
        let local = self.remote.local();
        local.write_ref(&self.tracking(name), from)?;
        match local.held(branch)? {
            Some(own) => local.write_ref(&format!("refs/heads/{name}"), &own),
            None => Ok(()),
        }
    }

    /// This host's copies of what a push moved: what the remote took is what
    /// a read with no fetch finds. A removed branch leaves none.
    fn moved(&self, branch: &str, to: Option<&Rev>, next: Option<&Rev>) -> Result<()> {
        let local = self.remote.local();
        let set = |name: &str, to: Option<&Rev>| match to {
            Some(to) => local.write_ref(name, to),
            None => local.delete_ref(name),
        };
        if to.is_none() {
            local.delete_ref(&format!("refs/heads/{branch}"))?;
        }
        set(&self.tracking(branch), to)?;
        set(&self.copy(branch), next)
    }

    /// This host's copy of the lead ref, beside its copies of the remote's
    /// other refs of sluice.
    fn copy(&self, branch: &str) -> String {
        format!("refs/sluice-fetched/{}/lead/{branch}", self.remote.name())
    }

    fn tracking(&self, branch: &str) -> String {
        format!("refs/remotes/{}/{branch}", self.remote.name())
    }

    fn failed(&self, what: &str, out: &Output) -> String {
        format!(
            "pushing {what} to {} failed: {}",
            self.remote.name(),
            words(out)
        )
    }

    /// The lead that the commit `at` of `branch`'s lead ref names.
    fn named_by(&self, branch: &str, at: Rev) -> Result<Lead> {
        let holder = self
            .remote
            .local()
            .read_file(&at, FILE)
            .and_then(|bytes| read(&bytes.ok_or_else(|| anyhow!("its commit has no {FILE}"))?))
            .with_context(|| {
                format!(
                    "{} on {} is at {at}, which this sluice cannot read as a lead",
                    lead_ref(branch),
                    self.remote.name()
                )
            })?;
        Ok(Lead { at, holder })
    }

    /// The commit that names `holder` the lead of `branch`, at the landing
    /// `landed` where it goes with one, written with no process.
    fn write(&self, branch: &str, holder: &Holder, landed: Option<&Rev>) -> Result<Rev> {
        use gix::objs::tree::EntryKind;
        let bytes = written(holder, landed)?;
        let repo = self.remote.local().repository().to_thread_local();
        let blob = repo
            .write_blob(&bytes)
            .map_err(|e| anyhow!("writing a blob: {e}"))?
            .detach();
        let mut tree = repo
            .edit_tree(gix::ObjectId::empty_tree(gix::hash::Kind::Sha1))
            .map_err(|e| anyhow!("making a tree: {e}"))?;
        tree.upsert(FILE, EntryKind::Blob, blob)
            .map_err(|e| anyhow!("putting {FILE} in a tree: {e}"))?;
        let tree = tree
            .write()
            .map_err(|e| anyhow!("writing a tree: {e}"))?
            .detach();
        let sluice = Author::sluice();
        let who = gix::actor::Signature {
            name: sluice.name.as_str().into(),
            email: sluice.email.as_str().into(),
            time: gix::date::Time {
                seconds: 0,
                offset: 0,
            },
        };
        let commit = gix::objs::Commit {
            tree,
            parents: Default::default(),
            author: who.clone(),
            committer: who,
            encoding: None,
            message: format!("sluice: {} leads {branch}\n", holder.host).into(),
            extra_headers: vec![],
        };
        let id = repo
            .write_object(&commit)
            .map_err(|e| anyhow!("writing a commit: {e}"))?;
        Ok(Rev::new(id.to_string()))
    }
}

/// [`FILE`] as it is written.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Form {
    schema: String,
    client: String,
    host: String,
    take: u64,
    /// The landing that the ref moved with; `None` at a change of lead.
    landed: Option<String>,
}

impl Form {
    /// Refused where a field holds what sluice never writes: the ref is on
    /// a remote that others can write, and its names are shown to people.
    fn checked(self) -> Result<Form> {
        if self.schema != SCHEMA {
            bail!("its schema is {:?}, not {SCHEMA:?}", self.schema);
        }
        for (field, name) in [("client", &self.client), ("host", &self.host)] {
            if name.trim().is_empty() || name.chars().any(char::is_control) {
                bail!("its {field} {name:?} is no name");
            }
        }
        if self.take == 0 {
            bail!("its take is 0, and the first take is 1");
        }
        if let Some(landed) = &self.landed {
            gix::ObjectId::from_hex(landed.as_bytes())
                .map_err(|e| anyhow!("its landing {landed:?} is no commit: {e}"))?;
        }
        Ok(self)
    }
}

/// The bytes that name `holder`, and `landed` where there is one.
fn written(holder: &Holder, landed: Option<&Rev>) -> Result<Vec<u8>> {
    let form = Form {
        schema: SCHEMA.into(),
        client: holder.client.clone(),
        host: holder.host.clone(),
        take: holder.take,
        landed: landed.map(Rev::to_string),
    }
    .checked()
    .context("naming the lead")?;
    let mut bytes = serde_json::to_vec(&form)?;
    bytes.push(b'\n');
    Ok(bytes)
}

/// The holder that `bytes` name; an error for any other form.
fn read(bytes: &[u8]) -> Result<Holder> {
    let form: Form = serde_json::from_slice(bytes).context("its form is not a lead's")?;
    let form = form.checked()?;
    Ok(Holder {
        client: form.client,
        host: form.host,
        take: form.take,
    })
}

/// One ref that a push's porcelain says was refused, and why.
struct RefRefused {
    name: String,
    why: String,
}

impl RefRefused {
    /// Whether it was refused only since another ref of the push was: git
    /// and the remote each say `atomic` of it, and of no other refusal.
    fn follows(&self) -> bool {
        self.why.contains("atomic")
    }
}

/// Each ref that `out`, a failed `git push --porcelain`, says was refused,
/// `!\t<from>:<to>\t<summary>`. None means that the remote judged no ref.
fn refusals(out: &Output) -> Vec<RefRefused> {
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| {
            let (refspec, why) = l.strip_prefix("!\t")?.split_once('\t')?;
            Some(RefRefused {
                name: refspec.rsplit(':').next()?.to_string(),
                why: why.to_string(),
            })
        })
        .collect()
}

/// Why a push failed, in the remote's words and git's, without the refs
/// that were refused only for another's sake.
fn words(out: &Output) -> String {
    let kept: Vec<String> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter(|l| !(l.starts_with('!') && l.contains("atomic")))
        .map(str::to_string)
        .collect();
    refusal(&Output {
        status: out.status,
        stdout: kept.join("\n").into_bytes(),
        stderr: out.stderr.clone(),
    })
}

/// A push with no answer, and what reading the refs then said.
fn unanswered(out: &Output, holds: &str) -> String {
    let said = words(out);
    match said.is_empty() {
        true => format!("the push went unanswered, and {holds}"),
        false => format!("{said}; the push went unanswered, and {holds}"),
    }
}

#[cfg(test)]
mod tests;
