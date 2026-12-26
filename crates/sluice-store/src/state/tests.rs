//! What a clone's branches answer of who is connected, and what two clones of
//! one repository share.

use serde_json::{json, Value};
use sluice_events::host::v1::CheckoutReleaseFailed;
use sluice_seams::connected::Here;
use weir_resident::kit::cloud::brought;
use weir_resident::kit::Kit;

use super::*;
use crate::drive::tests::{attach, build, run, MemoryKeys};
use crate::drive::{host_calls, Accounts, SPOKEN};
use crate::live::tests::{alive_of, facts, pass, unpushable, Cloud, Door, SETTLED};
use crate::live::{Link, Links};

const LEASE: Duration = Duration::from_secs(300);
const MINUTE: Duration = Duration::from_secs(60);
const HOST: &str = "deneb";
const SHOP: &str = "acme/shop";
const SITE: &str = "acme/site";
/// No drive registers it, so its store is this computer's, whose events stand
/// at their commit.
const OWN: &str = "acme/own";

/// The Git side of a clone, whose branches are on a remote but for `mine`.
struct FakeGit;

impl Git for FakeGit {
    fn remote(&self, branch: &str) -> Result<Option<String>> {
        match branch {
            "broken" => bail!("its policy does not read"),
            _ => Ok((branch != "mine").then(|| "origin".into())),
        }
    }
    fn remote_at(&self, branch: &str, _: &Rev) -> Result<Option<String>> {
        self.remote(branch)
    }
    fn publish_head(&self, _: &str, _: &Rev) -> Result<bool> {
        Ok(false)
    }
    fn unpublish_head(&self, _: &str, _: &Rev) -> Result<()> {
        Ok(())
    }
    fn publish_candidate(&self, _: &str, _: &str, _: &Rev) -> Result<bool> {
        Ok(false)
    }
    fn unpublish_candidate(&self, _: &str, _: &str) -> Result<()> {
        Ok(())
    }
    fn fetch_work(&self, _: &str) -> Result<()> {
        Ok(())
    }
    fn fetch_candidate(&self, _: &str, _: &str) -> Result<()> {
        Ok(())
    }
    fn stale(&self, _: &str) -> Option<ReadRefused> {
        None
    }
    fn tip(&self, _: &str) -> Result<Option<Rev>> {
        Ok(None)
    }
    fn contains(&self, _: &Rev, _: &Rev) -> Result<bool> {
        Ok(false)
    }
    fn highest_landing(&self, _: &str) -> Result<Option<i64>> {
        Ok(None)
    }
    fn counts_signed(&self, _: &str) -> Result<bool> {
        Ok(false)
    }
    fn sign(&self, _: &str, _: &[u8]) -> Result<Vec<SignedRun>> {
        Ok(Vec::new())
    }
    fn verified(&self, _: &str, _: &[SignedRun]) -> Result<Vec<ResultLine>> {
        Ok(Vec::new())
    }
    fn lists(&self, _: &str, _: &Rev, _: &Signs) -> Result<bool> {
        Ok(false)
    }
    fn key_fingerprint(&self) -> Option<String> {
        Some("SHA256:own".into())
    }
}

/// The computer [`HOST`], whose drive `d1` has the repository `acme/shop` and
/// whose `d2` has `acme/site`.
#[derive(Clone)]
struct Computer {
    kit: Kit,
    stores: Arc<Stores>,
    /// The objects of the two stores in the cloud, by the drive.
    clouds: BTreeMap<String, Cloud>,
    /// Each connection that a store asked for, in order.
    doors: Arc<Mutex<Vec<(String, Arc<Door>)>>>,
}

impl Computer {
    fn new(kit: &Kit) -> Computer {
        let (host, accounts) = (kit.state().join("host"), kit.state().join("accounts"));
        std::fs::create_dir_all(&host).unwrap();
        // Nothing answers there: what the cloud says of the connections comes
        // over the links, and what others wrote is brought by hand.
        let host_toml = attach(&accounts, "acct-1", "http://127.0.0.1:9", &["d1", "d2"]);
        let mut written = std::fs::read_to_string(&host_toml).unwrap();
        written.push_str(&format!(
            "\n[registered_repositories]\nd1 = [\"{SHOP}\"]\nd2 = [\"{SITE}\"]\n"
        ));
        std::fs::write(&host_toml, written).unwrap();
        let clouds = ["d1", "d2"].map(|drive| (drive.to_string(), Cloud::default()));
        let clouds = BTreeMap::from(clouds);
        let doors = Arc::<Mutex<Vec<_>>>::default();
        let (of, made) = (clouds.clone(), doors.clone());
        let stores = Stores::new(&host, kit.tasks(), SPOKEN, build())
            .attached(Accounts {
                folder: accounts,
                keys: Arc::new(MemoryKeys::default()),
                words: host_calls(),
            })
            .linked(Links {
                of: Some(Box::new(move |drive, _| {
                    let door = of[drive].door(HOST);
                    locked(&made).push((drive.to_string(), door.clone()));
                    Some(door as Arc<dyn Link>)
                })),
                every: live::EVERY,
            });
        Computer {
            kit: kit.clone(),
            stores: Arc::new(stores),
            clouds,
            doors,
        }
    }

    /// The branches of the clone `name` of `repository`, whose folder this
    /// makes.
    fn clone_of(&self, name: &str, repository: &str) -> Arc<StoreState> {
        let folder = self.folder(name);
        std::fs::create_dir_all(&folder).unwrap();
        let state = StoreState::new(
            self.stores.clone(),
            Arc::new(FakeGit),
            repository,
            &folder,
            HOST,
        );
        Arc::new(state)
    }

    fn folder(&self, name: &str) -> PathBuf {
        self.kit.state().join("clones").join(name)
    }

    /// What `ask` gets of `state`, off the runtime, as the core asks.
    async fn ask<T: Send + 'static>(
        &self,
        state: &Arc<StoreState>,
        ask: impl FnOnce(&StoreState) -> Result<T> + Send + 'static,
    ) -> T {
        let state = state.clone();
        let answer = self.kit.tasks().core(move |_| ask(&state)).await;
        answer.unwrap()
    }

    /// The cloud brings `events` to the store of `drive`. The store's order
    /// does not come with them here, so nobody is told of them: whoever is to
    /// see them at once shows a sign of life after them, as each round does.
    async fn hears(&self, drive: &'static str, events: Vec<Event>) {
        let stores = self.stores.clone();
        let store = self.kit.tasks().core(move |_| {
            let store = stores.open(&Drive::named(drive)).unwrap();
            let events = events.into_iter().map(|e| e.input().unwrap());
            brought(&store, events.collect())
        });
        store.await.unwrap();
    }
}

/// The published example of the event `name`, of `repository`'s `main`, from
/// vega, with the fields of `with` in place of its own.
fn event(n: u32, name: &str, repository: &str, with: Value) -> Event {
    let schemas = concat!(env!("CARGO_MANIFEST_DIR"), "/../sluice-events/schemas/v8");
    let schema = std::fs::read(format!("{schemas}/{name}.schema.json")).unwrap();
    let schema: Value = serde_json::from_slice(&schema).unwrap();
    let mut event = schema["examples"][0].clone();
    let every = json!({
        "event_id": format!("0190b1c2-{n:04}-7c3e-9e21-4f0d6b7c8a91"), "repository": repository,
        "branch": "main", "branch_has_remote": true, "host": "vega", "cause": null,
    });
    for more in [every, with] {
        let more = more.as_object().unwrap().clone();
        event.as_object_mut().unwrap().extend(more);
    }
    Event::read(&format!("v8.{name}"), event).unwrap()
}

/// `host` leads `main` of `repository`, and one submission waits on it.
fn led_by(host: &str, repository: &str) -> Vec<Event> {
    let first = json!({ "first_submission_number": 7 });
    let lead = json!({ "lead_term": 1, "host": host });
    vec![
        event(1, "SubmissionNumberingStarted", repository, first),
        event(2, "LeadAcquired", repository, lead),
        event(
            3,
            "WorkSubmitted",
            repository,
            json!({ "submission_id": "s1" }),
        ),
    ]
}

/// vega holds the one run of the branch's combination.
fn run_with_vega() -> Vec<Event> {
    let at = "9b2d7c1e0f3a4b5c6d7e8f901a2b3c4d5e6f7a8b";
    let moved = json!({ "from_revision": null, "to_revision": at, "lead_term": 1, "host": HOST });
    let formed = json!({
        "combination_id": "c1", "branch_revision": at, "submission_ids": ["s1"], "lead_term": 1,
        "host": HOST,
    });
    let planned = json!({
        "run_id": "c1/0", "combination_id": "c1", "checks": ["a:test"], "lead_term": 1,
        "host": HOST,
    });
    vec![
        event(4, "BranchMoved", SHOP, moved),
        event(5, "CombinationFormed", SHOP, formed),
        event(6, "RunPlanned", SHOP, planned),
        event(7, "RunClaimed", SHOP, json!({ "run_id": "c1/0" })),
    ]
}

fn here(now: Connected) -> Here {
    match now {
        Connected::Here(here) => here,
        other => panic!("{other:?}"),
    }
}

fn connected(state: &StoreState) -> Result<Connected> {
    State::connected(state, "main")
}

/// Another host leads a branch where work waits, and goes. A take of the
/// branch, or a word that its run is lost, reads the list anew: where the host
/// is back at that last read it loses nothing.
#[test]
fn a_host_that_is_back_at_the_last_read_loses_nothing() {
    run(|kit| async move {
        let deneb = Computer::new(&kit);
        let cloud = &deneb.clouds["d1"];
        cloud.has(facts("vega"));
        let state = deneb.clone_of("one", SHOP);
        deneb.hears("d1", led_by("vega", SHOP)).await;
        deneb.ask(&state, |s| s.shows(alive_of(HOST))).await;
        pass(SETTLED).await;
        let now = deneb.ask(&state, connected).await;
        assert!(matches!(now.of("vega"), Presence::Connected(_)), "{now:?}");
        let gone = |s: &StoreState| s.gone("main", "vega", LEASE);
        assert!(!deneb.ask(&state, gone).await);

        cloud.leaves("vega");
        // It comes back between two reads.
        pass(6 * MINUTE + Duration::from_secs(10)).await;
        cloud.has(facts("vega"));
        let now = deneb.ask(&state, connected).await;
        let Presence::NotConnected { unseen } = now.of("vega") else {
            panic!("{now:?}")
        };
        assert!(unseen >= LEASE, "{unseen:?}");
        assert!(!deneb.ask(&state, gone).await);
        let now = deneb.ask(&state, |s| s.connected_anew("main")).await;
        assert!(matches!(now.of("vega"), Presence::Connected(_)), "{now:?}");

        // It goes for good.
        cloud.leaves("vega");
        pass(6 * MINUTE + Duration::from_secs(10)).await;
        assert!(deneb.ask(&state, gone).await);
        let beat = deneb.ask(&state, |s| s.observed_beat("vega")).await;
        assert_eq!(beat.expect("missed since then").0, "");

        // The cloud does not answer the last read: nobody is known to be gone.
        deneb.doors.lock().unwrap()[0].1.lose();
        assert!(!deneb.ask(&state, gone).await);
        let anew = deneb.ask(&state, |s| s.connected_anew("main")).await;
        assert_eq!(anew, Connected::Unknown);
        assert_eq!(deneb.ask(&state, |s| s.observed_beat("vega")).await, None);
        deneb.stores.shut().await;
    });
}

/// A lead that can not push is absent for the lead alone: its count is there
/// for whoever wants to lead, and its claims and its runs go on.
#[test]
fn a_lead_that_can_not_push_keeps_its_runs() {
    run(|kit| async move {
        let deneb = Computer::new(&kit);
        let cloud = &deneb.clouds["d1"];
        cloud.has(unpushable("vega", &["*"]));
        let state = deneb.clone_of("one", SHOP);
        deneb.hears("d1", led_by("vega", SHOP)).await;
        deneb.ask(&state, |s| s.shows(alive_of(HOST))).await;
        pass(6 * MINUTE + SETTLED).await;
        let there = here(deneb.ask(&state, connected).await);
        assert!(there.hosts["vega"].barred[SHOP] >= LEASE);
        assert!(!deneb.ask(&state, |s| s.gone("main", "vega", LEASE)).await);
        let beats = deneb.ask(&state, |s| s.beats()).await;
        assert_eq!(beats.keys().collect::<Vec<_>>(), [HOST, "vega"]);
        let vega = &beats["vega"].1;
        assert_eq!(vega.systems, ["aarch64-darwin"]);
        assert_eq!(vega.signer.as_deref(), Some("vega"));
        assert_eq!(vega.room().unwrap().free().cores, 6);
        assert_eq!(deneb.ask(&state, |s| s.observed_beat("vega")).await, None);
        deneb.stores.shut().await;
    });
}

/// Two stores on one computer have a connection each, whatever number of
/// clones and branches they hold, and one that breaks is no word on the other.
#[test]
fn each_store_has_one_connection() {
    run(|kit| async move {
        let deneb = Computer::new(&kit);
        let (shop, site) = (deneb.clone_of("one", SHOP), deneb.clone_of("site", SITE));
        let again = deneb.clone_of("two", SHOP);
        for (drive, repository) in [("d1", SHOP), ("d2", SITE)] {
            deneb.clouds[drive].has(facts("vega"));
            deneb.hears(drive, led_by("vega", repository)).await;
        }
        for state in [&shop, &site, &again] {
            deneb.ask(state, |s| s.shows(alive_of(HOST))).await;
        }
        pass(MINUTE).await;
        let of = |doors: &[(String, Arc<Door>)]| -> Vec<String> {
            doors.iter().map(|(drive, _)| drive.clone()).collect()
        };
        assert_eq!(of(&locked(&deneb.doors)), ["d1", "d2"]);
        locked(&deneb.doors)[0].1.lose();
        assert_eq!(deneb.ask(&shop, connected).await, Connected::Unknown);
        assert_eq!(deneb.ask(&again, connected).await, Connected::Unknown);
        let there = here(deneb.ask(&site, connected).await);
        assert!(there.hosts.contains_key("vega"));
        let mine = |s: &StoreState| State::connected(s, "mine");
        assert_eq!(deneb.ask(&shop, mine).await, Connected::Alone);
        deneb.stores.shut().await;
    });
}

/// The list is read while work waits on a branch that this process does not
/// lead, whoever does, and at no other time but once for a branch that nobody
/// leads.
#[test]
fn the_list_is_read_while_work_waits_for_a_lead() {
    run(|kit| async move {
        let deneb = Computer::new(&kit);
        let cloud = &deneb.clouds["d1"];
        cloud.has(facts("vega"));
        let state = deneb.clone_of("one", SHOP);
        let mut events = led_by(HOST, SHOP);
        let work = events.split_off(2);
        deneb.hears("d1", events).await;
        deneb.ask(&state, |s| s.shows(alive_of(HOST))).await;
        pass(10 * MINUTE).await;
        assert_eq!(cloud.reads(HOST), 0);
        // The process of this computer that led it ended.
        here(deneb.ask(&state, connected).await);
        here(deneb.ask(&state, connected).await);
        assert_eq!(cloud.reads(HOST), 1);

        deneb.hears("d1", work).await;
        deneb.ask(&state, |s| s.shows(alive_of(HOST))).await;
        pass(10 * MINUTE).await;
        assert!((20..=23).contains(&cloud.reads(HOST)));
        deneb.stores.shut().await;
    });
}

/// Of a branch that this process leads, the list is read while a run is open
/// that it has not claimed, which another host may take, and while another
/// host holds one. Then the lead knows that host.
#[test]
fn the_list_is_read_while_a_run_waits_on_another_host() {
    run(|kit| async move {
        let deneb = Computer::new(&kit);
        let cloud = &deneb.clouds["d1"];
        cloud.has(facts("vega"));
        let state = deneb.clone_of("one", SHOP);
        // Before any other thing here asks who is there.
        let leads = |s: &StoreState| {
            s.change_own("main", &mut |own| {
                (own.term, own.moved) = (Some(1), true);
            })
        };
        deneb.ask(&state, leads).await;
        let show = |s: &StoreState| s.shows(alive_of(HOST));
        let mut events = led_by(HOST, SHOP);
        deneb.hears("d1", std::mem::take(&mut events)).await;
        deneb.ask(&state, show).await;
        pass(10 * MINUTE).await;
        assert_eq!(cloud.reads(HOST), 0, "nothing waits on another host");

        let mut runs = run_with_vega();
        let claimed = runs.split_off(3);
        deneb.hears("d1", runs).await;
        deneb.ask(&state, show).await;
        pass(10 * MINUTE).await;
        let open = cloud.reads(HOST);
        assert!((20..=23).contains(&open), "{open}");
        let beats = deneb.ask(&state, |s| s.beats()).await;
        assert!(beats.contains_key("vega"));

        deneb.hears("d1", claimed).await;
        deneb.ask(&state, show).await;
        pass(10 * MINUTE).await;
        let held = cloud.reads(HOST);
        assert!((open + 19..=open + 22).contains(&held), "{held}");

        let lost = json!({
            "run_id": "c1/0", "claim_event_id": "0190b1c2-0007-7c3e-9e21-4f0d6b7c8a91",
            "lead_term": 1, "host": HOST,
        });
        deneb
            .hears("d1", vec![event(8, "RunLost", SHOP, lost)])
            .await;
        deneb.ask(&state, show).await;
        pass(10 * MINUTE).await;
        assert!(cloud.reads(HOST) <= held + 1);
        deneb.stores.shut().await;
    });
}

/// What the events do not say waits too, once the core found it: a lead that
/// went before it told an outcome, or before it took a landing of its base.
#[test]
fn what_a_gone_lead_still_owes_is_watched_for() {
    run(|kit| async move {
        let deneb = Computer::new(&kit);
        let cloud = &deneb.clouds["d1"];
        let state = deneb.clone_of("one", SHOP);
        let mut events = led_by("vega", SHOP);
        events.truncate(2);
        deneb.hears("d1", events).await;
        deneb.ask(&state, |s| s.shows(alive_of(HOST))).await;
        pass(10 * MINUTE).await;
        assert_eq!(cloud.reads(HOST), 0);
        deneb
            .ask(&state, |s| s.waits_for_a_lead("main", true))
            .await;
        pass(6 * MINUTE).await;
        let now = deneb.ask(&state, connected).await;
        let Presence::NotConnected { unseen } = now.of("vega") else {
            panic!("{now:?}")
        };
        assert!(unseen >= LEASE, "{unseen:?}");
        deneb
            .ask(&state, |s| s.waits_for_a_lead("main", false))
            .await;
        let reads = cloud.reads(HOST);
        pass(10 * MINUTE).await;
        assert!(cloud.reads(HOST) <= reads + 1);
        deneb.stores.shut().await;
    });
}

/// What the cloud has of this computer: where one of two clones can push, the
/// repository is one that it can push to; where none can, or none is there any
/// more, it is not.
#[test]
fn a_repository_is_unpushable_where_no_clone_of_it_can_push() {
    run(|kit| async move {
        let deneb = Computer::new(&kit);
        let (one, two) = (deneb.clone_of("one", SHOP), deneb.clone_of("two", SHOP));
        deneb.hears("d1", led_by(HOST, SHOP)).await;
        for state in [&one, &two] {
            deneb.ask(state, |s| s.shows(alive_of(HOST))).await;
        }
        let cloud = deneb.clouds["d1"].clone();
        let says = || cloud.facts_of(HOST).unwrap();
        let unpushable = || says().unpushable_repositories;
        let said = |s: RemoteSaid| move |state: &StoreState| state.remote_said("main", s);
        pass(MINUTE).await;
        assert!(unpushable().is_empty());
        assert_eq!(says().signer_key_fingerprint.as_deref(), Some("SHA256:own"));
        assert_eq!(says().platforms, ["aarch64-darwin"]);

        deneb.ask(&one, said(RemoteSaid::Unreached)).await;
        pass(MINUTE).await;
        assert!(unpushable().is_empty(), "the other clone can");
        let waits = |s: &StoreState| s.remote_waits("main", LEASE);
        deneb.ask(&one, said(RemoteSaid::Unreached)).await;
        assert!(deneb.ask(&one, waits).await.remote);
        assert!(!deneb.ask(&two, waits).await.remote);

        deneb.ask(&two, said(RemoteSaid::LeadRefused)).await;
        pass(MINUTE).await;
        assert_eq!(unpushable(), [SHOP]);
        // An answer clears no refused move of a lead ref, and a move does.
        deneb.ask(&two, said(RemoteSaid::Answered)).await;
        pass(MINUTE).await;
        assert_eq!(unpushable(), [SHOP]);
        assert_eq!(deneb.ask(&two, waits).await.lead_ref, Some(true));
        deneb.ask(&two, said(RemoteSaid::LeadMoved)).await;
        pass(MINUTE).await;
        assert!(unpushable().is_empty());

        // The clone that can push goes, then the other, which could again.
        std::fs::remove_dir_all(deneb.folder("two")).unwrap();
        deneb.ask(&one, |s| s.shows(alive_of(HOST))).await;
        pass(MINUTE).await;
        assert_eq!(unpushable(), [SHOP]);
        deneb.ask(&one, said(RemoteSaid::Answered)).await;
        pass(MINUTE).await;
        assert!(unpushable().is_empty());
        std::fs::remove_dir_all(deneb.folder("one")).unwrap();
        deneb.ask(&one, |s| s.shows(alive_of(HOST))).await;
        pass(MINUTE).await;
        assert_eq!(unpushable(), [SHOP]);
        deneb.stores.shut().await;
    });
}

/// Two clones of one repository have one lock, one lead and one memory of a
/// branch on its remote. While the push of the first is out, the second reads
/// it as out. A branch that this computer alone has is of its clone.
#[test]
fn two_clones_share_a_branch_and_the_push_that_is_out() {
    run(|kit| async move {
        let deneb = Computer::new(&kit);
        let (one, two) = (deneb.clone_of("one", OWN), deneb.clone_of("two", OWN));
        deneb.hears("local", led_by(HOST, OWN)).await;
        let second = two.clone();
        let test = move |one: &StoreState| {
            let held = one.wait_lock("main")?;
            one.change_own("main", &mut |own| {
                (own.term, own.moved) = (Some(1), true);
                own.push = sluice_seams::Pushing::Out;
            })?;
            one.note_held_pushed("main", "2026-12-26T09:00:00Z")?;
            assert!(second.lock("main")?.is_none(), "the first holds it");
            assert_eq!(second.own("main")?.push, sluice_seams::Pushing::Out);
            assert_eq!(second.own("main")?.term, Some(1));
            assert!(second.held_pushed("main")?.is_some());
            drop(held);
            assert!(second.lock("main")?.is_some());

            let _mine = one.wait_lock("mine")?;
            one.note_held_pushed("mine", "2026-12-26T09:00:00Z")?;
            assert!(second.lock("mine")?.is_some());
            assert_eq!(second.held_pushed("mine")?, None);

            // What refused a read is remembered while the read is refused.
            one.keep_refusal("broken", Some(b"why"))?;
            assert_eq!(one.refusal("broken")?.as_deref(), Some(&b"why"[..]));
            assert!(one.lock("broken")?.is_some());
            Ok(())
        };
        deneb.ask(&one, test).await;
        deneb.stores.shut().await;
    });
}

/// Each clone tells the submitters of every clone of the repository. The
/// submitter of a submission is the one of its head.
#[test]
fn a_clone_knows_the_submitters_of_every_clone() {
    run(|kit| async move {
        let deneb = Computer::new(&kit);
        let (one, two) = (deneb.clone_of("one", SHOP), deneb.clone_of("two", SHOP));
        deneb.hears("d1", led_by(HOST, SHOP)).await;
        // The submission's document says no host but where it was made here.
        let mine = json!({ "submission_id": "s2", "host": HOST });
        let mine = event(9, "WorkSubmitted", SHOP, mine);
        let Event::WorkSubmitted(work) = &mine else {
            panic!("{mine:?}")
        };
        let head = work.head_revision.clone();
        deneb.hears("d1", vec![mine]).await;
        let stores = deneb.stores.clone();
        let kept = [
            (
                "one",
                "1111111111111111111111111111111111111111",
                "/w/other",
            ),
            ("two", &head, "/w/its"),
            (
                "three",
                "3333333333333333333333333333333333333333",
                "/w/none",
            ),
        ]
        .map(|(clone, head, worktree)| {
            HostEvent::SubmitterRecorded(SubmitterRecorded {
                at: "2026-12-26T09:00:00Z".into(),
                branch: "main".into(),
                event_id: new_id(HOST, clone),
                head_revision: head.into(),
                repository_path: deneb.folder(clone).to_string_lossy().into_owned(),
                session: Some("a-session".into()),
                span_id: None,
                submission_id: "s2".into(),
                trace_id: None,
                worktree_path: Some(worktree.into()),
            })
        });
        // Each clone is served before any reads.
        deneb.ask(&two, |s| s.read("main").map(drop)).await;
        let read = move |state: &StoreState| {
            stores.host_store().keep(kept.to_vec())?;
            let files = state.read("main")?.files;
            let body: Value = serde_json::from_slice(&files[&submission_file(8)])?;
            Ok(body["from"]["path"].clone())
        };
        assert_eq!(deneb.ask(&one, read).await, json!("/w/its"));
        deneb.stores.shut().await;
    });
}

/// A run that the store does not take leaves no signature of it behind.
#[test]
fn a_signature_stands_with_its_result_or_not_at_all() {
    run(|kit| async move {
        let deneb = Computer::new(&kit);
        let state = deneb.clone_of("one", OWN);
        let own = json!({ "host": HOST });
        let signed = |n| event(n, "RunResultSigned", OWN, json!({ "host": HOST }));
        let taken = event(3, "AgentRunFinished", OWN, own);
        let mut refused = event(5, "AgentRunFinished", OWN, json!({ "host": HOST }));
        if let Event::AgentRunFinished(run) = &mut refused {
            run.at = "no time".into();
        }
        let facts = vec![signed(1), signed(2), taken, signed(4), refused];
        let note = |s: &StoreState| Ok(s.note(facts, Brought::default()).is_err());
        assert!(deneb.ask(&state, note).await);
        let stores = deneb.stores.clone();
        let events = move |_: &StoreState| stores.events(&Drive::local());
        let events = deneb.ask(&state, events).await;
        let names: Vec<&str> = events.iter().map(|(name, _)| name.as_str()).collect();
        let signed = "v8.RunResultSigned";
        assert_eq!(names, [signed, signed, "v8.AgentRunFinished"]);
        deneb.stores.shut().await;
    });
}

/// What waits says why the cloud refuses it, in the cloud's words.
#[test]
fn what_waits_says_why_the_cloud_refuses_it() {
    let what = || "#4's landing".to_string();
    assert_eq!(with_refusal(what(), None), what());
    assert_eq!(
        with_refusal(what(), Some("v8.LandingStarted is not spoken")),
        "#4's landing (the cloud refuses it: v8.LandingStarted is not spoken)"
    );
}

/// Rules 44a and 44b: an event that the store of this computer refuses for
/// what it says counts from memory, with those that follow it of its branch,
/// and holds back nothing else.
#[test]
fn an_event_that_this_computers_own_store_refuses_still_counts() {
    run(|kit| async move {
        let deneb = Computer::new(&kit);
        let state = deneb.clone_of("one", OWN);
        let failed = move |branch: &str, count: i64, words: &str| {
            HostEvent::CheckoutReleaseFailed(CheckoutReleaseFailed {
                at: "2026-12-26T09:00:00Z".into(),
                branch: branch.into(),
                checkout_name: "place-1".into(),
                error_message: words.into(),
                event_id: new_id(HOST, branch),
                failed_count: count,
                repository_path: String::new(),
                will_retry: count < 3,
            })
        };
        let secret = format!("the volume is busy, {}_{}", "ghp", "a1B2".repeat(9));
        let read = move |s: &StoreState| {
            let tries = |branch: &str| -> Result<Vec<_>> {
                let facts = HostFacts::parse(&s.facts(branch)?.unwrap())?;
                let of = facts.releases.iter().map(|f| (f.tries, f.stopped));
                Ok(of.collect())
            };
            let busy = "the volume is busy";
            let rounds = [("main", &*secret), ("main", &secret), ("main", busy)];
            for (branch, words) in rounds.into_iter().chain([("next", busy)]) {
                // Each round counts from what it reads.
                let count = tries(branch)?.last().map_or(0, |(n, _)| *n) + 1;
                let event = failed(branch, count.into(), words);
                // Whatever it answers, the rounds go on.
                let _ = s.keep_facts(branch, vec![event], BTreeMap::new());
            }
            Ok((tries("main")?, tries("next")?, s.facts_refused()))
        };
        let (main, next, why) = deneb.ask(&state, read).await;
        assert_eq!((main, next), (vec![(3, true)], vec![(1, false)]));
        let why = why.expect("one is refused");
        assert!(!why.contains("ghp_"), "{why}");
        let stores = deneb.stores.clone();
        let events = move |_: &StoreState| stores.host_store().events();
        let events = deneb.ask(&state, events).await;
        let branches: Vec<_> = events.iter().map(|(_, e)| e["branch"].clone()).collect();
        assert_eq!(branches, ["next"]);
        deneb.stores.shut().await;
    });
}

/// A drive that no `host.toml` attaches has no cloud: this computer is alone,
/// also where its stores have its name.
#[test]
fn a_drive_with_no_cloud_is_of_this_computer_alone() {
    run(|kit| async move {
        let host = kit.state().join("host");
        std::fs::create_dir_all(&host).unwrap();
        let stores = Stores::new(&host, kit.tasks(), SPOKEN, build()).named(HOST.into());
        let stores = Arc::new(stores);
        let state = StoreState::new(stores.clone(), Arc::new(FakeGit), OWN, &host, HOST);
        let ask = move |_: &weir_bounded::Halt| {
            state.shows(alive_of(HOST)).unwrap();
            let beats: Vec<_> = state.beats().unwrap().into_keys().collect();
            (
                connected(&state).unwrap(),
                beats,
                state.waits("main").unwrap(),
            )
        };
        let (now, beats, waits) = kit.tasks().core(ask).await;
        assert_eq!((now, waits), (Connected::Alone, None));
        assert_eq!(beats, [HOST]);
        stores.shut().await;
    });
}
