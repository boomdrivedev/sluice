//! `sluice refresh`: a remote's state now, asked of sluice host
//! (`sluice-host-alone-fetches-and-only-when-an-act-asks@8b34f363a28c`,
//! items 2 and 7).
//!
//! A refresh is an act. It asks each remote through the repository's one
//! fetcher of it ([`crate::profiles::fetches`]), so it joins the fetch in
//! flight or the one that began within the floor before it, and otherwise
//! makes a fetch; during a refusal's wait it makes none. Then it reads,
//! with no process, what that fetch brought: each remote's copy and its
//! age, as the overview gives them in `copies`, and, for a branch, the
//! branch's revision on the remote, which is the head of the branch as the
//! remote holds it now. A branch that its policy keeps in this host's own
//! refs is answered from them, with nothing fetched.
//!
//! What it says is its document under `--json`, whatever its exit, and
//! otherwise each remote's line as the overview says it, a branch's head
//! before it. Its exit is 0 where each remote asked answered and the
//! branch, where one is named, is there; 1 where the remote answered and
//! has no such branch; 2 for a remote the repository lacks; and 3 where a
//! remote's refusal stands, with the remote's words on standard error, or
//! where sluice itself failed.

use std::sync::Arc;

use anyhow::Result;
use sluice_seams::Branch as _;

use crate::host_process::protocol::Output;
use crate::profiles::branches::Branches;
use crate::profiles::fetches::{self, CopyAge};
use crate::profiles::pushed_refs::PushedRefs;
use crate::told::{self, Kind};

/// What a refresh is asked: the head of `branch`, or the copies where it
/// names none; of the remote `remote`, or, where it names none, of the
/// branch's remote or of each of the repository's remotes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Asked {
    pub branch: Option<String>,
    pub remote: Option<String>,
}

/// What a refresh found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refreshed {
    /// The remote asked is none of the repository's, whose remotes are
    /// `remotes`: nothing was fetched.
    NoRemote {
        remote: String,
        remotes: Vec<String>,
    },
    /// The copy of each remote asked, as the overview gives it.
    Copies(Vec<CopyAge>),
    /// The head of a branch.
    Head(Head),
}

/// The head of a branch, as the refresh's document gives it: its revision
/// on `remote` as the fetch it read left it, with when that fetch began and
/// ended and the remote's words while a refusal stands; or, with `remote`
/// `None`, its revision in this host's own refs, with nothing fetched.
/// `revision` is `None` where there is no such branch.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Head {
    pub branch: String,
    pub remote: Option<String>,
    pub revision: Option<String>,
    pub began: Option<String>,
    pub ended: Option<String>,
    pub refused: Option<String>,
}

/// The refresh `asked` of the repository `branches` binds. `--remote`
/// names a remote of the repository, or nothing is fetched. A branch is
/// read on that remote, or on the one [`Branches::remote`] routes it to;
/// one routed to no remote is read in this host's own refs, with nothing
/// fetched. With no branch, each remote asked is fetched, one after
/// another. A remote that refuses is answered with its copy as last
/// fetched and the fetcher's words, and nothing more is asked of it.
pub fn refresh(branches: &Branches, asked: &Asked) -> Result<Refreshed> {
    let remotes = branches.remotes()?;
    if let Some(remote) = &asked.remote {
        if !remotes.contains(remote) {
            return Ok(Refreshed::NoRemote {
                remote: remote.clone(),
                remotes,
            });
        }
    }
    let Some(branch) = &asked.branch else {
        let asking = match &asked.remote {
            Some(remote) => vec![remote.clone()],
            None => remotes,
        };
        let mut copies = Vec::new();
        for remote in &asking {
            copies.push(fetched(branches, remote)?.1);
        }
        return Ok(Refreshed::Copies(copies));
    };
    let remote = match &asked.remote {
        Some(remote) => Some(remote.clone()),
        None => branches.remote(branch)?,
    };
    let Some(remote) = remote else {
        return Ok(Refreshed::Head(Head {
            branch: branch.clone(),
            remote: None,
            revision: branches.local().read(branch)?.map(|r| r.to_string()),
            began: None,
            ended: None,
            refused: None,
        }));
    };
    let (pushed, copy) = fetched(branches, &remote)?;
    Ok(Refreshed::Head(Head {
        branch: branch.clone(),
        revision: pushed.held(branch)?.map(|r| r.to_string()),
        remote: Some(copy.remote),
        began: copy.began,
        ended: copy.ended,
        refused: copy.refused,
    }))
}

/// `remote` asked through its one fetcher, and its copy as that ask left
/// it. A refusal, the remote's or the fetch's own, is the copy's words,
/// which the fetcher keeps; a failure that leaves no words there is
/// sluice's own, and the error.
fn fetched(branches: &Branches, remote: &str) -> Result<(Arc<PushedRefs>, CopyAge)> {
    let pushed = branches.on_remote(remote)?;
    let asked = pushed.ask();
    let mut copies = fetches::copies(&branches.common_dir()?, &[remote.to_string()]);
    let copy = copies.pop().unwrap_or_default();
    match asked {
        Err(e) if copy.refused.is_none() => Err(e),
        _ => Ok((pushed, copy)),
    }
}

/// What the refresh that `ran` says, as `sluice refresh` prints it: what
/// it found, or sluice's own failure as every command says it, exit 3.
pub fn answered(ran: Result<Refreshed>, json: bool) -> Output {
    match ran {
        Ok(refreshed) => said(&refreshed, json),
        Err(e) => crate::host_process::reads::failed(&format!("{e:#}"), json),
    }
}

/// What `refreshed` says: its document or its text, the words of each
/// refusal that stands, and its exit.
fn said(refreshed: &Refreshed, json: bool) -> Output {
    let (stdout, refused, code) = match refreshed {
        Refreshed::NoRemote { remote, remotes } => {
            let text = match remotes.is_empty() {
                true => {
                    format!("refused: {remote} is no remote of this repository, which has none")
                }
                false => format!(
                    "refused: {remote} is no remote of this repository, whose remotes are {}",
                    remotes.join(", ")
                ),
            };
            let next = match remotes.is_empty() {
                true => Vec::new(),
                false => vec!["sluice refresh".to_string()],
            };
            let stdout = match json {
                true => line(&told::document(Kind::Refused, &text, &next)),
                false => format!("{text}\n"),
            };
            (stdout, Vec::new(), 2)
        }
        Refreshed::Copies(copies) => {
            let stdout = match json {
                true => line(&serde_json::json!({ "copies": copies })),
                false => copies
                    .iter()
                    .map(|c| format!("{}\n", copy_line(c)))
                    .collect(),
            };
            let refused: Vec<String> = copies.iter().filter_map(refusal).collect();
            let code = if refused.is_empty() { 0 } else { 3 };
            (stdout, refused, code)
        }
        Refreshed::Head(head) => {
            let stdout = match json {
                true => line(&serde_json::json!(head)),
                false => format!("{}\n", head_line(head)),
            };
            let refused: Vec<String> = head.copy().as_ref().and_then(refusal).into_iter().collect();
            let code = match (refused.is_empty(), &head.revision) {
                (false, _) => 3,
                (true, None) => 1,
                (true, Some(_)) => 0,
            };
            (stdout, refused, code)
        }
    };
    Output {
        stdout,
        stderr: refused,
        code,
        pass: None,
    }
}

impl Head {
    /// The copy of the remote it was read on, as the overview gives it;
    /// `None` for a branch this host keeps in its own refs.
    fn copy(&self) -> Option<CopyAge> {
        Some(CopyAge {
            remote: self.remote.clone()?,
            began: self.began.clone(),
            ended: self.ended.clone(),
            refused: self.refused.clone(),
        })
    }
}

/// A branch's head on one line: where it is and at which revision, or
/// that it is not there, before the line of the copy it was read from.
fn head_line(head: &Head) -> String {
    let short = |rev: &str| rev.chars().take(7).collect::<String>();
    let branch = &head.branch;
    let copy = head.copy().map(|c| copy_line(&c)).unwrap_or_default();
    match (&head.remote, &head.revision) {
        (Some(remote), Some(rev)) => format!("{branch} on {remote} at {} · {copy}", short(rev)),
        (Some(remote), None) => format!("{remote} has no branch {branch} · {copy}"),
        (None, Some(rev)) => format!(
            "{branch} is this host's own branch, at {}: nothing was fetched",
            short(rev)
        ),
        (None, None) => format!(
            "this host has no branch {branch}, and no copy of it names a remote: nothing was fetched"
        ),
    }
}

/// A copy's line, as the overview says it.
fn copy_line(copy: &CopyAge) -> String {
    crate::overview::copy_line(&serde_json::json!(copy))
}

/// The words of `copy`'s refusal, where one stands, as sluice says them on
/// standard error.
fn refusal(copy: &CopyAge) -> Option<String> {
    let words = copy.refused.as_ref()?;
    Some(format!(
        "sluice: the last fetch of {} was refused: {words}",
        copy.remote
    ))
}

/// `value` as one line of a document.
fn line(value: &serde_json::Value) -> String {
    format!("{}\n", crate::json::line(value))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profiles::pushed_refs::fake::World;
    use crate::scratch_repo::ScratchRepo;

    /// A policy whose `main` and bolts are on `origin`.
    const ORIGIN: &str =
        "[branches.main]\nremote = \"origin\"\n[branches.\"bolt/*\"]\nremote = \"origin\"\n";

    /// The binding a refresh in sluice host makes of `repo`: its branches
    /// alone, each remote reached through the world's way.
    fn bound(world: &World, repo: &ScratchRepo) -> Branches {
        Branches::open_as(
            repo.path(),
            None,
            Arc::new(crate::retry::Policy::command().recording()),
            world.programs(),
        )
        .unwrap()
        .through(world.remotes.clone())
    }

    /// The fetches made of `remote` through the world's way.
    fn fetches_of(world: &World, remote: &str) -> usize {
        world
            .remotes
            .calls()
            .iter()
            .filter(|l| l.first().map(String::as_str) == Some("fetch"))
            .filter(|l| l.iter().any(|w| w == remote))
            .count()
    }

    fn asked(branch: Option<&str>, remote: Option<&str>) -> Asked {
        Asked {
            branch: branch.map(str::to_string),
            remote: remote.map(str::to_string),
        }
    }

    /// Spec remote-refresh, "A refresh fetches each remote of the
    /// repository": with no remote named, each of the repository's remotes
    /// is fetched and its copy given; `--remote upstream` fetches
    /// `upstream` alone; and a remote the repository lacks is refused,
    /// naming its remotes, with nothing fetched.
    #[test]
    fn a_refresh_fetches_each_remote_or_the_one_named() {
        crate::in_kit(|kit, _| {
            let world = World::new(&kit, "refresh-remotes", &[(".config/sluice.toml", ORIGIN)]);
            let upstream = ScratchRepo::new(kit.state(), "refresh-remotes-upstream");
            let base = upstream.commit(&[], &[("README", "upstream\n")]);
            upstream.set_ref("refs/heads/main", &base);
            let repo = world.clone("host");
            repo.config(&format!(
                "[remote \"upstream\"]\n\turl = {}\n",
                upstream.path().display()
            ));
            let b = bound(&world, &repo);

            let one = refresh(&b, &asked(None, Some("upstream"))).unwrap();
            let Refreshed::Copies(copies) = one else {
                panic!("{one:?}");
            };
            assert_eq!(copies.len(), 1, "{copies:?}");
            assert_eq!(copies[0].remote, "upstream");
            assert!(copies[0].began.is_some() && copies[0].ended.is_some());
            assert_eq!(copies[0].refused, None);
            assert_eq!(fetches_of(&world, "upstream"), 1);
            assert_eq!(fetches_of(&world, "origin"), 0, "origin is not fetched");
            let local = b.local();
            assert_eq!(
                local.read_ref("refs/remotes/upstream/main").unwrap(),
                Some(base)
            );

            let calls = world.remotes.calls().len();
            let lacks = refresh(&b, &asked(None, Some("nowhere"))).unwrap();
            assert_eq!(
                lacks,
                Refreshed::NoRemote {
                    remote: "nowhere".into(),
                    remotes: vec!["origin".into(), "upstream".into()],
                }
            );
            assert_eq!(world.remotes.calls().len(), calls, "nothing is fetched");

            let each = refresh(&b, &asked(None, None)).unwrap();
            let Refreshed::Copies(copies) = each else {
                panic!("{each:?}");
            };
            let named: Vec<&str> = copies.iter().map(|c| c.remote.as_str()).collect();
            assert_eq!(named, ["origin", "upstream"]);
            assert!(copies.iter().all(|c| c.began.is_some()), "{copies:?}");
            assert_eq!(fetches_of(&world, "origin"), 1);
            assert_eq!(fetches_of(&world, "upstream"), 1, "within its floor");
        })
    }

    /// Spec remote-refresh, "A refresh of a branch gives its head as its
    /// remote holds it now": a branch another clone moved is answered at
    /// the remote's revision, with the fetch's times; a branch the remote
    /// lacks is answered with no revision; and in a repository with no
    /// policy on any branch, `--remote` names the remote it is read on.
    #[test]
    fn a_refresh_of_a_branch_gives_its_head_on_its_remote() {
        crate::in_kit(|kit, _| {
            let world = World::new(&kit, "refresh-head", &[(".config/sluice.toml", ORIGIN)]);
            let repo = world.clone("host");
            let r1 = world.on_origin("refs/heads/main").unwrap();
            let r2 = world.moved("main", &[("b.txt", "b\n")]);
            let b = bound(&world, &repo);
            assert_eq!(
                b.local().read_ref("refs/remotes/origin/main").unwrap(),
                Some(r1),
                "this host's copy is at R1"
            );
            let moved = refresh(&b, &asked(Some("main"), None)).unwrap();
            let Refreshed::Head(head) = moved else {
                panic!("{moved:?}");
            };
            assert_eq!(head.branch, "main");
            assert_eq!(head.remote.as_deref(), Some("origin"));
            assert_eq!(head.revision, Some(r2.to_string()));
            assert!(head.began.is_some() && head.ended.is_some(), "{head:?}");
            assert_eq!(head.refused, None);
            assert_eq!(fetches_of(&world, "origin"), 1);

            let gone = refresh(&b, &asked(Some("bolt/gone"), Some("origin"))).unwrap();
            let Refreshed::Head(gone) = gone else {
                panic!("{gone:?}");
            };
            assert_eq!(gone.remote.as_deref(), Some("origin"));
            assert_eq!(gone.revision, None);
            assert_eq!(gone.began, head.began, "the fetch within the floor");
            assert_eq!(fetches_of(&world, "origin"), 1);

            let plain = World::new(&kit, "refresh-no-queue", &[("README", "no sluice\n")]);
            let repo = plain.clone("host");
            let moved = plain.moved("main", &[("c.txt", "c\n")]);
            let b = bound(&plain, &repo);
            assert_eq!(b.remote("main").unwrap(), None, "no policy routes it");
            let read = refresh(&b, &asked(Some("main"), Some("origin"))).unwrap();
            let Refreshed::Head(head) = read else {
                panic!("{read:?}");
            };
            assert_eq!(head.remote.as_deref(), Some("origin"));
            assert_eq!(head.revision, Some(moved.to_string()));
            assert_eq!(fetches_of(&plain, "origin"), 1);
        })
    }

    /// Spec remote-refresh, "Refreshes within the floor share one fetch",
    /// and spec reader-tick, "sluice host asks a remote only for an act"
    /// (`a-host-fetches-only-for-an-act-even-under-load@19964faff924`):
    /// twenty refreshes of `main` and a submit's read of it, through a
    /// binding of its own, ask `origin` within one floor and make one
    /// fetch, each refresh answering that fetch's `began`; a refresh a
    /// floor later makes one more.
    #[test]
    fn refreshes_within_a_floor_make_one_fetch() {
        crate::in_kit(|kit, _| {
            let world = World::new(&kit, "refresh-burst", &[(".config/sluice.toml", ORIGIN)]);
            let repo = world.clone("host");
            let b = bound(&world, &repo);
            let submit = bound(&world, &repo);
            let clock = tokio::runtime::Handle::current();
            let mut began = std::collections::BTreeSet::new();
            for n in 0..20 {
                if n == 10 {
                    submit.read("main").unwrap();
                }
                let Refreshed::Head(head) = refresh(&b, &asked(Some("main"), None)).unwrap() else {
                    panic!("a head");
                };
                assert!(head.began.is_some(), "{head:?}");
                began.insert(head.began);
                clock.block_on(tokio::time::advance(fetches::FLOOR / 40));
            }
            assert_eq!(
                fetches_of(&world, "origin"),
                1,
                "twenty-one acts, one fetch"
            );
            assert_eq!(began.len(), 1, "each answers the one fetch's began");
            fetches::floor_passes();
            refresh(&b, &asked(Some("main"), None)).unwrap();
            assert_eq!(fetches_of(&world, "origin"), 2, "a floor later");
        })
    }

    /// Spec remote-refresh, "A refused remote gives the copy, its age and
    /// its words": once `origin` refuses, two refreshes of `main` within
    /// one floor each answer this host's `origin/main` as the answered
    /// fetch left it, that fetch's `began` and `ended`, and git's words;
    /// only the first calls `origin`, and a refresh of the copies in the
    /// refusal's wait calls it no more.
    #[test]
    fn a_refused_refresh_gives_the_copy_its_age_and_the_words() {
        crate::in_kit(|kit, _| {
            let world = World::new(&kit, "refresh-refused", &[(".config/sluice.toml", ORIGIN)]);
            let repo = world.clone("host");
            let r1 = world.on_origin("refs/heads/main").unwrap();
            let b = bound(&world, &repo);
            let Refreshed::Head(answered) = refresh(&b, &asked(Some("main"), None)).unwrap() else {
                panic!("a head");
            };
            assert_eq!(answered.refused, None);
            fetches::floor_passes();
            let aside = world.origin.path().with_extension("aside");
            std::fs::rename(world.origin.path(), &aside).unwrap();
            let before = world.remotes.calls().len();
            let first = refresh(&b, &asked(Some("main"), None));
            let calls = world.remotes.calls().len();
            assert!(calls > before, "the first refresh calls origin");
            let second = refresh(&b, &asked(Some("main"), None));
            let copies = refresh(&b, &asked(None, None));
            let after = world.remotes.calls().len();
            std::fs::rename(&aside, world.origin.path()).unwrap();
            assert_eq!(after, calls, "only the first refresh calls origin");
            for refused in [first.unwrap(), second.unwrap()] {
                let Refreshed::Head(head) = refused else {
                    panic!("{refused:?}");
                };
                assert_eq!(head.remote.as_deref(), Some("origin"));
                assert_eq!(
                    head.revision,
                    Some(r1.to_string()),
                    "the copy as last fetched"
                );
                assert_eq!(head.began, answered.began, "the answered fetch's");
                assert_eq!(head.ended, answered.ended);
                let words = head.refused.expect("the remote's words");
                assert!(
                    words.contains("does not appear to be a git repository"),
                    "{words}"
                );
            }
            let Refreshed::Copies(copies) = copies.unwrap() else {
                panic!("the copies");
            };
            assert_eq!(copies[0].began, answered.began);
            assert!(copies[0].refused.is_some(), "{copies:?}");
        })
    }

    /// Spec remote-refresh, "A branch kept in this host's own refs is
    /// answered with nothing fetched": `main`'s policy names no remote, so
    /// its head is this host's own `main`, and no remote is called.
    #[test]
    fn a_branch_this_host_keeps_is_answered_with_nothing_fetched() {
        crate::in_kit(|kit, _| {
            let world = World::new(
                &kit,
                "refresh-own",
                &[(".config/sluice.toml", "[branches.main]\n")],
            );
            let repo = world.clone("host");
            let main = world.on_origin("refs/heads/main").unwrap();
            let b = bound(&world, &repo);
            let own = refresh(&b, &asked(Some("main"), None)).unwrap();
            assert_eq!(
                own,
                Refreshed::Head(Head {
                    branch: "main".into(),
                    remote: None,
                    revision: Some(main.to_string()),
                    began: None,
                    ended: None,
                    refused: None,
                })
            );
            assert!(world.remotes.calls().is_empty(), "no remote is called");
        })
    }

    /// Spec remote-refresh, each requirement's text and exit: a branch on
    /// its remote, one the remote lacks, the host's own branch, a refusal
    /// that stands, the copies, a remote the repository lacks and sluice's
    /// own failure, each as its text, its document and its exit.
    #[test]
    fn a_refreshs_text_and_exit_say_what_it_found() {
        const R2: &str = "4f0c2a1d9e8b7c6a5f4e3d2c1b0a9f8e7d6c5b4a";
        const AT: &str = "2026-12-12T10:00:00Z";
        let fetched = |remote: &str, refused: Option<&str>| CopyAge {
            remote: remote.into(),
            began: Some(AT.into()),
            ended: Some("2026-12-12T10:00:02Z".into()),
            refused: refused.map(str::to_string),
        };
        let head = |remote: Option<&str>, revision: Option<&str>, refused: Option<&str>| {
            let copy = remote.map(|r| fetched(r, refused));
            Refreshed::Head(Head {
                branch: "main".into(),
                remote: remote.map(str::to_string),
                revision: revision.map(str::to_string),
                began: copy.as_ref().and_then(|c| c.began.clone()),
                ended: copy.as_ref().and_then(|c| c.ended.clone()),
                refused: refused.map(str::to_string),
            })
        };
        let text = |r: &Refreshed| said(r, false);
        let doc = |r: &Refreshed| -> serde_json::Value {
            serde_json::from_str(&said(r, true).stdout).unwrap()
        };

        let moved = head(Some("origin"), Some(R2), None);
        let out = text(&moved);
        assert_eq!(
            out.stdout,
            format!("main on origin at 4f0c2a1 · origin as fetched at {AT}\n")
        );
        assert_eq!((out.code, out.stderr.len()), (0, 0));
        assert_eq!(
            doc(&moved),
            serde_json::json!({
                "branch": "main", "remote": "origin", "revision": R2,
                "began": AT, "ended": "2026-12-12T10:00:02Z", "refused": null,
            })
        );

        let Refreshed::Head(mut gone) = head(Some("origin"), None, None) else {
            unreachable!()
        };
        gone.branch = "bolt/gone".into();
        let gone = Refreshed::Head(gone);
        let out = text(&gone);
        assert_eq!(
            out.stdout,
            format!("origin has no branch bolt/gone · origin as fetched at {AT}\n")
        );
        assert_eq!(out.code, 1);
        assert_eq!(doc(&gone)["revision"], serde_json::Value::Null);
        assert_eq!(said(&gone, true).code, 1, "whatever its exit");

        let own = head(None, Some(R2), None);
        let out = text(&own);
        assert_eq!(
            out.stdout,
            "main is this host's own branch, at 4f0c2a1: nothing was fetched\n"
        );
        assert_eq!(out.code, 0);
        let d = doc(&own);
        for field in ["remote", "began", "ended", "refused"] {
            assert_eq!(d[field], serde_json::Value::Null, "{field}: {d}");
        }

        let words = "fatal: unable to access 'https://github.com/o/r/'\nmore";
        let refused = head(Some("origin"), Some(R2), Some(words));
        let out = text(&refused);
        assert_eq!(
            out.stdout,
            format!(
                "main on origin at 4f0c2a1 · origin as fetched at {AT} · its last fetch was \
                 refused: fatal: unable to access 'https://github.com/o/r/'\n"
            )
        );
        assert_eq!(out.code, 3);
        assert_eq!(
            out.stderr,
            [format!(
                "sluice: the last fetch of origin was refused: {words}"
            )]
        );
        let out = said(&refused, true);
        assert_eq!(out.code, 3);
        let d: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
        assert_eq!(d["refused"], words, "the refresh's own document: {d}");
        assert_eq!(d["revision"], R2);

        let copies = Refreshed::Copies(vec![
            fetched("origin", None),
            CopyAge {
                remote: "upstream".into(),
                ..CopyAge::default()
            },
        ]);
        let out = text(&copies);
        assert_eq!(
            out.stdout,
            format!("origin as fetched at {AT}\nupstream never fetched on this host\n")
        );
        assert_eq!(out.code, 0);
        assert_eq!(
            doc(&copies),
            serde_json::json!({"copies": [
                {"remote": "origin", "began": AT, "ended": "2026-12-12T10:00:02Z", "refused": null},
                {"remote": "upstream", "began": null, "ended": null, "refused": null},
            ]})
        );
        let refused = Refreshed::Copies(vec![fetched("origin", Some("fatal: no"))]);
        let out = text(&refused);
        assert_eq!(out.code, 3);
        assert_eq!(
            out.stderr,
            ["sluice: the last fetch of origin was refused: fatal: no"]
        );

        let lacks = Refreshed::NoRemote {
            remote: "nowhere".into(),
            remotes: vec!["origin".into(), "upstream".into()],
        };
        let out = text(&lacks);
        assert_eq!(
            out.stdout,
            "refused: nowhere is no remote of this repository, whose remotes are origin, \
             upstream\n"
        );
        assert_eq!(out.code, 2);
        let d = doc(&lacks);
        assert_eq!(d["error"]["kind"], "refused", "{d}");
        assert_eq!(d["error"]["next"], serde_json::json!(["sluice refresh"]));

        let out = answered(Err(anyhow::anyhow!("opening the repository")), true);
        assert_eq!(out.code, 3);
        let d: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
        assert_eq!(d["error"]["kind"], "internal", "{d}");
        assert_eq!(out.stderr, ["sluice: opening the repository"]);
    }
}
