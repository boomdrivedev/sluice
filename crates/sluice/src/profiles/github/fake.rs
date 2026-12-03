//! The fake GitHub of the units, `sluice_forge_fake`'s, each call an
//! [`App`] makes given to it in the test's own process with no connection
//! ([`App::answered_by`]), so a test of what sluice does with GitHub's
//! answers starts no server and binds no socket; and what the forge's
//! units share.
//!
//! [`App`]: crate::profiles::github::App
//! [`App::answered_by`]: crate::profiles::github::App::answered_by

pub use sluice_forge_fake::*;

use std::sync::Arc;

use crate::profiles::github::client::{Answered, Answerer};

/// GitHub's API in this process: `sluice_forge_fake`'s, each call given
/// to it as [`Answering::answerer`] gives it.
pub mod api {
    pub use super::Answering;
    pub use sluice_forge_fake::api::*;

    /// What the forge's units share: the app's key, a fake GitHub holding one
    /// open pull request in a folder under the kit's state folder, the
    /// folder standing for the host's state, the kit's clock, and the retry
    /// policies they call under.
    pub(crate) mod testing {
        use crate::Locked as _;
        use std::path::PathBuf;
        use std::sync::Arc;
        use std::sync::Mutex;
        use std::time::Duration;

        use chrono::{DateTime, Utc};

        use super::{Answering, GitHub};
        use crate::profiles::github::kept::Kept;
        use crate::profiles::github::App;
        use crate::retry::Policy;

        /// The app's private key, which the fake takes any JWT of.
        pub const KEY: &[u8] = include_bytes!("../../../tests/profiles/forge/test-key.pem");

        /// A fake GitHub holding one open pull request from `unit/a` at
        /// `aaa`, its file in a folder of its own under the kit's state
        /// folder, the folder that stands for the host's state, and the
        /// kit's clock, which the app reads.
        pub struct OnGitHub {
            pub gh: GitHub,
            /// The open pull request's number.
            pub n: u64,
            pub state: PathBuf,
            now: Arc<dyn Fn() -> DateTime<Utc> + Send + Sync>,
        }

        impl OnGitHub {
            pub fn new(kit: &weir_resident::kit::Kit) -> OnGitHub {
                static MADE: std::sync::atomic::AtomicUsize =
                    std::sync::atomic::AtomicUsize::new(0);
                let made = MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let dir = kit.state().join(format!("github-{made}"));
                std::fs::create_dir_all(&dir).unwrap();
                let gh = GitHub::start(&dir.join("github.json"));
                let n = gh
                    .forge
                    .open_by("ann", "main", "unit/a", "aaa", false, None)
                    .unwrap();
                let state = kit.state().join(format!("host-{made}"));
                std::fs::create_dir_all(&state).unwrap();
                OnGitHub {
                    gh,
                    n,
                    state,
                    now: Arc::new(crate::kit_clock(kit)),
                }
            }

            /// The app on the fake under `policy`, keeping nothing on the
            /// host, reading the kit's clock.
            pub fn app(&self, policy: Arc<Policy>) -> App {
                let now = self.now.clone();
                App::new(
                    super::APP,
                    KEY,
                    self.gh.url(),
                    Box::new(move || now()),
                    policy,
                )
                .unwrap()
                .answered_by(self.gh.answerer())
            }

            /// The app on the fake under `policy`, keeping its answers and
            /// pauses in the host's state, as each process on one host does.
            pub fn kept(&self, policy: Arc<Policy>) -> App {
                self.app(policy).keeping(Kept::new(&self.state))
            }
        }

        /// A command's retry policy, its pauses skipped.
        pub fn skipping() -> Arc<Policy> {
            Arc::new(Policy::command().recording())
        }

        /// `policy`, each pause kept and skipped, its clock the kit's, moved
        /// on by each.
        pub fn pausing_as(policy: Policy) -> (Arc<Policy>, Arc<Mutex<Vec<Duration>>>) {
            let pauses = Arc::new(Mutex::new(Vec::new()));
            let clock = Arc::new(Mutex::new(crate::kit_instant()));
            let (kept, moved) = (pauses.clone(), clock.clone());
            let policy = policy.pausing(
                move |d| {
                    kept.locked().push(d);
                    *moved.locked() += d;
                    true
                },
                move || *clock.locked(),
            );
            (Arc::new(policy), pauses)
        }
    }
}

/// A fake that answers each call an app makes in this process.
pub trait Answering {
    /// The answerer an app's calls are given to ([`App::answered_by`]).
    ///
    /// [`App::answered_by`]: crate::profiles::github::App::answered_by
    fn answerer(&self) -> Answerer;
}

impl Answering for api::Api {
    fn answerer(&self) -> Answerer {
        let api = self.clone();
        Arc::new(move |req| {
            let (status, headers, body) = api.answer(&request(&req));
            match status {
                api::CUT => Answered::Cut,
                api::UNCONNECTED => Answered::Unconnected,
                _ => {
                    let mut answer = http::Response::builder().status(status);
                    for (k, v) in headers {
                        answer = answer.header(k, v);
                    }
                    Answered::Answer(answer.body(body).expect("an answer the fake can give"))
                }
            }
        })
    }
}

impl Answering for api::GitHub {
    fn answerer(&self) -> Answerer {
        self.api.answerer()
    }
}

/// The call as the fake takes it from `req`.
fn request(req: &http::Request<String>) -> api::Request {
    api::Request {
        method: req.method().to_string(),
        path: req
            .uri()
            .path_and_query()
            .map_or_else(|| req.uri().path().to_string(), |p| p.to_string()),
        headers: req
            .headers()
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_str().unwrap_or_default().to_string()))
            .collect(),
        body: req.body().clone(),
    }
}
