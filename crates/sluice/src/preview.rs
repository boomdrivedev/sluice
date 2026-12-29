//! `sluice preview`, `sluice previews` and `sluice release <preview>`: a
//! running copy of a revision a branch has landed, held until its caller
//! asks for its release
//! (`a-preview-is-made-only-at-a-landed-revision-and-decides-nothing`).
//! Its command counts against the host's bound while it runs, as a
//! session run does, and never takes the reserve.

use std::io::Write;

use anyhow::Result;
use sluice_core::preview::{Dropped, PreviewRefusal, PreviewState, PreviewView};
use sluice_core::{Clock, Sluice};
use sluice_seams::{Asked, PreviewPlace, Rev};

use crate::exec::Host;
use crate::scrub::{Scrub, NOT_SHOWN};
use crate::sessions::SessionRun;
use crate::told::{self, Kind};
use crate::{Pause, CONFLICT, FAILED, LANDED, STOPPED};

pub struct Ask<'a> {
    pub branch: String,
    pub revision: String,
    /// The drive the preview belongs to, as its caller named it
    /// (`a-previews-drive-is-the-one-its-caller-names`).
    pub drive: Option<String>,
    /// The cloud's ask this run takes, which `sluice host` reads from the
    /// store of `drive`; none for a caller's asking. The preview is made
    /// under the ask's id with its lease, and a preview of the revision that
    /// stands under another id refuses it.
    pub asked: Option<Asked>,
    /// Return once the command has ended, not once it has started.
    pub wait: bool,
    pub json: bool,
    pub host: &'a dyn Host,
    pub clock: &'a dyn Clock,
    pub pause: &'a dyn Pause,
}

/// Write human text: to stderr when stdout is the JSON document's.
fn say(out: &mut dyn Write, json: bool, text: &str) -> Result<()> {
    if json {
        crate::telemetry::say(text);
    } else {
        writeln!(out, "{text}")?;
    }
    Ok(())
}

/// Say what was released because nobody could use it.
pub fn tell_dropped(out: &mut dyn Write, json: bool, dropped: &[Dropped]) -> Result<()> {
    for d in dropped {
        let text = match (&d.error, &d.failed) {
            (Some(e), _) if d.held => format!(
                "{name} is held: its release failed: {e}. `sluice release {name}` runs it again",
                name = d.name
            ),
            (Some(e), _) => format!("could not release {}: {e}", d.name),
            (None, Some(_)) => format!(
                "released {}: its command failed; `sluice previews` shows what it printed",
                d.name
            ),
            (None, None) => {
                let gone = d.gone.clone().unwrap_or_default();
                format!(
                    "freed {}: its checkout no longer exists; {}; its ports and names free",
                    d.name,
                    crate::exec::gone_release(gone.ran, gone.failed.as_deref())
                )
            }
        };
        say(out, json, &text)?;
    }
    Ok(())
}

/// What was released because nobody could use it, as a JSON document
/// lists it.
pub fn dropped_json(dropped: &[Dropped]) -> Vec<serde_json::Value> {
    dropped
        .iter()
        .map(|d| {
            let mut doc = serde_json::json!({
                "name": d.name,
                "branch": d.branch,
                "released": d.error.is_none(),
                "failed": d.failed.is_some(),
                "error": d.error,
                "held": d.held,
            });
            if let Some(g) = &d.gone {
                doc["gone"] = serde_json::json!({"ran": g.ran, "failed": g.failed});
            }
            doc
        })
        .collect()
}

/// What a preview's command that failed printed, `output`, as `scrub`,
/// [`Scrub::here`], cleans it; none of it where the host's settings do not
/// read (`no-tool-repeats-a-secret-or-a-private-name@05fee066a88b`).
fn printed(output: &str, scrub: impl FnOnce() -> Result<Scrub>) -> String {
    match scrub() {
        Ok(scrub) => scrub.scrub(output),
        Err(_) => NOT_SHOWN.into(),
    }
}

/// One preview as `--json` prints it.
pub(crate) fn preview_json(v: &PreviewView) -> serde_json::Value {
    let p = &v.place;
    let mut doc = serde_json::json!({
        "name": p.name,
        "branch": p.branch,
        "revision": p.revision,
        "state": v.state.word(),
        "made": p.made,
        "checkout": p.path,
        "addresses": p.addresses,
        "names": p.names,
        "ports": p.ports,
    });
    if let PreviewState::Failed(output) = &v.state {
        doc["output"] = printed(output, Scrub::here).into();
    }
    if let Some(f) = &p.release_failed {
        doc["release_failed"] = serde_json::json!(f);
    }
    // An ask's preview: when its lease ends, and with it the preview.
    if let Some(lease) = &p.lease {
        doc["lease"] = lease.clone().into();
    }
    doc
}

/// One preview as text: its name, revision and state, and for an ask's
/// preview when its lease ends, then each address.
fn write_preview(v: &PreviewView, out: &mut dyn Write) -> Result<()> {
    let p = &v.place;
    let until = p
        .lease
        .as_ref()
        .map(|lease| format!(" until {lease}"))
        .unwrap_or_default();
    writeln!(
        out,
        "{} of {} at {}: {}{until}",
        p.name,
        p.branch,
        p.revision.short(),
        v.state.word()
    )?;
    let width = p.addresses.keys().map(String::len).max().unwrap_or(0);
    for (label, address) in &p.addresses {
        writeln!(out, "  {label:width$}  {address}")?;
    }
    if !p.ports.is_empty() {
        let ports: Vec<String> = p.ports.iter().map(|(k, v)| format!("{k}={v}")).collect();
        writeln!(out, "  ports: {}", ports.join(" "))?;
    }
    if let PreviewState::Failed(output) = &v.state {
        for line in printed(output, Scrub::here).trim_end().lines() {
            writeln!(out, "  | {line}")?;
        }
    }
    // Kept until it is released by name, or its failure accepted
    // (`a-failed-release-holds-its-place-and-never-its-branch`).
    if let Some(f) = &p.release_failed {
        let tries = match f.tries {
            1 => "1 try".to_string(),
            n => format!("{n} tries"),
        };
        let held = if f.stopped { ", held" } else { "" };
        writeln!(
            out,
            "  its release failed ({tries}{held}): sluice release {} runs it again, with --accept-failure frees it without",
            p.name
        )?;
        for line in f.failed.trim_end().lines() {
            writeln!(out, "  | {line}")?;
        }
    }
    Ok(())
}

/// A preview's command no longer runs: it counts against nothing.
fn uncount(host: &dyn Host, s: &Sluice<'_>, p: &PreviewPlace) -> Result<PreviewState> {
    let state = s.preview_state(p)?;
    if !matches!(state, PreviewState::Starting | PreviewState::Waiting) {
        host.end_session(&p.path.to_string_lossy())?;
    }
    Ok(state)
}

/// What a run of `sluice preview` gives its caller: its exit, and where it
/// refused, the refusal and its words, those it prints after `refused: `,
/// so a caller in the host process reads no printed text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ran {
    pub code: i32,
    pub refused: Option<(PreviewRefusal, String)>,
}

impl Ran {
    fn code(code: i32) -> Ran {
        Ran {
            code,
            refused: None,
        }
    }
}

impl Ask<'_> {
    pub fn run(&self, s: &Sluice<'_>, out: &mut dyn Write) -> Result<i32> {
        Ok(self.take(s, out)?.code)
    }

    /// [`Ask::run`], giving back its refusal, where it refused, beside its
    /// exit.
    pub fn take(&self, s: &Sluice<'_>, out: &mut dyn Write) -> Result<Ran> {
        let seams = s.seams();
        let json = self.json;
        let Some(revision) = self.host.revision(&self.revision)? else {
            return self.refuse(out, PreviewRefusal::NoRevision, &Rev::new(&self.revision));
        };
        let revision = Rev::new(revision);
        tell_dropped(out, json, &s.release_unusable_previews()?)?;
        let plan = match s.preview_plan(&self.branch, &revision)? {
            Ok(p) => p,
            Err(r) => return self.refuse(out, r, &revision),
        };

        // A preview of the revision that stands under another id refuses
        // the cloud's ask, and is left as it is.
        let standing = s.preview_of(&revision)?;
        if let (Some(asked), Some(p)) = (&self.asked, &standing) {
            if p.id.as_deref() != Some(asked.preview.as_str()) {
                return self.refuse(out, PreviewRefusal::Standing(p.name.clone()), &revision);
            }
        }
        // A preview whose command has started is given back as it is;
        // one whose asker stopped while it waited is taken up.
        let existing = standing.filter(|p| p.run.is_some() || p.failed.is_some());
        if existing.is_none() {
            let made = {
                let _lock = seams.state.wait_lock(&self.branch)?;
                s.make_preview(&plan, self.drive.as_deref(), self.asked.as_ref())?
            };
            let (place, preview) = match made {
                Ok(made) => made,
                Err(r) => return self.refuse(out, r, &revision),
            };
            // Its room asked of the host process, which holds the host's
            // bound for every repository, waiting in its order while it
            // says why, never in the reserve; a start refused at the bound
            // asks again, in the place it had.
            let here = crate::host_process::Here {
                s,
                host: self.host,
                pulls: &(),
                clock: self.clock,
            };
            let mut told = crate::host_process::room::Told::default();
            let stopped = |out: &mut dyn Write| -> Result<Ran> {
                say(
                    out,
                    json,
                    &format!(
                        "stopped: {} waits; ask for it again to start it",
                        preview.name
                    ),
                )?;
                Ok(Ran::code(STOPPED))
            };
            // Kept until the command has started, so a refused start waits
            // where it stood in the host's line. A preview's command is one
            // check with no declared cost.
            let mut holding = self.host.host_process().hold(
                &here,
                &crate::host_process::protocol::PartAsk {
                    kind: sluice_seams::RunKind::Session,
                    place: preview.name.clone(),
                    branch: self.branch.clone(),
                    cost: sluice_seams::DeclaredCost::EVEN_SHARE,
                },
            )?;
            'start: loop {
                let part = loop {
                    match holding.next(std::time::Duration::from_millis(100))? {
                        Some(crate::host_process::Holds::Held(part)) => break part,
                        Some(crate::host_process::Holds::Waiting(why)) => {
                            if let Some(words) = told.first(why) {
                                say(out, json, words)?;
                            }
                        }
                        None => {}
                    }
                    if !self.pause.pause() {
                        return stopped(out);
                    }
                };
                let _guard = seams.state.wait_lock(&self.branch)?;
                match s.start_preview(&plan, place.clone(), part) {
                    Ok(run) => {
                        let held = self.host.lock_sessions()?;
                        self.host.begin_session(
                            held.as_ref(),
                            &SessionRun {
                                worktree: preview.path.to_string_lossy().into_owned(),
                                place: preview.name.clone(),
                                branch: self.branch.clone(),
                                pid: std::process::id(),
                                started: self
                                    .clock
                                    .now()
                                    .to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
                                run_dir: self.host.run_dir(&run).unwrap_or_default(),
                                command: None,
                                tasks: Vec::new(),
                            },
                        )?;
                        break 'start;
                    }
                    Err(e) if e.downcast_ref::<sluice_seams::AtBound>().is_some() => {
                        if let Some(words) = told.first(crate::host_process::room::Why::Full) {
                            say(out, json, words)?;
                        }
                        if !self.pause.pause() {
                            return stopped(out);
                        }
                    }
                    Err(e) => return Err(e),
                }
            }
        }

        let mut view = self.view(s, &revision)?;
        while self.wait && view.state == PreviewState::Starting {
            if !self.pause.pause() {
                say(out, json, "stopped: the preview's command goes on")?;
                return Ok(Ran::code(STOPPED));
            }
            view = self.view(s, &revision)?;
        }
        let code = match (&view.state, self.wait) {
            (PreviewState::Failed(_), true) => FAILED,
            _ => LANDED,
        };
        if matches!(view.state, PreviewState::Failed(_)) {
            tell_dropped(out, json, &s.release_unusable_previews()?)?;
            view = self.view(s, &revision)?;
        }
        if json {
            let mut doc = preview_json(&view);
            doc["exit"] = code.into();
            writeln!(out, "{}", crate::json::line(&doc))?;
        } else {
            write_preview(&view, out)?;
        }
        Ok(Ran::code(code))
    }

    /// Says the refusal `r` of a preview of `revision`, and gives it back
    /// with its words, exiting 2.
    fn refuse(&self, out: &mut dyn Write, r: PreviewRefusal, revision: &Rev) -> Result<Ran> {
        let next = match r {
            PreviewRefusal::NoRevision
            | PreviewRefusal::NoTable
            | PreviewRefusal::UnlistedPort(_) => vec![],
            PreviewRefusal::Standing(_) => vec!["sluice previews".to_string()],
            _ => vec!["sluice overview".to_string()],
        };
        let words = match &r {
            PreviewRefusal::NoRevision => format!("no revision {}", self.revision),
            PreviewRefusal::NoBranch => format!("no branch {}", self.branch),
            PreviewRefusal::NotManaged => format!(
                "no [branches] table in .config/sluice.toml on {} names it",
                self.branch
            ),
            PreviewRefusal::NotLanded => format!(
                "{} has not landed {}: only what a branch has landed is previewed",
                self.branch,
                revision.short()
            ),
            PreviewRefusal::NoTable => format!(
                "no [preview] table in .config/sluice.toml at {}",
                revision.short()
            ),
            PreviewRefusal::Standing(name) => format!(
                "the preview {name} of {} stands under another id; one revision has one preview \
                 on a host",
                revision.short()
            ),
            PreviewRefusal::UnlistedPort(words) => words.clone(),
        };
        told::tell(
            out,
            self.json,
            Kind::Refused,
            &format!("refused: {words}"),
            &next,
        )?;
        Ok(Ran {
            code: CONFLICT,
            refused: Some((r, words)),
        })
    }

    /// The preview of `revision` as it stands, each preview read up
    /// recorded so first: after its command starts, at each look while
    /// `--wait` waits, and before it prints.
    fn view(&self, s: &Sluice<'_>, revision: &Rev) -> Result<PreviewView> {
        s.record_previews_up()?;
        let place = s
            .preview_of(revision)?
            .ok_or_else(|| anyhow::anyhow!("the preview of {revision} was released meanwhile"))?;
        let state = uncount(self.host, s, &place)?;
        Ok(PreviewView { place, state })
    }
}

/// `sluice previews`: every preview on the host, with its state, each
/// read up recorded so before it lists.
pub fn list(s: &Sluice<'_>, host: &dyn Host, json: bool, out: &mut dyn Write) -> Result<i32> {
    tell_dropped(out, json, &s.release_unusable_previews()?)?;
    s.record_previews_up()?;
    let mut views = Vec::new();
    for place in s.seams().checkout.previews()? {
        let state = uncount(host, s, &place)?;
        views.push(PreviewView { place, state });
    }
    if json {
        let docs: Vec<serde_json::Value> = views.iter().map(preview_json).collect();
        writeln!(
            out,
            "{}",
            crate::json::pretty(&serde_json::Value::from(docs))?
        )?;
    } else if views.is_empty() {
        writeln!(out, "no previews")?;
    } else {
        for v in &views {
            write_preview(v, out)?;
        }
    }
    Ok(LANDED)
}

/// `sluice release <preview>`: release a preview at its caller's asking. The
/// name may be given whole, `preview/<rev>`, or as the revision. A release
/// that fails exits 1, saying what failed, and leaves the preview held
/// (`a-failed-release-holds-its-place-and-never-its-branch`); with `accept`,
/// it is freed with nothing run.
pub fn release(
    s: &Sluice<'_>,
    host: &dyn Host,
    preview: &str,
    accept: bool,
    json: bool,
    out: &mut dyn Write,
) -> Result<i32> {
    let name = if preview.starts_with(sluice_core::preview::PREVIEW) {
        preview.to_string()
    } else {
        match host.revision(preview)? {
            Some(rev) => Sluice::preview_name(&Rev::new(rev)),
            None => format!("{}{preview}", sluice_core::preview::PREVIEW),
        }
    };
    let place = s
        .seams()
        .checkout
        .previews()?
        .into_iter()
        .find(|p| p.name == name);
    let released = match accept {
        true => s.accept_preview(&name, crate::BY_HAND),
        false => s.release_preview(&name),
    };
    let (released, failed) = match released {
        Ok(r) => (r, None),
        Err(e) => (false, Some(format!("{e:#}"))),
    };
    if released {
        if let Some(p) = place {
            host.end_session(&p.path.to_string_lossy())?;
        }
    }
    let text = match (&failed, released) {
        (Some(e), _) => format!(
            "could not release {name}: {e}\n\
             `sluice release {name}` runs it again; `sluice release {name} --accept-failure` frees it without"
        ),
        (None, true) if accept => format!(
            "freed {name} without its release command: its command's run ended, its checkout removed, its ports and names free"
        ),
        (None, true) => format!(
            "released {name}: its command's run ended, the release command run, its ports and names free"
        ),
        (None, false) => "nothing to release".into(),
    };
    if json {
        if failed.is_some() {
            crate::telemetry::say(&text);
        }
        let mut doc = serde_json::json!({ "preview": name, "released": released });
        if accept {
            doc["accepted"] = released.into();
        }
        if let Some(f) = &failed {
            doc["failed"] = f.clone().into();
        }
        writeln!(out, "{}", crate::json::line(&doc))?;
    } else {
        writeln!(out, "{text}")?;
    }
    Ok(if failed.is_some() { FAILED } else { LANDED })
}

#[cfg(test)]
mod tests {
    use std::any::Any;
    use std::path::PathBuf;

    use sluice_core::policy::POLICY_PATH;
    use sluice_fakes::Fakes;
    use sluice_seams::{Checkout as _, RunHandle, RunKind, TaskProgress, Tests as _};

    use super::*;
    use crate::exec::Host;

    const POLICY: &str = "[tests]\nrunner = \"fake\"\n\n[checkout]\n\n\
                          [branches.main]\nrequire = [\"#gate\"]\ntimeout = \"20m\"\n\n\
                          [preview]\ncommand = \"make preview\"\n";

    const ASKED: &str = "7c9e6679-7425-40de-944b-e07fc1f90ae7";

    /// What a preview's command printed is shown with no secret the host
    /// gives its runs, and not at all where the host's settings do not read.
    #[test]
    fn a_failed_previews_output_holds_no_secret() {
        let given = [("CACHE_PASSWORD".to_string(), "made-up-by-this-test".into())];
        let scrub = Scrub::with(std::iter::empty(), given.into_iter());
        let output = "login made-up-by-this-test";
        assert_eq!(printed(output, || Ok(scrub)), "login [redacted]");
        assert_eq!(printed(output, || anyhow::bail!("unread")), NOT_SHOWN);
    }

    /// A host as a preview whose command has started, or a refusal, asks
    /// it: the revisions it holds, by name, and the end of a session.
    /// Nothing else of it is asked.
    struct Here {
        revisions: Vec<(String, String)>,
    }

    impl Host for Here {
        fn reserved(&self) -> usize {
            unreachable!("no room is asked")
        }
        fn programs(&self) -> Result<crate::programs::Programs> {
            unreachable!("no program runs")
        }
        fn host_process(&self) -> &dyn crate::host_process::HostProcess {
            unreachable!("no room is asked of the host process")
        }
        fn worktree(&self, _: &str) -> Result<String> {
            unreachable!("no worktree is read")
        }
        fn lock_sessions(&self) -> Result<Box<dyn Any>> {
            unreachable!("no session begins")
        }
        fn begin_session(&self, _: &dyn Any, _: &crate::sessions::SessionRun) -> Result<()> {
            unreachable!("no session begins")
        }
        fn end_session(&self, _: &str) -> Result<()> {
            Ok(())
        }
        fn session_tasks(&self, _: &str, _: &[TaskProgress]) -> Result<()> {
            unreachable!("no session runs")
        }
        fn run_dir(&self, _: &RunHandle) -> Option<PathBuf> {
            unreachable!("no run starts")
        }
        fn end_run(&self, _: &RunHandle) -> Result<()> {
            unreachable!("no run ends")
        }
        fn revision(&self, rev: &str) -> Result<Option<String>> {
            Ok(self
                .revisions
                .iter()
                .find(|(name, _)| name == rev)
                .map(|(_, full)| full.clone()))
        }
        fn name(&self) -> String {
            unreachable!("nothing is recorded")
        }
        fn repository(&self) -> Result<String> {
            unreachable!("no repository is read")
        }
        fn repository_gone(&self, _: &str) -> bool {
            unreachable!("nothing is watched")
        }
        fn tips(&self) -> Result<Vec<Rev>> {
            unreachable!("no tip is read")
        }
        fn holds_policy(&self, _: &[Rev]) -> Result<bool> {
            unreachable!("no tip is read")
        }
        fn default_branch(&self) -> Result<Option<sluice_core::overview::OrderFrom>> {
            unreachable!("nothing is ordered")
        }
    }

    struct Never;

    impl Pause for Never {
        fn pause(&self) -> bool {
            false
        }
    }

    /// `main` landed with a preview table, the host holding its tip by
    /// the name `R2` and a commit `main` has not landed by `R9`.
    fn fakes() -> (Fakes, Here) {
        let f = Fakes::new();
        f.world.hold_runs(true);
        let rev = f.world.init("main", &[(POLICY_PATH, POLICY), ("lib", "1")]);
        let host = Here {
            revisions: vec![
                ("R2".into(), rev.to_string()),
                (
                    "R9".into(),
                    "d00d000000000000000000000000000000000000".into(),
                ),
            ],
        };
        (f, host)
    }

    /// The run of `sluice preview main <revision>` for `asked` on `host`:
    /// what it gave back and what it said.
    fn take(f: &Fakes, host: &Here, revision: &str, asked: Option<Asked>) -> (Ran, String) {
        let s = Sluice::new(f.seams(), &f.clock);
        let mut out = Vec::new();
        let ran = Ask {
            branch: "main".into(),
            revision: revision.into(),
            drive: Some("d1".into()),
            asked,
            wait: false,
            json: false,
            host,
            clock: &f.clock,
            pause: &Never,
        }
        .take(&s, &mut out)
        .unwrap();
        (ran, String::from_utf8(out).unwrap())
    }

    /// The preview of `main`'s tip made and its command started, for
    /// `asked` or a caller; the preview.
    fn started(f: &Fakes, asked: Option<&Asked>) -> PreviewPlace {
        let s = Sluice::new(f.seams(), &f.clock);
        let rev = f.world.tip("main");
        let plan = s.preview_plan("main", &rev).unwrap().unwrap();
        let (place, made) = s.make_preview(&plan, Some("d1"), asked).unwrap().unwrap();
        let part = f
            .tests
            .hold(
                RunKind::Session,
                "main",
                &sluice_seams::DeclaredCost::EVEN_SHARE,
            )
            .unwrap()
            .unwrap();
        s.start_preview(&plan, place, part).unwrap();
        made
    }

    fn asked() -> Asked {
        Asked {
            preview: ASKED.into(),
            lease: "2026-12-08T12:00:00Z".into(),
        }
    }

    /// A run for an ask that `sluice preview` refuses gives the refusal
    /// back with its words, those it prints after `refused: `: a revision
    /// the branch has not landed, no revision of that name, and a preview
    /// of the revision that stands under another id, which stays.
    #[test]
    fn an_asks_refusal_is_given_back_with_its_words() {
        let (f, host) = fakes();
        let (ran, said) = take(&f, &host, "R9", Some(asked()));
        assert_eq!(ran.code, CONFLICT);
        let (refusal, words) = ran.refused.unwrap();
        assert_eq!(refusal, PreviewRefusal::NotLanded);
        assert_eq!(
            words,
            "main has not landed d00d000: only what a branch has landed is previewed"
        );
        assert!(said.contains(&format!("refused: {words}")), "{said}");

        let (ran, _) = take(&f, &host, "R7", Some(asked()));
        assert_eq!(
            ran.refused,
            Some((PreviewRefusal::NoRevision, "no revision R7".into()))
        );

        let callers = started(&f, None);
        let (ran, said) = take(&f, &host, "R2", Some(asked()));
        let (refusal, words) = ran.refused.unwrap();
        assert_eq!(refusal, PreviewRefusal::Standing(callers.name.clone()));
        assert!(words.contains(&callers.name), "{words}");
        assert!(said.contains(&format!("refused: {words}")), "{said}");
        let listed = f.checkout.previews().unwrap();
        assert_eq!((listed.len(), &listed[0].id), (1, &callers.id));
    }

    /// A caller's asking of a revision whose ask's preview stands is given
    /// that preview as it stands, with the ask's id and lease.
    #[test]
    fn a_caller_is_given_an_asks_preview_as_it_stands() {
        let (f, host) = fakes();
        let made = started(&f, Some(&asked()));
        let (ran, said) = take(&f, &host, "R2", None);
        assert_eq!(ran, Ran::code(LANDED));
        assert!(said.contains(&made.name), "{said}");
        let listed = f.checkout.previews().unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].id.as_deref(), Some(ASKED));
        assert_eq!(listed[0].lease.as_deref(), Some("2026-12-08T12:00:00Z"));
    }
}
