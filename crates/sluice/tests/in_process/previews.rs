//! `sluice preview`, `sluice previews` and `sluice release <preview>`
//! over the fakes.

use crate::support;
use std::cell::Cell;

use clap::Parser;
use sluice::{run, Cli, Pause, CONFLICT, FAILED, LANDED, STOPPED};
use sluice_fakes::Fakes;

const BRANCH: &str = "bolt/concurrent-units";

const POLICY: &str = "[checkout]\nports = [\"web\", \"api\"]\n\n\
[branches.\"bolt/*\"]\nrequire = [\"#gate\"]\nparallel = 4\n\n\
[preview]\ncommand = [\"moon\", \"run\", \"app:preview\"]\n\
addresses = { web = \"https://{name.web}.localhost\", api = \"http://localhost:{port.api}/docs\" }\n";

struct Then<F: Fn(usize) -> bool>(Cell<usize>, F);

impl<F: Fn(usize) -> bool> Pause for Then<F> {
    fn pause(&self) -> bool {
        self.0.set(self.0.get() + 1);
        assert!(self.0.get() < 50, "waited too long");
        (self.1)(self.0.get())
    }
}

fn setup() -> Fakes {
    let f = Fakes::new();
    f.world.init(
        BRANCH,
        &[
            (".config/sluice.toml", POLICY),
            ("plugin/lib/plan.py", "plan"),
        ],
    );
    f.world.task("plugin:test", "plugin/");
    f
}

fn sluice_with(f: &Fakes, reserved: usize, pause: &dyn Pause, args: &[&str]) -> (i32, String) {
    let cli = Cli::try_parse_from(std::iter::once("sluice").chain(args.iter().copied())).unwrap();
    let mut out = Vec::new();
    let host = support::FakeHost::new(f.world.clone(), reserved);
    let code = run(cli, f.seams(), &host, &(), &(), &f.clock, pause, &mut out).unwrap();
    (code, String::from_utf8(out).unwrap())
}

fn sluice(f: &Fakes, args: &[&str]) -> (i32, String) {
    sluice_with(f, 0, &Then(Cell::new(0), |_| true), args)
}

/// The arguments: a branch and a revision; `previews`; `release` with a
/// preview or none.
#[test]
fn the_arguments() {
    assert!(Cli::try_parse_from(["sluice", "preview", BRANCH]).is_err());
    assert!(Cli::try_parse_from(["sluice", "preview", BRANCH, "abc", "--wait", "--json"]).is_ok());
    assert!(Cli::try_parse_from(["sluice", "preview", BRANCH, "abc", "--drive", "d1"]).is_ok());
    assert!(Cli::try_parse_from(["sluice", "previews", "--json"]).is_ok());
    assert!(Cli::try_parse_from(["sluice", "release", "preview/abc"]).is_ok());
    assert!(Cli::try_parse_from(["sluice", "release", "--worktree", "w"]).is_ok());
}

/// The addresses are printed when `sluice preview` returns, with the
/// command started and not yet ended.
#[test]
fn a_preview_returns_its_addresses_once_its_command_starts() {
    let f = setup();
    f.world.hold_runs(true);
    let rev = f.world.tip(BRANCH);
    let (code, out) = sluice(&f, &["preview", BRANCH, rev.as_str()]);
    assert_eq!(code, LANDED, "{out}");
    let name = format!("preview/{}", &rev.as_str()[..12]);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(
        lines[0],
        format!("{name} of {BRANCH} at {}: starting", rev.short())
    );
    let p = &f.world.live_previews()[0];
    assert_eq!(
        lines[1],
        format!(
            "  api  http://localhost:{}/docs",
            p.ports["SLUICE_PORT_API"]
        )
    );
    assert_eq!(
        lines[2],
        format!("  web  https://{}.localhost", p.names["SLUICE_NAME_WEB"])
    );
    assert!(lines[3].starts_with("  ports: SLUICE_PORT_API="), "{out}");
    let req = f.world.requests().pop().unwrap();
    assert_eq!(req.place.name, name);
    assert_eq!(req.command.as_deref(), Some("moon run app:preview"));
    // `[tests]` is the policy's, which names no runner here.
    assert!(!req.tests.contains_key("runner") && !req.tests.contains_key("command"));
    assert_eq!(req.place.env["SLUICE_NAME_WEB"], p.names["SLUICE_NAME_WEB"]);
    // Counted toward the host's bound while it runs.
    assert_eq!(sluice_seams::Tests::running(&f.tests).unwrap().sessions, 1);
    f.world.complete(&rev);
    let (_, out) = sluice(&f, &["previews"]);
    assert!(
        out.starts_with(&format!("{name} of {BRANCH} at {}: up\n", rev.short())),
        "{out}"
    );
    assert_eq!(
        sluice_seams::Tests::running(&f.tests).unwrap().sessions,
        0,
        "an ended command counts against nothing"
    );
}

/// A revision the branch has not landed is refused, and nothing is made
/// (`a-preview-is-made-only-at-a-landed-revision-and-decides-nothing`).
#[test]
fn an_unlanded_revision_is_refused() {
    let f = setup();
    let head = f
        .world
        .work(&f.world.tip(BRANCH), &[("plugin/x", Some("x"))]);
    let (code, out) = sluice(&f, &["preview", BRANCH, head.as_str()]);
    assert_eq!(code, CONFLICT);
    assert_eq!(
        out,
        format!(
            "refused: {BRANCH} has not landed {}: only what a branch has landed is previewed\n",
            head.short()
        )
    );
    assert!(f.world.live_previews().is_empty() && f.world.requests().is_empty());
    let (code, out) = sluice(&f, &["preview", "bolt/none", head.as_str()]);
    assert_eq!(
        (code, out.as_str()),
        (CONFLICT, "refused: no branch bolt/none\n")
    );
}

/// Asking again gives the same preview and starts nothing.
#[test]
fn asking_again_gives_the_same_preview() {
    let f = setup();
    let rev = f.world.tip(BRANCH);
    let (_, first) = sluice(&f, &["preview", BRANCH, rev.as_str(), "--json"]);
    let (code, again) = sluice(&f, &["preview", BRANCH, rev.as_str(), "--json"]);
    assert_eq!(code, LANDED);
    let a: serde_json::Value = serde_json::from_str(&first).unwrap();
    let b: serde_json::Value = serde_json::from_str(&again).unwrap();
    assert_eq!(a, b);
    assert_eq!(a["state"], "up");
    assert_eq!(a["exit"], 0);
    assert_eq!(f.world.requests().len(), 1);
}

/// With the bound full, the preview waits and starts when a run ends; it
/// never takes the reserve.
#[test]
fn a_preview_waits_for_room_and_never_takes_the_reserve() {
    let f = setup();
    f.world.host_limit(2);
    f.world.session_run("/w/other", true);
    let rev = f.world.tip(BRANCH);
    let world = f.world.clone();
    let pause = Then(Cell::new(0), move |n| {
        if n == 1 {
            assert!(world.started().is_empty(), "started into the reserve");
            world.kill_session("/w/other");
        }
        true
    });
    let (code, out) = sluice_with(&f, 1, &pause, &["preview", BRANCH, rev.as_str()]);
    assert_eq!(code, LANDED, "{out}");
    assert!(out.starts_with("waiting: the host is full\n"), "{out}");
    assert_eq!(f.world.started().len(), 1);
}

/// A start the check seam refuses at the host's bound waits as one the
/// count refused, and starts on the next try.
#[test]
fn a_preview_waits_on_a_start_refused_at_the_bound() {
    let f = setup();
    let rev = f.world.tip(BRANCH);
    f.world.refuse_next_start();
    let (code, out) = sluice_with(
        &f,
        0,
        &Then(Cell::new(0), |_| true),
        &["preview", BRANCH, rev.as_str()],
    );
    assert_eq!(code, LANDED, "{out}");
    assert!(out.starts_with("waiting: the host is full\n"), "{out}");
    assert_eq!(f.world.started().len(), 1);
}

/// A preview whose start is refused waits where it stood in the host's
/// line: it starts before the run of a worktree that came to wait at the
/// refusal, which waits still.
#[test]
fn a_preview_whose_start_is_refused_keeps_its_place() {
    let f = setup();
    let rev = f.world.tip(BRANCH);
    f.world.refuse_next_start();
    let room = support::fake_room(sluice_seams::Tests::bound(&f.tests).unwrap(), 0);
    let pause = Then(Cell::new(0), |n| {
        if n == 1 {
            assert!(f.world.started().is_empty(), "its start was refused");
            assert_eq!(room.lock().waiting().sessions, 1, "it waits still");
            let repository = std::path::Path::new("/fake/repo.git");
            room.lock().wait(repository, "/w/b", Some(BRANCH));
        }
        true
    });
    let (code, out) = sluice_with(&f, 0, &pause, &["preview", BRANCH, rev.as_str()]);
    assert_eq!(code, LANDED, "{out}");
    assert_eq!(f.world.started().len(), 1);
    assert_eq!(room.lock().waiting().sessions, 1, "the worktree's alone");
}

/// Stopped while it waits, nothing ran; asked again, the same preview
/// is taken up.
#[test]
fn a_preview_stopped_while_waiting_is_taken_up_again() {
    let f = setup();
    f.world.host_limit(1);
    f.world.session_run("/w/other", true);
    let rev = f.world.tip(BRANCH);
    let (code, out) = sluice_with(
        &f,
        0,
        &Then(Cell::new(0), |_| false),
        &["preview", BRANCH, rev.as_str()],
    );
    assert_eq!(code, STOPPED, "{out}");
    assert!(f.world.started().is_empty());
    let (_, out) = sluice(&f, &["previews"]);
    assert!(out.contains(": waiting\n"), "{out}");
    let names = f.world.live_previews()[0].names.clone();
    f.world.kill_session("/w/other");
    let (code, out) = sluice(&f, &["preview", BRANCH, rev.as_str()]);
    assert_eq!(code, LANDED, "{out}");
    assert_eq!(f.world.started().len(), 1);
    assert_eq!(f.world.live_previews()[0].names, names);
}

/// A failed command is reported with what it printed and released; `--wait`
/// exits 1; nothing is recorded; it stays listed until released.
#[test]
fn a_failed_preview_is_reported_and_released() {
    support::in_kit(|_| {
        let f = setup();
        f.world.preview_fails(true);
        let rev = f.world.tip(BRANCH);
        let (code, out) = sluice(&f, &["preview", BRANCH, rev.as_str(), "--wait"]);
        assert_eq!(code, FAILED, "{out}");
        let name = format!("preview/{}", &rev.as_str()[..12]);
        assert!(
            out.starts_with(&format!(
                "released {name}: its command failed; `sluice previews` shows what it printed\n"
            )),
            "{out}"
        );
        assert!(
            out.contains(": failed\n") && out.contains("\n  | preview failed"),
            "{out}"
        );
        assert_eq!(f.world.results_log(), "");
        assert_eq!(f.world.preview_releases(), vec![(name.clone(), true)]);
        let (_, listed) = sluice(&f, &["previews", "--json"]);
        let docs: serde_json::Value = serde_json::from_str(&listed).unwrap();
        assert_eq!(docs[0]["state"], "failed");
        assert!(docs[0]["output"].as_str().unwrap().contains("failed"));
        let (code, out) = sluice(&f, &["release", &name]);
        assert_eq!(code, LANDED);
        assert!(out.starts_with(&format!("released {name}: ")), "{out}");
        assert_eq!(sluice(&f, &["previews"]).1, "no previews\n");
        assert_eq!(sluice(&f, &["release", &name]).1, "nothing to release\n");
        let (code, out) = sluice(&f, &["release", &name, "--json"]);
        assert_eq!(code, LANDED);
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&out).unwrap(),
            serde_json::json!({"preview": name, "released": false})
        );
    });
}

/// Released by its revision; a preview that is up is never released
/// by a step.
#[test]
fn a_preview_is_released_only_when_asked() {
    let f = setup();
    let rev = f.world.tip(BRANCH);
    sluice(&f, &["preview", BRANCH, rev.as_str()]);
    let (code, _) = sluice(&f, &["step", BRANCH]);
    assert_eq!(code, 0);
    assert!(f.world.preview_releases().is_empty());
    let (_, out) = sluice(&f, &["release", rev.as_str(), "--json"]);
    let doc: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert!(
        doc["preview"].as_str().unwrap().starts_with("preview/"),
        "{out}"
    );
    assert_eq!(doc["released"], true);
    assert!(f.world.live_previews().is_empty());
}

/// A preview's release is the one its run stored when its command started,
/// so it is released after its branch is deleted: nothing of the branch or
/// its policy is read, and it is listed no more.
#[test]
fn a_preview_is_released_after_its_branch_is_gone() {
    let f = setup();
    let rev = f.world.tip(BRANCH);
    let (_, out) = sluice(&f, &["preview", BRANCH, rev.as_str(), "--json"]);
    let name = serde_json::from_str::<serde_json::Value>(&out).unwrap()["name"]
        .as_str()
        .unwrap()
        .to_string();
    f.world.delete_branch(BRANCH);
    let (code, out) = sluice(&f, &["release", &name]);
    assert_eq!(code, LANDED, "{out}");
    assert!(out.starts_with(&format!("released {name}: ")), "{out}");
    assert_eq!(f.world.preview_releases(), vec![(name, false)]);
    assert!(f.world.live_previews().is_empty());
    assert_eq!(sluice(&f, &["previews"]).1, "no previews\n");
}

/// A preview whose checkout is removed by hand has the release its run
/// stored run once by the next `sluice previews`, which says so, and is
/// freed with its ports and names; no later listing runs that release again
/// or asks for another
/// (`a-place-whose-working-copy-is-gone-is-released-once-and-freed`).
#[test]
fn a_removed_checkout_is_freed_by_the_next_listing() {
    let f = setup();
    let rev = f.world.tip(BRANCH);
    let (_, out) = sluice(&f, &["preview", BRANCH, rev.as_str(), "--json"]);
    let name = serde_json::from_str::<serde_json::Value>(&out).unwrap()["name"]
        .as_str()
        .unwrap()
        .to_string();
    f.world.remove_preview_checkout(&name);
    let (code, out) = sluice(&f, &["previews"]);
    assert_eq!(code, LANDED, "{out}");
    assert_eq!(
        out,
        format!(
            "freed {name}: its checkout no longer exists; its release ran once from its \
             scratch directory; its ports and names free\nno previews\n"
        )
    );
    assert_eq!(f.world.gone_releases(), std::slice::from_ref(&name));
    assert_eq!(f.world.freed_places(), [name]);
    assert_eq!(sluice(&f, &["previews"]).1, "no previews\n");
    assert_eq!(f.world.gone_releases().len(), 1);
    assert!(f.world.preview_releases().is_empty());
}

/// A preview asked for without `--wait` returns while its command runs; the
/// next `sluice previews` after its command ends well records it up, once
/// (`sluices-store-records-a-preview-by-its-start-its-up-and-its-end`).
#[test]
fn a_preview_up_is_recorded_by_the_next_listing() {
    let f = setup();
    f.world.hold_runs(true);
    let rev = f.world.tip(BRANCH);
    let (code, out) = sluice(&f, &["preview", BRANCH, rev.as_str()]);
    assert_eq!(code, LANDED, "{out}");
    assert_eq!(f.world.live_previews()[0].up, None, "still starting");
    f.world.complete(&rev);
    let (_, out) = sluice(&f, &["previews"]);
    assert!(out.contains(": up\n"), "{out}");
    let up = f.world.live_previews()[0].up.clone().expect("recorded up");
    sluice(&f, &["previews"]);
    assert_eq!(f.world.live_previews()[0].up, Some(up), "recorded once");
}

/// A preview waited for is recorded up before `sluice preview` prints it.
#[test]
fn a_waited_preview_is_recorded_up() {
    let f = setup();
    let rev = f.world.tip(BRANCH);
    let (code, out) = sluice(&f, &["preview", BRANCH, rev.as_str(), "--wait"]);
    assert_eq!(code, LANDED, "{out}");
    assert!(out.contains(": up\n"), "{out}");
    assert!(f.world.live_previews()[0].up.is_some());
}

/// The preview's record names the drive its asking names, as it was given
/// (`a-previews-drive-is-the-one-its-caller-names`).
#[test]
fn a_preview_keeps_the_drive_it_names() {
    let f = setup();
    let rev = f.world.tip(BRANCH);
    let drive = "7c9e6679-7425-40de-944b-e07fc1f90ae7";
    let (code, out) = sluice(&f, &["preview", BRANCH, rev.as_str(), "--drive", drive]);
    assert_eq!(code, LANDED, "{out}");
    assert_eq!(f.world.live_previews()[0].drive.as_deref(), Some(drive));
}

/// A preview asked for with no drive names none.
#[test]
fn a_preview_with_no_drive_names_none() {
    let f = setup();
    let rev = f.world.tip(BRANCH);
    let (code, out) = sluice(&f, &["preview", BRANCH, rev.as_str()]);
    assert_eq!(code, LANDED, "{out}");
    assert_eq!(f.world.live_previews()[0].drive, None);
}

/// A preview asked for again with another drive, once its command has
/// started, is the same preview, whose record still names its first drive.
#[test]
fn asking_again_keeps_the_first_drive() {
    let f = setup();
    f.world.hold_runs(true);
    let rev = f.world.tip(BRANCH);
    sluice(&f, &["preview", BRANCH, rev.as_str(), "--drive", "d1"]);
    let first = f.world.live_previews()[0].clone();
    let (code, out) = sluice(&f, &["preview", BRANCH, rev.as_str(), "--drive", "d2"]);
    assert_eq!(code, LANDED, "{out}");
    let previews = f.world.live_previews();
    assert_eq!(previews.len(), 1);
    assert_eq!(previews[0].drive.as_deref(), Some("d1"));
    assert_eq!(previews[0].id, first.id);
}

/// A drive that is not of a drive's form, or the drive `host`, whose word
/// `sluice_host` is the store of the host, is a command line sluice cannot
/// read: the binary exits 64 with weir's words, which name the drive, and
/// no checkout is made and no port taken.
#[test]
fn a_preview_drive_not_of_a_drives_form_is_refused() {
    let f = setup();
    let rev = f.world.tip(BRANCH);
    for drive in ["a/b", "", "host"] {
        let args = ["sluice", "preview", BRANCH, rev.as_str(), "--drive", drive];
        let refused = match Cli::try_parse_from(args) {
            Ok(_) => panic!("{args:?} read"),
            Err(e) => e,
        };
        // The binary exits USAGE for any line it cannot read that asks for
        // no help and no version.
        assert_ne!(refused.exit_code(), 0, "{refused}");
        let named = format!("the drive `{drive}` is not a drive's id");
        assert!(refused.to_string().contains(&named), "{named} in {refused}");
        if drive == "host" {
            let words = refused.to_string();
            assert!(words.contains("`sluice_host`"), "sluice_host in {words}");
        }
    }
    assert!(f.world.live_previews().is_empty());
    assert!(f.world.requests().is_empty());
}

/// The preview of `rev` on `BRANCH` made for the cloud's ask, its lease
/// ending at `lease`, and its command started: as `sluice host` makes one
/// from its drive's store.
fn asked_preview(f: &Fakes, rev: &sluice_seams::Rev, lease: &str) -> String {
    let s = sluice_core::Sluice::new(f.seams(), &f.clock);
    let plan = s.preview_plan(BRANCH, rev).unwrap().unwrap();
    let asked = sluice_seams::Asked {
        preview: "7c9e6679-7425-40de-944b-e07fc1f90ae7".into(),
        lease: lease.into(),
    };
    let (place, made) = s
        .make_preview(&plan, Some("d1"), Some(&asked))
        .unwrap()
        .unwrap();
    let part = sluice_seams::Tests::hold(
        &f.tests,
        sluice_seams::RunKind::Session,
        BRANCH,
        &sluice_seams::DeclaredCost::EVEN_SHARE,
    )
    .unwrap()
    .unwrap();
    s.start_preview(&plan, place, part).unwrap();
    made.name
}

/// The previews `sluice previews --json` lists, by name.
fn listed(f: &Fakes) -> std::collections::BTreeMap<String, serde_json::Value> {
    let (code, out) = sluice(f, &["previews", "--json"]);
    assert_eq!(code, LANDED, "{out}");
    let docs: Vec<serde_json::Value> = serde_json::from_str(&out).unwrap();
    docs.into_iter()
        .map(|doc| (doc["name"].as_str().unwrap().to_owned(), doc))
        .collect()
}

/// An ask's preview lists its lease, in the document and after its state
/// in the text, beside a caller's preview, which lists none.
#[test]
fn an_asks_preview_lists_its_lease() {
    let f = setup();
    f.world.hold_runs(true);
    let r1 = f.world.tip(BRANCH);
    let r2 = f
        .world
        .hand_commit(BRANCH, &[("plugin/lib/plan.py", Some("plan 2"))]);
    let asked = asked_preview(&f, &r2, "2026-12-08T12:00:00Z");
    let (code, out) = sluice(&f, &["preview", BRANCH, r1.as_str()]);
    assert_eq!(code, LANDED, "{out}");
    let callers = format!("preview/{}", &r1.as_str()[..12]);
    f.world.complete_all();
    let listed = listed(&f);
    assert_eq!(listed[&asked]["lease"], "2026-12-08T12:00:00Z");
    assert!(listed[&callers].get("lease").is_none(), "{listed:?}");
    let (_, text) = sluice(&f, &["previews"]);
    assert!(
        text.contains(&format!(
            "{asked} of {BRANCH} at {}: up until 2026-12-08T12:00:00Z\n",
            r2.short()
        )),
        "{text}"
    );
    assert!(
        text.contains(&format!("{callers} of {BRANCH} at {}: up\n", r1.short())),
        "{text}"
    );
}

/// A caller's preview lists no lease, and is still up three hours on,
/// with the host's passes reading it.
#[test]
fn a_callers_preview_lists_no_lease() {
    let f = setup();
    let r1 = f.world.tip(BRANCH);
    let (code, out) = sluice(&f, &["preview", BRANCH, r1.as_str()]);
    assert_eq!(code, LANDED, "{out}");
    let name = format!("preview/{}", &r1.as_str()[..12]);
    f.world.complete_all();
    for _ in 0..3 {
        f.world.advance(chrono::Duration::hours(1));
        listed(&f);
    }
    let listed = listed(&f);
    assert_eq!(listed[&name]["state"], "up");
    assert!(listed[&name].get("lease").is_none(), "{listed:?}");
    let (_, text) = sluice(&f, &["previews"]);
    assert!(!text.contains(" until "), "{text}");
}
