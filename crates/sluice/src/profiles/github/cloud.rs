//! A repository's token on a host attached to the cloud whose settings
//! name no `[forge]`: the cloud mints it from its own app for that
//! repository alone, asked by a request that the host's key signs
//! (`a-repositorys-forge-tokens-come-from-the-control-plane-of-its-account`).
//! sluice asks the cloud itself, through weir-attach, which writes and
//! signs the request
//! (`a-hosts-statement-for-each-call-and-the-sockets-upgrade-comes-from-weir-attach`);
//! no other tool of the host gives sluice a token.
//!
//! The ask goes through the `host.toml` of flume's accounts folder whose
//! drive holds the repository
//! (`a-hosts-attachment-lies-in-flumes-configuration-folder`): the first,
//! in the order of the accounts' ids, whose `registered_repositories`
//! names it for a drive the file names, else the first whose drive's
//! repositories the cloud has not sent, which the cloud judges
//! ([`Accounts::holding`]). That file names the cloud, and the key the
//! host's credential store keeps for it signs the ask. The host holds no
//! key and no id of the app.
//!
//! The token is the app's [`super::App`] to hold, in this process's memory
//! alone, until five minutes before its end
//! (`the-host-process-keeps-a-repositorys-token-until-five-minutes-before-its-end`).
//! Nothing here is written anywhere. A repository no drive of the
//! attachments holds, and the cloud's refusal, are each a standing refusal
//! of the repository's credentials, [`Withheld`], naming the repository, in
//! sluice's, weir's or the cloud's words. A cloud weir could not reach,
//! after the tries of weir's own policy, fails the call, and a later call
//! asks again.

use anyhow::{anyhow, Context, Result};
use chrono::{DateTime, Utc};
use sluice_store::drive::Accounts;
use weir_attach::CallError;

use super::Repo;
use crate::identity::Withheld;

/// The cloud of the host's attachments, which mints each repository's
/// token: flume's accounts folder, the store of each attachment's key, and
/// the words of the host's calls.
#[derive(Clone)]
pub struct Cloud {
    accounts: Accounts,
}

/// A token the cloud gave for one repository, its end, and what it is.
pub(super) struct Given {
    pub secret: String,
    pub ends: DateTime<Utc>,
    /// The repository, the cloud, the `host.toml` it was asked through and
    /// the host; never the secret.
    pub about: String,
}

impl Cloud {
    /// The cloud of the attachments `accounts` holds.
    pub fn new(accounts: Accounts) -> Cloud {
        Cloud { accounts }
    }

    /// Whether `accounts` attaches the host: a `host.toml` of its folder
    /// that reads names a drive, as sluice host serves that drive's store.
    pub fn attaches(accounts: &Accounts) -> bool {
        accounts
            .attachments()
            .is_ok_and(|(read, _)| read.iter().any(|(_, a)| !a.drives.is_empty()))
    }

    /// A token for `repo` alone, asked of the cloud now, signed at `now`,
    /// through the `host.toml` whose drive holds it.
    pub(super) fn token(&self, repo: &Repo, now: DateTime<Utc>) -> Result<Given> {
        let repository = repo.to_string();
        let (holding, unread) = self.accounts.holding(&repository)?;
        let Some(holding) = holding else {
            let mut said = format!(
                "no drive of this host's attachments in {} registers {repo}, so the cloud is \
                 asked for no token of it",
                self.accounts.folder.display()
            );
            for refused in unread {
                said.push_str(&format!("; {refused}"));
            }
            return Err(Withheld {
                said,
                note: Some(format!(
                    "register {repo} to a drive on its account's page, and the host gets its \
                     token from the cloud"
                )),
            }
            .into());
        };
        let host_toml = holding.host_toml.display().to_string();
        let at = time::OffsetDateTime::from_unix_timestamp(now.timestamp())
            .map_err(|e| anyhow!("the time {now} names no time of the cloud's: {e}"))?;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .context("making a runtime for the cloud's forge token call")?;
        let asked = runtime.block_on(weir_attach::forge_token(
            &self.accounts.words,
            &holding.host_toml,
            self.accounts.keys.as_ref(),
            &repository,
            at,
            &weir_bounded::Halt::default(),
        ));
        drop(runtime);
        let given = asked.map_err(|e| {
            let said = format!("asking the cloud for {repo}'s token through {host_toml}: {e}");
            match standing(&e) {
                true => Withheld { said, note: None }.into(),
                false => anyhow!(said),
            }
        })?;
        let ends = DateTime::from_timestamp(given.ends().unix_timestamp(), 0)
            .ok_or_else(|| anyhow!("the cloud gave a token for {repo} whose end is no time"))?;
        Ok(Given {
            secret: given.token().to_owned(),
            ends,
            about: format!(
                "the cloud's token for {repo}, asked of {} through {host_toml} as host {}",
                holding.attachment.cloud_origin.as_str(),
                holding.attachment.host_id
            ),
        })
    }
}

/// Whether `e` stands until something on the host or in the cloud
/// changes: a refusal, a `host.toml` or a key that does not read, or no
/// attachment; not a cloud weir could not reach or that could not answer,
/// which weir tried again already, nor an answer it does not read.
fn standing(e: &CallError) -> bool {
    match e {
        CallError::NotAttached(_) | CallError::Attachment(_) | CallError::Key(_) => true,
        CallError::Failed { failure, .. } => {
            matches!(failure, weir_attach::Failure::Refused { .. })
        }
        CallError::Given(_) => false,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::collections::BTreeMap;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Mutex};

    use chrono::{DateTime, TimeDelta, Utc};
    use serde_json::{json, Value};
    use sluice_store::drive::{host_calls, Accounts, KeyRead, HOST_TOML};
    use weir_attach::{HostKey, KeyError, KeyName, KeyStore};
    use weir_bounded::Halt;

    use super::*;
    use crate::identity::withheld;
    use crate::profiles::github::fake::api::{json as answer, Api};
    use crate::profiles::github::fake::Answering as _;
    use crate::profiles::github::App;
    use crate::retry::Policy;

    /// A store of hosts' keys in memory, so no test reads the host's
    /// credential store.
    #[derive(Default)]
    pub(crate) struct MemoryKeys(Mutex<BTreeMap<String, HostKey>>);

    impl KeyStore for MemoryKeys {
        fn keep(&self, name: &KeyName, key: &HostKey) -> Result<(), KeyError> {
            self.0
                .lock()
                .unwrap()
                .insert(name.account().to_string(), key.clone());
            Ok(())
        }

        fn read<'a>(&'a self, name: &'a KeyName, _: &'a Halt) -> KeyRead<'a> {
            let key = self.0.lock().unwrap().get(name.account()).cloned();
            Box::pin(async move { Ok(key) })
        }
    }

    /// One ask the stand-in took: the repository it named, the scheme of
    /// its `Authorization`, and the key its statement names, base64url, as
    /// the header carries it after the scheme.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub(crate) struct Asked {
        pub repository: String,
        pub scheme: String,
        pub key: String,
    }

    /// What the stand-in refuses every ask with, where it does: the status,
    /// the check and the words.
    type Refusal = (u16, &'static str, String);

    /// The cloud's stand-in over HTTP on a port of this machine, answering
    /// `POST /host/v3/forge-token` as the cloud does: a token for a
    /// repository it mints for, ending when it was told; a refusal in the
    /// cloud's words otherwise.
    pub(crate) struct StandIn {
        pub origin: String,
        asked: Arc<Mutex<Vec<Asked>>>,
        refusal: Arc<Mutex<Option<Refusal>>>,
        mints: Arc<Mutex<BTreeMap<String, usize>>>,
        ends: Arc<Mutex<DateTime<Utc>>>,
    }

    /// The token the stand-in mints for `repository` the `n`th time.
    pub(crate) fn minted(repository: &str, n: usize) -> String {
        format!("ghs_cloud{n}{}", repository.replace('/', "X"))
    }

    impl StandIn {
        /// The stand-in, minting for each of `minting` and refusing every
        /// other repository as one no drive registers, each token ending at
        /// `ends`.
        pub(crate) fn start(minting: &[&str], ends: DateTime<Utc>) -> StandIn {
            let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
            let origin = format!("http://{}", listener.local_addr().unwrap());
            let asked = Arc::new(Mutex::new(Vec::new()));
            let refusal: Arc<Mutex<Option<Refusal>>> = Arc::default();
            let mints = Arc::new(Mutex::new(BTreeMap::new()));
            let ends = Arc::new(Mutex::new(ends));
            let minting: Vec<String> = minting.iter().map(|r| r.to_string()).collect();
            let (kept, refusing, count) = (asked.clone(), refusal.clone(), mints.clone());
            let ending = ends.clone();
            std::thread::spawn(move || {
                for stream in listener.incoming() {
                    let Ok(mut stream) = stream else { continue };
                    let Some((path, auth, body)) = read(&mut BufReader::new(&stream)) else {
                        continue;
                    };
                    let body: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
                    let repository = body["repository"].as_str().unwrap_or_default().to_owned();
                    let (scheme, rest) = auth.split_once(' ').unwrap_or_default();
                    kept.lock().unwrap().push(Asked {
                        repository: repository.clone(),
                        scheme: scheme.to_owned(),
                        key: rest.split('.').next().unwrap_or_default().to_owned(),
                    });
                    let refused = refusing.lock().unwrap().clone();
                    let (status, answer) = match refused {
                        _ if path != "/host/v3/forge-token" => {
                            (404, json!({ "refused": "body", "words": "no such call" }))
                        }
                        Some((status, refused, words)) => {
                            (status, json!({ "refused": refused, "words": words }))
                        }
                        None if minting.contains(&repository) => {
                            let mut count = count.lock().unwrap();
                            let n = count.entry(repository.clone()).or_insert(0);
                            *n += 1;
                            (
                                200,
                                json!({
                                    "repository": repository,
                                    "token": minted(&repository, *n),
                                    "expires_at": ending.lock().unwrap().to_rfc3339(),
                                }),
                            )
                        }
                        None => (
                            403,
                            json!({
                                "refused": "unregistered",
                                "words": format!(
                                    "no drive of this host's account registers {repository}; \
                                     register it to a drive to give its hosts a token"
                                ),
                            }),
                        ),
                    };
                    let text = answer.to_string();
                    let _ = write!(
                        stream,
                        "HTTP/1.1 {status} X\r\nConnection: close\r\nContent-Type: \
                         application/json\r\nContent-Length: {}\r\n\r\n{text}",
                        text.len()
                    );
                }
            });
            StandIn {
                origin,
                asked,
                refusal,
                mints,
                ends,
            }
        }

        /// Each token it mints from now ends at `ends`.
        pub(crate) fn ending(&self, ends: DateTime<Utc>) {
            *self.ends.lock().unwrap() = ends;
        }

        /// Each ask it took, in order.
        pub(crate) fn asked(&self) -> Vec<Asked> {
            self.asked.lock().unwrap().clone()
        }

        /// It refuses every ask from now with `status`, the check
        /// `refused` and `words`, as the cloud refuses a host it removed.
        pub(crate) fn refuse(&self, status: u16, refused: &'static str, words: &str) {
            *self.refusal.lock().unwrap() = Some((status, refused, words.to_owned()));
        }

        /// How many tokens it minted for `repository`.
        pub(crate) fn mints(&self, repository: &str) -> usize {
            self.mints
                .lock()
                .unwrap()
                .get(repository)
                .copied()
                .unwrap_or(0)
        }
    }

    /// The path, the `Authorization` and the body of one request read from
    /// `r`.
    fn read(r: &mut impl BufRead) -> Option<(String, String, String)> {
        let mut line = String::new();
        r.read_line(&mut line).ok()?;
        let path = line.split_whitespace().nth(1)?.to_owned();
        let (mut auth, mut len) = (String::new(), 0);
        loop {
            let mut h = String::new();
            r.read_line(&mut h).ok()?;
            let h = h.trim_end();
            if h.is_empty() {
                break;
            }
            let (k, v) = h.split_once(':')?;
            match k.trim().to_ascii_lowercase().as_str() {
                "authorization" => auth = v.trim().to_owned(),
                "content-length" => len = v.trim().parse().ok()?,
                _ => {}
            }
        }
        let mut body = vec![0; len];
        r.read_exact(&mut body).ok()?;
        Some((path, auth, String::from_utf8_lossy(&body).into()))
    }

    /// Account `account`'s `host.toml` in `accounts`, attaching the host
    /// to the cloud at `origin` with a key kept in `keys`, naming each of
    /// `drives`, with `registered` written after weir's keys as flume host
    /// writes its table: its path, and the key as the stand-in names it.
    pub(crate) fn attach(
        accounts: &Path,
        account: &str,
        origin: &str,
        keys: &MemoryKeys,
        drives: &[&str],
        registered: &str,
    ) -> (PathBuf, String) {
        let folder = accounts.join(account);
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join(HOST_TOML);
        let key = HostKey::make().unwrap();
        keys.keep(&KeyName::of(&path).unwrap(), &key).unwrap();
        let attachment = weir_attach::Attachment {
            host_id: key.id(),
            account_id: account.into(),
            cloud_origin: weir_attach::Origin::of_address(origin).unwrap(),
            drives: drives
                .iter()
                .map(|id| weir_attach::Drive {
                    id: id.to_string(),
                    name: None,
                    stores: vec![sluice_store::drive::STORE.into()],
                })
                .collect(),
            tools: Default::default(),
        };
        weir_attach::write_attachment(&path, &attachment).unwrap();
        let mut file = std::fs::OpenOptions::new()
            .append(true)
            .open(&path)
            .unwrap();
        file.write_all(registered.as_bytes()).unwrap();
        use base64::Engine as _;
        let named = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(key.public());
        (path, named)
    }

    /// The accounts folder `folder`, its keys `keys`, with the host
    /// calls' words.
    pub(crate) fn accounts(folder: &Path, keys: Arc<MemoryKeys>) -> Accounts {
        Accounts {
            folder: folder.to_path_buf(),
            keys,
            words: host_calls(),
        }
    }

    fn o_r() -> Repo {
        Repo {
            owner: "o".into(),
            name: "r".into(),
        }
    }

    /// GitHub's fake for the cloud's app: its bot, `sluice[bot]`, is the
    /// viewer of each token the stand-in mints, and the app of that slug
    /// is app 4242.
    fn github() -> Api {
        Api::start(|r| match (r.method.as_str(), r.path.as_str()) {
            ("POST", "/graphql") => answer(
                200,
                json!({ "data": { "viewer": { "login": "sluice[bot]" } } }),
            ),
            ("GET", "/users/sluice%5Bbot%5D") => {
                answer(200, json!({ "login": "sluice[bot]", "id": 900042 }))
            }
            ("GET", "/apps/sluice") => answer(200, json!({ "id": 4242, "slug": "sluice" })),
            _ => answer(404, json!({ "message": "Not Found" })),
        })
    }

    /// A host attached to the cloud asks it for `o/r`'s token, through the
    /// `host.toml` whose drive registers `o/r`, signed by that file's key
    /// in the host calls' scheme, and holds it until five minutes before
    /// its end, asking nothing more meanwhile. A commit it pushes names the
    /// app's bot, read with that token, and the app's id is read once with
    /// it.
    #[test]
    fn an_attached_host_asks_the_cloud_for_a_repositorys_token_and_holds_it() {
        crate::in_kit(|kit, _| {
            let now = crate::kit_clock(&kit);
            let cloud = StandIn::start(&["o/r"], now() + TimeDelta::hours(1));
            let folder = kit.state().join("accounts-asks");
            let keys = Arc::new(MemoryKeys::default());
            attach(
                &folder,
                "acct-1",
                &cloud.origin,
                &keys,
                &["d0"],
                "\n[registered_repositories]\nd0 = [\"o/other\"]\n",
            );
            let (_, signer) = attach(
                &folder,
                "acct-2",
                &cloud.origin,
                &keys,
                &["d1"],
                "\n[registered_repositories]\nd1 = [\"O/R\"]\n",
            );
            let gh = github();
            let clock = Arc::new(Mutex::new(TimeDelta::zero()));
            let moved = clock.clone();
            let app = App::cloud(
                Cloud::new(accounts(&folder, keys)),
                gh.url(),
                Box::new(move || now() + *moved.lock().unwrap()),
                Arc::new(Policy::command().recording()),
            )
            .answered_by(gh.answerer());
            let token = app.token(&o_r()).unwrap();
            assert_eq!(token, minted("o/r", 1));
            assert_eq!(
                cloud.asked(),
                [Asked {
                    repository: "o/r".into(),
                    scheme: "BoomdriveHost".into(),
                    key: signer,
                }],
                "asked once, through acct-2's host.toml, by its key"
            );
            *clock.lock().unwrap() = TimeDelta::minutes(54);
            assert_eq!(app.token(&o_r()).unwrap(), minted("o/r", 1));
            assert_eq!(
                cloud.asked().len(),
                1,
                "held while it lasts five minutes more"
            );
            *clock.lock().unwrap() = TimeDelta::minutes(56);
            cloud.ending(now() + TimeDelta::minutes(116));
            assert_eq!(app.token(&o_r()).unwrap(), minted("o/r", 2));
            assert_eq!(
                cloud.mints("o/r"),
                2,
                "asked again within five minutes of its end"
            );

            let author = app.author(&o_r()).unwrap();
            assert_eq!(author.name, "sluice[bot]");
            assert_eq!(author.email, "900042+sluice[bot]@users.noreply.github.com");
            assert_eq!(app.github_id(&o_r()).unwrap(), 4242);
            assert_eq!(app.github_id(&o_r()).unwrap(), 4242);
            let auths: Vec<String> = gh
                .requests()
                .iter()
                .filter(|r| r.path == "/graphql")
                .filter_map(|r| r.header("Authorization").map(str::to_owned))
                .collect();
            assert!(!auths.is_empty());
            assert!(
                auths.iter().all(|a| a.ends_with(&minted("o/r", 2))),
                "{auths:?}"
            );
            let apps = gh
                .requests()
                .iter()
                .filter(|r| r.path == "/apps/sluice")
                .count();
            assert_eq!(apps, 1, "the app's id read once");
            let issued = app.issue(&o_r(), None).unwrap();
            assert!(
                issued.about.contains("the cloud's token for o/r"),
                "{}",
                issued.about
            );
            assert!(!issued.about.contains(&issued.secret), "{}", issued.about);
        })
    }

    /// A drive whose repositories the cloud has not sent asks the cloud
    /// through its file, which judges the ask; an earlier name in the
    /// table of each name names the repository too.
    #[test]
    fn a_drive_whose_repositories_were_not_sent_asks_the_cloud() {
        crate::in_kit(|kit, _| {
            let now = crate::kit_clock(&kit);
            let cloud = StandIn::start(&["o/r", "o/moved"], now() + TimeDelta::hours(1));
            let folder = kit.state().join("accounts-unsent");
            let keys = Arc::new(MemoryKeys::default());
            let (_, unsent) = attach(&folder, "acct-1", &cloud.origin, &keys, &["d0"], "");
            let (_, moved) = attach(
                &folder,
                "acct-2",
                &cloud.origin,
                &keys,
                &["d1"],
                "\n[registered_repositories.d1]\n\"o/new\" = { id = 7, was = [\"o/moved\"] }\n",
            );
            let accounts = accounts(&folder, keys);
            let (holding, _) = accounts.holding("o/moved").unwrap();
            assert!(holding
                .as_ref()
                .is_some_and(|h| h.registers && h.drive == "d1"));
            let cloud_of = Cloud::new(accounts);
            cloud_of.token(&o_r(), now()).unwrap();
            let earlier = Repo {
                owner: "o".into(),
                name: "moved".into(),
            };
            cloud_of.token(&earlier, now()).unwrap();
            let keys: Vec<String> = cloud.asked().into_iter().map(|a| a.key).collect();
            assert_eq!(keys, [unsent, moved]);
        })
    }

    /// A repository no drive of the attachments holds is refused in
    /// sluice's words naming it and the folder, and the cloud is asked
    /// nothing; the cloud's refusal of a host it removed is refused in its
    /// words naming the repository; each is a standing refusal of the
    /// repository's credentials.
    #[test]
    fn a_repository_no_drive_holds_and_a_removed_host_are_refused_naming_it() {
        crate::in_kit(|kit, _| {
            let now = crate::kit_clock(&kit);
            let cloud = StandIn::start(&["o/r"], now() + TimeDelta::hours(1));
            let folder = kit.state().join("accounts-refused");
            let keys = Arc::new(MemoryKeys::default());
            attach(
                &folder,
                "acct-1",
                &cloud.origin,
                &keys,
                &["d0"],
                "\n[registered_repositories]\nd0 = [\"o/r\"]\n",
            );
            let app = App::cloud(
                Cloud::new(accounts(&folder, keys)),
                "http://api.github.fake",
                Box::new(now),
                Arc::new(Policy::command().recording()),
            );
            let elsewhere = Repo {
                owner: "o".into(),
                name: "elsewhere".into(),
            };
            let e = app.token(&elsewhere).unwrap_err();
            let words = format!("{e:#}");
            assert!(
                words.contains(&format!(
                    "no drive of this host's attachments in {} registers o/elsewhere",
                    folder.display()
                )),
                "{words}"
            );
            assert!(withheld(&e).is_some(), "{words}");
            assert!(cloud.asked().is_empty(), "the cloud is asked nothing");

            let removed = "this host was removed from its account; attach it again with a new \
                           code from the account's page";
            cloud.refuse(401, "removed", removed);
            let e = app.token(&o_r()).unwrap_err();
            let words = format!("{e:#}");
            assert!(
                words.contains("asking the cloud for o/r's token through"),
                "{words}"
            );
            assert!(words.contains("`removed`"), "{words}");
            assert!(words.contains(removed), "{words}");
            assert!(withheld(&e).is_some(), "{words}");
        })
    }
}
