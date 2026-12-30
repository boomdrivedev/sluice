//! See the module's line in `main.rs`. The lead ref against real git: a bare
//! repository on this host is the remote, and each host is a clone of it.
//! What a push of two refs leaves where the remote refuses one of them is
//! git's to say. The check-tools tier: run with `--features tools`.

#![cfg(feature = "tools")]

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::process::Output;
use std::sync::Arc;

use anyhow::Result;
use sluice::profiles::lead_ref::{lead_ref, line, Answer, LeadRefs, Remote, Step};
use sluice::profiles::local_refs::LocalRefs;
use sluice::profiles::pushed_refs::PushedRefs;
use sluice::retry;
use sluice_seams::{Holder, Landed, Over, Rev, Taken};
use weir_resident::kit::Kit;

use crate::support::{in_kit, Repo};

const MAIN: &str = "refs/heads/main";
const LEAD: &str = "refs/sluice/lead/main";

/// How the answer of a host's next push is lost.
#[derive(Clone, Copy, PartialEq)]
enum Lost {
    /// The push never reached the remote.
    Before,
    /// The remote took it, and its answer never came.
    After,
}

/// A host's clone of the bare repository, each push it makes together kept.
struct Host {
    repo: Repo,
    pushed: PushedRefs,
    pushes: RefCell<Vec<Vec<String>>>,
    lose: Cell<Option<Lost>>,
}

impl Remote for Host {
    fn name(&self) -> &str {
        self.pushed.remote()
    }

    fn local(&self) -> &LocalRefs {
        self.pushed.local()
    }

    fn fetch(&self, name: &str, into: &str) -> Result<Option<Rev>> {
        self.pushed.fetch_ref(name, into)
    }

    fn push_together(&self, steps: &[Step]) -> Result<Answer> {
        self.pushes.borrow_mut().push(line(self.name(), steps));
        let lose = self.lose.take();
        if lose == Some(Lost::Before) {
            return Ok(Answer::Unread(cut_off()));
        }
        let answer = self.pushed.push_together(steps)?;
        Ok(match lose {
            Some(_) => Answer::Unread(cut_off()),
            None => answer,
        })
    }
}

/// What git leaves of a push whose connection was cut.
fn cut_off() -> Output {
    use std::os::unix::process::ExitStatusExt as _;
    Output {
        status: std::process::ExitStatus::from_raw(128 << 8),
        stdout: Vec::new(),
        stderr: b"fatal: the remote end hung up unexpectedly\n".to_vec(),
    }
}

impl Host {
    fn new(repo: Repo) -> Host {
        let pushed = PushedRefs::open_as(
            repo.dir(),
            "origin",
            None,
            Arc::new(retry::Policy::command().recording()),
            repo.programs().clone(),
        )
        .unwrap();
        Host {
            repo,
            pushed,
            pushes: RefCell::default(),
            lose: Cell::new(None),
        }
    }

    fn refs(&self) -> LeadRefs<'_> {
        LeadRefs::new(self)
    }

    /// A commit over `parent` on a branch `name`, of a file so named.
    fn work(&self, parent: &Rev, name: &str) -> Rev {
        let changes = [(name, Some("1\n"))];
        Rev::new(self.repo.branch(name, parent.as_str(), &changes))
    }

    fn pushes(&self) -> usize {
        self.pushes.borrow().len()
    }
}

/// The bare repository that the hosts push to, its `main` at `base`.
struct Bench {
    kit: Kit,
    origin: PathBuf,
    base: Rev,
}

impl Bench {
    /// The bench, and the repository `box` that it was cloned from.
    fn new(kit: &Kit) -> (Bench, Host) {
        let repo = Repo::new(kit, "box");
        let bench = Bench {
            kit: kit.clone(),
            origin: repo.bare_origin(),
            base: Rev::new(repo.rev("main")),
        };
        (bench, Host::new(repo))
    }

    fn host(&self, name: &str) -> Host {
        Host::new(Repo::clone_of(&self.kit, &self.origin, name))
    }

    /// What the bare repository's ref `name` holds.
    fn at(&self, name: &str) -> Option<Rev> {
        LocalRefs::open(&self.origin)
            .unwrap()
            .read_ref(name)
            .unwrap()
    }

    /// The bare repository's hook declines each push of `name`, saying
    /// `words`, as a forge's ruleset does for one ref.
    fn decline(&self, name: &str, words: &str) {
        use std::os::unix::fs::PermissionsExt as _;
        let hook: &Path = &self.origin.join("hooks/update");
        std::fs::create_dir_all(hook.parent().unwrap()).unwrap();
        let text =
            format!("#!/bin/sh\n[ \"$1\" = {name} ] || exit 0\necho '{words}' >&2\nexit 1\n");
        std::fs::write(hook, text).unwrap();
        std::fs::set_permissions(hook, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
}

fn holder(host: &str, take: u64) -> Holder {
    Holder {
        client: format!("client-{host}"),
        host: host.into(),
        take,
    }
}

/// The clients of one store that `box` and `studio` share.
fn shared() -> Vec<String> {
    vec!["client-box".into(), "client-studio".into()]
}

/// `host` names itself the lead of `main` at its take `take`.
fn leads(host: &Host, name: &str, take: u64) -> Holder {
    let by = holder(name, take);
    let took = host.refs().take("main", &by, Over::Store(&shared()));
    assert_eq!(took.unwrap(), Taken::Named);
    by
}

/// A lead ref that holds another form is an error at each call, which
/// names the ref, and nothing writes over it.
#[test]
fn a_ref_of_another_form_is_never_written_over() {
    in_kit(|kit| {
        let (bench, a) = Bench::new(&kit);
        let step = Step {
            name: LEAD.into(),
            from: None,
            to: Some(bench.base.clone()),
        };
        assert!(matches!(a.push_together(&[step]).unwrap(), Answer::Taken));
        let by = holder("box", 1);
        let to = a.work(&bench.base, "u");
        let refs = a.refs();
        for e in [
            refs.read("main").unwrap_err(),
            refs.take("main", &by, Over::Store(&shared())).unwrap_err(),
            refs.land("main", &by, &bench.base, &to).unwrap_err(),
        ] {
            assert!(format!("{e:#}").contains(LEAD), "{e:#}");
        }
        assert_eq!(bench.at(LEAD), Some(bench.base.clone()));
        assert_eq!(bench.at(MAIN), Some(bench.base));
    })
}

/// A change of lead writes the ref where it is absent, and over a lower
/// count of its own store alone. The same take written again is done with
/// no push.
#[test]
fn a_change_of_lead_writes_over_a_lower_count_alone() {
    in_kit(|kit| {
        let (bench, a) = Bench::new(&kit);
        let b = bench.host("studio");
        assert_eq!(b.refs().read("main").unwrap(), None);
        let first = leads(&a, "box", 1);
        leads(&a, "box", 1);
        assert_eq!(a.pushes(), 1, "a take that is written is not pushed again");
        assert_eq!(b.refs().read("main").unwrap().unwrap().holder, first);

        let store = shared();
        let same = b
            .refs()
            .take("main", &holder("studio", 1), Over::Store(&store));
        assert_eq!(same.unwrap(), Taken::Held(first));
        assert_eq!(b.pushes(), 0);
        let second = leads(&b, "studio", 2);
        assert_eq!(a.refs().read("main").unwrap().unwrap().holder, second);
    })
}

/// A host whose store does not sync with the lead's is told who leads,
/// however high its own count. A person's move writes over the holder that
/// the person was shown, with a take above its, and over no other.
#[test]
fn another_store_is_refused_and_told_who_leads() {
    in_kit(|kit| {
        let (bench, a) = Bench::new(&kit);
        let b = bench.host("laptop");
        let leads = leads(&a, "box", 2);
        let own = ["client-laptop".to_string()];
        let refused = b
            .refs()
            .take("main", &holder("laptop", 9), Over::Store(&own));
        assert_eq!(refused.unwrap(), Taken::Held(leads.clone()));

        let shown = holder("box", 1);
        let stale = b
            .refs()
            .take("main", &holder("laptop", 9), Over::Shown(&shown));
        assert_eq!(stale.unwrap(), Taken::Held(leads.clone()));
        let low = b
            .refs()
            .take("main", &holder("laptop", 2), Over::Shown(&leads));
        assert!(low.is_err());
        assert_eq!(b.pushes(), 0);
        let moved = b
            .refs()
            .take("main", &holder("laptop", 3), Over::Shown(&leads));
        assert_eq!(moved.unwrap(), Taken::Named);
        assert_eq!(
            a.refs().read("main").unwrap().unwrap().holder,
            holder("laptop", 3)
        );
    })
}

/// Each landing moves the branch and the lead ref in one push, the ref to a
/// commit of its own, and this host's copies with them.
#[test]
fn a_landing_moves_the_branch_and_the_lead_ref_together() {
    in_kit(|kit| {
        let (bench, a) = Bench::new(&kit);
        let by = leads(&a, "box", 1);
        let mut from = bench.base.clone();
        let mut seen = vec![bench.at(LEAD)];
        for name in ["u", "v"] {
            let to = a.work(&from, name);
            let landed = a.refs().land("main", &by, &from, &to);
            assert_eq!(landed.unwrap(), Landed::Moved);
            assert_eq!(bench.at(MAIN), Some(to.clone()));
            let lead = a.refs().held("main").unwrap().unwrap();
            assert_eq!(lead.holder, by);
            assert_eq!(bench.at(LEAD), Some(lead.at.clone()));
            assert!(
                !seen.contains(&Some(lead.at.clone())),
                "a commit of its own"
            );
            assert_eq!(
                a.local().read_ref("refs/remotes/origin/main").unwrap(),
                Some(to.clone())
            );
            seen.push(Some(lead.at));
            from = to;
        }
        assert_eq!(a.pushes(), 3, "the take and one push for each landing");
    })
}

/// A push names one lease for each ref, the revisions that it was decided
/// on. A branch that moved since is reported with what it holds, and
/// neither ref moves.
#[test]
fn a_push_carries_the_lease_it_was_decided_on() {
    in_kit(|kit| {
        let (bench, a) = Bench::new(&kit);
        let by = leads(&a, "box", 1);
        let lead = bench.at(LEAD).unwrap();
        let person = bench.host("person");
        person.pushed.fetch_ref(MAIN, "refs/x/main").unwrap();
        let aside = person.work(&bench.base, "p");
        person.pushed.push_branch(&aside, "main", None).unwrap();

        let to = a.work(&bench.base, "u");
        let landed = a.refs().land("main", &by, &bench.base, &to).unwrap();
        assert_eq!(landed, Landed::Elsewhere(Some(aside.clone())));
        assert_eq!(bench.at(MAIN), Some(aside));
        assert_eq!(bench.at(LEAD), Some(lead.clone()));
        let pushes = a.pushes.borrow();
        assert_eq!(pushes.len(), 2, "the take, and the landing made once");
        for arg in [
            "--atomic".to_string(),
            format!("--force-with-lease={MAIN}:{}", bench.base),
            format!("--force-with-lease={LEAD}:{lead}"),
        ] {
            assert!(pushes[1].contains(&arg), "{arg}: {:?}", pushes[1]);
        }
    })
}

/// `box` sleeps before its push, `studio` takes the lead, and `box` wakes
/// and pushes: the remote refuses the push whole, though `main` is where
/// `box` expected it, and `box` is told that `studio` leads.
#[test]
fn a_late_push_of_a_former_lead_is_refused_whole() {
    in_kit(|kit| {
        let (bench, a) = Bench::new(&kit);
        let b = bench.host("studio");
        let slept = leads(&a, "box", 1);
        let now = leads(&b, "studio", 2);
        let named = bench.at(LEAD);

        let late = a.work(&bench.base, "u");
        let landed = a.refs().land("main", &slept, &bench.base, &late);
        assert_eq!(landed.unwrap(), Landed::Lost(Some(now.clone())));
        assert_eq!(a.pushes(), 2, "the late push was sent, and once");
        assert_eq!(bench.at(MAIN), Some(bench.base.clone()));
        assert_eq!(bench.at(LEAD), named);

        // It knows the new lead now, and sends nothing.
        let again = a.refs().land("main", &slept, &bench.base, &late);
        assert_eq!(again.unwrap(), Landed::Lost(Some(now)));
        assert_eq!(a.pushes(), 2);
    })
}

/// A push refused at the lead ref is a refusal of the work in no case: with
/// the ref gone the lead is lost to nobody, and where the forge declines
/// the ref itself, the push fails in the forge's words.
#[test]
fn a_push_refused_at_the_lead_ref_blames_nobody() {
    in_kit(|kit| {
        let (bench, a) = Bench::new(&kit);
        let by = leads(&a, "box", 1);
        let to = a.work(&bench.base, "u");
        bench.decline(LEAD, "no ref of sluice here");
        let declined = a.refs().land("main", &by, &bench.base, &to);
        let e = format!("{:#}", declined.unwrap_err());
        assert!(e.contains("no ref of sluice here"), "{e}");
        assert_eq!(bench.at(MAIN), Some(bench.base.clone()));

        std::fs::remove_file(bench.origin.join("hooks/update")).unwrap();
        LocalRefs::open(&bench.origin)
            .unwrap()
            .delete_ref(LEAD)
            .unwrap();
        let gone = a.refs().land("main", &by, &bench.base, &to);
        assert_eq!(gone.unwrap(), Landed::Lost(None));
        assert_eq!(bench.at(MAIN), Some(bench.base.clone()));
        assert_eq!(bench.at(LEAD), None);
    })
}

/// A landing whose branch the forge refuses moves neither ref, and gives
/// the forge's words, without what git says of the lead ref for its sake.
#[test]
fn a_landing_the_forge_refused_waits_with_its_words() {
    in_kit(|kit| {
        let (bench, a) = Bench::new(&kit);
        let by = leads(&a, "box", 1);
        let named = bench.at(LEAD);
        let words = "push declined due to repository rule violations";
        bench.decline(MAIN, words);
        let to = a.work(&bench.base, "u");
        match a.refs().land("main", &by, &bench.base, &to).unwrap() {
            Landed::Refused(said) => {
                assert!(said.contains(words), "{said}");
                assert!(said.contains("[remote rejected]"), "{said}");
                assert!(!said.contains("atomic"), "{said}");
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(bench.at(MAIN), Some(bench.base.clone()));
        assert_eq!(bench.at(LEAD), named);
    })
}

/// A push whose answer was not read is settled by reading both refs, and
/// never sent again: moved where the remote took it, even once the branch
/// moved on, and otherwise unanswered with neither ref moved.
#[test]
fn a_push_with_no_read_answer_is_settled_by_reading_the_branch() {
    in_kit(|kit| {
        let (bench, a) = Bench::new(&kit);
        let by = holder("box", 1);
        let store = shared();
        a.lose.set(Some(Lost::Before));
        let took = a.refs().take("main", &by, Over::Store(&store)).unwrap();
        assert!(matches!(took, Taken::Unanswered(_)), "{took:?}");
        a.lose.set(Some(Lost::After));
        let took = a.refs().take("main", &by, Over::Store(&store)).unwrap();
        assert_eq!(took, Taken::Named);

        let to = a.work(&bench.base, "u");
        a.lose.set(Some(Lost::Before));
        match a.refs().land("main", &by, &bench.base, &to).unwrap() {
            Landed::Unanswered(said) => assert!(said.contains("went unanswered"), "{said}"),
            other => panic!("{other:?}"),
        }
        assert_eq!(bench.at(MAIN), Some(bench.base.clone()));
        a.lose.set(Some(Lost::After));
        let landed = a.refs().land("main", &by, &bench.base, &to).unwrap();
        assert_eq!(landed, Landed::Moved);
        assert_eq!(bench.at(MAIN), Some(to));
        assert_eq!(a.pushes(), 4, "one push for each call");
    })
}

/// With the refs out of reach too, a push with no answer says so.
#[test]
fn a_push_with_no_answer_and_no_reading_is_unanswered() {
    in_kit(|kit| {
        let (bench, a) = Bench::new(&kit);
        let by = leads(&a, "box", 1);
        let to = a.work(&bench.base, "u");
        let aside = bench.origin.with_extension("aside");
        std::fs::rename(&bench.origin, &aside).unwrap();
        a.lose.set(Some(Lost::Before));
        let landed = a.refs().land("main", &by, &bench.base, &to).unwrap();
        assert!(matches!(landed, Landed::Unanswered(_)), "{landed:?}");
        // git's own words for a remote that is not there say no more.
        let landed = a.refs().land("main", &by, &bench.base, &to).unwrap();
        assert!(matches!(landed, Landed::Unanswered(_)), "{landed:?}");
        std::fs::rename(&aside, &bench.origin).unwrap();
        assert_eq!(bench.at(MAIN), Some(bench.base));
    })
}

/// A removed branch takes its lead ref with it, on the remote and among
/// this host's copies; one that another host leads stays, and one that
/// nobody led goes alone.
#[test]
fn a_removed_branch_leaves_no_lead_ref() {
    in_kit(|kit| {
        let (bench, a) = Bench::new(&kit);
        let b = bench.host("studio");
        let (by, other) = (holder("box", 1), holder("studio", 1));
        for branch in ["bolt/x", "bolt/y"] {
            a.pushed.push_branch(&bench.base, branch, None).unwrap();
        }
        let store = shared();
        let took = a.refs().take("bolt/x", &by, Over::Store(&store));
        assert_eq!(took.unwrap(), Taken::Named);

        let kept = b.refs().remove("bolt/x", &other, &bench.base);
        assert_eq!(kept.unwrap(), Landed::Lost(Some(by.clone())));
        assert_eq!(bench.at("refs/heads/bolt/x"), Some(bench.base.clone()));

        for branch in ["bolt/x", "bolt/y"] {
            let gone = a.refs().remove(branch, &by, &bench.base);
            assert_eq!(gone.unwrap(), Landed::Moved, "{branch}");
            for name in [format!("refs/heads/{branch}"), lead_ref(branch)] {
                assert_eq!(bench.at(&name), None, "{name}");
            }
            for name in [
                format!("refs/heads/{branch}"),
                format!("refs/remotes/origin/{branch}"),
                format!("refs/sluice-fetched/origin/lead/{branch}"),
            ] {
                assert_eq!(a.local().read_ref(&name).unwrap(), None, "{name}");
            }
        }
    })
}

/// A branch moves aside in one atomic push: its new name is at the same
/// commit, and the branch and its lead ref are gone, on the remote and among
/// this host's copies. A lease that is stale, of the old name or of the new,
/// refuses the push whole.
#[test]
fn a_branch_moves_aside_in_one_push_or_not_at_all() {
    in_kit(|kit| {
        let (bench, a) = Bench::new(&kit);
        let by = holder("box", 1);
        let (old, new) = ("refs/heads/bolt/x", "refs/heads/ended/bolt/x");
        a.pushed.push_branch(&bench.base, "bolt/x", None).unwrap();
        let store = shared();
        let took = a.refs().take("bolt/x", &by, Over::Store(&store));
        assert_eq!(took.unwrap(), Taken::Named);
        a.local().write_ref(old, &bench.base).unwrap();
        let lead = bench.at(&lead_ref("bolt/x"));
        let aside = |from: &Rev| a.refs().set_aside("bolt/x", "ended/bolt/x", &by, from);

        let stale = a.work(&bench.base, "u");
        let refused = aside(&stale).unwrap();
        assert_eq!(refused, Landed::Elsewhere(Some(bench.base.clone())));
        assert_eq!(bench.at(new), None);

        a.pushed.push_branch(&stale, "ended/bolt/x", None).unwrap();
        let taken = format!("{:#}", aside(&bench.base).unwrap_err());
        assert!(taken.contains("ended/bolt/x was made on origin"), "{taken}");
        assert_eq!(bench.at(new), Some(stale));
        assert_eq!(bench.at(old), Some(bench.base.clone()));
        assert_eq!(bench.at(&lead_ref("bolt/x")), lead);

        let bare = LocalRefs::open(&bench.origin).unwrap();
        bare.delete_ref(new).unwrap();
        let before = a.pushes();
        assert_eq!(aside(&bench.base).unwrap(), Landed::Moved);
        assert_eq!(a.pushes(), before + 1, "one push");
        assert_eq!(bench.at(new), Some(bench.base.clone()));
        assert_eq!(bench.at(old), None);
        assert_eq!(bench.at(&lead_ref("bolt/x")), None);
        for (name, at) in [
            (old, None),
            ("refs/remotes/origin/bolt/x", None),
            (new, Some(&bench.base)),
            ("refs/remotes/origin/ended/bolt/x", Some(&bench.base)),
        ] {
            assert_eq!(a.local().read_ref(name).unwrap().as_ref(), at, "{name}");
        }
    })
}
