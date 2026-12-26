//! The bundle of a signed result, read again by the digest that the record
//! of the result names, as a landing verifies the result once more
//! (`a-run-counts-only-through-a-signer-the-gate-trusts`,
//! `a-pools-run-hands-over-through-the-drives-registry@002bfd75f72e`).

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use anyhow::{anyhow, Context, Result};
use sluice_core::policy::{Policy, POLICY_PATH};
use sluice_seams::Branch as _;

use super::registry::Wire;
use super::{Https, Login, Registry, Repository};
use crate::profiles::branch_git::Bundles;
use crate::profiles::branches::Branches;
use crate::profiles::github::{App, Repo};
use crate::profiles::pushed_refs::remote_url;
use crate::retry;

/// The user that an installation's token signs in to GitHub's registry as.
pub(crate) const INSTALLATION: &str = "x-access-token";

/// What gives the token that a repository's results are read with.
type Token = dyn Fn(&Repo) -> Result<String> + Send + Sync;

/// What reads a bundle of a branch by its digest from the registries that
/// the branch's own policy names for its pools on GitHub, at its revision
/// on its remote as the last ask fetched it: as `app`, or as nobody on a
/// host that has none. `common` is the clone's common folder. None for a
/// branch on no remote, whose results no forge signs.
pub fn bundles(common: &Path, branches: Branches, app: Option<Arc<App>>) -> Bundles {
    let common = common.to_path_buf();
    let retry = Arc::new(retry::Policy::round());
    let token = app.map(|app| Box::new(move |repo: &Repo| app.token(repo)) as Box<Token>);
    let wire: Arc<dyn Wire> = Arc::new(Https);
    Box::new(move |branch, digest| {
        let Some((repo, policy)) = policy_of(&common, &branches, branch)? else {
            return Ok(None);
        };
        read(&policy, &repo, token.as_deref(), &wire, &retry, digest)
            .with_context(|| format!("reading the signature of a result of {branch}"))
    })
}

/// The repository on GitHub that `branch` is in, and its policy there, read
/// whole; none where it is on no remote, or its revision holds no policy.
fn policy_of(common: &Path, branches: &Branches, branch: &str) -> Result<Option<(Repo, Policy)>> {
    let Some(remote) = branches.remote(branch)? else {
        return Ok(None);
    };
    let Some(at) = branches.on_remote(&remote)?.held(branch)? else {
        return Ok(None);
    };
    let Some(bytes) = branches.file_at(&at, POLICY_PATH)? else {
        return Ok(None);
    };
    let policy =
        Policy::read(&bytes).with_context(|| format!("{branch}'s policy on {remote} at {at}"))?;
    let url = remote_url(common, &remote)?;
    let repo = Repo::from_url(&url)
        .ok_or_else(|| anyhow!("{remote} ({url}) is no repository on GitHub"))?;
    Ok(Some((repo, policy)))
}

/// The bundle under `digest`, its SHA-256 as hexadecimal digits, from the
/// first registry of `policy`'s pools on GitHub that holds it; none where
/// each answers that it does not. One that could not be read is an error
/// where no other holds the bundle, so it is asked again.
fn read(
    policy: &Policy,
    repo: &Repo,
    token: Option<&Token>,
    wire: &Arc<dyn Wire>,
    retry: &Arc<retry::Policy>,
    digest: &str,
) -> Result<Option<Vec<u8>>> {
    let on_github = policy.pools.iter().filter(|p| p.kind.0 == "github");
    let hosts: BTreeSet<String> = on_github.map(|p| p.registry(None)).collect::<Result<_>>()?;
    let of = |host: &str| {
        let login = match token {
            Some(token) => Login::of_github(host, INSTALLATION, || token(repo))?,
            None => None,
        };
        let results = Repository::runs(host, &repo.owner, &repo.name)?;
        Registry::new(results, login, Box::new(wire.clone()), retry.clone())
            .bundle(&format!("sha256:{digest}"))
    };
    let mut unread = None;
    for host in &hosts {
        match of(host) {
            Ok(Some(bundle)) => return Ok(Some(bundle)),
            Ok(None) => {}
            Err(e) => {
                unread.get_or_insert(e);
            }
        }
    }
    unread.map_or(Ok(None), Err)
}

#[cfg(test)]
mod tests {
    use super::super::registry::{Answer, Ask};
    use super::*;
    use crate::retry::Failed;
    use crate::signing::sha256_hex;
    use crate::Locked as _;
    use std::sync::Mutex;
    use std::time::Duration;

    /// Registries that ask for no sign-in: `holder` holds the bundle, and
    /// every other answers `status`.
    struct Registries {
        holder: &'static str,
        bundle: Vec<u8>,
        status: u16,
        asked: Mutex<Vec<String>>,
    }

    impl Wire for Registries {
        fn call(&self, ask: &Ask<'_>, _: Duration) -> Result<Answer, Failed<anyhow::Error>> {
            self.asked.locked().push(ask.url.clone());
            let named = ask.url.ends_with(&sha256_hex(&self.bundle));
            let held = named && ask.url.starts_with(&format!("https://{}/", self.holder));
            Ok(match held {
                true => Answer {
                    status: 200,
                    body: self.bundle.clone(),
                    ..Answer::default()
                },
                false => Answer {
                    status: self.status,
                    ..Answer::default()
                },
            })
        }
    }

    /// A policy with a pool on GitHub for each of `registries`.
    fn policy(registries: &[&str]) -> Policy {
        let workflow = "github = { workflow = \".github/workflows/sluice.yml\" }\n";
        let mut text = format!(
            "[tests]\nrunner = \"fake\"\n\n[branches.main]\nremote = \"origin\"\n\
             trust = [\"forge\"]\n\n[signers.forge]\n{workflow}\
             \n[systems]\nlinux-x64 = {{ os = \"linux\", arch = \"x86_64\" }}\n"
        );
        for (i, host) in registries.iter().enumerate() {
            text.push_str(&format!(
                "\n[pools.p{i}]\n{workflow}signer = \"forge\"\nregistry = \"{host}\"\n\
                 runners = {{ linux-x64 = \"ubuntu-24.04\" }}\n"
            ));
        }
        Policy::parse(&text).unwrap()
    }

    /// A landing reads a bundle by its digest from the registry of the
    /// branch's pools that holds it. Where none holds it there is none, and
    /// where one could not be read that is an error, never an absence.
    #[test]
    fn a_bundle_is_read_by_its_digest_from_the_policys_registries() {
        let bundle = b"signed".to_vec();
        let repo = Repo::from_url("https://github.com/o/r.git").unwrap();
        let retry = Arc::new(retry::Policy::command().recording());
        let ask = |hosts: &[&str], holder: &'static str, status: u16, digest: &str| {
            let there = Arc::new(Registries {
                holder,
                bundle: bundle.clone(),
                status,
                asked: Mutex::default(),
            });
            let wire: Arc<dyn Wire> = there.clone();
            let found = read(&policy(hosts), &repo, None, &wire, &retry, digest);
            let asked = there.asked.locked().clone();
            (found, asked)
        };
        let digest = sha256_hex(&bundle);
        let both = ["a.example", "b.example"];

        let (found, asked) = ask(&both, "b.example", 404, &digest);
        assert_eq!(found.unwrap(), Some(bundle.clone()));
        assert!(asked[0].starts_with("https://a.example/v2/o/r/runs/blobs/sha256:"));

        let (found, _) = ask(&both, "c.example", 404, &digest);
        assert_eq!(found.unwrap(), None);

        // A registry that refuses is passed over where another holds it.
        let (found, _) = ask(&both, "b.example", 403, &digest);
        assert_eq!(found.unwrap(), Some(bundle.clone()));
        let (found, _) = ask(&both, "c.example", 403, &digest);
        assert!(found.is_err());

        let (found, asked) = ask(&both, "a.example", 404, "../manifests/1");
        assert!(found.is_err());
        assert!(
            asked.is_empty(),
            "only a digest goes into an address: {asked:?}"
        );
    }
}
