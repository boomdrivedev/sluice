//! sluice's identity on GitHub, the one the forge's rules let make, move or
//! remove a branch sluice lands on
//! (`only-sluices-identity-moves-a-branch-on-its-remote`): a GitHub App
//! whose key is on the host, or whose token the host's credential command
//! gives. A JWT signed with the key finds the app's installation on a
//! repository and buys an installation token for it, which only sluice's
//! own git calls are given. On a host attached to the cloud whose settings
//! name no `[forge]`, the app is the cloud's, which mints each repository's
//! token for the host ([`cloud`]).

pub mod actions;
mod acts;
pub mod app;
pub mod check;
pub mod client;
pub mod cloud;
#[cfg(test)]
pub mod fake;
pub mod kept;
pub mod keyless;
pub mod pulls;
pub mod readable;
pub mod render;
pub mod request_refs;
mod rest;
#[cfg(test)]
mod tests;
pub mod workflows;

pub use app::{App, Bearer, Call, Repo};
/// What the pull request driver asks of GitHub, and the pull requests,
/// reviews and checks it reads: a crate of its own, which the fake GitHub
/// of the tests takes too.
pub use sluice_forge as forge;
pub use sluice_forge::Forge;

use anyhow::Result;

use crate::identity::{Author, Credentials, Identity, Withheld};

/// The username git gives GitHub with an installation token.
const TOKEN_USER: &str = "x-access-token";

impl Identity for App {
    fn name(&self) -> String {
        match self.id() {
            app::CLOUD_APP => "the cloud's GitHub app".into(),
            id => format!("GitHub app {id}"),
        }
    }

    /// A remote on github.com, over HTTPS whatever its URL, since the
    /// app's token is no SSH key.
    fn url(&self, remote_url: &str) -> Option<String> {
        Repo::from_url(remote_url).map(|r| r.https())
    }

    fn credentials(&self, url: &str) -> Result<Credentials> {
        given(self, url, None)
    }

    /// A token in place of the refused one: one another call got since,
    /// or one bought afresh, since GitHub sometimes refuses one it has
    /// just given, and a token held since may have lost what it reached.
    fn renew(&self, url: &str, refused: &str) -> Result<Credentials> {
        given(self, url, Some(refused))
    }

    /// The app's bot, read for the repository `url` names and kept on the
    /// host ([`App::author`]).
    fn author(&self, url: &str) -> Result<Author> {
        let repo = Repo::from_url(url)
            .ok_or_else(|| anyhow::anyhow!("{url} is no repository on GitHub"))?;
        App::author(self, &repo)
    }

    fn may_write_workflows(&self, url: &str) -> Result<Option<bool>> {
        let repo = Repo::from_url(url)
            .ok_or_else(|| anyhow::anyhow!("{url} is no repository on GitHub"))?;
        App::may_write_workflows(self, &repo)
    }
}

/// Credentials for `url` with a token for its repository alone, or one in
/// place of the `refused` token. A token GitHub refused to give is
/// [`Withheld`] in its words, so a read that needed it is a read of the
/// remote refused.
fn given(app: &App, url: &str, refused: Option<&str>) -> Result<Credentials> {
    let repo =
        Repo::from_url(url).ok_or_else(|| anyhow::anyhow!("{url} is no repository on GitHub"))?;
    let token = app
        .issue(&repo, refused)
        .map_err(|e| match app::refused(&e) {
            Some(r) => Withheld {
                said: r.said.clone(),
                note: r.note.clone(),
            }
            .into(),
            None => e,
        })?;
    Ok(Credentials {
        username: TOKEN_USER.into(),
        password: token.secret,
        about: token.about,
    })
}
