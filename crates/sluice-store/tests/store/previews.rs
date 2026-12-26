//! Whole lives of previews through sluice's core over the fakes, its
//! checkout `Previewed` with the stores of a host folder in the kit's state
//! folder, on the kit's tasks: each preview's start, its being ready and its end in the
//! store of the drive its caller named, or of `local`, once each, and a
//! store that fails holds up no preview
//! (`sluices-store-records-a-preview-by-its-start-its-up-and-its-end`).

use std::sync::{Arc, Mutex};

use serde_json::{json, Value};
use sluice_core::{Seams, Sluice};
use sluice_events::v8;
use sluice_fakes::{FakeCheckout, Fakes};
use sluice_seams::{Checkout, PreviewEnd, RunKind, Tests};
use sluice_store::drive::{Drive, Stores};
use sluice_store::{Event, Previewed};

use crate::git::FakeGit;

const BRANCH: &str = "main";

/// main's gate, and a preview table whose command the fakes run.
const POLICY: &str = "[tests]\nrunner = \"fake\"\n\n[checkout]\nports = [\"web\"]\n\n\
    [branches.main]\nrequire = [\"#gate\"]\ntimeout = \"20m\"\n\n\
    [preview]\ncommand = \"make preview\"\n\
    addresses = { web = \"https://{name.web}.localhost\" }\n";

/// The first preview's id, as the fake checkout makes it.
const ID: &str = "00000000-0000-4000-8000-000000000001";

struct Life {
    fakes: Fakes,
    previewed: Previewed<FakeCheckout>,
    stores: Arc<Stores>,
    git: FakeGit,
    /// What the stores said of their failures.
    said: Arc<Mutex<Vec<String>>>,
}

/// `test` run in the kit, off its runtime as sluice's core runs, over
/// `main` in the repository `o/r` with a preview table. The stores are a
/// host folder's in the kit's state folder, made by `host` first, and shut
/// at the test's end.
fn in_life_with(
    host: impl FnOnce(&std::path::Path) + Send + 'static,
    test: impl FnOnce(&Life) + Send + 'static,
) {
    crate::run(|kit| async move {
        let folder = kit.state().join("host");
        std::fs::create_dir_all(&folder).unwrap();
        host(&folder);
        let said = Arc::new(Mutex::new(Vec::new()));
        let saying = said.clone();
        let stores = Arc::new(
            Stores::new(
                &folder,
                kit.tasks(),
                sluice_store::drive::SPOKEN,
                weir_resident::store::Build::new("a test", "a test"),
            )
            .named("studio".into())
            .saying(move |line| saying.lock().unwrap().push(line.to_owned())),
        );
        let fakes = Fakes::new();
        fakes
            .world
            .init(BRANCH, &[(".config/sluice.toml", POLICY), ("a/lib", "a1")]);
        let checkout = Fakes::of(fakes.world.clone()).checkout;
        let git = FakeGit::on_a_remote();
        let life = Life {
            previewed: Previewed::new(checkout, "o/r", stores.clone(), Arc::new(git.clone())),
            git,
            fakes,
            stores: stores.clone(),
            said,
        };
        kit.tasks().core(move |_| test(&life)).await;
        stores.shut().await;
    });
}

fn in_life(test: impl FnOnce(&Life) + Send + 'static) {
    in_life_with(|_| {}, test)
}

impl Life {
    fn sluice(&self) -> Sluice<'_> {
        Sluice::new(
            Seams {
                checkout: &self.previewed,
                tests: &self.fakes.tests,
                branch: &self.fakes.branch,
                driver: &self.fakes.driver,
                state: &self.fakes.state,
                deliveries: &self.fakes.deliveries,
                approvals: &self.fakes.approvals,
                quarantine: &sluice_seams::NoQuarantine,
            },
            &self.fakes.clock,
        )
    }

    /// The preview of main's tip made, of the drive `drive`; its name.
    fn made(&self, drive: Option<&str>) -> String {
        let s = self.sluice();
        let plan = s
            .preview_plan(BRANCH, &self.fakes.world.tip(BRANCH))
            .unwrap()
            .unwrap();
        s.make_preview(&plan, drive, None).unwrap().unwrap().1.name
    }

    /// The preview of main's tip made, of the drive `drive`, and its command
    /// started, running until the world completes it; its name.
    fn started(&self, drive: Option<&str>) -> String {
        self.fakes.world.hold_runs(true);
        let s = self.sluice();
        let plan = s
            .preview_plan(BRANCH, &self.fakes.world.tip(BRANCH))
            .unwrap()
            .unwrap();
        let (place, made) = s.make_preview(&plan, drive, None).unwrap().unwrap();
        let part = self
            .fakes
            .tests
            .hold(
                RunKind::Session,
                BRANCH,
                &sluice_seams::DeclaredCost::EVEN_SHARE,
            )
            .unwrap()
            .unwrap();
        s.start_preview(&plan, place, part).unwrap();
        made.name
    }

    /// The preview's command ended, and read up.
    fn up(&self) {
        self.fakes.world.complete_all();
        self.sluice().record_previews_up().unwrap();
    }

    /// The events of `drive`'s store, by name and arguments, in its log's
    /// order; none where its store was never made.
    fn events(&self, drive: &str) -> Vec<(String, Value)> {
        let drive = Drive::named(drive);
        if !self.stores.folder(&drive).exists() {
            return Vec::new();
        }
        self.stores.events(&drive).unwrap()
    }

    /// The names of `drive`'s store's events, in its log's order.
    fn names(&self, drive: &str) -> Vec<String> {
        self.events(drive)
            .into_iter()
            .map(|(name, _)| name)
            .collect()
    }

    /// The reason of each `v8.PreviewEnded` of `drive`'s store.
    fn ends(&self, drive: &str) -> Vec<String> {
        self.events(drive)
            .into_iter()
            .filter(|(name, _)| name == "v8.PreviewEnded")
            .map(|(_, args)| args["reason"].as_str().unwrap().to_owned())
            .collect()
    }
}

/// A preview that names the drive `d1`, up and released at its caller's
/// asking, puts its start, its being ready and its end, `stopped`, in that
/// order, in `sluice_d1`, and nothing in `sluice_local`; each names the
/// repository, the branch, the preview's id, this computer and its cause,
/// which is the caller's request, and the start its revision and addresses.
#[test]
fn a_previews_life_is_three_events_in_its_drives_store() {
    in_life(|life| {
        let name = life.started(Some("d1"));
        life.up();
        assert!(life.sluice().release_preview(&name).unwrap());
        let events = life.events("d1");
        let names: Vec<&str> = events.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(
            names,
            ["v8.PreviewStarted", "v8.PreviewReady", "v8.PreviewEnded"]
        );
        for (event, args) in &events {
            assert_eq!(args["repository"], "o/r", "{event}");
            assert_eq!(args["branch"], BRANCH, "{event}");
            assert_eq!(args["branch_has_remote"], true, "{event}");
            assert_eq!(args["host"], "studio", "{event}");
            assert_eq!(args["preview_id"], ID, "{event}");
            assert_eq!(args["cause"], ID, "{event}");
        }
        let started = &events[0].1;
        let web = life.fakes.world.tip(BRANCH);
        assert_eq!(started["revision"], web.as_str());
        assert_eq!(
            started["addresses"],
            json!([{
                "label": "web",
                "url": format!("https://web-{}--main.localhost", web.short()),
            }])
        );
        assert_eq!(life.ends("d1"), ["stopped"]);
        assert_eq!(life.names("local"), Vec::<String>::new());
    });
}

/// A preview that names no drive puts its events in `sluice_local`.
#[test]
fn a_preview_with_no_drive_goes_to_local() {
    in_life(|life| {
        life.started(None);
        assert_eq!(life.names("local"), ["v8.PreviewStarted"]);
    });
}

/// A preview asked for again, and its run kept again, starts once.
#[test]
fn asked_again_starts_once() {
    in_life(|life| {
        let name = life.started(Some("d1"));
        life.made(Some("d2"));
        let run = life.previewed.previews().unwrap()[0].run.clone().unwrap();
        life.previewed.preview_run(&name, &run).unwrap();
        assert_eq!(life.names("d1"), ["v8.PreviewStarted"]);
        assert_eq!(life.names("d2"), Vec::<String>::new());
    });
}

/// A preview whose command fails is never up, and its release for that
/// ends it `command_failed`.
#[test]
fn a_failed_command_ends_failed_and_is_never_up() {
    in_life(|life| {
        life.fakes.world.preview_fails(true);
        life.started(None);
        life.up();
        life.sluice().release_unusable_previews().unwrap();
        assert_eq!(
            life.names("local"),
            ["v8.PreviewStarted", "v8.PreviewEnded"]
        );
        assert_eq!(life.ends("local"), ["command_failed"]);
    });
}

/// A preview whose command stopped with the host before it reported ends
/// `host_restarted`, and is kept as a failed one is.
#[test]
fn a_command_lost_with_the_host_ends_host_restarted() {
    in_life(|life| {
        life.started(None);
        life.fakes.world.lose(&life.fakes.world.tip(BRANCH));
        life.sluice().release_unusable_previews().unwrap();
        assert_eq!(life.ends("local"), ["host_restarted"]);
        assert!(life.previewed.previews().unwrap()[0].failed.is_some());
    });
}

/// A member's preview says at its start that the ask made it, and at its
/// end that the ask for its stop did, or the ask where its lease ended.
#[test]
fn a_members_preview_names_what_made_each_event() {
    const REQUEST: &str = "0190b1c2-0060-7c3e-9e21-4f0d6b7c8a91";
    const STOP: &str = "0190b1c2-0068-7c3e-9e21-4f0d6b7c8a91";
    for (end, reason, cause) in [
        (PreviewEnd::Stopped, "stopped", STOP),
        (PreviewEnd::Expired, "expired", REQUEST),
    ] {
        in_life(move |life| {
            let asks = vec![
                Event::PreviewRequested(v8::PreviewRequested {
                    at: "2026-12-08T10:00:00Z".into(),
                    branch: BRANCH.into(),
                    branch_has_remote: true,
                    cause: "the cloud's request".into(),
                    event_id: REQUEST.into(),
                    expires_at: "2026-12-08T12:00:00Z".into(),
                    host: None,
                    preview_id: ID.into(),
                    repository: "o/r".into(),
                    requested_by_member: "mbr-3f2b".into(),
                    requested_host_id: "hst-0123456789abcdef0123456789abcdef".into(),
                    revision: life.fakes.world.tip(BRANCH).to_string(),
                }),
                Event::PreviewStopRequested(v8::PreviewStopRequested {
                    at: "2026-12-08T10:30:00Z".into(),
                    branch: BRANCH.into(),
                    branch_has_remote: true,
                    cause: "the cloud's request".into(),
                    event_id: STOP.into(),
                    host: None,
                    preview_id: ID.into(),
                    repository: "o/r".into(),
                    requested_by_member: "mbr-3f2b".into(),
                }),
            ];
            life.stores.commit(&Drive::named("d1"), asks).unwrap();
            let name = life.started(Some("d1"));
            assert!(life.previewed.release_preview(&name, end, 0).unwrap());
            let events = life.events("d1");
            assert_eq!(events[2].1["cause"], REQUEST);
            assert_eq!(life.ends("d1"), [reason]);
            assert_eq!(events[3].1["cause"], cause);
        });
    }
}

/// The end of a preview whose branch was deleted meanwhile says of its
/// remote what its start said.
#[test]
fn a_deleted_branchs_preview_ends_as_it_started() {
    in_life(|life| {
        let name = life.started(None);
        life.git.forget_remote();
        assert!(life.sluice().release_preview(&name).unwrap());
        let events = life.events("local");
        assert_eq!(events[1].0, "v8.PreviewEnded");
        assert_eq!(events[1].1["branch_has_remote"], true);
    });
}

/// A failed preview, kept and then released by its caller, ends once.
#[test]
fn a_failed_preview_released_by_its_caller_ends_once() {
    in_life(|life| {
        life.fakes.world.preview_fails(true);
        let name = life.started(None);
        life.fakes.world.complete_all();
        life.sluice().release_unusable_previews().unwrap();
        assert!(life.sluice().release_preview(&name).unwrap());
        assert_eq!(life.ends("local"), ["command_failed"]);
    });
}

/// A preview whose checkout is removed by hand ends `checkout_missing`
/// once it is freed.
#[test]
fn a_gone_checkout_ends_gone() {
    in_life(|life| {
        let name = life.started(None);
        life.up();
        life.fakes.world.remove_preview_checkout(&name);
        life.sluice().release_unusable_previews().unwrap();
        assert_eq!(
            life.names("local"),
            ["v8.PreviewStarted", "v8.PreviewReady", "v8.PreviewEnded"]
        );
        assert_eq!(life.ends("local"), ["checkout_missing"]);
    });
}

/// A release that fails ends nothing; the preview ends `cleanup_waived` once its
/// failure is accepted and it is freed.
#[test]
fn a_failed_release_ends_nothing_until_accepted() {
    in_life(|life| {
        let name = life.started(None);
        life.up();
        life.fakes.world.release_fails(Some("boom"));
        assert!(life.sluice().release_preview(&name).is_err());
        assert_eq!(
            life.names("local"),
            ["v8.PreviewStarted", "v8.PreviewReady"]
        );
        life.fakes.world.release_fails(None);
        assert!(life.sluice().accept_preview(&name).unwrap());
        assert_eq!(life.ends("local"), ["cleanup_waived"]);
    });
}

/// A preview whose command never started, made and then released, has no
/// event in any store.
#[test]
fn a_preview_that_never_started_has_no_event() {
    in_life(|life| {
        let name = life.made(Some("d1"));
        assert!(life.sluice().release_preview(&name).unwrap());
        assert_eq!(life.names("d1"), Vec::<String>::new());
        assert_eq!(life.names("local"), Vec::<String>::new());
    });
}

/// A preview whose record an earlier sluice made, with no id, has no event
/// for its start, its being ready or its end.
#[test]
fn a_preview_with_no_id_has_no_event() {
    in_life(|life| {
        let name = life.made(None);
        life.fakes.world.earlier_preview(&name);
        life.fakes.world.hold_runs(true);
        let s = life.sluice();
        let plan = s
            .preview_plan(BRANCH, &life.fakes.world.tip(BRANCH))
            .unwrap()
            .unwrap();
        let (place, _) = s.make_preview(&plan, None, None).unwrap().unwrap();
        let part = life
            .fakes
            .tests
            .hold(
                RunKind::Session,
                BRANCH,
                &sluice_seams::DeclaredCost::EVEN_SHARE,
            )
            .unwrap()
            .unwrap();
        s.start_preview(&plan, place, part).unwrap();
        life.up();
        assert!(s.release_preview(&name).unwrap());
        assert_eq!(life.names("local"), Vec::<String>::new());
    });
}

/// No event of a preview holds its checkout's path, its ports' variables
/// or what its command printed.
#[test]
fn no_preview_event_holds_a_path_or_output() {
    in_life(|life| {
        life.fakes.world.preview_fails(true);
        life.started(None);
        let p = life.previewed.previews().unwrap()[0].clone();
        life.fakes.world.complete_all();
        life.sluice().release_unusable_previews().unwrap();
        let output = life.previewed.previews().unwrap()[0]
            .failed
            .clone()
            .expect("its output is kept");
        let events = life.events("local");
        assert_eq!(events.len(), 2, "{events:?}");
        for (event, args) in events {
            let text = args.to_string();
            let path = p.path.to_string_lossy();
            assert!(!text.contains(path.as_ref()), "{event}: {text}");
            assert!(!text.contains("SLUICE_PORT"), "{event}: {text}");
            for port in p.ports.values() {
                assert!(!text.contains(port.as_str()), "{event}: {text}");
            }
            assert!(!text.contains(output.trim()), "{event}: {text}");
        }
    });
}

/// A store that cannot be written holds up no preview: its command starts,
/// it is read up and released all the same, and the host's log names the
/// store and the preview.
#[test]
fn a_store_that_cannot_be_written_holds_up_no_preview() {
    in_life_with(
        |host| {
            // A file where the drive's store's folder goes: no store opens.
            std::fs::create_dir_all(host.join("stores")).unwrap();
            std::fs::write(host.join("stores/sluice_local"), "no folder").unwrap();
        },
        |life| {
            let name = life.started(None);
            life.up();
            let p = life.previewed.previews().unwrap()[0].clone();
            assert!(p.up.is_some(), "{p:?}");
            assert!(life.sluice().release_preview(&name).unwrap());
            assert!(life.previewed.previews().unwrap().is_empty());
            let said = life.said.lock().unwrap().clone();
            assert_eq!(said.len(), 3, "{said:?}");
            for line in &said {
                assert!(line.contains("sluice_local"), "{line}");
                assert!(line.contains(&name), "{line}");
            }
        },
    );
}
