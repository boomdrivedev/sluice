//! A pull request whose checks, statuses or reviews are more than GitHub
//! gives at a time, read as each round reads it: by the one query, and
//! alone where GitHub refuses that; and then shown.

use super::*;
use crate::profiles::github::fake::api::testing::{skipping, OnGitHub};
use crate::profiles::github::fake::api::{self as fake, Trouble};
use crate::profiles::github::request_refs::GitRefs;
use crate::profiles::github::App;
use sluice_core::verdict_view::RowResult;

/// Where sluice makes a check run.
const RUNS: &str = "/repos/o/r/check-runs";

/// `n` required checks that failed.
fn failed(n: usize) -> VerdictView {
    let row = |i: usize| Row {
        task: format!("t{i:03}:test"),
        system: None,
        key: Some("k".into()),
        result: RowResult::Failed,
        replayed: false,
        host: Some("box-1".into()),
        signer: Some("box".into()),
        executor: None,
        took_ms: Some(1_000),
        attempts: None,
        flaky: None,
        not_run: None,
        failed_by: Vec::new(),
        failed_by_left_out: 0,
        unsigned: None,
        unsigned_pass: None,
        settings: Vec::new(),
        log: None,
        quarantined: Vec::new(),
        figures: Default::default(),
    };
    VerdictView {
        branch: "main".into(),
        id: 12,
        standing: Stands::Blamed { timed_out: false },
        combination: Some(Rev::new("c1")),
        on: Some(Rev::new("m0")),
        submissions: vec![12],
        runs: Vec::new(),
        rows: (0..n).map(row).collect(),
        tasks: Vec::new(),
        pending: Vec::new(),
        quarantine_unread: None,
    }
}

/// The open pull request of a GitHub of its own, at `aaa`, as a host's
/// rounds read and show it.
struct Rounds {
    g: OnGitHub,
    app: Arc<App>,
    pulls: Pulls,
    reading: Reading,
}

impl Rounds {
    fn new(kit: &weir_resident::kit::Kit, programs: &crate::programs::Programs) -> Rounds {
        let g = OnGitHub::new(kit);
        let app = Arc::new(g.app(skipping()));
        let dir = kit.state().join("pulls");
        std::fs::create_dir_all(&dir).unwrap();
        let refs = GitRefs::new(
            &dir,
            None,
            Arc::new(retry::Policy::command()),
            programs.clone(),
        );
        let pulls = Pulls::new(
            Arc::new(refs),
            &dir,
            Some(app.clone()),
            Kept::new(&dir.join("state")),
            crate::instance::DISCOVERY,
            sluice_core::Peer::default(),
        );
        Rounds {
            g,
            app,
            pulls,
            reading: at("aaa"),
        }
    }

    /// The pull request read by the one query.
    fn read(&mut self) {
        let q = self.app.requests(&fake::repo(), "main").unwrap().remove(0);
        read_whole(&mut self.reading, &q);
    }

    /// `view` shown on the pull request.
    fn show(&mut self, view: &VerdictView) -> Result<()> {
        let status = sluice_core::Status::default();
        let (repo, n) = (fake::repo(), self.g.n);
        self.pulls
            .before_making(&repo, "main", n, Some(view), &self.reading)?;
        self.pulls.show_report(
            &*self.app,
            &fake::repo(),
            self.g.n,
            "aaa",
            None,
            &BTreeMap::from([(12, "#12".to_string())]),
            queued("main", &[], queue_at("b", None, &status)),
            Some(view),
            &mut self.reading,
        )
    }

    /// `view` delivered to the pull request as its submission's outcome.
    fn deliver(&self, view: &VerdictView) -> Result<Delivery> {
        let entry = Entry {
            repo: fake::repo(),
            number: self.g.n,
            head: "aaa".into(),
        };
        self.pulls.entries.locked().insert(12, entry);
        self.pulls.notify(&Notification {
            id: "12:failed".into(),
            submission: 12,
            branch: "main".into(),
            to: Submitter {
                agent: "ann".into(),
                worktree: place(self.g.n),
                path: None,
                head: None,
                host: None,
                session: None,
            },
            decided: Decided::Failed {
                failed: vec!["t000:test".into()],
                combination: Rev::new("c1"),
                submissions: vec![12],
                timed_out: false,
                logs: Vec::new(),
            },
            report: Some(view.clone()),
        })
    }

    /// How many calls made a check run, or were refused one.
    fn makes(&self) -> usize {
        self.g.gh.calls("POST", RUNS)
    }

    /// How many check runs GitHub holds of sluice's on the head, and how
    /// many names they have.
    fn held(&self) -> (usize, usize) {
        let held = self.g.gh.forge.held().unwrap();
        let on = held.posted.get("aaa").map_or(&[][..], Vec::as_slice);
        let names: std::collections::BTreeSet<&str> = on.iter().map(|p| p.name.as_str()).collect();
        (on.len(), names.len())
    }

    /// What the host keeps of the pull request.
    fn kept(&self) -> Reading {
        self.pulls.kept.readings(&fake::repo(), "main").requests[&self.g.n].clone()
    }
}

/// A reading of a pull request at `head`, ready for review.
fn at(head: &str) -> Reading {
    Reading {
        head: head.into(),
        ..Reading::default()
    }
}

/// 183 required checks failed, and six rounds each read the pull request by
/// the one query and show it: each name is made once, where GitHub refuses
/// no call and where it refuses one, which the next round makes
/// (`a-pull-request-is-read-again-only-once-it-moved`,
/// `a-forge-write-that-makes-something-is-read-back-before-it-is-made-again`).
#[test]
fn a_failed_tasks_check_is_made_once_however_many_failed() {
    for refused in [false, true] {
        crate::in_kit(move |kit, programs| {
            let mut on = Rounds::new(&kit, &programs);
            if refused {
                on.g.gh.trouble("POST", RUNS, 180, Trouble::With(vec![]));
                on.g.gh.trouble("POST", RUNS, 1, Trouble::Status(403));
            }
            for _ in 0..6 {
                on.read();
                let shown = on.show(&failed(183));
                assert!(shown.is_ok() || refused, "{shown:?}");
            }
            assert_eq!(on.held(), (184, 184), "one refused: {refused}");
            assert_eq!(on.makes(), 184 + usize::from(refused));
        })
    }
}

/// A round that ends once it made 50 of 183 checks keeps nothing of them:
/// the next makes no name twice, where it reads the pull request by the one
/// query, and where nothing GitHub lists moved, so it makes no query
/// (`a-forge-write-that-makes-something-is-read-back-before-it-is-made-again`).
#[test]
fn a_round_cut_off_makes_no_check_twice_in_the_next() {
    for queried in [true, false] {
        crate::in_kit(move |kit, programs| {
            let mut on = Rounds::new(&kit, &programs);
            // An earlier round showed the head, and kept what it read.
            on.show(&failed(1)).unwrap();
            let (n, whole) = (on.g.n, on.reading.clone());
            on.pulls
                .kept
                .change_readings(&fake::repo(), "main", |k| k.requests.insert(n, whole))
                .unwrap();
            on.g.gh.trouble("POST", RUNS, 50, Trouble::With(vec![]));
            on.g.gh.trouble("POST", RUNS, 1, Trouble::Status(403));
            on.show(&failed(183)).unwrap_err();
            assert_eq!(on.held(), (52, 52));
            // The process ended there: the next starts from what is kept.
            on.reading = on.kept();
            if queried {
                on.read();
            }
            on.show(&failed(183)).unwrap();
            assert_eq!(on.held(), (184, 184), "read by the query: {queried}");
        })
    }
}

/// What the open pull request lacks of `conditions`, as the one query reads
/// it and as the reads of it alone do.
fn lacking(g: &OnGitHub, app: &App, conditions: &Conditions) -> [Vec<String>; 2] {
    let repo = fake::repo();
    let q = app.requests(&repo, "main").unwrap().remove(0);
    let mut r = at("aaa");
    read_whole(&mut r, &q);
    let whole = r.lists.expect("read whole");
    let lack = |reviews: &[Review], checks: &[Check]| {
        lacks(conditions, &q.pull, Offer::Made, reviews, checks, || false)
    };
    let reviews = app.reviews(&repo, g.n).unwrap();
    let checks = app.checks(&repo, "aaa").unwrap();
    [lack(&whole.reviews, &whole.checks), lack(&reviews, &checks)]
}

fn needs(check: &str) -> Conditions {
    Conditions {
        checks: vec![check.into()],
        ..Conditions::default()
    }
}

/// A condition that another system passed is met behind 50 checks and
/// behind 120, by the one query and by the reads of the request alone
/// (`a-ready-pull-request-is-its-persons-standing-offer`).
#[test]
fn a_condition_that_passed_is_met_however_many_checks_the_head_has() {
    for n in [50, 120] {
        crate::in_kit(move |kit, _| {
            let g = OnGitHub::new(&kit);
            let app = g.app(skipping());
            for i in 0..n {
                g.gh.forge
                    .check("aaa", &format!("ci {i:03}"), Standing::Failed)
                    .unwrap();
            }
            g.gh.forge
                .check("aaa", "qa/approved", Standing::Passed)
                .unwrap();
            let none: [Vec<String>; 2] = Default::default();
            assert_eq!(lacking(&g, &app, &needs("qa/approved")), none, "{n}");
        })
    }
}

/// An approval behind 30 other reviews counts, and so does a commit status
/// behind 100 others, by the one query and by the reads of the request
/// alone (`a-ready-pull-request-is-its-persons-standing-offer`).
#[test]
fn an_approval_and_a_status_are_met_however_many_are_before_them() {
    crate::in_kit(|kit, _| {
        let g = OnGitHub::new(&kit);
        let (app, f) = (g.app(skipping()), g.gh.forge.clone());
        for i in 0..30 {
            f.review(g.n, &format!("r{i}"), "CHANGES_REQUESTED", "aaa")
                .unwrap();
        }
        f.review(g.n, "bob", "APPROVED", "aaa").unwrap();
        let none: [Vec<String>; 2] = Default::default();
        let one_review = Conditions {
            reviews: 1,
            ..Conditions::default()
        };
        assert_eq!(lacking(&g, &app, &one_review), none);
        for i in 0..100 {
            f.status("aaa", &format!("ci {i:03}"), Standing::Failed)
                .unwrap();
        }
        f.status("aaa", "qa/approved", Standing::Passed).unwrap();
        assert_eq!(lacking(&g, &app, &needs("qa/approved")), none);
    })
}

/// An approval by somebody who may not push counts for nothing, in the first
/// part of a pull request's reviews and in a further one, and one by
/// somebody who may push counts, by the one query and by the reads of the
/// request alone (`a-ready-pull-request-is-its-persons-standing-offer`).
#[test]
fn an_approval_counts_from_one_who_may_push_in_every_part() {
    crate::in_kit(|kit, _| {
        let g = OnGitHub::new(&kit);
        let (app, f) = (g.app(skipping()), g.gh.forge.clone());
        for reader in ["eve", "mal"] {
            f.may_only_read(reader).unwrap();
        }
        f.review(g.n, "eve", "APPROVED", "aaa").unwrap();
        for i in 0..40 {
            f.review(g.n, &format!("r{i}"), "CHANGES_REQUESTED", "aaa")
                .unwrap();
        }
        f.review(g.n, "mal", "APPROVED", "aaa").unwrap();
        let one_review = Conditions {
            reviews: 1,
            ..Conditions::default()
        };
        let lacks = vec!["1 review".to_string()];
        assert_eq!(lacking(&g, &app, &one_review), [lacks.clone(), lacks]);
        assert_eq!(g.gh.went_on(), [format!("PR_{}", g.n)]);
        f.review(g.n, "bob", "APPROVED", "aaa").unwrap();
        let none: [Vec<String>; 2] = Default::default();
        assert_eq!(lacking(&g, &app, &one_review), none);
    })
}

/// On a head of 120 checks, the newest run of a name decides: one that
/// passed first and failed after is not met, and one that failed first and
/// passed after is, by the one query and by the reads of the request alone
/// (`a-ready-pull-request-is-its-persons-standing-offer`).
#[test]
fn the_newest_run_of_a_name_decides_on_a_long_head() {
    use Standing::{Failed, Passed};
    for (first, after, met) in [(Passed, Failed, false), (Failed, Passed, true)] {
        crate::in_kit(move |kit, _| {
            let g = OnGitHub::new(&kit);
            let (app, f) = (g.app(skipping()), g.gh.forge.clone());
            f.check_again("aaa", "sign", first).unwrap();
            for i in 0..118 {
                f.check("aaa", &format!("ci {i:03}"), Passed).unwrap();
            }
            f.check_again("aaa", "sign", after).unwrap();
            let lacks = match met {
                true => vec![],
                false => vec!["sign".to_string()],
            };
            assert_eq!(lacking(&g, &app, &needs("sign")), [lacks.clone(), lacks]);
        })
    }
}

/// Two pull requests into one branch, one with 183 checks and one with 5:
/// the first costs one query more, and the second none of its own; a draft
/// and a fork's, which decide nothing by their checks, cost none however
/// many they have. The app's own name is read once for all of them, and no
/// more in the next round (`a-pull-request-is-read-again-only-once-it-moved`).
#[test]
fn a_long_list_costs_its_own_pull_request_one_query() {
    crate::in_kit(|kit, _| {
        let g = OnGitHub::new(&kit);
        let (app, f) = (g.app(skipping()), g.gh.forge.clone());
        f.open_by("bob", "main", "unit/b", "bbb", false, None)
            .unwrap();
        f.open_by("cat", "main", "unit/c", "ccc", true, None)
            .unwrap();
        f.open_by("dan", "main", "unit/d", "ddd", false, Some("dan/r"))
            .unwrap();
        for (head, n) in [("aaa", 183), ("bbb", 5), ("ccc", 120), ("ddd", 120)] {
            for i in 0..n {
                f.check(head, &format!("ci {i:03}"), Standing::Passed)
                    .unwrap();
            }
        }
        let from = g.gh.requests().len();
        let read = app.requests(&fake::repo(), "main").unwrap();
        assert_eq!(read.len(), 4);
        assert_eq!(g.gh.queries(), 1);
        assert_eq!(g.gh.went_on(), [format!("PR_{}", g.n)]);
        let reads = |from: usize| -> Vec<String> {
            let asked = g.gh.requests().split_off(from);
            let read = |r: &fake::Request| r.method == "GET" && !r.path.ends_with("/installation");
            asked.into_iter().filter(read).map(|r| r.path).collect()
        };
        assert_eq!(reads(from), ["/app"], "the app's own name");
        let from = g.gh.requests().len();
        app.requests(&fake::repo(), "main").unwrap();
        assert_eq!(g.gh.queries(), 2);
        assert_eq!(g.gh.went_on().len(), 2, "the long list alone, once a round");
        assert_eq!(reads(from), Vec::<String>::new());
    })
}

/// GitHub's answer to a query it refuses with `kind`, its allowance whole
/// again in twenty minutes.
fn refusal(kind: &str) -> Trouble {
    let reset = Utc::now() + chrono::TimeDelta::minutes(20);
    let headers = match kind {
        "RATE_LIMITED" => vec![
            ("x-ratelimit-remaining".into(), "0".into()),
            ("x-ratelimit-reset".into(), reset.timestamp().to_string()),
            ("x-ratelimit-resource".into(), "graphql".into()),
        ],
        _ => vec![],
    };
    Trouble::Limited {
        status: 200,
        headers,
        body: serde_json::json!({ "data": null, "errors": [{ "type": kind, "message": "no" }] }),
    }
}

/// A GitHub whose pull request has 120 checks of sluice's and one of
/// another system's, and whose second query is troubled as `trouble` says.
fn troubled(kit: &weir_resident::kit::Kit, trouble: Trouble) -> (OnGitHub, App) {
    let g = OnGitHub::new(kit);
    let app = g.app(skipping());
    let passed = Posting {
        status: Status::Success,
        title: "passed".into(),
        summary: String::new(),
        text: None,
    };
    for i in 0..120 {
        app.post_named(
            &fake::repo(),
            "aaa",
            &format!("sluice / t{i}"),
            None,
            &passed,
        )
        .unwrap();
    }
    g.gh.forge
        .check("aaa", "qa/approved", Standing::Passed)
        .unwrap();
    g.gh.trouble("POST", "/graphql", 1, Trouble::With(vec![]));
    g.gh.trouble("POST", "/graphql", 1, trouble);
    (g, app)
}

/// A delivery makes the checks of 183 failures with the reading the host
/// keeps, reading none back; and one cut off once it made 50 leaves the next
/// to read back what GitHub holds, and make no name twice
/// (`a-forge-write-that-makes-something-is-read-back-before-it-is-made-again`).
#[test]
fn a_delivery_cut_off_makes_no_check_twice_in_the_next() {
    for cut in [false, true] {
        crate::in_kit(move |kit, programs| {
            let mut on = Rounds::new(&kit, &programs);
            on.show(&failed(1)).unwrap();
            let (n, whole) = (on.g.n, on.reading.clone());
            on.pulls
                .kept
                .change_readings(&fake::repo(), "main", |k| k.requests.insert(n, whole))
                .unwrap();
            if cut {
                // Killed there, it keeps nothing of what it made.
                on.g.gh.trouble("POST", RUNS, 50, Trouble::With(vec![]));
                on.g.gh.trouble("POST", RUNS, 1, Trouble::Status(403));
                on.show(&failed(183)).unwrap_err();
                assert_eq!(on.held(), (52, 52));
            }
            let reads = || on.g.gh.calls("GET", "/repos/o/r/commits/aaa/check-runs");
            let before = reads();
            on.deliver(&failed(183)).unwrap();
            assert_eq!(on.held(), (184, 184), "cut off: {cut}");
            assert_eq!(reads() > before, cut, "read back only after a cut");
        })
    }
}

/// Where GitHub refuses a further part of one pull request's checks, that
/// request is not taken whole, so what the host keeps as posted stands and
/// the request is read alone; another into the branch is taken whole
/// (`what-sluice-reads-of-one-pull-request-decides-that-request-alone`).
#[test]
fn a_part_github_refuses_is_never_taken_for_the_whole() {
    crate::in_kit(|kit, _| {
        let (g, app) = troubled(&kit, refusal("FORBIDDEN"));
        g.gh.forge
            .open_by("bob", "main", "unit/b", "bbb", false, None)
            .unwrap();
        let read = app.requests(&fake::repo(), "main").unwrap();
        assert!(matches!(&read[0].lists, Lists::Refused(why) if why.contains("no")));
        assert!(matches!(&read[1].lists, Lists::Whole(_)));
        let mut r = at("aaa");
        r.posted_on = Some("aaa".into());
        r.posted = app
            .posted_all(&fake::repo(), "aaa")
            .unwrap()
            .into_iter()
            .map(|p| (p.name.clone(), p))
            .collect();
        read_whole(&mut r, &read[0]);
        assert_eq!(
            (r.posted.len(), r.posted_now, r.missing),
            (120, false, None)
        );
        assert!(r.lists.is_none());
    })
}

/// GitHub's allowance spent at a further part is the query's own failure, as
/// at its first page
/// (`a-spent-forge-allowance-pauses-every-process-on-the-host`).
#[test]
fn an_allowance_spent_at_a_further_part_ends_the_query() {
    crate::in_kit(|kit, _| {
        let (g, _) = troubled(&kit, refusal("RATE_LIMITED"));
        let app = g.app(Arc::new(retry::Policy::round()));
        let e = app.requests(&fake::repo(), "main").unwrap_err();
        assert!(retry::limited(&e).is_some(), "{e:#}");
    })
}

/// A pull request pushed to between two parts of its checks is left for the
/// next round, which reads it at its new head
/// (`a-ready-pull-request-is-its-persons-standing-offer`).
#[test]
fn a_head_that_moves_between_two_parts_is_left_for_the_next_round() {
    crate::in_kit(|kit, _| {
        let head = "bbb".to_string();
        let (_g, app) = troubled(&kit, Trouble::Pushed { number: 1, head });
        let read = app.requests(&fake::repo(), "main").unwrap().remove(0);
        assert_eq!(read.lists, Lists::Moved);
        let mut r = at("aaa");
        r.missing = Some(vec![]);
        read_whole(&mut r, &read);
        assert!(r.missing.is_none() && left_for_the_next(&r).is_err());
        let next = app.requests(&fake::repo(), "main").unwrap().remove(0);
        assert_eq!(next.pull.head, "bbb");
        assert!(matches!(next.lists, Lists::Whole(_)));
    })
}
