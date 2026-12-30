//! `sluice overview`: every branch's queue at a glance, for a person, a
//! pane or a status line. A reader only: it releases, counts and writes
//! nothing (`a-read-of-sluice-changes-nothing`), so `sluice previews`' own
//! tidying is left to it. A watch writes nothing: it follows the reader's
//! document sluice's host process writes, and ends where the repository
//! has no sluice.

use std::collections::BTreeSet;
use std::io::Write;
use std::time::Duration;

use anyhow::Result;
use chrono::SecondsFormat;
use sluice_core::overview::{BranchView, Room, OVERVIEW_SCHEMA};
use sluice_core::records::{CandidateState, RefusedWrite, State};
use sluice_core::{Clock, Sluice};

use crate::exec::Host;
use crate::host_process::room::{InLine, WaitingCombination, WaitsFor, PASS_KEEPS};
use crate::preview::preview_json;
use crate::{
    hashes, held_line, progress, sessions_json, telemetry, waits_line, Across, Names, PullRequests,
};

/// How the overview reads the pull requests into each branch this host
/// follows and another host takes in.
#[derive(Clone, Copy)]
pub enum Follows<'a> {
    /// As `sluice status` reads them, each one due asked of GitHub at the
    /// host's one bound: a one-shot overview's.
    Asked(&'a dyn PullRequests),
    /// As the host last kept them, GitHub asked nothing: a reader's
    /// document's, read again only once what the host keeps of them moved.
    Kept(&'a dyn PullRequests),
}

/// Every branch's part, and the whole document as `--json` prints it,
/// asking no remote: every branch read as the host holds it since the last
/// ask, with the pull requests into it the host follows, read as
/// `follows` says.
fn document_held(
    s: &Sluice<'_>,
    host: &dyn Host,
    clock: &dyn Clock,
    follows: Follows<'_>,
) -> Result<(Vec<BranchView>, serde_json::Value)> {
    let branches = s.overview(host.default_branch()?.as_ref())?;
    let mut views = serde_json::to_value(&branches)?;
    // Each branch the document lists, in its order, for what the room
    // answers of it.
    let mut listed = branches.clone();
    // Each branch with pull requests the host follows and another host
    // takes in carries them, as `sluice status` gives them; one this host
    // has no records of is listed with its empty queue, as status shows it,
    // after the others.
    let names: Vec<String> = branches.iter().map(|b| b.branch.clone()).collect();
    for (branch, a) in followed(s, clock, follows, &names) {
        let views = views.as_array_mut().expect("the branches are a list");
        let at = match views.iter().position(|v| v["branch"] == branch.as_str()) {
            Some(at) => at,
            None => {
                let view = s
                    .branch_view_of(&branch)
                    .unwrap_or_else(|e| BranchView::unread(&branch, &e));
                views.push(serde_json::to_value(&view)?);
                listed.push(view);
                views.len() - 1
            }
        };
        views[at]["taken_in_by"] = serde_json::to_value(&a.taken_in_by)?;
        views[at]["pull_requests"] = serde_json::to_value(&a.pull_requests)?;
    }
    let mut sessions = sessions_json(&s.session_places()?, &s.held()?);
    // Each worktree's session run going, from the host's state;
    // a run in another repository counts only in `room`.
    let runs = s.seams().tests.session_runs()?;
    for w in &mut sessions {
        if let Some(r) = runs.iter().find(|r| w["worktree"] == r.worktree.as_str()) {
            let mut run = serde_json::json!({ "started": r.started });
            if let Some(c) = &r.command {
                run["command"] = c.as_str().into();
            }
            if !r.tasks.is_empty() {
                run["tasks"] = serde_json::json!(r.tasks);
            }
            w["run"] = run;
        }
    }
    let previews: Vec<serde_json::Value> = s.previews()?.iter().map(preview_json).collect();
    let hosts = s.hosts()?;
    let (room, process) = room_and_process(s, host, clock)?;
    // Each branch whose queue agents' checks hold back, as the same room
    // the document gives answers for it, so a reader says it exactly when
    // the counts line does.
    let counted: Option<Room> = serde_json::from_value(room.clone()).ok();
    let views_mut = views.as_array_mut().expect("the branches are a list");
    for (view, b) in views_mut.iter_mut().zip(&listed) {
        if let Some(n) = held_by_checks(counted.as_ref(), b) {
            view["held_by_checks"] = n.into();
        }
    }
    let doc = serde_json::json!({
        "schema": OVERVIEW_SCHEMA,
        "host": host.name(),
        "repository": host.repository()?,
        "at": clock.now().to_rfc3339_opts(SecondsFormat::Secs, true),
        "branches": views,
        "sessions": sessions,
        "previews": previews,
        "hosts": hosts,
        "room": room,
        "host_process": process,
        "copies": host.copies().unwrap_or_default(),
    });
    Ok((branches, doc))
}

/// The host's room as the overview gives it, the runs waiting by kind,
/// whose turn the next contested run is, each repository's runs under test
/// and waiting and the runs in the host's line beside the count, and sluice's host process,
/// `{version, revision, build, pid, since, daemon}`, its `version` null
/// where its package names none, both read from the host process where one
/// answers: where none does, nothing waits and the process is `null`.
pub(crate) fn room_and_process(
    s: &Sluice<'_>,
    host: &dyn Host,
    clock: &dyn Clock,
) -> Result<(serde_json::Value, serde_json::Value)> {
    let mut room = serde_json::to_value(s.room(host.reserved())?)?;
    let here = crate::host_process::Here {
        s,
        host,
        pulls: &(),
        clock,
    };
    let answered = host.host_process().room(&here).unwrap_or(None);
    Ok(match answered {
        Some((named, view)) => {
            held_by_the_process(&mut room, &view)?;
            let process = serde_json::json!({
                "version": named.release().map(|v| v.to_string()),
                "revision": named.revision,
                "build": named.build,
                "pid": named.pid,
                "since": named.since,
                "daemon": named.daemon,
            });
            (room, process)
        }
        None => {
            room["waiting"] = serde_json::json!({ "queue": 0, "sessions": 0 });
            room["turn"] = "queue".into();
            room["repositories"] = serde_json::json!({});
            room["in_line"] = serde_json::json!([]);
            room["combinations"] = serde_json::json!([]);
            (room, serde_json::Value::Null)
        }
    })
}

/// What the host process's room says beside the counts: the runs waiting,
/// whose turn the next contested run is, each repository's runs, the line of
/// sessions' and previews' runs in its order, the combinations that wait in
/// theirs, and when the host was drained, left out while it is not.
fn held_by_the_process(
    room: &mut serde_json::Value,
    view: &crate::host_process::protocol::RoomView,
) -> Result<()> {
    room["waiting"] = serde_json::to_value(view.waiting)?;
    room["turn"] = serde_json::to_value(view.turn)?;
    room["repositories"] = serde_json::to_value(&view.repositories)?;
    room["in_line"] = serde_json::to_value(&view.in_line)?;
    room["combinations"] = serde_json::to_value(&view.combinations)?;
    if let Some(since) = &view.drained {
        room["drained"] = since.as_str().into();
    }
    Ok(())
}

/// This host's copy of one remote on one line, from an entry of the
/// overview's `copies`, in [`CopyAge::words`].
///
/// [`CopyAge::words`]: crate::profiles::fetches::CopyAge::words
fn copy_line(copy: &serde_json::Value) -> String {
    serde_json::from_value::<crate::profiles::fetches::CopyAge>(copy.clone())
        .unwrap_or_default()
        .words()
}

/// The host's room on one line, as the overview and `sluice status` say
/// it, from the room as the overview gives it: the cores and memory held
/// of the allocation, then the runs that hold them and those waiting by
/// kind, each left out while none, then whether the host is drained; `None`
/// while nothing runs or waits on a host that is not. It counts no runs
/// against `[runs] max`, which costs let runs exceed.
pub(crate) fn room_line(room: &serde_json::Value) -> Option<String> {
    let n = |v: &serde_json::Value| v.as_u64().unwrap_or(0);
    let (queue, sessions) = (n(&room["queue"]), n(&room["sessions"]));
    let waiting = &room["waiting"];
    let (wq, ws) = (n(&waiting["queue"]), n(&waiting["sessions"]));
    let drained = room["drained"].is_string();
    if queue + sessions + wq + ws == 0 && !drained {
        return None;
    }
    let (cores, memory) = (&room["cores"], &room["memory"]);
    let holds = sluice_seams::Cost {
        cores: (n(&cores["queue"]) + n(&cores["sessions"])) as usize,
        memory: n(&memory["queue"]) + n(&memory["sessions"]),
    };
    let allocation = sluice_seams::Cost {
        cores: n(&cores["allocation"]) as usize,
        memory: n(&memory["allocation"]),
    };
    let mut line = format!("host: {}", crate::words::held_of(&holds, &allocation));
    if queue > 0 {
        line.push_str(&format!(" · {queue} queue"));
    }
    match sessions {
        0 => {}
        1 => line.push_str(" · 1 agent"),
        n => line.push_str(&format!(" · {n} agents")),
    }
    if wq + ws > 0 {
        let mut waits = Vec::new();
        if wq > 0 {
            waits.push(format!(
                "{wq} combination{}",
                if wq == 1 { "" } else { "s" }
            ));
        }
        if ws > 0 {
            waits.push(format!("{ws} agent{}", if ws == 1 { "" } else { "s" }));
        }
        line.push_str(&format!(" · waiting: {}", waits.join(", ")));
        if room["turn"] == "sessions" {
            line.push_str(" · an agent's next");
        }
    }
    if drained {
        line.push_str(" · drained");
    }
    Some(line)
}

/// The combinations that wait for room, a line of text for each, the first to
/// start first, from the room as the overview gives it: its branch and
/// repository, since when it waits, and why
/// (`a-freed-part-goes-to-the-repository-with-the-fewest-runs-under-test@8aa62d48b80f`).
pub(crate) fn lines_of_combinations(room: &serde_json::Value) -> Vec<String> {
    let waiting = serde_json::from_value::<Vec<WaitingCombination>>(room["combinations"].clone());
    let waiting = waiting.unwrap_or_default();
    let line = |(at, c): (usize, &WaitingCombination)| {
        let of = c.branch.as_ref().map(|b| format!("{b} of "));
        let base = c.takes.as_deref().unwrap_or("its base");
        let why = match c.why {
            WaitsFor::Turn => {
                let runs = if c.under_test == 1 { "run" } else { "runs" };
                format!("{} {runs} of its repository under test", c.under_test)
            }
            WaitsFor::GoesLast => format!(
                "takes {base} in and nobody waits for it: it goes last until {}",
                c.hour_ends_at.as_deref().unwrap_or("its hour is over")
            ),
            WaitsFor::SecondPart => format!("takes {base} in: each second part goes to it"),
            WaitsFor::LongPass => format!(
                "its repository's pass has run for {} minutes: no room is kept for it",
                PASS_KEEPS.as_secs() / 60
            ),
        };
        format!(
            "combination {}: {}{} · since {} · {why}",
            at + 1,
            of.unwrap_or_default(),
            c.repository.display(),
            c.asked_at
        )
    };
    waiting.iter().enumerate().map(line).collect()
}

/// The runs in the host's line, a line of text for each, the first to start
/// first, from the room as the overview gives it: `waiting <n>: <worktree> →
/// <branch>`. A preview is `<name> of <repository>`, since two repositories
/// may have a preview of one name.
pub(crate) fn line_of_runs(room: &serde_json::Value) -> Vec<String> {
    let runs = serde_json::from_value::<Vec<InLine>>(room["in_line"].clone()).unwrap_or_default();
    runs.iter()
        .enumerate()
        .map(|(at, run)| {
            let mut line = format!("waiting {}: {}", at + 1, run.worktree);
            if run.worktree.starts_with(sluice_core::preview::PREVIEW) {
                line.push_str(&format!(" of {}", run.repository.display()));
            }
            if let Some(branch) = &run.branch {
                line.push_str(&format!(" → {branch}"));
            }
            line
        })
        .collect()
}

/// Each branch's pull requests the host follows and another host takes in,
/// by branch, read as `follows` says: the overview's branches and every
/// branch the default branch's policy takes pull requests on. A one-shot
/// read that fails is warned of, as `sluice status` warns of it, and its
/// branch shown without them; a reader's tick shows it without them and
/// says nothing, since the next one-shot read says it.
fn followed(
    s: &Sluice<'_>,
    clock: &dyn Clock,
    follows: Follows<'_>,
    names: &[String],
) -> Vec<(String, Across)> {
    let (pulls, asked) = match follows {
        Follows::Asked(pulls) => (pulls, true),
        Follows::Kept(pulls) => (pulls, false),
    };
    let warn = |e: anyhow::Error| {
        if asked {
            telemetry::warn(&format!("sluice: warning: {e:#}"));
        }
    };
    let mut branches: BTreeSet<String> = names.iter().cloned().collect();
    match pulls.branches(s.seams()) {
        Ok(b) => branches.extend(b),
        Err(e) => warn(e),
    }
    let mut out = Vec::new();
    for branch in branches {
        let read = match follows {
            Follows::Asked(_) => pulls.across(s.seams(), clock, &branch),
            Follows::Kept(_) => pulls.kept_across(s.seams(), clock, &branch),
        };
        match read {
            Ok(Some(a)) => out.push((branch, a)),
            Ok(None) => {}
            Err(e) => warn(e),
        }
    }
    out
}

/// A one-shot overview: the records as `sluice host` holds them after its
/// current reading, asking no remote, and the pull requests it follows as
/// it last kept them: the document that a subscription gets too, which
/// says `"set_up": false` where the repository has no sluice. A watch is
/// `crate::subscriber::watch`'s.
pub fn run(
    s: &Sluice<'_>,
    host: &dyn Host,
    clock: &dyn Clock,
    pulls: &dyn PullRequests,
    json: bool,
    out: &mut dyn Write,
) -> Result<i32> {
    let doc = read_held(s, host, clock, Follows::Kept(pulls), &mut None)?;
    let branches = serde_json::from_value::<Vec<BranchView>>(doc["branches"].clone())?;
    if json {
        writeln!(out, "{}", crate::json::pretty(&doc)?)?;
    } else {
        write_overview(&branches, &doc, out)?;
    }
    Ok(0)
}

/// Whether `doc`, an overview document, says its repository has no
/// sluice: `"set_up": false`.
pub fn no_sluice(doc: &serde_json::Value) -> bool {
    doc.get("set_up") == Some(&serde_json::Value::Bool(false))
}

/// `doc` but for the time it was read: what `sluice host` sends again,
/// and a watch prints again, only when it changes.
pub fn untimed(doc: &serde_json::Value) -> serde_json::Value {
    let mut doc = doc.clone();
    if let Some(o) = doc.as_object_mut() {
        o.remove("at");
    }
    doc
}

/// `doc` as a reader writes it: naming its tick, the pause between its
/// reads, in whole seconds, so a forecast can tell whether it keeps it.
pub(crate) fn ticked(mut doc: serde_json::Value, tick: Duration) -> serde_json::Value {
    doc["tick"] = tick.as_secs().into();
    doc
}

/// What a watch last asked of whether the repository has sluice: the tips
/// the host held, and whether any held the policy.
pub(crate) struct Asked {
    tips: Vec<sluice_seams::Rev>,
    holds: bool,
}

/// The reader's document of one pass, asking no remote: every branch read
/// as the host holds it since the pass's own ask. The overview says
/// `"set_up": false` where the records list no branch and no branch the
/// host holds, its own or a remote's as last fetched, has the policy. The
/// policy is looked for again only once the tips the host holds, or the
/// records' list of branches, changed since `asked`: a list with a branch
/// in it forgets what was asked, so its emptying asks again. A check of
/// the branches that fails is a read it could not make.
pub(crate) fn read_held(
    s: &Sluice<'_>,
    host: &dyn Host,
    clock: &dyn Clock,
    follows: Follows<'_>,
    asked: &mut Option<Asked>,
) -> Result<serde_json::Value> {
    let (branches, mut doc) = document_held(s, host, clock, follows)?;
    if !set_up(host, !branches.is_empty(), asked)? {
        doc["set_up"] = false.into();
    }
    Ok(doc)
}

/// What a pass reads of what an overview says, with no overview built:
/// each request this host follows into `records`, the branches the
/// records list, or a branch the forge's requests name, read as it falls
/// due, and whether the repository has no sluice, as [`read_held`] reads
/// it. A pass reads no branch's view, its log or its policy, for it,
/// which a reader's document reads afresh when asked.
pub(crate) fn pass_reads(
    s: &Sluice<'_>,
    host: &dyn Host,
    clock: &dyn Clock,
    pulls: &dyn PullRequests,
    records: &[String],
    asked: &mut Option<Asked>,
) -> Result<bool> {
    followed(s, clock, Follows::Asked(pulls), records);
    Ok(!set_up(host, !records.is_empty(), asked)?)
}

/// Whether the repository has sluice: records that list a branch, else a
/// tip the host holds with the policy, looked for again only once the tips
/// changed since `asked`. A list with a branch in it forgets what was
/// asked, so its emptying asks again.
fn set_up(host: &dyn Host, listed: bool, asked: &mut Option<Asked>) -> Result<bool> {
    if listed {
        *asked = None;
        return Ok(true);
    }
    let tips = host.tips()?;
    let holds = match asked.take() {
        Some(a) if a.tips == tips => a.holds,
        _ => host.holds_policy(&tips)?,
    };
    *asked = Some(Asked { tips, holds });
    Ok(holds)
}

/// The overview as text: a line per branch, its combinations under test,
/// and its latest landings, blames and conflicts, newest first.
fn write_overview(
    branches: &[BranchView],
    doc: &serde_json::Value,
    out: &mut dyn Write,
) -> Result<()> {
    if branches.is_empty() {
        writeln!(out, "no branch has records here")?;
    }
    let room: Option<Room> = serde_json::from_value(doc["room"].clone()).ok();
    let now = doc["at"]
        .as_str()
        .and_then(|at| at.parse().ok())
        .unwrap_or_default();
    let mut gone = Vec::new();
    for b in branches {
        // A branch that could not be read is shown with the refusal, in its
        // words, and nothing read of it
        // (`a-branch-that-cannot-be-read-is-refused-alone`).
        if let Some(why) = &b.unread {
            writeln!(
                out,
                "{} could not be read: {}",
                b.branch,
                why.replace('\n', "\n  ")
            )?;
            write_held_places(&held_places(&b.branch, Some(b), doc), out)?;
            write_across(doc, &b.branch, out)?;
            continue;
        }
        let places = held_places(&b.branch, Some(b), doc);
        // A branch gone with nothing of it to watch is named apart, after
        // the branches it lands on.
        if b.gone && nothing_to_watch(b, &places) {
            gone.push(b.branch.as_str());
            continue;
        }
        let at = b.at.as_ref().map_or("nothing", |r| r.short());
        let testing = b.candidates.iter().filter(|c| c.state.under_test()).count();
        let up_to = b
            .parallel
            .map_or(String::new(), |p| format!(" (up to {p})"));
        let held = held_back(room.as_ref(), b);
        if b.gone {
            writeln!(out, "{}", gone_line(&b.branch, b.at.as_ref()))?;
        } else {
            writeln!(
                out,
                "{} at {at} · {} in the queue · testing {testing} at once{up_to}{held}",
                b.branch, b.depth
            )?;
        }
        if let Some(hold) = &b.held {
            writeln!(out, "  {}", held_line(&b.branch, hold))?;
        }
        // Its records as last fetched, and why.
        if let Some(why) = &b.stale {
            writeln!(out, "  {why}: shown as last fetched")?;
        }
        if let Some(waits) = &b.waits {
            writeln!(out, "  {}", waits_line(waits))?;
        }
        write_held_places(&places, out)?;
        // What failed after a merge and has not passed since.
        let failed = b.after_merge.iter().flat_map(|a| &a.failed);
        let failed: Vec<_> = failed.collect();
        for f in &failed {
            writeln!(
                out,
                "  {} failed after the merge at {}: {}",
                f.check.check,
                f.revision.short(),
                crate::check::why(f)
            )?;
        }
        if !failed.is_empty() {
            writeln!(out, "    sluice status {} has its log", b.branch)?;
        }
        write_refused_writes(&b.branch, &b.refused_writes, out)?;
        let names = branch_names(b);
        for c in &b.candidates {
            if !matches!(c.state, CandidateState::Testing) {
                continue;
            }
            // How far it has got, as of when the overview was read.
            writeln!(
                out,
                "  {}",
                progress::testing_line(&b.branch, c, now, Some(&names))
            )?;
        }
        for r in b.recent.iter().rev().take(3) {
            writeln!(out, "  {}", recent_line(r, &names))?;
        }
        write_across(doc, &b.branch, out)?;
    }
    if !gone.is_empty() {
        writeln!(out, "gone, nothing queued or recent: {}", gone.join(", "))?;
    }
    // A worktree's or a preview's held place whose branch has no records
    // is named all the same; so are the pull requests into it the host
    // follows.
    for branch in unlisted_branches(branches, doc) {
        writeln!(out, "{branch} · no records")?;
        write_held_places(&held_places(&branch, None, doc), out)?;
        write_across(doc, &branch, out)?;
    }
    // The hosts serving a remote, by their last sign of life.
    for h in doc["hosts"].as_array().map_or(&[][..], Vec::as_slice) {
        let mut line = format!(
            "host {}  {}  {}  {} held",
            h["host"].as_str().unwrap_or(""),
            h["signer"].as_str().unwrap_or("signs nothing"),
            h["system"].as_str().unwrap_or("any system"),
            h["held"].as_u64().unwrap_or(0),
        );
        let cost = |key: &str| serde_json::from_value::<sluice_seams::Cost>(h[key].clone()).ok();
        if h["lapsed"].as_bool() == Some(true) {
            line.push_str(" · lapsed: no sign of life for the bound");
        } else if h["drained"].as_bool() == Some(true) {
            line.push_str(" · drained");
        } else if let (Some(holds), Some(allocation)) = (cost("holds"), cost("allocation")) {
            line.push_str(&format!(
                " · {}",
                crate::words::held_of(&holds, &allocation)
            ));
        } else {
            line.push_str(&format!(" · room for {}", h["room"].as_u64().unwrap_or(0)));
        }
        writeln!(out, "{line}")?;
    }
    let sessions = doc["sessions"].as_array().map_or(&[][..], Vec::as_slice);
    // Agents' checks, as load on the host, never as submissions.
    for w in sessions {
        let run = &w["run"];
        if run.is_null() {
            continue;
        }
        let what = match (run["command"].as_str(), run["tasks"].as_array()) {
            (Some(c), _) => format!(" {c}"),
            (None, Some(t)) => {
                let done = t
                    .iter()
                    .filter(|t| {
                        matches!(t["state"].as_str(), Some("passed" | "failed" | "replayed"))
                    })
                    .count();
                format!(" {done}/{}", t.len())
            }
            (None, None) => String::new(),
        };
        writeln!(
            out,
            "checking {} → {}{what} since {}",
            w["worktree"].as_str().unwrap_or(""),
            w["branch"].as_str().unwrap_or(""),
            run["started"].as_str().unwrap_or("")
        )?;
    }
    if let Some(line) = room_line(&doc["room"]) {
        writeln!(out, "{line}")?;
    }
    let copies = doc["copies"].as_array().map_or(&[][..], Vec::as_slice);
    for copy in copies {
        writeln!(out, "{}", copy_line(copy))?;
    }
    // Another host may have queued what these copies do not hold yet.
    if !copies.is_empty() && branches.iter().all(|b| b.submissions.is_empty()) {
        writeln!(
            out,
            "no submission in a queue in this host's copies; sluice refresh fetches them again"
        )?;
    }
    let held = sessions.iter().filter(|w| w.get("ports").is_some()).count();
    let previews = doc["previews"].as_array().map_or(0, Vec::len);
    if held + previews > 0 {
        let worktrees = if held == 1 { "worktree" } else { "worktrees" };
        writeln!(out, "{held} {worktrees} held · {previews} previews")?;
    }
    for w in sessions {
        if let Some(b) = w["holds_queued_branch"].as_str() {
            writeln!(
                out,
                "warning: {} has {b} checked out: sluice moves {b} under it",
                w["worktree"].as_str().unwrap_or("")
            )?;
        }
    }
    Ok(())
}

/// The pull requests into `branch` the host follows and another host
/// takes in, as the document carries them; `None` where it carries none.
fn across_in(doc: &serde_json::Value, branch: &str) -> Option<Across> {
    let view = doc["branches"]
        .as_array()?
        .iter()
        .find(|v| v["branch"] == branch)?;
    Some(Across {
        taken_in_by: serde_json::from_value(view["taken_in_by"].clone()).ok()?,
        pull_requests: serde_json::from_value(view.get("pull_requests")?.clone()).ok()?,
    })
}

/// Under `branch`, the pull requests the host follows and another host
/// takes in, as `sluice status <branch>` words them.
fn write_across(doc: &serde_json::Value, branch: &str, out: &mut dyn Write) -> Result<()> {
    if let Some(a) = across_in(doc, branch) {
        writeln!(out, "  {}", a.heading(branch))?;
        for row in &a.pull_requests {
            writeln!(out, "    {}", a.line(row))?;
        }
    }
    Ok(())
}

/// A branch that is gone, by the revision its records last saw, as the
/// overview and `sluice status` head it.
pub fn gone_line(branch: &str, at: Option<&sluice_seams::Rev>) -> String {
    match at {
        Some(at) => format!("{branch} is gone, last at {}", at.short()),
        None => format!("{branch} is gone"),
    }
}

/// Nothing of a branch a person watches its queue for: nothing queued,
/// under test or recent, no hold, no held place, no refused write and no
/// read refused.
fn nothing_to_watch(b: &BranchView, places: &[HeldPlace]) -> bool {
    b.depth == 0
        && b.submissions.is_empty()
        && b.candidates.is_empty()
        && b.recent.is_empty()
        && b.held.is_none()
        && b.stale.is_none()
        && b.waits.is_none()
        && b.refused_writes.is_empty()
        && places.is_empty()
}

/// A place of a branch held because its release failed and tried no
/// more, as the overview names it.
struct HeldPlace {
    /// `sluice/try/main/48`, `worktree /work/app/unit-a` or `preview docs`.
    name: String,
    /// What `sluice release` is given to release it.
    release: String,
    /// How many times its release failed.
    tries: u64,
    /// The last line of what failed.
    failed: String,
    /// Another host's, on which alone it is released.
    host: Option<String>,
}

/// `branch`'s held places: its checkouts held, then the worktrees and the
/// previews of it whose release failed and is tried no more.
fn held_places(branch: &str, b: Option<&BranchView>, doc: &serde_json::Value) -> Vec<HeldPlace> {
    let here = doc["host"].as_str();
    let checkouts = b
        .into_iter()
        .flat_map(|b| &b.held_checkouts)
        .filter(|f| f.stopped)
        .map(|f| HeldPlace {
            name: f.place.clone(),
            release: f.place.clone(),
            tries: f.tries.into(),
            failed: last_line(&f.failed),
            host: f.host.clone().filter(|h| Some(h.as_str()) != here),
        });
    let of = |key: &str| doc[key].as_array().map_or(&[][..], Vec::as_slice);
    let stopped = |v: &&serde_json::Value| {
        v["branch"] == branch && v["release_failed"]["stopped"].as_bool() == Some(true)
    };
    let failure = |v: &serde_json::Value| {
        (
            v["release_failed"]["tries"].as_u64().unwrap_or(0),
            last_line(v["release_failed"]["failed"].as_str().unwrap_or("")),
        )
    };
    let worktrees = of("sessions").iter().filter(stopped).map(|w| {
        let path = w["worktree"].as_str().unwrap_or("");
        let (tries, failed) = failure(w);
        HeldPlace {
            name: format!("worktree {path}"),
            release: format!("--worktree {path}"),
            tries,
            failed,
            host: None,
        }
    });
    let previews = of("previews").iter().filter(stopped).map(|p| {
        let name = p["name"].as_str().unwrap_or("");
        let (tries, failed) = failure(p);
        HeldPlace {
            name: format!("preview {name}"),
            release: name.to_string(),
            tries,
            failed,
            host: None,
        }
    });
    checkouts.chain(worktrees).chain(previews).collect()
}

/// The branches that have no records of held worktrees and previews, and
/// of the pull requests the host follows, in name order.
fn unlisted_branches(branches: &[BranchView], doc: &serde_json::Value) -> BTreeSet<String> {
    let of = |key: &str| doc[key].as_array().map_or(&[][..], Vec::as_slice);
    let held = ["sessions", "previews"]
        .iter()
        .flat_map(|key| of(key))
        .filter(|v| v["release_failed"]["stopped"].as_bool() == Some(true));
    let followed = of("branches")
        .iter()
        .filter(|v| v.get("pull_requests").is_some());
    held.chain(followed)
        .filter_map(|v| v["branch"].as_str())
        .filter(|b| !branches.iter().any(|v| v.branch == *b))
        .map(str::to_string)
        .collect()
}

/// The last line of `text` with anything on it.
fn last_line(text: &str) -> String {
    text.lines()
        .map(str::trim)
        .rfind(|l| !l.is_empty())
        .unwrap_or("")
        .to_string()
}

/// Each held place in two lines, as the round says a hold: what failed,
/// then how to run its release again or free it without.
fn write_held_places(places: &[HeldPlace], out: &mut dyn Write) -> Result<()> {
    for p in places {
        let on = p
            .host
            .as_ref()
            .map_or(String::new(), |h| format!(" on {h}"));
        let times = match p.tries {
            1 => "once".to_string(),
            n => format!("{n} times"),
        };
        let failed = match p.failed.as_str() {
            "" => String::new(),
            f => format!(": {f}"),
        };
        writeln!(
            out,
            "  {}{on} is held: its release failed {times}{failed}",
            p.name
        )?;
        let run = p
            .host
            .as_ref()
            .map_or(String::new(), |h| format!("on {h}: "));
        writeln!(
            out,
            "    {run}sluice release {r} runs it again; sluice release {r} --accept-failure frees it without",
            r = p.release
        )?;
    }
    Ok(())
}

/// How many of a branch's refused writes the overview shows under it.
const REFUSED_SHOWN: usize = 3;

/// A line for each of the branch's standing causes of refused writes,
/// newest first and at most three, then how many more and where they are.
fn write_refused_writes(branch: &str, causes: &[RefusedWrite], out: &mut dyn Write) -> Result<()> {
    for c in causes.iter().take(REFUSED_SHOWN) {
        let writes = match c.times {
            1 => "1 write".to_string(),
            n => format!("{n} writes"),
        };
        writeln!(
            out,
            "  sluice refused {writes} on {}, last {}: {}",
            c.host,
            c.last,
            command_line(&c.command)
        )?;
    }
    if causes.len() > REFUSED_SHOWN {
        writeln!(
            out,
            "  and {} more: sluice status {branch}",
            causes.len() - REFUSED_SHOWN
        )?;
    }
    Ok(())
}

/// How many characters a line shows of what a refused write is told by.
const COMMAND_SHOWN: usize = 100;

/// What a refused write is told by, as a line shows it: its first line, cut
/// after a hundred characters, `…` where anything of it is left out.
/// `--json` carries it whole.
pub(crate) fn command_line(command: &str) -> String {
    let mut lines = command.lines();
    let first = lines.next().unwrap_or_default();
    let mut shown: String = first.chars().take(COMMAND_SHOWN).collect();
    if shown.len() < first.len() || lines.next().is_some() {
        shown.push('…');
    }
    shown
}

/// How many agents' checks hold a branch's queue back, as
/// [`Room::held_by_checks`] answers for it; `None` when they hold nothing
/// back.
pub fn held_by_checks(room: Option<&Room>, b: &BranchView) -> Option<usize> {
    let queued = b
        .submissions
        .iter()
        .filter(|s| s.state == State::Queued)
        .count();
    let testing = b.candidates.iter().filter(|c| c.state.under_test()).count();
    room.and_then(|r| r.held_by_checks(queued, testing, b.window))
}

/// The clause a branch's counts line ends with when agents' checks hold
/// its queue back; empty otherwise.
pub fn held_back(room: Option<&Room>, b: &BranchView) -> String {
    checks_clause(held_by_checks(room, b))
}

/// The clause for `queued` submissions, `testing` candidates and a
/// `window`, as [`Room::held_by_checks`] decides it.
pub fn held_clause(room: Option<&Room>, queued: usize, testing: usize, window: usize) -> String {
    checks_clause(room.and_then(|r| r.held_by_checks(queued, testing, window)))
}

/// The clause for `held` agents' checks holding a queue back.
fn checks_clause(held: Option<usize>) -> String {
    match held {
        None => String::new(),
        Some(1) => " · held back by 1 agent's checks".into(),
        Some(n) => format!(" · held back by {n} agents' checks"),
    }
}

/// Each submission a branch's lines may name, beside its number
/// (`an-entry-is-shown-by-its-number-and-its-subject`): one in its chain
/// by its record, one its recent lines name by its subject, else the
/// worktree it came from; one a document gives neither for, by its
/// number alone.
fn branch_names(b: &BranchView) -> Names {
    let mut names = Names::default();
    for (id, from) in &b.recent_from {
        names.insert(*id, from);
    }
    for (id, subject) in &b.recent_subjects {
        names.insert(*id, subject);
    }
    for s in &b.submissions {
        names.insert(s.id, s.name());
    }
    names
}

/// One recent log line, as text, its submissions by `names`.
fn recent_line(r: &serde_json::Value, names: &Names) -> String {
    let at = r["at"].as_str().unwrap_or("");
    let ids = |v: &serde_json::Value| -> Vec<u64> {
        v.as_array()
            .map(|a| a.iter().filter_map(serde_json::Value::as_u64).collect())
            .unwrap_or_default()
    };
    let short =
        |v: &serde_json::Value| v.as_str().unwrap_or("").chars().take(7).collect::<String>();
    let named = |ids: &[u64]| hashes(ids, Some(names), &mut BTreeSet::new());
    let id = |v: &serde_json::Value| named(&[v.as_u64().unwrap_or(0)]);
    match r["event"].as_str() {
        Some("landed") => format!(
            "{at}  landed {} as {}{}",
            named(&ids(&r["ids"])),
            short(&r["to"]),
            // Landed beside the queue, with no check run.
            if r["beside"] == true {
                " beside the queue"
            } else {
                ""
            }
        ),
        Some("blamed") => format!(
            "{at}  blamed {} on {}",
            id(&r["id"]),
            short(&r["combination"])
        ),
        Some("conflict") => {
            let paths: Vec<&str> = r["paths"]
                .as_array()
                .map(|a| a.iter().filter_map(serde_json::Value::as_str).collect())
                .unwrap_or_default();
            format!("{at}  conflict {} on {}", id(&r["id"]), paths.join(", "))
        }
        _ => at.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::{copy_line, held_by_the_process, line_of_runs, lines_of_combinations, room_line};

    /// Each remote's copy on a line of its own: when its last answered
    /// fetch began, or that none was, and the first line of a refusal that
    /// stands (`sluice-host-alone-fetches-and-only-when-an-act-asks@6356e2d574f7`).
    #[test]
    fn a_copys_line_says_when_it_was_fetched_and_a_refusal_that_stands() {
        let fetched = serde_json::json!({
            "remote": "origin",
            "began": "2026-12-12T05:00:00Z",
            "ended": "2026-12-12T05:00:02Z",
            "refused": null,
        });
        assert_eq!(
            copy_line(&fetched),
            "origin as fetched at 2026-12-12T05:00:00Z"
        );
        let refused = serde_json::json!({
            "remote": "origin",
            "began": "2026-12-12T05:00:00Z",
            "ended": "2026-12-12T05:00:02Z",
            "refused": "fatal: unable to access\nmore",
        });
        assert_eq!(
            copy_line(&refused),
            "origin as fetched at 2026-12-12T05:00:00Z · its last fetch was refused: \
             fatal: unable to access"
        );
        let never = serde_json::json!({
            "remote": "upstream",
            "began": null,
            "ended": null,
            "refused": null,
        });
        assert_eq!(copy_line(&never), "upstream never fetched on this host");
    }

    /// The room as `sluice overview --json` counts it, with `sessions` runs
    /// of agents, and what the host process's room says beside it.
    fn room(sessions: usize, drained: Option<&str>) -> serde_json::Value {
        use crate::host_process::protocol::RoomView;
        use crate::host_process::room::{Turn, Waiting};
        let mut room = serde_json::json!({
            "bound": 4,
            "queue": 0,
            "sessions": sessions,
            "reserve": 0,
            "cores": {
                "allocation": 16,
                "queue": 0,
                "sessions": 4 * sessions,
                "reserve": 0,
                "share": 4,
            },
            "memory": { "allocation": 0, "queue": 0, "sessions": 0 },
        });
        let view = RoomView {
            bound: 4,
            reserve: 0,
            queue: 0,
            sessions,
            waiting: Waiting {
                queue: 0,
                sessions: 0,
            },
            turn: Turn::Queue,
            drained: drained.map(str::to_string),
            repositories: Default::default(),
            in_line: Vec::new(),
            combinations: Vec::new(),
        };
        held_by_the_process(&mut room, &view).unwrap();
        room
    }

    /// The host line ends with ` · drained` while the host is drained, and
    /// stands then with nothing running.
    #[test]
    fn the_host_line_says_the_host_is_drained() {
        let since = Some("2026-12-20T12:00:00Z");
        assert_eq!(room_line(&room(0, None)), None);
        let idle = room_line(&room(0, since)).expect("a line");
        assert!(idle.starts_with("host: "), "{idle}");
        assert!(idle.ends_with(" · drained"), "{idle}");
        let open = room_line(&room(1, None)).expect("a line");
        assert!(open.ends_with(" · 1 agent"), "{open}");
        assert_eq!(room_line(&room(1, since)), Some(open + " · drained"));
    }

    /// What `sluice status --json` gives of `shared`, beside its counts.
    fn given(shared: &crate::host_process::room::Shared) -> serde_json::Value {
        let mut room = serde_json::json!({});
        let view = crate::host_process::view_of(shared).unwrap();
        held_by_the_process(&mut room, &view).unwrap();
        room
    }

    /// A room of one run.
    fn room_of_one() -> crate::host_process::room::Shared {
        use crate::host_process::room::{Room, Shared};
        let allocation = sluice_seams::Cost {
            cores: 4,
            memory: 0,
        };
        Shared::new(Room::new(allocation, 1, 0))
    }

    /// A preview that waits is named with its repository, a worktree by its
    /// path alone, and each with its branch where its ask named one.
    #[test]
    fn a_waiting_preview_is_named_with_its_repository() {
        let shared = room_of_one();
        let app = std::path::Path::new("/r/app/.git");
        let preview = "preview/0a1b2c3d4e5f";
        shared.lock().wait(app, preview, Some("main"));
        assert_eq!(
            line_of_runs(&given(&shared)),
            ["waiting 1: preview/0a1b2c3d4e5f of /r/app/.git → main"]
        );
        shared.lock().wait(app, "/w/a", None);
        let room = given(&shared);
        assert_eq!(line_of_runs(&room)[1], "waiting 2: /w/a");
        assert_eq!(
            room["in_line"],
            serde_json::json!([
                { "repository": "/r/app/.git", "worktree": preview, "branch": "main" },
                { "repository": "/r/app/.git", "worktree": "/w/a" },
            ])
        );
    }

    /// A combination that waits is counted as waiting, and is in no line.
    #[test]
    fn a_waiting_combination_is_not_in_the_line() {
        use sluice_seams::{DeclaredCost, RunKind};
        let shared = room_of_one();
        let app = std::path::Path::new("/r/app/.git");
        let ask = || {
            let even = DeclaredCost::EVEN_SHARE;
            shared.hold(RunKind::Queue, app, "main", &even).unwrap()
        };
        let _held = ask().expect("the first holds the room");
        assert!(ask().is_none(), "the second waits");
        let room = given(&shared);
        assert_eq!(room["waiting"]["queue"], 1);
        assert_eq!(room["in_line"], serde_json::json!([]));
        assert!(line_of_runs(&room).is_empty());
    }

    /// A room of `bound` runs of the even share, each of `going`, a
    /// repository's runs, holding a part until the parts are dropped.
    fn full(
        bound: usize,
        going: &[(&str, usize)],
    ) -> (
        crate::host_process::room::Shared,
        Vec<Option<sluice_seams::Part>>,
    ) {
        use crate::host_process::room::{Room, Shared};
        let allocation = sluice_seams::Cost {
            cores: 4 * bound,
            memory: 0,
        };
        let shared = Shared::new(Room::new(allocation, bound, 0));
        let mut held = Vec::new();
        for (repository, runs) in going {
            for _ in 0..*runs {
                let part = combination(&shared, repository, "main");
                assert!(part.is_some(), "{repository}'s run found no room");
                held.push(part);
            }
        }
        (shared, held)
    }

    /// An ask for the room of `repository`'s combination of `branch`.
    fn combination(
        shared: &crate::host_process::room::Shared,
        repository: &str,
        branch: &str,
    ) -> Option<sluice_seams::Part> {
        let even = sluice_seams::DeclaredCost::EVEN_SHARE;
        let kind = sluice_seams::RunKind::Queue;
        let asked = shared.hold(kind, repository.as_ref(), branch, &even);
        asked.unwrap()
    }

    /// A take of `main` into `bolt/x` of `/r/b.git` that nobody waits for,
    /// refused, whose landing was `minutes` ago: when its hour ends.
    fn take_waits(shared: &crate::host_process::room::Shared, minutes: i64) -> String {
        let said = |at: chrono::DateTime<chrono::Utc>| {
            at.to_rfc3339_opts(super::SecondsFormat::Secs, true)
        };
        let since = chrono::Utc::now() - chrono::TimeDelta::minutes(minutes);
        let last = sluice_seams::GoesLast {
            base: "main".into(),
            since: said(since),
        };
        let even = sluice_seams::DeclaredCost::EVEN_SHARE;
        let part = shared.hold_take("/r/b.git".as_ref(), "bolt/x", &last, &even);
        assert!(part.unwrap().is_none(), "the take found room");
        said(since + chrono::TimeDelta::hours(1))
    }

    /// The repository with the fewest runs under test is first, and each line
    /// says how many it has.
    #[test]
    fn the_status_says_why_each_combination_waits() {
        let (shared, _held) = full(3, &[("/r/a.git", 2), ("/r/b.git", 1)]);
        assert!(combination(&shared, "/r/a.git", "main").is_none());
        assert!(combination(&shared, "/r/b.git", "main").is_none());
        let room = given(&shared);
        let at = |n: usize| room["combinations"][n]["asked_at"].as_str().unwrap();
        assert_eq!(
            lines_of_combinations(&room),
            [
                format!(
                    "combination 1: main of /r/b.git · since {} · 1 run of its repository \
                     under test",
                    at(0)
                ),
                format!(
                    "combination 2: main of /r/a.git · since {} · 2 runs of its repository \
                     under test",
                    at(1)
                ),
            ]
        );
        assert_eq!(room["combinations"][0]["why"], "turn");
        assert!(room["combinations"][0].get("takes").is_none());
    }

    /// A take that nobody waits for says until when it goes last, and once
    /// that is past, that each second part goes to it.
    #[test]
    fn the_status_says_until_when_a_take_goes_last() {
        for (minutes, why) in [(20, "goes_last"), (61, "second_part")] {
            let (shared, _held) = full(1, &[("/r/a.git", 1)]);
            let ends = take_waits(&shared, minutes);
            let room = given(&shared);
            let entry = &room["combinations"][0];
            assert_eq!(entry["why"], why);
            assert_eq!(entry["takes"], "main");
            assert_eq!(entry["hour_ends_at"], ends.as_str());
            let says = match why {
                "goes_last" => {
                    format!("takes main in and nobody waits for it: it goes last until {ends}")
                }
                _ => "takes main in: each second part goes to it".to_string(),
            };
            let line = &lines_of_combinations(&room)[0];
            assert!(line.starts_with("combination 1: bolt/x of /r/b.git · since "));
            assert!(line.ends_with(&format!(" · {says}")), "{line}");
        }
    }

    /// Once a pass of its repository has run for five minutes, a combination
    /// that waits says that no room is kept for it.
    #[tokio::test(start_paused = true)]
    async fn the_status_says_that_a_long_pass_keeps_no_room() {
        let (shared, _held) = full(1, &[("/r/a.git", 1)]);
        let _pass = shared.passing("/r/b.git".as_ref());
        assert!(combination(&shared, "/r/b.git", "main").is_none());
        assert_eq!(given(&shared)["combinations"][0]["why"], "turn");
        tokio::time::advance(crate::host_process::room::PASS_KEEPS).await;
        let room = given(&shared);
        assert_eq!(room["combinations"][0]["why"], "long_pass");
        let line = &lines_of_combinations(&room)[0];
        let says = "its repository's pass has run for 5 minutes: no room is kept for it";
        assert!(line.ends_with(&format!(" · {says}")), "{line}");
    }

    /// Two reads with no change of the room between give the same list, however
    /// much later the second is, and a change of the room gives another.
    #[tokio::test(start_paused = true)]
    async fn the_waiting_combinations_read_the_same_until_the_room_changes() {
        let (shared, held) = full(1, &[("/r/a.git", 1)]);
        take_waits(&shared, 20);
        assert!(combination(&shared, "/r/a.git", "main").is_none());
        let first = given(&shared)["combinations"].clone();
        assert_eq!(first.as_array().map(Vec::len), Some(2));
        tokio::time::advance(std::time::Duration::from_secs(90)).await;
        assert_eq!(given(&shared)["combinations"], first);
        drop(held);
        let _part = combination(&shared, "/r/a.git", "main").expect("the part that freed");
        let left = given(&shared)["combinations"].clone();
        assert_eq!(left.as_array().map(Vec::len), Some(1));
        assert_eq!(left[0]["branch"], "bolt/x");
    }

    /// A host process that gives no combinations is read as one with none.
    #[test]
    fn a_room_of_an_older_host_process_lists_no_combination() {
        let shared = room_of_one();
        let view = crate::host_process::view_of(&shared).unwrap();
        let mut older = serde_json::to_value(view).unwrap();
        assert!(older
            .as_object_mut()
            .unwrap()
            .remove("combinations")
            .is_some());
        let view = serde_json::from_value(older).expect("an older room reads");
        let mut room = serde_json::json!({});
        held_by_the_process(&mut room, &view).unwrap();
        assert_eq!(room["combinations"], serde_json::json!([]));
        assert!(lines_of_combinations(&room).is_empty());
    }

    /// `room.drained` is when the host was drained, and is left out while
    /// it is not.
    #[test]
    fn the_overview_gives_when_the_host_was_drained() {
        let drained = room(0, Some("2026-12-20T12:00:00Z"));
        assert_eq!(drained["drained"], "2026-12-20T12:00:00Z");
        assert!(room(0, None).get("drained").is_none());
    }
}
