//! weir's restart cases on sluice's function, its records and its acts, over
//! stores that are opened again after each stop. The outside is one branch.

use std::sync::{Arc, Mutex};

use sluice_core::acts::{look_at_push, push, push_of};
use sluice_core::machine::act::Begin;
use sluice_core::records::BranchDoc;
use sluice_events::v8;
use weir_resident::kit::{self, Kit, Setup};
use weir_resident::store::Opening;
use weir_testing::{restart_cases, RestartScenario};

use super::*;
use crate::decided::HostFiles;
use crate::drive::{fields, store_folders, SPOKEN, STORE};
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
}

impl Landing {
    fn new() -> Landing {
        let outside = Outside(Arc::new(Mutex::new((whole("b0"), Vec::new()))));
        Landing { outside }
    }
}

fn main() -> BranchKey {
    BranchKey::with_remote("o/r", "main")
}

/// The commit whose full id begins with `short`.
fn whole(short: &str) -> Rev {
    Rev::new(format!("{short:0<40}"))
}

fn begin() -> Begin {
    push("main", &whole("b0"), &whole("b1"))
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
            crate::decided::decided(tables::schema(), HostFiles::new(kit.state().join("files"))),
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
        let event = v8::Decided {
            at: v8::Time("2026-12-25T12:00:00Z".into()),
            branch: v8::BranchOrNone(Some("main".into())),
            changes: vec![
                v8::Change::LeadTaken {
                    client: v8::Id(store.client_id().into()),
                    from: v8::NameOrNone(None),
                    host: v8::Name(HOST.into()),
                    take: v8::Count(1),
                },
                v8::Change::BranchMoved {
                    from: v8::Revision(whole("a0").to_string()),
                    to: v8::Revision(whole("b0").to_string()),
                },
            ],
            computer: v8::Name(HOST.into()),
            id: v8::EventId("0190b1c2-0001-8c3e-9e21-4f0d6b7c8a91".into()),
            owner: v8::IdOrNone(None),
            read: vec![Thing::Lead.read(None), Thing::Queue.read(None)],
            repository: v8::Repository("o/r".into()),
        };
        let input = write::input(event, store.client_id()).unwrap();
        store.commit(vec![input]).await.unwrap();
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
                let (from, to) = push_of(&open.target).expect("the act is a push");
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
        let (from, to) = push_of(&open.target).expect("the act is a push");
        let looked = look_at_push(Some(self.0.at()), &from, &to, |_, _| Ok(false));
        match looked.expect("nothing here fails") {
            Looked::Happened(came) => Checked::Happened(Outcome::Came(came)),
            Looked::NotDone => Checked::NotDone,
            Looked::Unknown(why) => Checked::Unknown(why),
        }
    }
}

impl RestartScenario for Landing {
    type Decide = Machine;
    type Records = BranchRecords;
    type Acts = OnOutside;
    type Compared = (Option<Rev>, usize);

    async fn stores(&self, kit: &Kit) -> Stores {
        Stores {
            store: led(kit).await,
            host: None,
        }
    }

    fn decide(&self) -> Machine {
        Machine
    }

    fn records(&self) -> BranchRecords {
        BranchRecords {
            client: String::new(),
            host: Arc::new(OnceLock::from(HOST.to_string())),
            clock: Arc::new(chrono::Utc::now),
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
    let queues = BranchQueues::open(led(kit).await, Arc::new(chrono::Utc::now), kit.tasks());
    let queues = queues.await.unwrap();
    queues.host.get_or_init(|| HOST.into());
    queues
}

/// The event `n` of `main`, which moves the branch to `to`.
fn moves(n: u32, to: &str) -> v8::Decided {
    v8::Decided {
        at: v8::Time("2026-12-25T12:01:00Z".into()),
        branch: v8::BranchOrNone(Some("main".into())),
        changes: vec![v8::Change::BranchMoved {
            from: v8::Revision(whole("b0").to_string()),
            to: v8::Revision(whole(to).to_string()),
        }],
        computer: v8::Name(HOST.into()),
        id: v8::EventId(format!("0190b1c2-{n:04}-8c3e-9e21-4f0d6b7c8a91")),
        owner: v8::IdOrNone(None),
        read: Vec::new(),
        repository: v8::Repository("o/r".into()),
    }
}

fn commit(read_at: Option<u64>, event: v8::Decided) -> Commit {
    Commit {
        read_at,
        decided: vec![event],
        brought: Brought::default(),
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
    open[0].act.clone()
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
        there.branch = v8::BranchOrNone(Some("other".into()));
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
