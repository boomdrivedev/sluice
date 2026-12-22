//! `sluice previews` and a wait start no queue
//! (`a-read-of-sluice-changes-nothing`).
//!
//! `sluice host` answers a listing of previews as a change, since it frees
//! each preview whose checkout is gone, and takes a wait's steps. Each
//! one only reads, so neither starts the queue of a repository. A
//! repository has a queue on this host once a command that changes it
//! has noted it in the host's index
//! (`the-host-process-keeps-nothing-the-records-do-not-hold`), or while a
//! drive of the host registers it and the host's clone of it has sluice
//! ([`super::registered`]). Where the host serves the repository that a
//! listing or a wait names by neither, `sluice host` says that it has no queue here, and changes nothing: it
//! notes no repository, puts back no hook, binds no repository, makes no
//! record and takes no pass.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::protocol::{Answer, Output, Request, WaitAsk, WaitStep};
use super::reads::{failed, resolved};
use super::Hosting;

/// What a listing and a wait say of a repository that has no queue on
/// this host.
pub const NO_QUEUE: &str = "this repository has no queue on this host";

/// The answer to `request` where its repository has no queue on this host,
/// said so; `None` for a request of a repository that has one, and for
/// any request but a listing of previews and a wait's step.
pub(crate) async fn answer(hosting: &Arc<Hosting>, request: &Request) -> Option<Answer> {
    let folder = folder_of(request)?;
    // A folder in no repository is the request's own answer to say.
    let repository = resolved(hosting, folder).await.ok()?;
    let listed = hosting.index().list();
    let answer = unqueued(
        request,
        &repository,
        listed.as_deref().map_err(|e| format!("{e:#}")),
    )?;
    super::log(&format!(
        "sluice host: {}: {NO_QUEUE}, so it starts none for {}",
        repository.display(),
        serde_json::to_string(request).unwrap_or_default()
    ));
    Some(answer)
}

/// The folder a listing of previews or a wait's step names; `None` for
/// any other request.
fn folder_of(request: &Request) -> Option<&Path> {
    match request {
        Request::Previews { folder, .. } | Request::Wait { folder, .. } => Some(folder),
        _ => None,
    }
}

/// What `request` is answered where the host serves `listed`, its index's
/// repositories and its drives', or its index could not be read for the
/// words given: `None` where `repository` is among them, so it has a queue, and the request is answered as before.
fn unqueued(
    request: &Request,
    repository: &Path,
    listed: Result<&[PathBuf], String>,
) -> Option<Answer> {
    let json = match request {
        Request::Previews { json, .. } => *json,
        Request::Wait { wait, .. } => wait.json,
        _ => return None,
    };
    let output = match listed {
        Ok(listed) if listed.iter().any(|r| r == repository) => return None,
        Ok(_) => match request {
            Request::Wait { wait, .. } => nothing_to_wait_for(wait),
            _ => no_previews(json),
        },
        // An index it cannot read tells nothing of a queue: the request
        // starts none, and fails.
        Err(words) => failed(&format!("reading the host's index: {words}"), json),
    };
    Some(match request {
        Request::Wait { .. } => Answer::Waited(WaitStep::Ended(output)),
        _ => Answer::Output(output),
    })
}

/// A listing of previews of a repository with no queue: no previews, and
/// why; for a reader of JSON, the empty list, the words on standard
/// error. Its exit, 0.
fn no_previews(json: bool) -> Output {
    let words = format!("no previews: {NO_QUEUE}");
    let (stdout, stderr) = match json {
        true => ("[]\n".to_string(), vec![words]),
        false => (format!("{words}\n"), Vec::new()),
    };
    Output {
        stdout,
        stderr,
        code: 0,
        pass: None,
    }
}

/// A wait in a repository with no queue: nothing to wait for, said as a
/// wait says a submission it does not find, exit 1, naming the submit
/// that starts a queue where the wait names a branch.
fn nothing_to_wait_for(wait: &WaitAsk) -> Output {
    let text = format!("nothing to wait for: {NO_QUEUE}");
    let branch = wait
        .branch
        .clone()
        .or_else(|| {
            wait.target
                .parse::<u64>()
                .is_err()
                .then(|| wait.target.clone())
        })
        .filter(|b| !b.is_empty());
    let next: Vec<String> = branch
        .map(|b| format!("sluice submit {b}"))
        .into_iter()
        .collect();
    let mut stdout = Vec::new();
    let _ = crate::told::tell(
        &mut stdout,
        wait.json,
        crate::told::Kind::NotFound,
        &text,
        &next,
    );
    Output {
        stdout: String::from_utf8_lossy(&stdout).into_owned(),
        stderr: Vec::new(),
        code: crate::FAILED,
        pass: None,
    }
}

#[cfg(test)]
mod tests {
    use super::super::index::Index;
    use super::super::registered::tests as registered;
    use super::*;

    fn previews(json: bool) -> Request {
        Request::Previews {
            folder: "/w/feat".into(),
            caller: Default::default(),
            json,
        }
    }

    fn wait(target: &str, json: bool) -> Request {
        Request::Wait {
            folder: "/w/feat".into(),
            caller: Default::default(),
            wait: WaitAsk {
                target: target.into(),
                json,
                ..Default::default()
            },
        }
    }

    fn output(answer: Option<Answer>) -> Output {
        match answer {
            Some(Answer::Output(o)) | Some(Answer::Waited(WaitStep::Ended(o))) => o,
            other => panic!("not an output: {other:?}"),
        }
    }

    /// A listing of previews and a wait of a repository in no index of
    /// the host's say that it has no queue on this host: the listing lists
    /// nothing and exits 0, its reader of JSON getting the empty list; the
    /// wait ends as not found, exit 1, naming the submit that starts one
    /// where it names a branch. A repository the index lists is answered
    /// as before, and so are one the host serves for a drive that registers
    /// it, though the index does not list it, and any other request.
    #[test]
    fn a_listing_or_a_wait_of_a_repository_with_no_queue_says_so() {
        let repo = Path::new("/r/.git");
        let none: &[PathBuf] = &[];

        let listed = output(unqueued(&previews(false), repo, Ok(none)));
        assert_eq!(
            (listed.stdout.as_str(), listed.code),
            (
                "no previews: this repository has no queue on this host\n",
                0
            )
        );
        let json = output(unqueued(&previews(true), repo, Ok(none)));
        assert_eq!((json.stdout.as_str(), json.code), ("[]\n", 0));
        assert_eq!(
            json.stderr,
            ["no previews: this repository has no queue on this host"]
        );

        let unwaited = output(unqueued(&wait("main", false), repo, Ok(none)));
        assert_eq!(
            (unwaited.stdout.as_str(), unwaited.code),
            (
                "nothing to wait for: this repository has no queue on this host\n",
                crate::FAILED
            )
        );
        let doc = output(unqueued(&wait("main", true), repo, Ok(none)));
        let doc: serde_json::Value = serde_json::from_str(&doc.stdout).unwrap();
        assert_eq!(doc["error"]["kind"], "not_found", "{doc}");
        assert_eq!(
            doc["error"]["next"],
            serde_json::json!(["sluice submit main"])
        );
        let number = output(unqueued(&wait("26", true), repo, Ok(none)));
        let number: serde_json::Value = serde_json::from_str(&number.stdout).unwrap();
        assert_eq!(number["error"]["next"], serde_json::json!([]), "{number}");

        let queued = [repo.to_path_buf()];
        assert!(unqueued(&previews(true), repo, Ok(&queued)).is_none());
        assert!(unqueued(&wait("main", true), repo, Ok(&queued)).is_none());

        // One held by its registration alone, and one no drive registers.
        let (atlas, other, listed) = crate::in_kit(|kit, _| {
            let host = registered::Host::new(&kit, "no-queue");
            let atlas = host.clone_of("acme", "atlas", registered::POLICY);
            let other = host.clone_of("acme", "other", registered::POLICY);
            host.registers("acct-1", "[\"acme/atlas\"]");
            let dir = host.state.join("host");
            std::fs::create_dir_all(&dir).unwrap();
            let folder = super::super::folder::Folder::open(&dir).unwrap();
            let index = Index::held(Arc::new(folder), host.registered.clone());
            index.renew();
            assert!(Index::at(&dir).list().unwrap().is_empty());
            (atlas, other, index.list().unwrap())
        });
        for request in [previews(true), wait("main", true)] {
            assert!(unqueued(&request, &atlas, Ok(&listed)).is_none());
            let said = output(unqueued(&request, &other, Ok(&listed)));
            assert!(!said.stdout.is_empty(), "{said:?}");
        }
        let protect = Request::Protect {
            folder: "/w/feat".into(),
            caller: Default::default(),
            remove: false,
            json: false,
        };
        assert!(unqueued(&protect, repo, Ok(none)).is_none());
    }

    /// An index that cannot be read starts no queue: the listing and the
    /// wait fail, exit 3, saying why.
    #[test]
    fn an_index_that_cannot_be_read_starts_no_queue() {
        let repo = Path::new("/r/.git");
        let listed = output(unqueued(&previews(false), repo, Err("denied".into())));
        assert_eq!(listed.code, crate::INTERNAL);
        assert_eq!(listed.stderr, ["sluice: reading the host's index: denied"]);
        let waited = output(unqueued(&wait("main", false), repo, Err("denied".into())));
        assert_eq!(waited.code, crate::INTERNAL);
    }
}
