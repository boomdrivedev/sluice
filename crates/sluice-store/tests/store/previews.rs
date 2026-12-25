//! Whole lives of previews through sluice's core over the fakes, its
//! checkout `Previewed` with the stores of a host folder in the kit's state
//! folder, on the kit's tasks: each preview's start, up and end in the
//! store of the drive its caller named, or of `local`, once each, and a
//! store that fails holds up no preview
//! (`sluices-store-records-a-preview-by-its-start-its-up-and-its-end`).

use std::sync::{Arc, Mutex};

use serde_json::{json, Value};
use sluice_core::{Seams, Sluice};
use sluice_fakes::{FakeCheckout, Fakes};
use sluice_seams::{Checkout, RunKind, Tests};
use sluice_store::drive::{Drive, Stores};
use sluice_store::Previewed;
use weir_resident::kit::{self, Setup};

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
    kit::run(Setup::default(), |kit| async move {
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
            .saying(move |line| saying.lock().unwrap().push(line.to_owned())),
        );
        let fakes = Fakes::new();
        fakes
            .world
            .init(BRANCH, &[(".config/sluice.toml", POLICY), ("a/lib", "a1")]);
        let checkout = Fakes::of(fakes.world.clone()).checkout;
        let life = Life {
            previewed: Previewed::new(checkout, "o/r", stores.clone()),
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

    /// The `how` of each `v2.PreviewEnded` of `drive`'s store.
    fn ends(&self, drive: &str) -> Vec<String> {
        self.events(drive)
            .into_iter()
            .filter(|(name, _)| name == "v2.PreviewEnded")
            .map(|(_, args)| args["how"].as_str().unwrap().to_owned())
            .collect()
    }
}

/// A preview that names the drive `d1`, up and released at its caller's
/// asking, puts its start, its up and its end naming `released`, in that
/// order, in `sluice_d1`, and nothing in `sluice_local`; each names the
/// repository and the preview's id, and the start its branch, revision and
/// addresses.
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
            ["v2.PreviewStarted", "v2.PreviewUp", "v2.PreviewEnded"]
        );
        let started = &events[0].1;
        let web = life.fakes.world.tip(BRANCH);
        assert_eq!(started["repository"], "o/r");
        assert_eq!(started["branch"], BRANCH);
        assert_eq!(started["preview"], ID);
        assert_eq!(started["revision"], web.as_str());
        assert_eq!(
            started["addresses"],
            json!({ "web": format!("https://web-{}--main.localhost", web.short()) })
        );
        assert_eq!(events[1].1["preview"], ID);
        assert_eq!(events[2].1["preview"], ID);
        assert_eq!(life.ends("d1"), ["released"]);
        assert_eq!(life.names("local"), Vec::<String>::new());
    });
}

/// A preview that names no drive puts its events in `sluice_local`.
#[test]
fn a_preview_with_no_drive_goes_to_local() {
    in_life(|life| {
        life.started(None);
        assert_eq!(life.names("local"), ["v2.PreviewStarted"]);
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
        assert_eq!(life.names("d1"), ["v2.PreviewStarted"]);
        assert_eq!(life.names("d2"), Vec::<String>::new());
    });
}

/// A preview whose command fails is never up, and its release for that
/// ends it `failed`.
#[test]
fn a_failed_command_ends_failed_and_is_never_up() {
    in_life(|life| {
        life.fakes.world.preview_fails(true);
        life.started(None);
        life.up();
        life.sluice().release_unusable_previews().unwrap();
        assert_eq!(
            life.names("local"),
            ["v2.PreviewStarted", "v2.PreviewEnded"]
        );
        assert_eq!(life.ends("local"), ["failed"]);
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
        assert_eq!(life.ends("local"), ["failed"]);
    });
}

/// A preview whose checkout is removed by hand ends `gone` once it is
/// freed.
#[test]
fn a_gone_checkout_ends_gone() {
    in_life(|life| {
        let name = life.started(None);
        life.up();
        life.fakes.world.remove_preview_checkout(&name);
        life.sluice().release_unusable_previews().unwrap();
        assert_eq!(
            life.names("local"),
            ["v2.PreviewStarted", "v2.PreviewUp", "v2.PreviewEnded"]
        );
        assert_eq!(life.ends("local"), ["gone"]);
    });
}

/// A release that fails ends nothing; the preview ends `accepted` once its
/// failure is accepted and it is freed.
#[test]
fn a_failed_release_ends_nothing_until_accepted() {
    in_life(|life| {
        let name = life.started(None);
        life.up();
        life.fakes.world.release_fails(Some("boom"));
        assert!(life.sluice().release_preview(&name).is_err());
        assert_eq!(life.names("local"), ["v2.PreviewStarted", "v2.PreviewUp"]);
        life.fakes.world.release_fails(None);
        assert!(life.sluice().accept_preview(&name).unwrap());
        assert_eq!(life.ends("local"), ["accepted"]);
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
/// for its start, its up or its end.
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
