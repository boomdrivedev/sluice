//! `sluice branch create` and `sluice branch delete`: sluice makes and
//! removes the branches it lands on, on their remote when their policy
//! names one and in local refs otherwise. `sluice branch set-aside`: a branch
//! whose work ended gives up its name to a new one. `sluice branch accept`: the
//! operator accepts the revision a branch is read at, where that revision
//! lacks the branch's last landing and sluice holds the branch. `sluice
//! branch lead`: who leads a branch, and the operator's move of the lead to
//! this host from one whose store does not sync with this one's
//! (`one-lead-advances-a-branch-at-a-time@49c042012573`).

use std::collections::BTreeSet;
use std::io::Write;

use anyhow::Result;
use sluice_core::branches::{AcceptRefusal, AsideRefusal, InUse, MakeRefusal, RemoveRefusal};
use sluice_core::{LeadMoved, Sluice};
use sluice_seams::{Holder, Rev};

use crate::told::{self, Kind};
use crate::{BranchCommand, CONFLICT};

pub fn run(s: &Sluice<'_>, command: BranchCommand, out: &mut dyn Write) -> Result<i32> {
    match command {
        BranchCommand::Create { branch, from, json } => create(s, &branch, &from, json, out),
        BranchCommand::Delete { branch, into, json } => delete(s, &branch, &into, json, out),
        BranchCommand::SetAside { branch, json } => set_aside(s, &branch, json, out),
        BranchCommand::Accept {
            branch,
            revision,
            json,
        } => accept(s, &branch, &revision, json, out),
        BranchCommand::Lead { branch, from, json } => lead(s, &branch, from.as_deref(), json, out),
    }
}

fn create(
    s: &Sluice<'_>,
    branch: &str,
    from: &str,
    json: bool,
    out: &mut dyn Write,
) -> Result<i32> {
    let refusal = match s.make_branch(branch, from)? {
        Ok(at) => {
            if json {
                let doc = serde_json::json!({ "branch": branch, "created": at, "from": from });
                writeln!(out, "{}", crate::json::pretty(&doc)?)?;
            } else {
                writeln!(out, "created {branch} at {at}, {from}'s revision")?;
            }
            return Ok(0);
        }
        Err(r) => r,
    };
    let (kind, text) = match refusal {
        MakeRefusal::Busy => (
            Kind::Refused,
            format!("refused: a step holds {branch}; ask again"),
        ),
        MakeRefusal::NoFrom => (Kind::NotFound, format!("no branch {from}")),
        MakeRefusal::FromNotManaged => (
            Kind::Refused,
            format!("refused: no [branches] table in .config/sluice.toml on {from} names {from}"),
        ),
        MakeRefusal::NotManaged => (
            Kind::Refused,
            format!("refused: no [branches] table in .config/sluice.toml on {from} names {branch}"),
        ),
        MakeRefusal::Queued(ids) => (
            Kind::Refused,
            format!(
                "refused: {branch}'s records still queue {}; withdraw them first",
                crate::hashes(&ids, None, &mut BTreeSet::new())
            ),
        ),
        MakeRefusal::Led(lead) => (
            Kind::Refused,
            format!("refused: {} leads {branch}; make it there", lead.host),
        ),
        MakeRefusal::Present(at) => return taken(s, branch, at.as_ref(), json, out),
    };
    told::tell(out, json, kind, &text, &[format!("sluice status {branch}")])?;
    Ok(exit(kind))
}

/// The refusal of a name that a branch holds: what uses that branch, where
/// something does, and the command that frees the name.
fn taken(
    s: &Sluice<'_>,
    branch: &str,
    at: Option<&Rev>,
    json: bool,
    out: &mut dyn Write,
) -> Result<i32> {
    let frees = format!("sluice branch set-aside {branch}");
    let used = s.in_use(branch)?;
    let at = at.map_or(String::new(), |at| format!(", at {at}"));
    let there = format!("refused: {branch} is already there{at}");
    let text = match &used {
        None => {
            format!("{there}; `{frees}` moves it aside with every commit on it, and frees the name")
        }
        Some(used) => format!(
            "{there}, and {}; once nothing uses it, `{frees}` moves it aside with every commit \
             on it, and frees the name",
            uses(branch, used)
        ),
    };
    let next = [frees.clone(), format!("sluice status {branch}")];
    let mut more = serde_json::json!({ "frees_name": frees });
    if let Some(used) = &used {
        more["in_use"] = used_json(used);
    }
    refuse(out, json, &text, &next, more)
}

/// What uses `branch`, in words.
fn uses(branch: &str, used: &InUse) -> String {
    match used {
        InUse::Submissions(ids) => format!(
            "{} {} open on it",
            crate::hashes(ids, None, &mut BTreeSet::new()),
            if ids.len() == 1 { "is" } else { "are" }
        ),
        InUse::Worktree(path) => format!("the worktree {path} is on it"),
        InUse::Led(host) => format!("{host} leads {branch}"),
    }
}

fn used_json(used: &InUse) -> serde_json::Value {
    match used {
        InUse::Submissions(ids) => serde_json::json!({ "submissions": ids }),
        InUse::Worktree(path) => serde_json::json!({ "worktree": path }),
        InUse::Led(host) => serde_json::json!({ "host": host }),
    }
}

/// Refuse with `text`, or with `json` its document with the fields of `more`
/// in its error.
fn refuse(
    out: &mut dyn Write,
    json: bool,
    text: &str,
    next: &[String],
    more: serde_json::Value,
) -> Result<i32> {
    if !json {
        writeln!(out, "{text}")?;
        return Ok(exit(Kind::Refused));
    }
    let mut doc = told::document(Kind::Refused, text, next);
    if let serde_json::Value::Object(more) = more {
        for (field, value) in more {
            doc["error"][field.as_str()] = value;
        }
    }
    writeln!(out, "{}", crate::json::line(&doc))?;
    Ok(exit(Kind::Refused))
}

fn set_aside(s: &Sluice<'_>, branch: &str, json: bool, out: &mut dyn Write) -> Result<i32> {
    let refusal = match s.set_aside_branch(branch)? {
        Ok(aside) => {
            let (to, at) = (&aside.to, &aside.at);
            if json {
                let doc = serde_json::json!({ "branch": branch, "set_aside_as": to, "at": at });
                writeln!(out, "{}", crate::json::pretty(&doc)?)?;
            } else {
                writeln!(
                    out,
                    "moved {branch} aside to {to}, at {at}; the name {branch} is free"
                )?;
            }
            return Ok(0);
        }
        Err(r) => r,
    };
    let next = [format!("sluice status {branch}")];
    let text = match refusal {
        AsideRefusal::Absent => {
            told::tell(
                out,
                json,
                Kind::NotFound,
                &format!("no branch {branch}"),
                &next,
            )?;
            return Ok(exit(Kind::NotFound));
        }
        AsideRefusal::InUse(used) => {
            let ends = match &used {
                InUse::Submissions(_) => "wait for the work to land, or withdraw it",
                InUse::Worktree(_) => "remove the worktree, or put it on another branch",
                InUse::Led(_) => {
                    "move it aside there, or ask again once that host wrote nothing on it for \
                     the lease"
                }
            };
            let text = format!(
                "refused: {branch} is in use: {}; {ends}",
                uses(branch, &used)
            );
            let more = serde_json::json!({ "in_use": used_json(&used) });
            return refuse(out, json, &text, &next, more);
        }
        AsideRefusal::Busy => format!("refused: a step holds {branch}; ask again"),
        AsideRefusal::LandingUnfinished => {
            format!("refused: a landing on {branch} is unfinished; the next round settles it")
        }
        AsideRefusal::NotAccepted => format!(
            "refused: {branch}'s policy does not list the key that this host signs with, so it \
             cannot take {branch} from the host that led it"
        ),
        AsideRefusal::Elsewhere(Some(at)) => {
            format!("refused: {branch} moved to {at} while it was being moved aside")
        }
        AsideRefusal::Elsewhere(None) => {
            format!("refused: {branch} went while it was being moved aside")
        }
    };
    told::tell(out, json, Kind::Refused, &text, &next)?;
    Ok(exit(Kind::Refused))
}

fn delete(
    s: &Sluice<'_>,
    branch: &str,
    into: &str,
    json: bool,
    out: &mut dyn Write,
) -> Result<i32> {
    let refusal = match s.remove_branch(branch, into)? {
        Ok(at) => {
            if json {
                let doc = serde_json::json!({ "branch": branch, "deleted": at, "into": into });
                writeln!(out, "{}", crate::json::pretty(&doc)?)?;
            } else {
                writeln!(
                    out,
                    "deleted {branch}, which was at {at}, landed into {into}"
                )?;
            }
            return Ok(0);
        }
        Err(r) => r,
    };
    let (kind, text) = match refusal {
        RemoveRefusal::Busy => (
            Kind::Refused,
            format!("refused: a step holds {branch}; ask again"),
        ),
        RemoveRefusal::Absent => (Kind::NotFound, format!("no branch {branch}")),
        RemoveRefusal::NoInto => (Kind::NotFound, format!("no branch {into}")),
        RemoveRefusal::Queued(ids) => (
            Kind::Refused,
            format!(
                "refused: {} still queued on {branch}; wait for them to land, or withdraw them",
                crate::hashes(&ids, None, &mut BTreeSet::new())
            ),
        ),
        RemoveRefusal::LandingUnfinished => (
            Kind::Refused,
            format!("refused: a landing on {branch} is unfinished; the next round settles it"),
        ),
        RemoveRefusal::NotLanded(at) => (
            Kind::Refused,
            format!("refused: {branch} at {at} has not landed into {into}; submit it there first"),
        ),
        RemoveRefusal::Led(lead) => (
            Kind::Refused,
            format!("refused: {} leads {branch}; delete it there", lead.host),
        ),
        RemoveRefusal::Elsewhere(at) => (
            Kind::Refused,
            match at {
                Some(at) => format!("refused: {branch} moved to {at} while it was being deleted"),
                None => format!("refused: {branch} went while it was being deleted"),
            },
        ),
    };
    told::tell(out, json, kind, &text, &[format!("sluice status {branch}")])?;
    Ok(exit(kind))
}

fn accept(
    s: &Sluice<'_>,
    branch: &str,
    revision: &str,
    json: bool,
    out: &mut dyn Write,
) -> Result<i32> {
    let refusal = match s.accept_branch(branch, revision)? {
        Ok(a) => {
            if json {
                let doc = serde_json::json!({
                    "branch": branch, "accepted": a.revision, "lacked": a.lacked,
                });
                writeln!(out, "{}", crate::json::pretty(&doc)?)?;
            } else {
                writeln!(
                    out,
                    "accepted {branch} at {}, which lacks the landing {}; \
                     the next round forms the queue on it",
                    a.revision, a.lacked
                )?;
            }
            return Ok(0);
        }
        Err(r) => r,
    };
    let (kind, text) = match refusal {
        AcceptRefusal::Busy => (
            Kind::Refused,
            format!("refused: a step holds {branch}; ask again"),
        ),
        AcceptRefusal::Absent => (Kind::NotFound, format!("no branch {branch}")),
        AcceptRefusal::NotHeld(read) => (
            Kind::Refused,
            format!("refused: {branch} is not held; it reads {read}, which holds its last landing"),
        ),
        AcceptRefusal::NotHeldAt { held, read } if held == read => (
            Kind::Refused,
            format!("refused: {branch} is held at {held}, not at {revision}"),
        ),
        AcceptRefusal::NotHeldAt { held, read } => (
            Kind::Refused,
            format!(
                "refused: {branch} is held at {held} and now reads {read}; \
                 the next round holds it there or forms on it"
            ),
        ),
    };
    told::tell(out, json, kind, &text, &[format!("sluice status {branch}")])?;
    Ok(exit(kind))
}

fn lead(
    s: &Sluice<'_>,
    branch: &str,
    from: Option<&str>,
    json: bool,
    out: &mut dyn Write,
) -> Result<i32> {
    let Some(from) = from else {
        let holder = s.named_lead(branch)?;
        if json {
            let holder = holder.map(|h| led_by(&h));
            let doc = serde_json::json!({ "branch": branch, "lead": holder });
            writeln!(out, "{}", crate::json::pretty(&doc)?)?;
        } else {
            writeln!(out, "{}", who_leads(branch, holder.as_ref()))?;
        }
        return Ok(0);
    };
    let shown = s.named_lead(branch)?;
    let moved = match shown.filter(|h| h.host == from) {
        Some(shown) => s.move_lead(branch, &shown)?,
        None => LeadMoved::Held(s.named_lead(branch)?),
    };
    let text = match moved {
        LeadMoved::Here { take, left } => {
            if json {
                let doc = serde_json::json!({
                    "branch": branch, "moved_from": from, "take": take, "left_there": left,
                });
                writeln!(out, "{}", crate::json::pretty(&doc)?)?;
                return Ok(0);
            }
            writeln!(out, "{branch} is led by this host, moved from {from}")?;
            writeln!(out, "{}", left_there(branch, from, left.as_deref()))?;
            return Ok(0);
        }
        LeadMoved::Held(holder) => format!("refused: {}", who_leads(branch, holder.as_ref())),
        LeadMoved::NotAccepted => format!(
            "refused: {branch}'s policy does not list the key that this host signs with, so it \
             cannot lead {branch}"
        ),
    };
    let next = [format!("sluice branch lead {branch}")];
    told::tell(out, json, Kind::Refused, &text, &next)?;
    Ok(exit(Kind::Refused))
}

fn led_by(holder: &Holder) -> serde_json::Value {
    serde_json::json!({ "host": holder.host, "store": holder.client, "take": holder.take })
}

fn who_leads(branch: &str, holder: Option<&Holder>) -> String {
    match holder {
        Some(h) => format!("{} leads {branch}, by take {}", h.host, h.take),
        None => format!("no host on its remote leads {branch}"),
    }
}

/// What stays in the store of `from`, whose open submissions of `branch` are
/// `left`, where this computer keeps a copy of it.
fn left_there(branch: &str, from: &str, left: Option<&[u64]>) -> String {
    match left {
        Some([]) => format!("{from}'s store holds no open submission of {branch}"),
        Some(open) => format!(
            "{} stay{} in {from}'s store, and land from there no more: submit the work here again",
            crate::hashes(open, None, &mut BTreeSet::new()),
            if open.len() == 1 { "s" } else { "" }
        ),
        None => format!(
            "what is open in {from}'s store stays there, and lands from there no more: \
             `sluice status {branch}` on {from} names it, to submit here again"
        ),
    }
}

fn exit(kind: Kind) -> i32 {
    match kind {
        Kind::NotFound => 1,
        _ => CONFLICT,
    }
}
