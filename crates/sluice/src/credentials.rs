//! The credentials of a computer, which no check that sluice runs there
//! reaches (`a-check-never-reaches-a-credential-of-its-host@5f51beec0f93`).
//!
//! [`LIST`] is the one list of where they lie, each place with its reason.
//! [`Kept`] is that list as it stands on one computer. The sandbox's profile
//! refuses each place of it, and every other run, and each step that equips
//! a working copy, starts inside a [`hold`](Kept::hold) that refuses the same
//! places and nothing else
//! (`an-open-run-is-never-confined-and-every-open-run-has-one-grant@7c882bf18e54`).
//!
//! sluice's own work is no check: its fetches, its pushes, its signing and
//! its calls to a forge run in no hold.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use anyhow::{bail, Context as _, Result};

use crate::instance::{Instance, Machine, Source};
use crate::programs::Programs;

/// One kind of credential and where a computer keeps it.
pub struct Listed {
    /// What sluice calls it, in a refusal's words and in a grant.
    pub name: &'static str,
    /// Its files and folders, under `~/`.
    pub paths: &'static [&'static str],
    /// Why no check needs it.
    pub why: &'static str,
}

/// What the system's key store is called.
const KEY_STORE: &str = "the system's key store";

/// What sluice's own keys are called.
const OWN_KEYS: &str = "sluice's own keys";

/// Every place that a computer's credentials lie in. A computer's own
/// settings add to it, and nothing takes from it.
pub const LIST: &[Listed] = &[
    Listed {
        name: KEY_STORE,
        paths: &[
            "~/Library/Keychains",
            "~/.local/share/keyrings",
            "~/.local/share/kwalletd",
        ],
        why: "it holds the person's passwords and sign-ins, and each key that a tool keeps there",
    },
    Listed {
        name: OWN_KEYS,
        paths: &["~/.config/sluice/app.pem", "~/.config/sluice/signing"],
        why: "a check that signs as its computer could sign its own pass, and one that has the \
              app's key could move a branch",
    },
    Listed {
        name: "the keys of ssh",
        paths: &["~/.ssh"],
        why: "they sign, push and sign in to other computers as the person",
    },
    Listed {
        name: "the keys of gpg",
        paths: &["~/.gnupg"],
        why: "they sign and decrypt as the person",
    },
    Listed {
        name: "the keys of age",
        paths: &[
            "~/.config/age",
            "~/.config/sops/age",
            "~/Library/Application Support/sops/age",
        ],
        why: "they decrypt the secrets that a repository keeps encrypted",
    },
    Listed {
        name: "a password manager's store",
        paths: &[
            "~/.password-store",
            "~/.config/op",
            "~/.op",
            "~/.1password",
            "~/Library/Group Containers/2BUA8C4S2C.com.1password",
            "~/.config/Bitwarden CLI",
            "~/Library/Application Support/Bitwarden CLI",
            "~/.vault-token",
        ],
        why: "it opens every other sign-in of the person",
    },
    Listed {
        name: "git's sign-ins",
        paths: &[
            "~/.git-credentials",
            "~/.config/git/credentials",
            "~/.netrc",
            "~/.config/nix/netrc",
        ],
        why: "they push as the person",
    },
    Listed {
        name: "a forge's sign-in",
        paths: &[
            "~/.config/gh/hosts.yml",
            "~/.config/glab-cli/config.yml",
            "~/Library/Application Support/glab-cli/config.yml",
            "~/.config/hub",
        ],
        why: "it writes to every repository that the person can write to",
    },
    Listed {
        name: "a cloud's sign-in",
        paths: &[
            "~/.aws",
            "~/.azure",
            "~/.config/gcloud",
            "~/.oci",
            "~/.kube/config",
            "~/.fly/config.yml",
            "~/.config/doctl",
            "~/Library/Application Support/doctl",
            "~/.wrangler/config",
            "~/.config/.wrangler/config",
            "~/Library/Preferences/.wrangler/config",
            "~/.terraform.d/credentials.tfrc.json",
            "~/.terraformrc",
            "~/.pulumi/credentials.json",
            "~/.config/cachix",
        ],
        why: "it deploys and pays as the person",
    },
    Listed {
        name: "a registry's sign-in",
        paths: &[
            "~/.npmrc",
            "~/.yarnrc.yml",
            "~/.config/pnpm/rc",
            "~/.config/pnpm/auth.ini",
            "~/Library/Preferences/pnpm/rc",
            "~/Library/Preferences/pnpm/auth.ini",
            "~/.cargo/credentials",
            "~/.cargo/credentials.toml",
            "~/.pypirc",
            "~/.local/share/uv/credentials",
            "~/.gem/credentials",
            "~/.local/share/gem/credentials",
            "~/.config/composer/auth.json",
            "~/.composer/auth.json",
            "~/.m2/settings.xml",
            "~/.m2/settings-security.xml",
            "~/.gradle/gradle.properties",
            "~/.docker/config.json",
            "~/.config/containers/auth.json",
            "~/.config/dart/pub-credentials.json",
            "~/Library/Application Support/dart/pub-credentials.json",
        ],
        why: "it publishes packages and images as the person",
    },
    Listed {
        name: "an agent's sign-in",
        paths: &[
            "~/.claude/.credentials.json",
            "~/.codex/auth.json",
            "~/.gemini/oauth_creds.json",
            "~/.config/github-copilot",
        ],
        why: "it spends the person's account with a model's vendor",
    },
    Listed {
        name: "a browser's sign-ins",
        paths: &[
            "~/Library/Application Support/Google/Chrome",
            "~/Library/Application Support/Chromium",
            "~/Library/Application Support/BraveSoftware",
            "~/Library/Application Support/Microsoft Edge",
            "~/Library/Application Support/Arc",
            "~/Library/Application Support/Firefox",
            "~/Library/Cookies",
            "~/Library/Containers/com.apple.Safari",
            "~/.config/google-chrome",
            "~/.config/chromium",
            "~/.config/BraveSoftware",
            "~/.config/microsoft-edge",
            "~/.mozilla/firefox",
        ],
        why: "its cookies are the person's open sessions; a browser that a check starts keeps a \
              profile of its own",
    },
];

/// The names that macOS's key store answers at.
const KEY_STORE_SERVICES: [&str; 3] = [
    "com.apple.SecurityServer",
    "com.apple.securityd.xpc",
    "com.apple.securityd.general",
];

/// One credential of this computer: what sluice calls it, and its paths,
/// each as given and as it resolves.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Place {
    name: String,
    paths: Vec<PathBuf>,
}

/// [`LIST`] as it stands on one computer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Kept {
    places: Vec<Place>,
}

impl Kept {
    /// What this computer, whose settings are `instance`, keeps from the
    /// checks of every repository.
    pub fn here(instance: &Instance) -> Kept {
        Kept::of(
            crate::instance::home().as_deref(),
            |name| std::env::var_os(name).map(PathBuf::from),
            instance,
        )
    }

    /// As [`Kept::here`], on a computer whose home is `home` and whose
    /// variables `var` gives.
    fn of(home: Option<&Path>, var: impl Fn(&str) -> Option<PathBuf>, instance: &Instance) -> Kept {
        let set = |name: &str| var(name).filter(|d| d.is_absolute());
        let mut places: Vec<Place> = Vec::new();
        for listed in LIST {
            let mut paths = Vec::new();
            for path in listed.paths {
                let under = path.trim_start_matches("~/");
                paths.extend(home.map(|h| h.join(under)));
                // A folder that the person moved is kept where it is too.
                for (moved, from) in [
                    ("XDG_CONFIG_HOME", ".config/"),
                    ("XDG_DATA_HOME", ".local/share/"),
                    ("DOCKER_CONFIG", ".docker/"),
                ] {
                    if let (Some(rest), Some(to)) = (under.strip_prefix(from), set(moved)) {
                        paths.push(to.join(rest));
                    }
                }
            }
            if listed.name == OWN_KEYS {
                paths.extend(instance.signing.iter().map(|s| s.key.clone()));
                if let Some(Source::Key(key)) = instance.forge.as_ref().map(|f| &f.source) {
                    paths.push(key.clone());
                }
            }
            places.push(Place::new(listed.name, paths));
        }
        Kept { places }
    }

    /// Whether it keeps nothing, as the `Default` of a test does.
    pub fn is_empty(&self) -> bool {
        self.places.is_empty()
    }

    /// The Seatbelt rules that refuse each credential, the last of a
    /// profile, so nothing before them opens one. Each carries `mark`, by
    /// which the kernel's report of a refusal names the run.
    ///
    /// With `roles`, each path is named by its credential, as the grant
    /// names it: computers that keep one list give one grant, wherever
    /// their homes are.
    pub fn seatbelt(&self, mark: Option<&str>, roles: bool) -> String {
        if self.is_empty() {
            return String::new();
        }
        let quote = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
        let with = match (mark, roles) {
            (Some(_), true) => " (with message \"<mark>\")".to_string(),
            (Some(m), false) => format!(" (with message \"{}\")", quote(m)),
            (None, _) => String::new(),
        };
        let mut p = String::new();
        for place in &self.places {
            for path in &place.paths {
                let at = match roles {
                    true => format!("<credential {}>", quote(&place.name)),
                    false => quote(&path.to_string_lossy()),
                };
                p.push_str(&format!(
                    "(deny file-read* file-write* (subpath \"{at}\"){with})\n"
                ));
            }
        }
        for service in KEY_STORE_SERVICES {
            p.push_str(&format!(
                "(deny mach-lookup (global-name \"{service}\"){with})\n"
            ));
        }
        // A program that a service starts for the run would run in no hold.
        for asked in ["job-creation", "lsopen"] {
            p.push_str(&format!("(deny {asked}{with})\n"));
        }
        p
    }

    /// The words that a command starts with to run where it reaches no
    /// credential: none on a machine made for the one run, which holds no
    /// credential of anyone, and none where this process found that it
    /// cannot hold a run ([`prepare`]). What the hold reads is written at
    /// `file`, and `mark` is the run's.
    pub fn hold(&self, machine: Machine, file: &Path, mark: Option<&str>) -> Result<Vec<String>> {
        match (machine, WAY.get()) {
            (Machine::Shared, Some(way)) if !self.is_empty() => self.held_by(way, file, mark),
            _ => Ok(Vec::new()),
        }
    }

    /// As [`Kept::hold`], by `way`.
    fn held_by(&self, way: &Way, file: &Path, mark: Option<&str>) -> Result<Vec<String>> {
        match way {
            Way::Seatbelt => {
                let profile = format!(
                    "(version 1)\n(allow default)\n{}",
                    self.seatbelt(mark, false)
                );
                std::fs::write(file, profile)
                    .with_context(|| format!("writing {}", file.display()))?;
                Ok(vec![
                    SANDBOX_EXEC.into(),
                    "-f".into(),
                    file.to_string_lossy().into_owned(),
                ])
            }
        }
    }
}

impl Place {
    /// The credential `name` at `paths`, each kept as given and as it
    /// resolves, since Seatbelt matches the path that a link leads to.
    fn new(name: &str, paths: Vec<PathBuf>) -> Place {
        let mut all: Vec<PathBuf> = Vec::new();
        for path in paths {
            for p in crate::profiles::checks::given_and_resolved(&path) {
                if !all.contains(&p) {
                    all.push(p);
                }
            }
        }
        Place {
            name: name.into(),
            paths: all,
        }
    }
}

/// macOS's program that runs a command under a Seatbelt profile.
const SANDBOX_EXEC: &str = "/usr/bin/sandbox-exec";

/// How this computer holds a run from its credentials.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Way {
    /// macOS's Seatbelt.
    Seatbelt,
}

/// The way this process found, once it looked.
static WAY: OnceLock<Way> = OnceLock::new();

/// Find how this computer holds a run from its credentials, once, as the
/// process that starts its runs begins. The error says why it cannot: its
/// caller says so, and each run then starts in no hold.
pub fn prepare() -> Result<()> {
    let way = way(&Programs::of_command()?)?;
    let _ = WAY.set(way);
    Ok(())
}

/// The way that a command which does nothing ran in.
fn way(programs: &Programs) -> Result<Way> {
    let tried = |mut command: std::process::Command| -> Result<()> {
        command.env_clear().stdin(std::process::Stdio::null());
        let out = programs.output("hold", command)?;
        if !out.status.success() {
            bail!("{}", String::from_utf8_lossy(&out.stderr).trim());
        }
        Ok(())
    };
    if cfg!(target_os = "macos") {
        let mut command = programs.command(SANDBOX_EXEC);
        command.args(["-p", "(version 1)(allow default)", "/usr/bin/true"]);
        tried(command).context("sandbox-exec runs nothing here")?;
        return Ok(Way::Seatbelt);
    }
    bail!("sluice holds no run from them on {}", std::env::consts::OS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::instance::Signing;

    /// The settings of a computer that sets none.
    fn plain() -> Instance {
        Instance::from_file(None, 4).unwrap()
    }

    /// What a computer whose home is `home`, with no variable set, keeps.
    fn kept(home: &Path) -> Kept {
        Kept::of(Some(home), |_| None, &plain())
    }

    /// Each credential has one name and a reason, and lies in the home, so
    /// the list names no person's folder.
    #[test]
    fn each_place_of_the_list_has_its_reason() {
        let mut names = std::collections::BTreeSet::new();
        for listed in LIST {
            assert!(names.insert(listed.name), "{} is listed twice", listed.name);
            assert!(!listed.why.is_empty(), "{} has no reason", listed.name);
            assert!(!listed.paths.is_empty(), "{} has no place", listed.name);
            for path in listed.paths {
                assert!(path.starts_with("~/"), "{path}");
            }
        }
    }

    /// The profile refuses every place of the list and the system's key
    /// store, each rule with the run's mark.
    #[test]
    fn the_profile_refuses_every_place_of_the_list() {
        let home = Path::new("/no-such-folder/me");
        let text = kept(home).seatbelt(Some("m1"), false);
        for listed in LIST {
            for path in listed.paths {
                let at = home.join(path.trim_start_matches("~/"));
                let rule = format!(
                    "(deny file-read* file-write* (subpath \"{}\") (with message \"m1\"))",
                    at.display()
                );
                assert!(text.lines().any(|l| l == rule), "{rule}: {text}");
            }
        }
        assert!(text.contains("(global-name \"com.apple.SecurityServer\")"));
        assert!(text
            .lines()
            .all(|l| l.starts_with("(deny ") && l.ends_with("(with message \"m1\"))")));
        assert_eq!(Kept::default().seatbelt(Some("m1"), false), "");
    }

    /// Two homes, one with a key of its own to sign with and folders that
    /// its person moved, give the grant the same text.
    #[test]
    fn one_list_is_one_text_of_the_grant_wherever_the_home_is() {
        let roles = |kept: &Kept| -> std::collections::BTreeSet<String> {
            kept.seatbelt(Some("m"), true)
                .lines()
                .map(str::to_string)
                .collect()
        };
        let signs = Instance {
            signing: Some(Signing {
                signer: "box".into(),
                key: "/keys/box".into(),
            }),
            ..plain()
        };
        let moved = Kept::of(
            Some(Path::new("/no-such-folder/you")),
            |name| (name == "XDG_CONFIG_HOME").then(|| "/moved".into()),
            &signs,
        );
        let text = moved.seatbelt(None, false);
        assert!(text.contains("(subpath \"/keys/box\")"), "{text}");
        assert!(text.contains("(subpath \"/moved/gh/hosts.yml\")"), "{text}");
        assert_eq!(roles(&moved), roles(&kept(Path::new("/no-such-folder/me"))));
        assert!(!moved.seatbelt(None, true).contains("/keys/box"));
    }

    /// A run on a shared machine starts in the hold, which reads its
    /// profile from the file it is given.
    #[test]
    fn a_held_command_starts_under_its_profile() {
        crate::in_kit(|kit, _| {
            let file = kit.state().join("credentials.sb");
            let kept = kept(Path::new("/no-such-folder/me"));
            let hold = kept.held_by(&Way::Seatbelt, &file, Some("m1")).unwrap();
            assert_eq!(hold, [SANDBOX_EXEC, "-f", &*file.to_string_lossy()]);
            let profile = std::fs::read_to_string(&file).unwrap();
            assert!(profile.starts_with("(version 1)\n(allow default)\n(deny file-read*"));
            assert_eq!(
                kept.hold(Machine::RunsOwn, &file, None).unwrap(),
                Vec::<String>::new()
            );
        })
    }
}
