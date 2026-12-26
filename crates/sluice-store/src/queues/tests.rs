//! weir's restart cases on sluice's function, its records and its acts, over
//! stores that are opened again after each stop. The outside is one branch.

use std::sync::{Arc, Mutex};

use livestore_schema::SqlValue;
use sluice_core::machine::act::Begin;
use sluice_core::records::BranchDoc;
use sluice_events::v8;
use sluice_seams::event_refused::event_refused;
use sluice_seams::ActKind;
use weir_resident::kit::{self, Kit, Setup};
use weir_resident::store::Opening;
use weir_testing::{restart_cases, RestartScenario};

use super::*;
use crate::drive::{fields, store_folders, SPOKEN, STORE};
use crate::files::HostFiles;
use crate::tables;

const HOST: &str = "one";

/// A branch outside, and each move that sluice made of it.
#[derive(Clone)]
struct Outside(Arc<Mutex<(Rev, Vec<String>)>>);

impl Outside {
    fn at(&self) -> Rev {
        locked(&self.0).0.clone()
    }
}

/// A landing's push, as the round that decided it makes it, and the read of
/// the branch after news.
struct Landing {
    outside: Outside,
    /// The id of the store's copy, which stays through each stop.
    client: Arc<Mutex<String>>,
}

impl Landing {
    fn new() -> Landing {
        let outside = Outside(Arc::new(Mutex::new((whole("b0"), Vec::new()))));
        Landing {
            outside,
            client: Arc::default(),
        }
    }
}

fn main() -> BranchKey {
    BranchKey::with_remote("o/r", "main")
}

/// What this process knows as it leads `main`: each case stands for one that
/// took its lead before it.
fn lead() -> Own {
    Own {
        on_remote: true,
        term: Some(1),
        moved: true,
        ..Own::default()
    }
}

/// The commit whose full id begins with `short`.
fn whole(short: &str) -> Rev {
    Rev::new(format!("{short:0<40}"))
}

/// The act that pushes `main` from b0 to b1.
fn begin() -> Begin {
    Begin {
        kind: ActKind::PushRef,
        target: format!("refs/heads/main {}..{}", whole("b0"), whole("b1")),
    }
}

/// What that act moves the branch from, and to.
fn push_of(target: &str) -> (Rev, Rev) {
    let (_, moves) = target.rsplit_once(' ').expect("the act is a push");
    let (from, to) = moves.split_once("..").expect("the act is a push");
    (Rev::new(from), Rev::new(to))
}

/// The store of a drive on `kit`, in which the host `one` leads `main`, which
/// it read at `b0`.
async fn led(kit: &Kit) -> Arc<OpenStore> {
    let opening = Opening {
        fields: fields(),
        ..Opening::new(
            &store_folders(kit.state()),
            STORE,
            "local",
            crate::branch::branches(tables::schema(), HostFiles::new(kit.state().join("files"))),
            SPOKEN,
            crate::drive::tests::build(),
        )
    };
    let scope = kit.tasks().scope();
    let token = scope.token().child_token();
    let store = weir_resident::store::open(opening, scope.tracker(), token);
    let store = Arc::new(store.await.unwrap());
    let tables = store.tables().expect("the store is open");
    if read::version(&tables, &main()).unwrap() == 0 {
        // This host leads the branch, which it read at b0.
        let led = Event::LeadAcquired(v8::LeadAcquired {
            event_id: "0190b1c2-0001-8c3e-9e21-4f0d6b7c8a91".into(),
            repository: "o/r".into(),
            branch: "main".into(),
            branch_has_remote: true,
            host: HOST.into(),
            cause: None,
            at: "2026-12-25T12:00:00Z".into(),
            lead_term: 1,
        });
        let moved = moves(7, "b0");
        let events = vec![led.input().unwrap(), moved.input().unwrap()];
        store.commit(events).await.unwrap();
    }
    store
}

struct OnOutside(Outside);

impl Acts<Machine> for OnOutside {
    async fn run(&self, _: &BranchKey, act: &Act<Job>, _: Running) -> Outcome {
        match act.job() {
            Job::Read(_) => Outcome::Read(Some(BranchRead {
                tip: self.0.at(),
                holds_last: true,
            })),
            Job::Outside(open) => {
                let (from, to) = push_of(&open.target);
                let mut outside = locked(&self.0 .0);
                Outcome::Came(match outside.0 == from {
                    true => {
                        outside.0 = to;
                        outside.1.push(open.target.clone());
                        ActCame::done()
                    }
                    false => ActCame::failed(format!("the branch is at {}", outside.0)),
                })
            }
            Job::Merge(_) | Job::Push(_) => unreachable!("no message here asks for it"),
        }
    }

    async fn check(&self, _: &BranchKey, act: &Act<Job>, _: Running) -> Checked<Outcome> {
        let Job::Outside(open) = act.job() else {
            return Checked::NotDone;
        };
        let (from, to) = push_of(&open.target);
        let at = self.0.at();
        if at == from {
            return Checked::NotDone;
        }
        Checked::Happened(Outcome::Came(match at == to {
            true => ActCame::done(),
            false => ActCame::failed(format!("the branch is at {at}")),
        }))
    }
}

impl RestartScenario for Landing {
    type Decide = Machine;
    type Records = BranchRecords;
    type Acts = OnOutside;
    type Compared = (Option<Rev>, usize);

    async fn stores(&self, kit: &Kit) -> Stores {
        let store = led(kit).await;
        *locked(&self.client) = store.client_id().into();
        Stores { store, host: None }
    }

    fn decide(&self) -> Machine {
        Machine
    }

    fn records(&self) -> BranchRecords {
        BranchRecords {
            client: locked(&self.client).clone(),
            host: Arc::new(OnceLock::from(HOST.to_string())),
            clock: Arc::new(chrono::Utc::now),
            owns: Arc::new(Mutex::new(BTreeMap::from([(main(), lead())]))),
        }
    }

    fn acts(&self) -> OnOutside {
        OnOutside(self.outside.clone())
    }

    fn request(&self) -> (BranchKey, String, Request) {
        let id = "0190b1c2-0002-8c3e-9e21-4f0d6b7c8a91".to_string();
        (main(), id, Request::Begin(begin()))
    }

    fn change(&self) -> BranchKey {
        locked(&self.outside.0).0 = whole("b2");
        main()
    }

    fn effects(&self) -> Vec<String> {
        locked(&self.outside.0).1.clone()
    }

    /// The branch's revision and how many acts have no end.
    fn compared(&self, tables: &Tables) -> Result<(Option<Rev>, usize), String> {
        let doc: BranchDoc = self.records().state(tables, &main())?.line.doc;
        Ok((doc.base, doc.open_acts.len()))
    }
}

/// The landing's push is done once, whenever the process stops, and an act
/// with no recorded end is looked at before it is made again.
#[test]
fn the_restart_cases_hold_on_sluices_function_and_acts() {
    restart_cases(Landing::new);
}

/// The queues that a host process has, on a kit.
async fn opened(kit: &Kit) -> BranchQueues {
    let queues = BranchQueues::open(
        led(kit).await,
        Arc::new(chrono::Utc::now),
        Arc::default(),
        kit.tasks(),
    );
    let queues = queues.await.unwrap();
    queues.host.get_or_init(|| HOST.into());
    queues.change_own(&main(), &mut |own| *own = lead());
    queues
}

/// The event `n` of `main`, which moves the branch to `to`.
fn moves(n: u32, to: &str) -> Event {
    Event::BranchMoved(v8::BranchMoved {
        event_id: format!("0190b1c2-{n:04}-8c3e-9e21-4f0d6b7c8a91"),
        repository: "o/r".into(),
        branch: "main".into(),
        branch_has_remote: true,
        host: HOST.into(),
        cause: None,
        at: "2026-12-25T12:01:00Z".into(),
        from_revision: None,
        to_revision: whole(to).to_string(),
        lead_term: 1,
    })
}

fn commit(read_at: Option<u64>, event: Event) -> Commit {
    Commit {
        read_at,
        events: vec![event],
        brought: Brought::default(),
        push_out: false,
    }
}

fn tables(queues: &BranchQueues) -> Tables {
    queues.store.tables().expect("the store is open")
}

/// Has `queues` begin the push of `main`'s landing; the act's id.
async fn begun(queues: &BranchQueues) -> String {
    let request = Request::Begin(begin());
    let id = "0190b1c2-0009-8c3e-9e21-4f0d6b7c8a91";
    queues.queues.request(main(), id, request).await.unwrap();
    let open = read::open_acts(&tables(queues), &main()).unwrap();
    assert_eq!(open.len(), 1);
    open[0].id.clone()
}

/// A push that never answers holds no message of its branch, nor of another
/// (`a-call-that-can-wait-never-holds-a-queue@86cf773b3995`).
#[test]
fn a_branch_never_waits_for_the_turn_of_another() {
    kit::run(Setup::default(), |kit| async move {
        let queues = opened(&kit).await;
        let act = begun(&queues).await;
        let _desk = queues.desks.take(&act).expect("nobody works at it");
        let other = BranchKey::with_remote("o/r", "other");
        let mut there = moves(2, "c1");
        crate::branch::place(&mut there, &other);
        assert!(queues.commit(&other, commit(Some(0), there)).await.unwrap());
        assert!(queues
            .commit(&main(), commit(None, moves(3, "b2")))
            .await
            .unwrap());
        assert!(
            queues.is_open(&main(), &act).unwrap(),
            "the push still runs"
        );
        queues.shut().await;
    });
}

/// Of two commands that were decided on one state of the branch, the second
/// is refused, for its maker to decide on what the first left.
#[test]
fn two_commands_of_one_branch_are_decided_in_turn() {
    kit::run(Setup::default(), |kit| async move {
        let queues = opened(&kit).await;
        let read_at = read::version(&tables(&queues), &main()).unwrap();
        let main = main();
        let (one, two) = tokio::join!(
            queues.commit(&main, commit(Some(read_at), moves(4, "b1"))),
            queues.commit(&main, commit(Some(read_at), moves(5, "b2"))),
        );
        assert_eq!((one.unwrap(), two.unwrap()), (true, false));
        let again = commit(Some(read_at + 1), moves(6, "b3"));
        assert!(queues.commit(&main, again).await.unwrap());
        queues.shut().await;
    });
}

/// A cancel of the open landing that was decided before its push went out is
/// refused once it is out, and the empty turn that a push takes first writes
/// nothing.
#[test]
fn nothing_cancels_a_landing_whose_push_went_out() {
    kit::run(Setup::default(), |kit| async move {
        let queues = opened(&kit).await;
        let read_at = read::version(&tables(&queues), &main()).unwrap();
        assert!(queues.change_own(&main(), &mut |own| own.push = Pushing::Out));
        queues.settle(&main()).await.unwrap();
        let cancelled = Event::LandingCancelled(v8::LandingCancelled {
            event_id: "0190b1c2-0008-8c3e-9e21-4f0d6b7c8a91".into(),
            repository: "o/r".into(),
            branch: "main".into(),
            branch_has_remote: true,
            host: HOST.into(),
            cause: None,
            at: "2026-12-25T12:01:00Z".into(),
            branch_revision: None,
            landing_id: "0190b1c2-0010-8c3e-9e21-4f0d6b7c8a91".into(),
            lead_term: 1,
            reason: v8::LandingCancelledReason::SubmissionLeft,
        });
        let cancel = commit(Some(read_at), cancelled);
        assert!(!queues.commit(&main(), cancel).await.unwrap());
        assert_eq!(read::version(&tables(&queues), &main()).unwrap(), read_at);
        queues.shut().await;
    });
}

/// A commit of which the store passed over the first event, and took the last,
/// is not told as written.
#[test]
fn half_a_commit_is_not_told_as_written() {
    kit::run(Setup::default(), |kit| async move {
        let queues = opened(&kit).await;
        let read_at = read::version(&tables(&queues), &main()).unwrap();
        // The first is of a term that never began.
        let Event::BranchMoved(mut stale) = moves(11, "b1") else {
            panic!("a move");
        };
        stale.lead_term = 9;
        let mut both = commit(Some(read_at), stale.into());
        both.events.push(moves(12, "b2"));
        assert!(!queues.commit(&main(), both).await.unwrap());
        let doc = read::doc(&tables(&queues), &main()).unwrap();
        assert_eq!(doc.base, Some(whole("b2")), "the half that counts stands");
        queues.shut().await;
    });
}

/// A request's events are found by their ids and by their cause, and its
/// branch's version by its key, whatever else the branch holds.
#[test]
fn a_request_walks_no_other_event_of_its_branch() {
    kit::run(Setup::default(), |kit| async move {
        let queues = opened(&kit).await;
        let tables = tables(&queues);
        for sql in [read::BY_ID, read::BY_CAUSE, read::VERSION] {
            let binds = vec![SqlValue::Text("x".into()); sql.matches('?').count()];
            let plan = tables
                .rows(&format!("explain query plan {sql}"), &binds)
                .unwrap();
            let plan: Vec<&str> = plan.iter().filter_map(|r| r["detail"].as_str()).collect();
            println!("{sql}\n  {plan:?}");
            let whole = |step: &&str| step.contains("SCAN") || step.contains("events_of_a_branch");
            assert!(!plan.iter().any(whole), "{plan:?}");
        }
        queues.shut().await;
    });
}

/// An event that its store never takes is told apart, with its place in the
/// commit and the store's words, and nothing of the commit is written.
#[test]
fn an_event_past_the_stores_bound_is_refused_with_its_place() {
    kit::run(Setup::default(), |kit| async move {
        let queues = opened(&kit).await;
        let read_at = read::version(&tables(&queues), &main()).unwrap();
        let mut both = commit(Some(read_at), moves(7, "b7"));
        let Event::BranchMoved(mut large) = moves(8, "b8") else {
            panic!("a move");
        };
        large.host = "h".repeat(2_000_000);
        both.events.push(large.into());
        let refused = queues.commit(&main(), both).await.unwrap_err();
        let refused = event_refused(&refused).expect("told apart by its type");
        assert_eq!(refused.at, 1);
        assert!(!refused.words.is_empty());
        assert_eq!(read::version(&tables(&queues), &main()).unwrap(), read_at);
        queues.shut().await;
    });
}

/// An act that nothing answers for ends at its limit, as one that may have
/// happened.
#[test]
fn an_act_past_its_limit_ends_as_timed_out() {
    kit::run(Setup::default(), |kit| async move {
        let queues = opened(&kit).await;
        let mut stood = queues.stood.clone();
        let act = begun(&queues).await;
        let _desk = queues.desks.take(&act).expect("nobody works at it");
        while queues.is_open(&main(), &act).unwrap() {
            stood.changed().await.unwrap();
        }
        let log = queues.store.log().expect("the store is open");
        let events = log
            .events(&livestore_sqlite::EventQuery::default())
            .unwrap();
        let said = events.last().expect("the act's end").args.to_string();
        assert!(said.contains(r#""outcome":"timed_out""#), "{said}");
        queues.shut().await;
    });
}
