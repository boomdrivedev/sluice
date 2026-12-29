//! Each landing goes into the branches that follow the landed one, by the
//! host that leads each of them
//! (`sluice-takes-each-landing-into-each-branch-that-follows-its-base`).
//! `main` and each bolt made from it are on the remote, and the hosts are
//! apart in each test: each holds the commits that it made or fetched.

use std::time::Duration;

use sluice_conformance::{Harness, Rig, BRANCH};
use sluice_core::records::{State, Submission};
use sluice_core::{Peer, Sluice, Step, SubmitHead, SubmitRequest};
use sluice_seams::Rev;

/// A policy whose `main` accepts `box` alone, and whose bolts accept the
/// signers `bolts`.
fn policy(bolts: &str) -> String {
    let gate = "require = [\"#gate\"]\nparallel = 4\nbatch = false\nflaky = \"fail\"\n\
                timeout = \"20m\"\nremote = \"origin\"\n";
    format!(
        "[tests]\nrunner = \"fake\"\n\n[checkout]\n\n\
         [branches.main]\n{gate}trust = [\"box\"]\n\n\
         [branches.\"bolt/*\"]\n{gate}trust = [{bolts}]\n\n\
         [signers.box]\nssh = \"box ssh-ed25519 AAAA\"\n\n\
         [signers.studio]\nssh = \"studio ssh-ed25519 BBBB\"\n"
    )
}

/// Bolts that accept each host here.
const BOTH: &str = "\"box\", \"studio\"";

/// The host `name`, which signs as its own name, with a lease of five
/// minutes.
fn on<'a>(h: &'a Harness, name: &str) -> Sluice<'a> {
    h.w().be_host(name);
    h.w().signs_as(name);
    h.sluice().as_peer(Peer {
        name: name.into(),
        repository: "this-repository".into(),
        lease: Duration::from_secs(300),
        alive: Duration::from_secs(120),
        signer: Some(name.into()),
        systems: None,
        expire_after: sluice_core::EXPIRE_AFTER,
        version: None,
    })
}

/// `main` and each of `bolts`, a branch made from it, on the remote, where
/// `lead` leads each bolt and landed work of its own on it that writes the
/// bolt's path. The bolts accept the signers `accepts`.
fn following(accepts: &str, lead: &str, bolts: &[(&str, &str)]) -> Harness {
    following_under(&policy(accepts), lead, bolts)
}

/// [`following`], under `policy`.
fn following_under(policy: &str, lead: &str, bolts: &[(&str, &str)]) -> Harness {
    let h = Harness::new(policy);
    let main = h.w().tip(BRANCH);
    h.w().set_branch("main", &main);
    h.w().set_head("main");
    h.w().delete_branch(BRANCH);
    h.w().on_remote("main");
    h.w().hosts_apart(true);
    for (bolt, path) in bolts {
        let made = on(&h, lead).make_branch(bolt, "main").unwrap();
        assert_eq!(made, Ok(main.clone()));
        h.w().on_remote(bolt);
        lands_work(&h, lead, bolt, path);
    }
    h
}

/// Work that `host` submits to `branch`, writing `path`, landed by its own
/// rounds: the branch's revision.
fn lands_work(h: &Harness, host: &str, branch: &str, path: &str) -> Rev {
    let s = on(h, host);
    let head = h.w().work(&h.w().tip(branch), &[(path, Some(branch))]);
    let worktree = format!("unit/{branch}/{path}");
    h.w().session(&worktree, "agent", &head);
    h.w().from_host(&worktree, host);
    let request = SubmitRequest {
        head: SubmitHead::Worktree(worktree),
        branch: branch.into(),
        after: Vec::new(),
        priority: 0,
        subject: None,
        trace: None,
        drive: None,
    };
    let submitted = s.submit(&request).expect("submit runs");
    let id = submitted.expect("accepted").id;
    comes_to(h, host, branch, id, State::Landed);
    h.w().tip(branch)
}

/// Rounds of `branch` on `host` until the submission `id` is in `state`.
fn comes_to(h: &Harness, host: &str, branch: &str, id: u64, state: State) {
    let s = on(h, host);
    for _ in 0..10 {
        s.round(branch).unwrap();
        if s.state_on(branch, id).unwrap().expect("known").state == state {
            return;
        }
    }
    panic!("#{id} did not come to {state:?} on {branch} in ten rounds");
}

/// Each take of `main` that `branch` ever had.
fn takes(h: &Harness, branch: &str) -> Vec<Submission> {
    let mut all = h.sluice().history(branch).unwrap();
    all.retain(|s| s.takes.as_deref() == Some("main"));
    all
}

/// The one take of `main` that `branch` ever had.
fn the_take(h: &Harness, branch: &str) -> Submission {
    let mut takes = takes(h, branch);
    assert_eq!(takes.len(), 1, "{branch}: {takes:?}");
    takes.remove(0)
}

/// How many pushes moved `branch`, or would have.
fn pushes_of(h: &Harness, branch: &str) -> usize {
    let pushes = h.w().pushes();
    pushes.iter().filter(|p| p.branch == branch).count()
}

/// satisfies:
/// `sluice-takes-each-landing-into-each-branch-that-follows-its-base@8412dd3852ce`,
/// `one-lead-advances-a-branch-at-a-time`: `box` lands on `main`, and
/// `studio`, which leads `bolt/x`, makes the take; `box`'s round of `bolt/x`
/// makes none. Where `studio` wrote nothing for the lease, `box` takes the
/// lead and makes it.
#[test]
fn a_take_is_made_by_the_following_branchs_lead() {
    for studio_lives in [true, false] {
        let h = following(BOTH, "studio", &[(BRANCH, "b/lib")]);
        let landed = lands_work(&h, "box", "main", "a/lib");
        assert!(takes(&h, BRANCH).is_empty(), "the landing wrote none");
        for host in ["box", "studio"] {
            assert!(on(&h, host).in_play(BRANCH).unwrap(), "{host} is woken");
        }
        assert_eq!(on(&h, "box").round(BRANCH).unwrap().step, Step::Led);
        assert!(takes(&h, BRANCH).is_empty(), "box does not lead it");

        let lead = match studio_lives {
            true => "studio",
            false => {
                h.w().advance(chrono::Duration::minutes(6));
                "box"
            }
        };
        assert_eq!(on(&h, lead).round(BRANCH).unwrap().step, Step::Stepped);
        assert_eq!(h.doc().lead.as_deref(), Some(lead));
        let take = the_take(&h, BRANCH);
        assert_eq!(take.head, landed);
        assert_eq!(take.from.host.as_deref(), Some(lead));
        comes_to(&h, lead, BRANCH, take.id, State::Landed);
        assert!(h.w().is_ancestor(&landed, &h.w().tip(BRANCH)));
        the_take(&h, BRANCH);
    }
}

/// satisfies: after-merge-checks, "The lead asks for the list at the merged
/// commit": a take of the branch's base is a merge, and `main`, which has no
/// list, asks for none.
#[test]
fn a_take_lands_and_the_list_is_asked_for_at_each_merged_commit() {
    let trust = format!("trust = [{BOTH}]\n");
    let listed = policy(BOTH).replace(&trust, &format!("{trust}after_merge = [\"#e2e\"]\n"));
    let h = following_under(&listed, "studio", &[(BRANCH, "b/lib")]);
    h.w().tagged_task("a:e2e", "a/", "e2e");
    lands_work(&h, "box", "main", "a/lib");
    let main = on(&h, "box").status("main").unwrap();
    assert_eq!(main.after_merge, None);
    on(&h, "studio").round(BRANCH).unwrap();
    let take = the_take(&h, BRANCH);
    comes_to(&h, "studio", BRANCH, take.id, State::Landed);
    on(&h, "studio").round(BRANCH).unwrap();
    let taken = the_take(&h, BRANCH).landed_as;
    let doc = h.doc();
    assert_eq!(doc.merged, taken);
    let asked: Vec<Option<Rev>> = doc
        .after_merge_asks
        .into_iter()
        .map(|ask| Some(ask.revision))
        .collect();
    assert_eq!(asked, [taken]);
}

/// satisfies:
/// `sluice-takes-each-landing-into-each-branch-that-follows-its-base@8412dd3852ce`,
/// `one-lead-advances-a-branch-at-a-time`: `bolt/x` accepts `studio` alone,
/// which wrote nothing for the lease. `box`, which landed on `main`, takes
/// no lead of it and makes no take, and its status of `bolt/x` says for whom
/// the take waits. Once `studio` made the take, it says so no more.
#[test]
fn a_take_waits_for_a_host_its_branch_accepts() {
    let h = following("\"studio\"", "studio", &[(BRANCH, "b/lib")]);
    let waits = |host: &str| {
        let mut said = on(&h, host).status(BRANCH).unwrap().warnings;
        said.retain(|w| w.contains("its take waits"));
        said
    };
    assert!(waits("box").is_empty(), "nothing to take in yet");
    let landed = lands_work(&h, "box", "main", "a/lib");
    for _ in 0..3 {
        assert_eq!(on(&h, "box").round(BRANCH).unwrap().step, Step::Led);
        h.w().advance(chrono::Duration::minutes(6));
    }
    assert!(takes(&h, BRANCH).is_empty());
    assert_eq!(h.doc().lead.as_deref(), Some("studio"), "box took no lead");
    let said = format!(
        "{BRANCH} lacks main's landing {}: its take waits for a host that signs as studio",
        landed.short()
    );
    assert_eq!(waits("box"), [said]);

    on(&h, "studio").round(BRANCH).unwrap();
    assert_eq!(the_take(&h, BRANCH).from.host.as_deref(), Some("studio"));
    assert!(waits("box").is_empty(), "the take is made");
}

/// satisfies:
/// `sluice-takes-each-landing-into-each-branch-that-follows-its-base@8412dd3852ce`,
/// `a-host-fetches-only-for-an-act-even-under-load`: on `box`, which landed
/// on `main`, the take is made, tested and landed with no fetch. `studio`'s
/// clone lacks the landing's commits, and the same costs it one fetch.
#[test]
fn a_take_uses_the_commits_in_the_clone() {
    for (lead, fetched) in [("box", 0), ("studio", 1)] {
        let h = following(BOTH, lead, &[(BRANCH, "b/lib")]);
        let landed = lands_work(&h, "box", "main", "a/lib");
        assert_eq!(h.w().held_on(lead, &landed), fetched == 0, "{lead}");
        let before = h.w().fetches();
        on(&h, lead).round(BRANCH).unwrap();
        let take = the_take(&h, BRANCH);
        assert_eq!(take.head, landed);
        assert!(h.w().held_on(lead, &landed), "{lead}");
        comes_to(&h, lead, BRANCH, take.id, State::Landed);
        assert_eq!(h.w().fetches() - before, fetched, "{lead}");
    }
}

/// satisfies:
/// `sluice-takes-each-landing-into-each-branch-that-follows-its-base@8412dd3852ce`,
/// `a-submission-by-name-is-the-branchs-own-work`: `main`'s landing
/// conflicts with what `bolt/x` landed. The conflict is a submission of
/// `bolt/x`, which whoever reads `bolt/x` gets, on each host, in its status
/// and its overview. `main` holds nothing of it, and `bolt/x` stays where it
/// was.
#[test]
fn a_take_that_fails_is_its_branchs_own_work() {
    let h = following(BOTH, "studio", &[(BRANCH, "a/lib")]);
    let tip = h.w().tip(BRANCH);
    let landed = lands_work(&h, "box", "main", "a/lib");
    on(&h, "studio").round(BRANCH).unwrap();
    let id = the_take(&h, BRANCH).id;
    comes_to(&h, "studio", BRANCH, id, State::Conflict);
    assert_eq!(h.w().tip(BRANCH), tip);

    for host in ["studio", "box"] {
        let s = on(&h, host);
        let status = s.status(BRANCH).unwrap();
        let take = status.submissions.iter().find(|t| t.id == id);
        let take = take.unwrap_or_else(|| panic!("{host} reads no #{id}"));
        assert_eq!((take.state, &take.head), (State::Conflict, &landed));
        let conflict = take.conflict.as_ref().expect("what it conflicts on");
        assert_eq!(conflict.paths, ["a/lib"]);
        let recent = s.branch_view_of(BRANCH).unwrap().recent;
        let told = |line: &&serde_json::Value| line["event"] == "conflict" && line["id"] == id;
        assert_eq!(recent.iter().filter(told).count(), 1, "{recent:?}");
        let mains = s.history("main").unwrap();
        assert!(mains.iter().all(|m| m.state == State::Landed), "{mains:?}");
    }
}

/// satisfies:
/// `sluice-takes-each-landing-into-each-branch-that-follows-its-base@8412dd3852ce`,
/// `a-host-fetches-only-for-an-act-even-under-load`: with nothing else
/// moving, a landing on `main` that three bolts take in costs three pushes
/// beyond its own, and no fetch. Where a person pushed to `bolt/x` past the
/// queue, its take's push is refused at its lease, and costs one fetch and
/// one push more.
#[test]
fn a_landing_with_takes_makes_only_the_calls_it_needs() {
    let bolts = [(BRANCH, "b/lib"), ("bolt/y", "c/lib"), ("bolt/z", "b/more")];
    for past_the_queue in [false, true] {
        let h = following(BOTH, "box", &bolts);
        let leads = bolts.map(|(bolt, _)| h.w().lead_ref(bolt));
        let own = h.w().pushes().len();
        lands_work(&h, "box", "main", "a/lib");
        assert_eq!(h.w().pushes().len(), own + 1, "the landing's own push");

        let count = || (h.w().fetches(), h.w().pushes().len());
        let (fetches, pushes) = count();
        let mut person = None;
        if past_the_queue {
            // The take is under test on the revision that sluice landed.
            h.w().hold_runs(true);
            on(&h, "box").round(BRANCH).unwrap();
            h.w().be_host("laptop");
            person = Some(h.w().hand_commit(BRANCH, &[("person", Some("1"))]));
            h.w().hold_runs(false);
            h.w().be_host("box");
            h.w().complete_all();
        }
        for (bolt, _) in bolts {
            on(&h, "box").round(bolt).unwrap();
            let take = the_take(&h, bolt).id;
            comes_to(&h, "box", bolt, take, State::Landed);
        }
        let more = usize::from(past_the_queue);
        assert_eq!(count(), (fetches + more, pushes + 3 + more));
        let landings = pushes_of(&h, BRANCH) - 1;
        assert_eq!(landings, 1 + more, "the pushes of bolt/x's take");
        if let Some(person) = person {
            let last = h.w().moves().into_iter().rfind(|m| m.branch == BRANCH);
            assert_eq!(last.expect("the take's").from, person, "leased on it");
        }
        // No other machine took a run, and no lead changed.
        assert_eq!(h.w().head_pushes() + h.w().combination_pushes(), 0);
        assert_eq!(bolts.map(|(bolt, _)| h.w().lead_ref(bolt)), leads);
    }
}
