//! The credentials of a computer, which no check that sluice runs there
//! reaches (`a-check-never-reaches-a-credential-of-its-host@9a19d6c34b60`).
//!
//! [`LIST`] is the one list of where they lie, each place with its reason.
//! [`Kept`] is that list as it stands on one computer. The sandbox's profile
//! refuses each place of it, and every other run, and each step that equips
//! a working copy, starts inside a [`hold`](Kept::hold) that refuses the same
//! places and nothing else
//! (`an-open-run-is-never-confined-and-every-open-run-has-one-grant@7c882bf18e54`).
//! A computer that cannot hold a run starts none ([`unheld`]).
//!
//! sluice's own work is no check: its fetches, its pushes, its signing and
//! its calls to a forge run in no hold.
//!
//! A check that needs a credential gets one made for the checks, which only
//! reads: `[[credentials.give]]` of the computer's own settings names its
//! file, the one repository it was made for and the variable that tells that
//! repository's runs where it lies. No policy of a repository names one. The
//! file is held from no other run, since every open run is kept from the same
//! places: so it is only ever a credential that reads.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use anyhow::{bail, Context as _, Result};

use crate::instance::{Denied, Homes, Instance, Machine, Source};
use crate::profiles::refusals::Refusal;
use crate::programs::Programs;
use crate::Locked as _;

/// One kind of credential and where a computer keeps it.
pub struct Listed {
    /// What sluice calls it, in a refusal's words and in a grant.
    pub name: &'static str,
    /// Its files, folders and sockets, under `~/` in each of [`Homes`],
    /// under `$run/`, the folder of the user's running services on Linux, or
    /// absolute; or [`COMMANDS`].
    pub paths: &'static [&'static str],
    /// Why no check needs it.
    pub why: &'static str,
}

/// What the system's key store is called.
const KEY_STORE: &str = "the system's key store";

/// What sluice's own keys are called.
const OWN_KEYS: &str = "sluice's own keys";

/// What the socket on which sluice's host process takes commands is called.
pub const HOST: &str = "sluice's host process";

/// That socket in [`LIST`]: where it lies turns on the user and their state
/// folder ([`crate::host_process::Paths`]).
const COMMANDS: &str = "$sluice";

/// The variable that tells a run where the state folder of its host's sluice
/// is, where the person moved it: the home it was moved from and
/// `XDG_STATE_HOME`, joined as a `PATH` is. A run gets no `XDG_STATE_HOME`,
/// whose folder is for the person's own programs, and without this one a
/// sluice command of the run would look for another host process and start it.
pub const STATE_VAR: &str = "SLUICE_RUN_STATE";

/// The `XDG_STATE_HOME` of the host's sluice that `told`, a run's
/// [`STATE_VAR`], names for a program whose home is `home`; `None` for
/// another home, as a check that makes one for itself has.
pub fn told_state(home: &std::ffi::OsStr, told: &std::ffi::OsStr) -> Option<PathBuf> {
    let mut parts = std::env::split_paths(told);
    let (of, state) = (parts.next()?, parts.next()?);
    (of == Path::new(home)).then_some(state)
}

/// The variable that tells a sandboxed run where its own door is
/// ([`crate::host_process::doors`]): the common socket of its host's git hook
/// and the door, joined as a `PATH` is. The hook asks at the door only where
/// it would have asked at that common socket, so a check that has a host
/// process of its own asks that one.
pub const DOOR_VAR: &str = "SLUICE_RUN_DOOR";

/// The door that `told`, a run's [`DOOR_VAR`], names for a hook whose common
/// socket is `hook`; `None` for another.
pub fn told_door(hook: &Path, told: &std::ffi::OsStr) -> Option<PathBuf> {
    let mut parts = std::env::split_paths(told);
    let (of, door) = (parts.next()?, parts.next()?);
    (of == hook).then_some(door)
}

/// The sockets on which other host processes of the user's take commands,
/// each of another state folder, beside `commands`, this one's. One that
/// nobody answers on is passed over: a check that starts a sluice of its own
/// may have left it, and binds it again.
fn others(commands: &Path) -> Vec<PathBuf> {
    let Some(entries) = commands.parent().and_then(|d| std::fs::read_dir(d).ok()) else {
        return Vec::new();
    };
    let mut found: Vec<PathBuf> = entries
        .flatten()
        .filter(|e| {
            let name = e.file_name();
            let name = name.to_string_lossy();
            name.starts_with("host-") && name.ends_with(".sock")
        })
        .map(|e| e.path())
        .filter(|at| at != commands)
        .filter(|at| std::os::unix::net::UnixStream::connect(at).is_ok())
        .collect();
    found.sort();
    found
}

/// What an agent that holds a person's keys is called.
const AGENT: &str = "an agent that holds keys";

/// What a run is refused that would take another user's rights, by a program
/// as `sudo` or by a service of the system. Root reads every place of the
/// list, so a run is kept from both as it is from them.
pub const RIGHTS: &str = "another user's rights";

/// The variables by which a program finds such an agent. No run gets one,
/// whatever the computer's settings declare.
pub const AGENT_VARIABLES: [&str; 3] = ["SSH_AUTH_SOCK", "SSH_AGENT_PID", "GPG_AGENT_INFO"];

/// Every place that a computer's credentials lie in. A computer's own
/// settings add to it, and nothing takes from it.
pub const LIST: &[Listed] = &[
    Listed {
        name: KEY_STORE,
        paths: &[
            "~/Library/Keychains",
            "~/.local/share/keyrings",
            "~/.local/share/kwalletd",
            "$run/bus",
            "$run/keyring",
            "$run/systemd/private",
            "/run/systemd/io.systemd.Credentials",
        ],
        why: "it holds the person's passwords and sign-ins, and each key that a tool keeps there",
    },
    Listed {
        name: OWN_KEYS,
        paths: &[
            "~/.config/sluice/app.pem",
            "~/.config/sluice/signing",
            "~/.config/boomdrive/app.pem",
        ],
        why: "a check that signs as its computer could sign its own pass, and one that has the \
              app's key could move a branch",
    },
    // The git hook asks on a socket of its own, which takes its transaction
    // alone: the common one, or a sandboxed run's door.
    Listed {
        name: HOST,
        paths: &[COMMANDS],
        why: "it submits, lands, drains and stops for whoever asks, as the person",
    },
    // Linux's: a policy of the computer may let its user have a command run
    // as root by the service manager, with no program that `no_new_privs`
    // stops.
    Listed {
        name: RIGHTS,
        paths: &[
            "/run/dbus/system_bus_socket",
            "/run/systemd/private",
            "/run/systemd/io.systemd.Manager",
            "/run/systemd/machine",
        ],
        why: "root reads every place of this list",
    },
    Listed {
        name: "the keys of ssh",
        paths: &["~/.ssh"],
        why: "they sign, push and sign in to other computers as the person",
    },
    Listed {
        name: AGENT,
        paths: &[
            "~/Library/Containers/com.maxgoedjen.Secretive.SecretAgent",
            "$run/ssh-agent",
            "$run/ssh-agent.socket",
            "$run/openssh_agent",
            "$run/gcr",
            "~/.bitwarden-ssh-agent.sock",
            "~/Library/Containers/com.bitwarden.desktop",
            "$run/yubikey-agent",
        ],
        why: "it signs with each key that it holds, for any program that asks",
    },
    Listed {
        name: "the keys of gpg",
        paths: &["~/.gnupg", "$run/gnupg"],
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
            "~/.config/1Password",
            "~/.config/gopass",
            "~/.local/share/gopass",
            "~/.lpass",
            "~/.local/share/lpass",
            "~/.doppler",
            "~/.vault-token",
        ],
        why: "it opens every other sign-in of the person",
    },
    Listed {
        name: "git's sign-ins",
        paths: &[
            "~/.git-credentials",
            "~/.config/git/credentials",
            "~/.git-credential-cache",
            "~/.cache/git/credential",
            "~/.gcm",
            "~/.netrc",
            "~/.config/nix/netrc",
            "/etc/nix/netrc",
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
            "~/.config/tea",
            "~/Library/Application Support/tea",
            "~/.subversion/auth",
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
            "~/.config/attic",
            "~/.tofurc",
            "~/.config/opentofu",
            "~/.config/rclone",
            "~/.s3cfg",
            "~/.boto",
            "~/.cloudflared",
            "~/.config/hcloud",
            "~/.config/scw",
            "~/.config/configstore/firebase-tools.json",
            "~/.local/share/com.vercel.cli",
            "~/Library/Application Support/com.vercel.cli",
            "~/.config/netlify",
            "~/Library/Preferences/netlify",
            "~/.railway",
            "~/.supabase/access-token",
            "~/.config/stripe",
            "~/.sentryclirc",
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
            "~/.dockercfg",
            "~/.config/containers/auth.json",
            "$run/containers/auth.json",
            "~/.config/helm/registry",
            "~/Library/Preferences/helm/registry",
            "~/.bunfig.toml",
            "~/.config/.bunfig.toml",
            "~/.config/pypoetry/auth.toml",
            "~/Library/Application Support/pypoetry/auth.toml",
            "~/.bundle/config",
            "~/.ivy2/.credentials",
            "~/.sbt/.credentials",
            "~/.config/dart/pub-credentials.json",
            "~/Library/Application Support/dart/pub-credentials.json",
        ],
        why: "it publishes packages and images as the person",
    },
    Listed {
        name: "a database's sign-in",
        paths: &[
            "~/.pgpass",
            "~/.postgresql/postgresql.key",
            "~/.my.cnf",
            "~/.mylogin.cnf",
        ],
        why: "it reads and writes the person's data",
    },
    Listed {
        name: "an agent's sign-in",
        paths: &[
            "~/.claude/.credentials.json",
            "~/.codex/auth.json",
            "~/.gemini/oauth_creds.json",
            "~/.config/github-copilot",
            "~/.copilot/config.json",
            "~/.local/share/opencode/auth.json",
            "~/.mcp-auth",
            "~/.cache/huggingface/token",
            "~/.cache/huggingface/stored_tokens",
        ],
        why: "it spends the person's account with a model's vendor",
    },
    Listed {
        name: "a browser's sign-ins",
        paths: &[
            "~/Library/Application Support/Google/Chrome",
            "~/Library/Application Support/Google/Chrome Beta",
            "~/Library/Application Support/Google/Chrome Canary",
            "~/Library/Application Support/Chromium",
            "~/Library/Application Support/BraveSoftware",
            "~/Library/Application Support/Microsoft Edge",
            "~/Library/Application Support/Arc",
            "~/Library/Application Support/Vivaldi",
            "~/Library/Application Support/com.operasoftware.Opera",
            "~/Library/Application Support/Zen",
            "~/Library/Application Support/Firefox",
            "~/Library/Cookies",
            "~/Library/Containers/com.apple.Safari",
            "~/.config/google-chrome",
            "~/.config/chromium",
            "~/.config/BraveSoftware",
            "~/.config/microsoft-edge",
            "~/.config/vivaldi",
            "~/.config/opera",
            "~/.mozilla/firefox",
            "~/.config/mozilla/firefox",
            "~/snap/firefox",
            "~/snap/chromium",
            "~/.var/app/org.mozilla.firefox",
            "~/.var/app/com.google.Chrome",
        ],
        why: "its cookies are the person's open sessions; a browser that a check starts keeps a \
              profile of its own",
    },
];

/// The service of macOS's key store that its own TLS asks as it checks a
/// certificate, as proto's and moon's client of a plugin registry does.
const CERTIFICATES_SERVICE: &str = "com.apple.SecurityServer";

/// What the hold of the commands that ready the tools adds, last, to the hold
/// of a check: [`CERTIFICATES_SERVICE`] answers them. It gives a key only out
/// of a key store that its asker reads, so beside the person's own folder of
/// them, which the list keeps, the system's is shut, and each file named as a
/// key store wherever it lies. These commands are a repository's own code as
/// the checks are: its pins can name a plugin of its own, which starts
/// programs (`a-check-never-reaches-a-credential-of-its-host@9a19d6c34b60`).
const TOOLS_HOLD: &str = concat!(
    // Open, since the tools' client of a registry reads the system's
    // certificates through it; the key stores' files, shut, hold instead.
    "(allow mach-lookup (global-name \"com.apple.SecurityServer\"))\n",
    "(deny file-read* file-write* (subpath \"/Library/Keychains\"))\n",
    "(deny file-read* file-write* (regex #\"",
    r"\.[Kk][Ee][Yy][Cc][Hh][Aa][Ii][Nn](-[Dd][Bb])?$",
    "\"))\n",
);

/// The names that macOS's key store answers at, the last for the keys that
/// a card or the computer's own chip holds.
const KEY_STORE_SERVICES: [&str; 4] = [
    CERTIFICATES_SERVICE,
    "com.apple.securityd.xpc",
    "com.apple.securityd.general",
    "com.apple.ctkd.token-client",
];

/// The name that macOS's service for administrator rights answers at, which a
/// program asks with no set-user-id bit of its own.
const RIGHTS_SERVICE: &str = "com.apple.authd";

/// macOS's program that asks launchd, which a sandboxed run does not start.
pub const LAUNCHCTL: &str = "/bin/launchctl";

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
    /// The files that the computer's settings give this repository's runs,
    /// each by the variable that names it.
    given: Vec<(String, PathBuf)>,
    /// The common socket of sluice's git hook, which an open run is left.
    hook: Option<PathBuf>,
    /// What [`STATE_VAR`] tells a run; `None` where the person moved no
    /// state folder.
    state: Option<String>,
    /// Why no run starts with the home of the command that asked for it:
    /// under it the computer's settings deny that whole home, or give a file
    /// that is kept there.
    refused: Option<String>,
}

impl Kept {
    /// What this computer, whose settings are `instance`, keeps from the
    /// checks of the repository whose common directory is `common` in a run
    /// that gets the variables `run`.
    pub fn here(instance: &Instance, common: &Path, run: &BTreeMap<String, String>) -> Kept {
        Kept::of(
            &Homes::of_run(run),
            |name| std::env::var_os(name).map(PathBuf::from),
            instance,
            common,
        )
    }

    /// As [`Kept::here`], on a computer whose homes are `homes` and whose
    /// variables `var` gives.
    fn of(
        homes: &Homes,
        var: impl Fn(&str) -> Option<PathBuf>,
        instance: &Instance,
        common: &Path,
    ) -> Kept {
        let home = homes.started.as_deref();
        let set = |name: &str| var(name).filter(|d| d.is_absolute());
        // Where a variable of sluice's own, and one of the command that
        // asked, say that it lies.
        let moved = |name: &str| set(name).into_iter().chain(homes.moved.get(name).cloned());
        // Where the variable names the folder of the user's running services,
        // the system's own is kept beside it.
        let users = Path::new("/run/user").join(nix::unistd::Uid::current().to_string());
        let running: Vec<PathBuf> = moved("XDG_RUNTIME_DIR").chain([users]).collect();
        let sluices = crate::host_process::Paths::sockets_from_env(|name| {
            match name {
                "HOME" => home.map(Path::to_path_buf),
                _ => var(name),
            }
            .map(PathBuf::into_os_string)
        })
        .ok();
        let mut places: Vec<Place> = Vec::new();
        for listed in LIST {
            let mut paths = Vec::new();
            for path in listed.paths {
                if *path == COMMANDS {
                    // This host process's first: the grant names it alone.
                    if let Some((commands, _)) = &sluices {
                        paths.push(commands.clone());
                        paths.extend(others(commands));
                    }
                    continue;
                }
                let Some(under) = path.strip_prefix("~/") else {
                    match path.strip_prefix("$run/") {
                        Some(socket) => paths.extend(running.iter().map(|r| r.join(socket))),
                        None => paths.push(PathBuf::from(path)),
                    }
                    continue;
                };
                paths.extend(homes.each().into_iter().map(|h| h.join(under)));
                // A folder that the person moved is kept where it is too.
                for (name, from) in [
                    ("XDG_CONFIG_HOME", ".config/"),
                    ("XDG_DATA_HOME", ".local/share/"),
                    ("XDG_CACHE_HOME", ".cache/"),
                    ("DOCKER_CONFIG", ".docker/"),
                ] {
                    if let Some(rest) = under.strip_prefix(from) {
                        paths.extend(moved(name).map(|to| to.join(rest)));
                    }
                }
            }
            if listed.name == OWN_KEYS {
                paths.extend(instance.signing.iter().map(|s| s.key.clone()));
                if let Some(Source::Key(key)) = instance.forge.as_ref().map(|f| &f.source) {
                    paths.push(key.clone());
                }
            }
            if listed.name == AGENT {
                paths.extend(moved("SSH_AUTH_SOCK"));
            }
            places.push(Place::new(listed.name, paths));
        }
        // What the computer's settings add, each named as they name it.
        let named = |path: &Path| crate::profiles::checks::cache_name(path, home);
        let credentials = &instance.credentials;
        for denied in &credentials.deny {
            places.push(Place::new(&named(&denied.at), denied.paths(homes)));
        }
        // The settings were read with no home of a command that asks.
        let asked = homes.asked.as_deref();
        let whole = credentials.deny.iter().find(|d| d.holds(asked, homes));
        let refused = whole
            .map(|denied| {
                format!(
                    "[credentials] deny {:?} holds the whole home that the command was started \
                     with, which each check needs",
                    named(&denied.at)
                )
            })
            .or_else(|| {
                let mut given = credentials.give.iter().filter(|give| give.is_for(common));
                given.find_map(|give| {
                    let of = keeps(&give.file, &credentials.deny, homes)?;
                    Some(format!(
                        "the [[credentials.give]] file of {} is of {of} in the home that the \
                         command was started with, which no check reaches",
                        give.variable
                    ))
                })
            });
        let given = instance
            .credentials
            .give
            .iter()
            .filter(|give| give.is_for(common))
            .map(|give| (give.variable.clone(), give.file.clone()))
            .collect();
        let state = home.zip(set("XDG_STATE_HOME")).and_then(|(home, state)| {
            let moved = state != home.join(".local/state");
            let told = std::env::join_paths([home, state.as_path()]).ok()?;
            moved.then(|| told.into_string().ok()).flatten()
        });
        Kept {
            places,
            given,
            state,
            refused,
            hook: sluices.map(|(_, hook)| hook),
        }
    }

    /// Why no run starts with the home of the command that asked for it.
    pub fn refused(&self) -> Option<&str> {
        self.refused.as_deref()
    }

    /// The common socket of sluice's git hook, which an open run may reach
    /// and a sandboxed one may not.
    pub fn hook(&self) -> Option<&Path> {
        self.hook.as_deref()
    }

    /// `env`, a sandboxed run's, told of its own `door` ([`DOOR_VAR`]).
    pub fn at_door(&self, env: &mut BTreeMap<String, String>, door: &Path) {
        let told = self
            .hook
            .as_deref()
            .and_then(|hook| std::env::join_paths([hook, door]).ok())
            .and_then(|told| told.into_string().ok());
        if let Some(told) = told {
            env.insert(DOOR_VAR.into(), told);
        }
    }

    /// Whether `target` is a socket on which the host process answers git
    /// hooks: the common one, or a run's door, all in one folder.
    fn is_a_hooks(&self, target: &Path) -> bool {
        let folder = self.hook.as_deref().and_then(Path::parent);
        folder.is_some_and(|folder| {
            crate::profiles::checks::given_and_resolved(folder)
                .iter()
                .any(|at| target.parent() == Some(at))
        })
    }

    /// `env`, a run's, with the variable of each file that it is given, with
    /// where a moved state folder is ([`STATE_VAR`]), and with none by which
    /// it would find an agent.
    pub fn environment(&self, env: &mut BTreeMap<String, String>) {
        env.retain(|name, _| !AGENT_VARIABLES.contains(&name.as_str()));
        for (name, file) in &self.given {
            env.insert(name.clone(), file.to_string_lossy().into());
        }
        if let Some(state) = &self.state {
            env.insert(STATE_VAR.into(), state.clone());
        }
    }

    /// The credential that `refusal` kept a run from, by its name; `None`
    /// where it kept the run from anything else.
    pub fn name_of(&self, refusal: &Refusal) -> Option<&str> {
        if refusal.operation == "mach-lookup" {
            // The report may say after the name how it was asked: ` (xpc)`.
            let service = refusal.target.split(' ').next().unwrap_or_default();
            if service == RIGHTS_SERVICE {
                return Some(RIGHTS);
            }
            return KEY_STORE_SERVICES.contains(&service).then_some(KEY_STORE);
        }
        // The sandbox refuses one other program its start, `launchctl`,
        // which takes nobody's rights.
        if refusal.operation.starts_with("process-exec") {
            if refusal.target == LAUNCHCTL {
                return None;
            }
            return (!self.is_empty()).then_some(RIGHTS);
        }
        let target = Path::new(&refusal.target);
        self.places
            .iter()
            .find(|p| p.paths.iter().any(|at| target.starts_with(at)))
            .map(|p| p.name.as_str())
            .or_else(|| self.is_a_hooks(target).then_some(HOST))
            .or_else(|| (!self.is_empty() && is_agents_socket(&refusal.target)).then_some(AGENT))
    }

    /// Whether it keeps nothing, as the `Default` of a test does.
    pub fn is_empty(&self) -> bool {
        self.places.is_empty()
    }

    /// The Seatbelt rules that refuse each credential, each program that
    /// takes another user's rights, and a hold on a process outside the
    /// run, the last of a profile, so nothing before them opens one. Each
    /// refusal carries `mark`, by which the kernel's report of it names the
    /// run.
    ///
    /// With `roles`, each path is named by its credential, as the grant
    /// names it, and once however many paths it has here: computers that
    /// keep one list give one grant, wherever their homes and agents are.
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
            let paths = match roles {
                true => &place.paths[..place.paths.len().min(1)],
                false => &place.paths[..],
            };
            for path in paths {
                let at = match roles {
                    true => format!("<credential {}>", quote(&place.name)),
                    false => quote(&path.to_string_lossy()),
                };
                p.push_str(&format!(
                    "(deny file-read* file-write* (subpath \"{at}\"){with})\n\
                     (deny network-outbound (remote unix-socket (subpath \"{at}\")){with})\n"
                ));
            }
        }
        // A folder that holds a place stays where it is, and is copied whole
        // by no one: under another path no rule above would match the place.
        let above: BTreeSet<String> = match roles {
            true => BTreeSet::from(["<above a credential>".to_string()]),
            false => self
                .places
                .iter()
                .flat_map(|place| &place.paths)
                .flat_map(|path| path.ancestors().skip(1))
                .filter(|folder| folder.parent().is_some())
                .map(|folder| quote(&folder.to_string_lossy()))
                .collect(),
        };
        for folder in above {
            p.push_str(&format!(
                "(deny file-write-unlink file-clone (literal \"{folder}\"){with})\n"
            ));
        }
        p.push_str(&format!(
            "(deny network-outbound (remote unix-socket (regex #\"{AGENT_SOCKETS}\")){with})\n"
        ));
        for service in KEY_STORE_SERVICES.into_iter().chain([RIGHTS_SERVICE]) {
            p.push_str(&format!(
                "(deny mach-lookup (global-name \"{service}\"){with})\n"
            ));
        }
        // A program whose file sets the user or the group it runs as, by its
        // mode, wherever it lies. macOS starts none in a sandbox as it is,
        // and says which run it refused only by a rule.
        for sets in ["#o4000", "#o2000"] {
            p.push_str(&format!("(deny process-exec* (file-mode {sets}){with})\n"));
        }
        // A program that a service starts for the run would run in no hold.
        for asked in ["job-creation", "lsopen", "appleevent-send"] {
            p.push_str(&format!("(deny {asked}{with})\n"));
        }
        // A run acts on itself and its own processes, and none outside it.
        // The order holds it: the last rule that matches decides. A sandbox
        // is one start of `sandbox-exec`, so another run under the same
        // rules is outside, and so is a release command's run. sluice ends a
        // run from outside every sandbox, which no rule here reaches.
        p.push_str(&format!("(deny system-suspend-resume{with})\n"));
        for acts in ON_A_PROCESS {
            p.push_str(&format!(
                "(deny {acts}{with})\n\
                 (allow {acts} (target self))\n\
                 (allow {acts} (target same-sandbox))\n"
            ));
        }
        p
    }

    /// The words that a command starts with to run where it reaches no
    /// credential: none on a machine made for the one run, which holds no
    /// credential of anyone. An error where this computer cannot hold a run,
    /// so nothing of a repository's starts there without the hold. What the
    /// hold reads is written at `file`, and `mark` is the run's.
    pub fn hold(&self, machine: Machine, file: &Path, mark: Option<&str>) -> Result<Vec<String>> {
        let found = FOUND.locked().clone();
        self.hold_as(&found, machine, file, mark)
    }

    /// As [`Kept::hold`], for the commands that ready the tools of a working
    /// copy and those that ask its runner: [`TOOLS_HOLD`] on macOS, and the
    /// same hold as a check's elsewhere.
    pub fn hold_for_tools(&self, machine: Machine, file: &Path) -> Result<Vec<String>> {
        let hold = self.hold(machine, file, None)?;
        if hold.first().map(String::as_str) == Some(SANDBOX_EXEC) {
            let profile = std::fs::read_to_string(file)
                .with_context(|| format!("reading {}", file.display()))?;
            std::fs::write(file, profile + TOOLS_HOLD)
                .with_context(|| format!("writing {}", file.display()))?;
        }
        Ok(hold)
    }

    /// As [`Kept::hold`], where the process found `found`.
    fn hold_as(
        &self,
        found: &Found,
        machine: Machine,
        file: &Path,
        mark: Option<&str>,
    ) -> Result<Vec<String>> {
        if machine == Machine::RunsOwn || self.is_empty() {
            return Ok(Vec::new());
        }
        if let Some(why) = &self.refused {
            bail!("{why}");
        }
        match found {
            Found::Unlooked => Ok(Vec::new()),
            Found::Way(way) => self.held_by(way, file, mark),
            Found::None(why) => bail!("{why}"),
        }
    }

    /// The words of [`Kept::hold`] by `way`.
    fn held_by(&self, way: &Way, file: &Path, mark: Option<&str>) -> Result<Vec<String>> {
        match way {
            Way::Seatbelt => {
                let profile = format!(
                    "(version 1)\n(allow default)\n{}{PS}",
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
            Way::Bubblewrap(program) => {
                let mut paths: Vec<PathBuf> = self
                    .places
                    .iter()
                    .flat_map(|p| {
                        p.paths
                            .iter()
                            .map(|at| crate::profiles::checks::resolved(at))
                    })
                    .chain(agents_folders(Path::new("/tmp")))
                    .collect();
                paths.sort();
                paths.dedup();
                Ok(bubblewrap(program, &paths))
            }
        }
    }
}

/// `program`, bubblewrap, running a command that sees everything but
/// `paths`: an empty folder stands for each that is a folder and an empty
/// file for any other. A path that is not there stays so, since bubblewrap
/// would make it on the computer itself; so does one inside another. The
/// command sees the processes of its own run alone, since another's shows
/// that process's files. bubblewrap starts each command with `no_new_privs`
/// set, so no program of the run takes another user's rights.
fn bubblewrap(program: &Path, paths: &[PathBuf]) -> Vec<String> {
    let mut words = vec![program.to_string_lossy().into_owned()];
    words.extend(BUBBLEWRAP.map(String::from));
    let mut hidden: Vec<&Path> = Vec::new();
    for path in paths {
        if hidden.iter().any(|h| path.starts_with(h)) {
            continue;
        }
        let Ok(found) = std::fs::metadata(path) else {
            continue;
        };
        let at = path.to_string_lossy().into_owned();
        match found.is_dir() {
            true => words.extend(["--tmpfs".into(), at]),
            false => words.extend(["--ro-bind".into(), "/dev/null".into(), at]),
        }
        hidden.push(path);
    }
    words.push("--".into());
    words
}

/// What bubblewrap is told of a run before what it hides: the whole
/// computer as it is; the control groups to read alone, since a write there
/// ends processes too, and the run's own is its supervisor's to write; and
/// processes of the run's own, the only ones that it sees or signals.
const BUBBLEWRAP: [&str; 9] = [
    "--dev-bind",
    "/",
    "/",
    "--ro-bind-try",
    "/sys/fs/cgroup",
    "/sys/fs/cgroup",
    "--unshare-pid",
    "--proc",
    "/proc",
];

/// What a run does to itself and to each process of its own sandbox,
/// whatever group or session it is in, and to no other: takes its task port,
/// which macOS gives for a program built to be debugged and which holds all
/// of it, sets its scheduling, and signals it. The call that suspends a
/// process whole names none to macOS's rules, so a run has it for none.
const ON_A_PROCESS: [&str; 3] = ["mach-priv-task-port", "system-sched", "signal"];

/// What a failed release command's words say after what it printed, where
/// `argv` starts it in a sandbox of macOS's: what the tests left running is
/// outside that sandbox. It is said of each, and claims no refusal, since
/// nothing reads one from what a command prints. On Linux nothing that a run
/// started outlives it.
pub fn of_a_release(argv: &[String]) -> Option<&'static str> {
    (argv.first().map(String::as_str) == Some(SANDBOX_EXEC)).then_some(
        "a release command ends no process that a test left running by its process ID: \
         have it ask the server, or what keeps it, to stop",
    )
}

/// `ps`, for an open run, after the rule that refuses each program like it. It runs as root,
/// and macOS starts such a program inside no sandbox, whatever the profile
/// allows, so it leaves the hold or does not start. It reads no file for its
/// caller, and shows the environment of the caller's own user's processes
/// alone, which the kernel gives a run that asks it with no `ps`. A sandboxed
/// run's profile does not have it.
const PS: &str = "(allow process-exec (with no-sandbox) (literal \"/bin/ps\"))\n";

/// The sockets that macOS's launchd and `ssh-agent` give an agent of ssh,
/// each in a folder with a name of its own, in the system's folder for them
/// or the user's temporary one.
const AGENT_SOCKETS: &str = concat!(
    r"^/private/(tmp|var/run|var/folders/[^/]+/[^/]+/T)/",
    r"(com\.apple\.launchd\.[^/]+/Listeners|ssh-[^/]+/agent\.[0-9]+)$"
);

/// Whether `target` is one of [`AGENT_SOCKETS`].
fn is_agents_socket(target: &str) -> bool {
    let mut parts = target.rsplitn(3, '/');
    let (Some(socket), Some(folder), Some(at)) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    let users = at
        .strip_prefix("/private/var/folders/")
        .and_then(|rest| rest.strip_suffix("/T"))
        .is_some_and(|user| user.split('/').count() == 2);
    if !users && !["/private/tmp", "/private/var/run"].contains(&at) {
        return false;
    }
    folder.starts_with("com.apple.launchd.") && socket == "Listeners"
        || folder.starts_with("ssh-") && socket.starts_with("agent.")
}

/// The folders under `tmp` in which `ssh-agent` keeps its sockets.
fn agents_folders(tmp: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(tmp)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("ssh-"))
        .map(|e| e.path())
        .collect()
}

/// What no check reaches that a file which the settings give a run, `file`, is
/// of: a place of the list, or of `deny`, in one of `homes`.
pub(crate) fn keeps(file: &Path, deny: &[Denied], homes: &Homes) -> Option<String> {
    let of_deny = || {
        let paths = deny.iter().flat_map(|d| d.paths(homes));
        let mut holding = paths.filter(|at| file.starts_with(at) || at.starts_with(file));
        holding.next().map(|_| "[credentials] deny".to_string())
    };
    listed(file, homes).map(str::to_string).or_else(of_deny)
}

/// What the list calls the place that `path` lies in, or that lies in
/// `path`, in each of `homes`, by the path given and by where it leads;
/// `None` for a path apart from every place. The computer's settings give a
/// run no file of the list.
fn listed(path: &Path, homes: &Homes) -> Option<&'static str> {
    let given = crate::profiles::checks::given_and_resolved(path);
    LIST.iter()
        .find(|l| {
            l.paths
                .iter()
                .flat_map(|at| match at.strip_prefix("~/") {
                    Some(under) => homes.each().iter().map(|h| h.join(under)).collect(),
                    None if at.starts_with('/') => vec![PathBuf::from(at)],
                    None => Vec::new(),
                })
                .flat_map(|at| crate::profiles::checks::given_and_resolved(&at))
                .any(|at| {
                    given
                        .iter()
                        .any(|g| g.starts_with(&at) || at.starts_with(g))
                })
        })
        .map(|l| l.name)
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
    /// Linux's bubblewrap, at this path.
    Bubblewrap(PathBuf),
}

/// What a process that starts runs found of how its computer holds one.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Found {
    /// It has not looked: a process that starts no run, or a test's own.
    Unlooked,
    /// It holds a run this way.
    Way(Way),
    /// It cannot hold one, for this, so it starts none.
    None(String),
}

/// What this process found.
static FOUND: Mutex<Found> = Mutex::new(Found::Unlooked);

impl Found {
    fn of(way: Result<Way>) -> Found {
        match way {
            Ok(way) => Found::Way(way),
            Err(e) => Found::None(format!(
                "this computer cannot keep its credentials from the checks, so it runs none: {e:#}"
            )),
        }
    }

    /// Why no run starts; `None` where one may.
    fn why(&self) -> Option<&str> {
        match self {
            Found::None(why) => Some(why),
            Found::Unlooked | Found::Way(_) => None,
        }
    }
}

/// The tests' way to have a `sluice host` they start hold no run: sluice's
/// gate runs them in a sandbox, and macOS starts none inside another. Only
/// a build with debug assertions reads it, so no release of sluice does.
pub const TESTS_HOLD_NONE_VAR: &str = "SLUICE_TESTS_HOLD_NONE";

/// Find how this computer holds a run from its credentials, as the process
/// that starts its runs begins. The error says why it cannot: its caller
/// says so, and no run starts ([`unheld`]).
pub fn prepare() -> Result<()> {
    if cfg!(debug_assertions) && std::env::var_os(TESTS_HOLD_NONE_VAR).is_some() {
        return Ok(());
    }
    let found = Found::of(Programs::of_command().and_then(|programs| way(&programs)));
    let why = found.why().map(str::to_string);
    *FOUND.locked() = found;
    why.map_or(Ok(()), |why| bail!("{why}"))
}

/// Why this computer starts no run on `machine`: it cannot hold one from its
/// credentials. `None` where it can, and on a machine made for the one run.
/// It looks again each time while it cannot, so what a person installs is
/// found with no restart.
pub fn unheld(machine: Machine, programs: &Programs) -> Option<String> {
    if machine == Machine::RunsOwn {
        return None;
    }
    let mut found = FOUND.locked();
    if found.why().is_some() {
        *found = Found::of(way(programs));
    }
    found.why().map(str::to_string)
}

/// bubblewrap's program in a folder of `path`, a `PATH`. The error names
/// what is missing and what installs it.
fn bwrap_on(path: &std::ffi::OsStr) -> Result<PathBuf> {
    std::env::split_paths(path)
        .map(|folder| folder.join("bwrap"))
        .find(|p| p.is_file())
        .context(
            "`bwrap` is missing from sluice's PATH; the system's package `bubblewrap` installs \
             it, and sluice's NixOS module does",
        )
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
    if cfg!(target_os = "linux") {
        let bwrap = bwrap_on(&std::env::var_os("PATH").unwrap_or_default())?;
        let mut command = programs.command(&bwrap);
        command.args(BUBBLEWRAP).args(["--", "/bin/sh", "-c", ":"]);
        tried(command).with_context(|| format!("{} runs nothing here", bwrap.display()))?;
        return Ok(Way::Bubblewrap(bwrap));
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
        Kept::of(
            &Homes::one(Some(home)),
            |_| None,
            &plain(),
            Path::new("/repo/.git"),
        )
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
                let system = ["$run/", "/run/", "/etc/"]
                    .iter()
                    .any(|s| path.starts_with(s));
                assert!(
                    path.starts_with("~/") || system || *path == COMMANDS,
                    "{path}"
                );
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
            for under in listed.paths.iter().filter_map(|p| p.strip_prefix("~/")) {
                let at = home.join(under);
                let rule = format!(
                    "(deny file-read* file-write* (subpath \"{}\") (with message \"m1\"))",
                    at.display()
                );
                assert!(text.lines().any(|l| l == rule), "{rule}: {text}");
            }
        }
        assert!(text.contains("(global-name \"com.apple.SecurityServer\")"));
        assert!(text.contains("(global-name \"com.apple.authd\")"));
        for sets in ["#o4000", "#o2000"] {
            let rule = format!("(deny process-exec* (file-mode {sets}) (with message \"m1\"))");
            assert!(text.lines().any(|l| l == rule), "{rule}: {text}");
        }
        // Each folder above a place stays, the home and what holds it too,
        // and no folder beside one is named.
        for folder in [
            "/no-such-folder",
            "/no-such-folder/me",
            "/no-such-folder/me/.config",
            "/no-such-folder/me/.config/gh",
        ] {
            let rule = format!(
                "(deny file-write-unlink file-clone (literal \"{folder}\") (with message \"m1\"))"
            );
            assert!(text.lines().any(|l| l == rule), "{rule}: {text}");
        }
        assert!(!text.contains("(literal \"/\")"), "{text}");
        // The last rules refuse each hold on a process but one within the run.
        let refusals = text
            .strip_suffix(
                "(deny mach-priv-task-port (with message \"m1\"))\n\
                 (allow mach-priv-task-port (target self))\n\
                 (allow mach-priv-task-port (target same-sandbox))\n\
                 (deny system-sched (with message \"m1\"))\n\
                 (allow system-sched (target self))\n\
                 (allow system-sched (target same-sandbox))\n\
                 (deny signal (with message \"m1\"))\n\
                 (allow signal (target self))\n\
                 (allow signal (target same-sandbox))\n",
            )
            .unwrap_or_else(|| panic!("{text}"));
        assert!(refusals.ends_with("(deny system-suspend-resume (with message \"m1\"))\n"));
        assert!(refusals
            .lines()
            .all(|l| l.starts_with("(deny ") && l.ends_with("(with message \"m1\"))")));
        assert_eq!(Kept::default().seatbelt(Some("m1"), false), "");
    }

    /// The homes of a sluice that was started with `started` and runs as an
    /// account whose home is `account`.
    fn two(started: &Path, account: &Path) -> Homes {
        Homes {
            account: Some(Ok(account.to_path_buf())),
            ..Homes::one(Some(started))
        }
    }

    /// Each place of the list and of `deny` that is given by `~` is kept in
    /// the home that sluice was started with and in its account's, beside the
    /// folders that its variables moved, and a refusal in either is named
    /// alike. The grant is the one of a sluice whose two homes are one.
    #[test]
    fn each_place_is_kept_in_the_accounts_home_too() {
        let (started, account) = (
            Path::new("/no-such-folder/a"),
            Path::new("/no-such-folder/b"),
        );
        let of = |homes: &Homes| {
            let instance = Instance::read_in(
                "[credentials]\ndeny = [\"~/.acme/deploy\", \"/keys/deploy\"]\n",
                None,
                4,
                4,
                crate::instance::HostMemory::all(1 << 30),
                homes,
            )
            .unwrap();
            let var = |name: &str| (name == "XDG_CONFIG_HOME").then(|| "/moved".into());
            Kept::of(homes, var, &instance, Path::new("/repo/.git"))
        };
        let both = of(&two(started, account));
        let text = both.seatbelt(None, false);
        let listed = LIST
            .iter()
            .flat_map(|l| l.paths.iter().map(|p| (l.name, *p)));
        let places = listed.chain([("~/.acme/deploy", "~/.acme/deploy")]);
        for (name, under) in places.filter_map(|(n, p)| Some((n, p.strip_prefix("~/")?))) {
            for home in [started, account] {
                let at = home.join(under);
                let rule = format!(
                    "(deny file-read* file-write* (subpath \"{}\"))",
                    at.display()
                );
                assert!(text.lines().any(|l| l == rule), "{rule}: {text}");
                let read = refusal("file-read-data", &at.join("made").to_string_lossy());
                assert_eq!(both.name_of(&read), Some(name), "{read:?}");
            }
        }
        for at in ["/moved/gh/hosts.yml", "/keys/deploy"] {
            assert!(
                text.contains(&format!("(subpath \"{at}\")")),
                "{at}: {text}"
            );
        }
        let above = "(deny file-write-unlink file-clone (literal \"/no-such-folder/b/.config\"))";
        assert!(text.lines().any(|l| l == above), "{text}");

        let one = of(&Homes::one(Some(started)));
        assert_eq!(of(&two(started, started)), one);
        assert_eq!(
            both.seatbelt(Some("m"), true),
            one.seatbelt(Some("m"), true)
        );
    }

    /// A run whose checks get the home of the command that asked for it is
    /// kept from each place there too, and from those that this command's own
    /// variables name. The grant is the same, with a `deny` among its places.
    #[test]
    fn each_place_is_kept_in_the_home_of_the_command_that_asked() {
        let (started, account) = (
            Path::new("/no-such-folder/a"),
            Path::new("/no-such-folder/b"),
        );
        let run = BTreeMap::from([
            ("HOME".to_string(), "/no-such-folder/c".to_string()),
            ("DOCKER_CONFIG".to_string(), "/no-such-folder/d".to_string()),
            (
                "XDG_CONFIG_HOME".to_string(),
                "/no-such-folder/e".to_string(),
            ),
            ("XDG_DATA_HOME".to_string(), "/no-such-folder/f".to_string()),
            (
                "XDG_CACHE_HOME".to_string(),
                "/no-such-folder/g".to_string(),
            ),
            (
                "XDG_RUNTIME_DIR".to_string(),
                "/no-such-folder/h".to_string(),
            ),
            ("SSH_AUTH_SOCK".to_string(), "/no-such-folder/i".to_string()),
        ]);
        let homes = Homes {
            account: Some(Ok(account.into())),
            started: Some(started.into()),
            ..Homes::of_run(&run)
        };
        let of = |homes: &Homes| {
            let instance = Instance {
                credentials: crate::instance::Credentials {
                    deny: vec![Denied {
                        at: started.join(".acme/deploy"),
                        under_home: Some(".acme/deploy".into()),
                    }],
                    give: Vec::new(),
                },
                ..plain()
            };
            Kept::of(homes, |_| None, &instance, Path::new("/repo/.git"))
        };
        let kept = of(&homes);
        let text = kept.seatbelt(None, false);
        for home in ["a", "b", "c"] {
            for under in [".ssh", ".docker/config.json", ".acme/deploy"] {
                let at = format!("(subpath \"/no-such-folder/{home}/{under}\")");
                assert!(text.contains(&at), "{at}: {text}");
            }
        }
        for (at, name) in [
            ("d/config.json", "a registry's sign-in"),
            ("e/gh/hosts.yml", "a forge's sign-in"),
            ("f/keyrings", KEY_STORE),
            ("g/git/credential", "git's sign-ins"),
            ("h/ssh-agent", AGENT),
            ("i", AGENT),
        ] {
            let at = format!("/no-such-folder/{at}");
            assert!(
                text.contains(&format!("(subpath \"{at}\")")),
                "{at}: {text}"
            );
            assert_eq!(kept.name_of(&refusal("file-read-data", &at)), Some(name));
        }
        assert_eq!(kept.refused(), None);
        let one = of(&Homes::one(Some(started)));
        assert_eq!(
            kept.seatbelt(Some("m"), true),
            one.seatbelt(Some("m"), true)
        );
        // A home that is no whole path is none of a run's.
        let relative = BTreeMap::from([("HOME".to_string(), "c".to_string())]);
        assert_eq!(Homes::of_run(&relative).asked, None);
    }

    /// No run starts with a home that a `deny` under `~` holds whole, or in
    /// which the file that the settings give it is kept, and the reason names
    /// the key. A run of another repository, which is not given the file,
    /// starts.
    #[test]
    fn a_run_is_refused_a_home_that_the_settings_cannot_be_read_in() {
        let settings = "[credentials]\ndeny = [\"~/drives\"]\n\n[[credentials.give]]\n\
                        repository = \"/code/one\"\nfile = \"/no-such-folder/c/.ssh/made\"\n\
                        variable = \"ACME_FILE\"\n";
        let started = Homes::one(Some(Path::new("/no-such-folder/a")));
        let memory = crate::instance::HostMemory::all(1 << 30);
        let instance = Instance::read_in(settings, None, 4, 4, memory, &started).unwrap();
        let of = |asked: &str, common: &str| {
            let homes = Homes {
                asked: Some(asked.into()),
                ..started.clone()
            };
            Kept::of(&homes, |_| None, &instance, Path::new(common))
        };
        for (asked, common, says) in [
            (
                "/no-such-folder/a/drives/one",
                "/code/two",
                "[credentials] deny \"~/drives\"",
            ),
            (
                "/no-such-folder/c",
                "/code/one",
                "[[credentials.give]] file of ACME_FILE is of the keys of ssh",
            ),
        ] {
            let kept = of(asked, common);
            let why = kept.refused().expect("refused");
            assert!(why.contains(says), "{why}");
            let file = Path::new("/no-such-folder/hold.sb");
            let hold = kept.hold_as(&Found::Unlooked, Machine::Shared, file, None);
            assert_eq!(hold.unwrap_err().to_string(), why);
        }
        assert_eq!(of("/no-such-folder/c", "/code/two").refused(), None);
    }

    /// Where a variable names the folder of the user's running services, the
    /// sockets in the system's own folder are kept beside those in it, and
    /// the grant is the same.
    #[test]
    fn the_systems_folder_of_running_services_is_kept_beside_a_moved_one() {
        let of = |moved: bool| {
            let var = |name: &str| (moved && name == "XDG_RUNTIME_DIR").then(|| "/moved".into());
            let homes = Homes::one(Some(Path::new("/no-such-folder/me")));
            Kept::of(&homes, var, &plain(), Path::new("/repo/.git"))
        };
        let (kept, usual) = (of(true), of(false));
        let users = format!("/run/user/{}", nix::unistd::Uid::current());
        for socket in ["bus", "ssh-agent", "gnupg/made"] {
            for folder in ["/moved", users.as_str()] {
                let asked = refusal("network-outbound", &format!("{folder}/{socket}"));
                assert!(kept.name_of(&asked).is_some(), "{asked:?}");
            }
        }
        assert_eq!(kept.seatbelt(None, true), usual.seatbelt(None, true));
    }

    /// On Linux too, a run finds nothing at a place of either home. Where the
    /// system's record of users gives no home, a run starts and is kept from
    /// the places of the home that sluice was started with.
    #[test]
    fn bubblewrap_hides_a_place_in_the_accounts_home_too() {
        crate::in_kit(|kit, _| {
            let root = std::fs::canonicalize(kit.state()).unwrap();
            let (started, account) = (root.join("started"), root.join("account"));
            for home in [&started, &account] {
                std::fs::create_dir_all(home.join(".ssh")).unwrap();
                std::fs::write(home.join(".npmrc"), "made").unwrap();
            }
            let of = |homes: &Homes| Kept::of(homes, |_| None, &plain(), Path::new("/repo/.git"));
            let bwrap = Found::Way(Way::Bubblewrap("/bin/bwrap".into()));
            let file = root.join("credentials.sb");
            let hold = |kept: Kept| kept.hold_as(&bwrap, Machine::Shared, &file, None);
            let words = hold(of(&two(&started, &account))).unwrap();
            for home in [&started, &account] {
                let at = |under: &str| home.join(under).to_string_lossy().into_owned();
                let hides = |words: &[String], hidden: &[&str]| {
                    words.windows(hidden.len()).any(|w| w == hidden)
                };
                assert!(hides(&words, &["--tmpfs", &at(".ssh")]), "{words:?}");
                let file = ["--ro-bind", "/dev/null", &at(".npmrc")];
                assert!(hides(&words, &file), "{words:?}");
            }
            let none = Homes {
                account: Some(Err("no record".into())),
                ..Homes::one(Some(&started))
            };
            let words = hold(of(&none)).unwrap();
            let at = started.join(".ssh").to_string_lossy().into_owned();
            assert!(words.contains(&at), "{words:?}");
        })
    }

    /// Every run is kept from the socket on which sluice's host process takes
    /// commands, wherever the state folder is, and from no other of its
    /// sockets: the git hook's stays open, in a folder that no rule names.
    #[test]
    fn a_run_is_kept_from_the_hosts_socket_and_left_the_hooks() {
        let home = Path::new("/no-such-folder/me");
        let scratch = |name: &str| {
            (name == crate::profiles::places::USER_SCRATCH_VAR)
                .then(|| PathBuf::from("/no-such-folder/u"))
        };
        let moved = |name: &str| match name {
            "XDG_STATE_HOME" => Some("/no-such-folder/state".into()),
            _ => scratch(name),
        };
        let of = |var: &dyn Fn(&str) -> Option<PathBuf>| {
            Kept::of(
                &Homes::one(Some(home)),
                var,
                &plain(),
                Path::new("/repo/.git"),
            )
        };
        let (one, two) = (of(&scratch), of(&moved));
        let mut sockets = Vec::new();
        for (kept, state) in [
            (&one, "/no-such-folder/me/.local/state"),
            (&two, "/no-such-folder/state"),
        ] {
            let (commands, hook) =
                crate::host_process::Paths::sockets_from_env(|name| match name {
                    "XDG_STATE_HOME" => Some(state.into()),
                    _ => scratch(name).map(PathBuf::into_os_string),
                })
                .unwrap();
            let text = kept.seatbelt(Some("m1"), false);
            let rule = format!(
                "(deny network-outbound (remote unix-socket (subpath \"{}\")) \
                 (with message \"m1\"))",
                commands.display()
            );
            assert!(text.lines().any(|l| l == rule), "{rule}: {text}");
            assert!(!text.contains("/no-such-folder/u/git"), "{text}");
            assert_eq!(kept.hook(), Some(hook.as_path()));
            // A sandboxed run is told of its own door, for the hook of this
            // host process alone.
            let door = hook.with_file_name("door.sock");
            let mut env = BTreeMap::new();
            kept.at_door(&mut env, &door);
            let told = std::ffi::OsStr::new(&env[DOOR_VAR]);
            assert_eq!(told_door(&hook, told), Some(door.clone()));
            assert_eq!(told_door(&commands, told), None);
            // The sandbox refuses it the common socket and another's door.
            for at in [&hook, &door] {
                let refused = refusal("network-outbound", &at.to_string_lossy());
                assert_eq!(kept.name_of(&refused), Some(HOST));
            }
            let refused = refusal("network-outbound", &commands.to_string_lossy());
            assert_eq!(kept.name_of(&refused), Some(HOST));
            sockets.push(commands);
        }
        assert_ne!(sockets[0], sockets[1]);
        assert_eq!(one.seatbelt(None, true), two.seatbelt(None, true));
    }

    /// Every run is kept from the socket of each host process of the user's
    /// that answers, whatever its state folder, and from none that nobody
    /// answers on, which a check's own sluice left. The grant is the same.
    #[test]
    fn a_run_is_kept_from_every_answering_host_process() {
        crate::in_kit(|kit, _| {
            let user = kit.state().join("u");
            std::fs::create_dir_all(&user).unwrap();
            let user = std::fs::canonicalize(&user).unwrap();
            let of = || {
                let var = |name: &str| {
                    (name == crate::profiles::places::USER_SCRATCH_VAR).then(|| user.clone())
                };
                let home = Path::new("/no-such-folder/me");
                Kept::of(
                    &Homes::one(Some(home)),
                    var,
                    &plain(),
                    Path::new("/repo/.git"),
                )
            };
            let alone = of();
            let (live, left) = (user.join("host-a.sock"), user.join("host-b.sock"));
            let _answers = std::os::unix::net::UnixListener::bind(&live).unwrap();
            drop(std::os::unix::net::UnixListener::bind(&left).unwrap());
            let kept = of();
            let asked = |at: &Path| refusal("network-outbound", &at.to_string_lossy());
            assert_eq!(alone.name_of(&asked(&live)), None);
            assert_eq!(kept.name_of(&asked(&live)), Some(HOST));
            assert_eq!(kept.name_of(&asked(&left)), None);
            assert_eq!(kept.seatbelt(None, true), alone.seatbelt(None, true));
        })
    }

    /// A run is told where the person moved the state folder to, and of no
    /// folder where it is the default one. What it is told holds for the
    /// host's home, and for no home that a check makes.
    #[test]
    fn a_run_is_told_of_a_moved_state_folder() {
        let home = Path::new("/no-such-folder/me");
        let told = |state: Option<&str>| {
            let var = |name: &str| (name == "XDG_STATE_HOME").then(|| state.map(PathBuf::from));
            let kept = Kept::of(
                &Homes::one(Some(home)),
                |name| var(name).flatten(),
                &plain(),
                Path::new("/repo/.git"),
            );
            let mut env = BTreeMap::new();
            kept.environment(&mut env);
            env.remove(STATE_VAR)
        };
        assert_eq!(told(None), None);
        assert_eq!(told(Some("/no-such-folder/me/.local/state")), None);
        let moved = told(Some("/no-such-folder/state")).expect("told");
        let named = |home: &str| told_state(home.as_ref(), moved.as_ref());
        assert_eq!(
            named("/no-such-folder/me"),
            Some("/no-such-folder/state".into())
        );
        assert_eq!(named("/no-such-folder/checks-own"), None);
    }

    /// Two homes, one with a key of its own to sign with and folders that
    /// its person moved, give the grant the same text.
    #[test]
    fn one_list_is_one_text_of_the_grant_wherever_the_home_is() {
        let roles = |kept: &Kept| kept.seatbelt(Some("m"), true);
        let signs = Instance {
            signing: Some(Signing {
                signer: "box".into(),
                key: "/keys/box".into(),
            }),
            ..plain()
        };
        let moved = Kept::of(
            &Homes::one(Some(Path::new("/no-such-folder/you"))),
            |name| match name {
                "XDG_CONFIG_HOME" => Some("/moved".into()),
                "SSH_AUTH_SOCK" => Some("/agents/ssh.sock".into()),
                _ => None,
            },
            &signs,
            Path::new("/repo/.git"),
        );
        let text = moved.seatbelt(None, false);
        assert!(text.contains("(subpath \"/keys/box\")"), "{text}");
        assert!(
            text.contains("(remote unix-socket (subpath \"/agents/ssh.sock\"))"),
            "{text}"
        );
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
            // The last rule that matches decides, so `ps` starts and `sudo`
            // does not.
            assert!(profile.ends_with(PS), "{profile}");
            // Beside it and the first, a hold on the run's own processes alone
            // is allowed.
            assert_eq!(profile.matches("(allow ").count(), 8, "{profile}");
            let own = profile.matches("(target self))").count()
                + profile.matches("(target same-sandbox))").count();
            assert_eq!(own, 6, "{profile}");
            assert_eq!(
                kept.hold(Machine::RunsOwn, &file, None).unwrap(),
                Vec::<String>::new()
            );
        })
    }

    /// The service that macOS's TLS asks is the one thing that the tools'
    /// hold gives over a check's, and every key store's file stays shut there.
    #[test]
    fn the_tools_hold_opens_one_service_and_no_key_stores_file() {
        assert!(KEY_STORE_SERVICES.contains(&CERTIFICATES_SERVICE));
        let opened: Vec<&str> = TOOLS_HOLD
            .lines()
            .filter(|l| !l.starts_with("(deny "))
            .collect();
        let service = format!("(allow mach-lookup (global-name \"{CERTIFICATES_SERVICE}\"))");
        assert_eq!(opened, [service]);
        for shut in ["(subpath \"/Library/Keychains\")", "(regex #\"\\."] {
            assert!(TOOLS_HOLD.contains(shut), "{shut}: {TOOLS_HOLD}");
        }
        crate::in_kit(|kit, _| {
            let file = kit.state().join("tools.sb");
            let kept = kept(Path::new("/no-such-folder/me"));
            let none = kept.hold_for_tools(Machine::RunsOwn, &file).unwrap();
            assert!(none.is_empty() && !file.exists());
        })
    }

    /// A computer that cannot hold a run starts nothing of a repository's:
    /// the hold is an error that names what is missing and what installs it.
    /// A machine made for the one run is asked for no hold.
    #[test]
    fn a_computer_that_cannot_hold_a_run_starts_none() {
        crate::in_kit(|kit, _| {
            let folder = kit.state().join("programs");
            std::fs::create_dir_all(&folder).unwrap();
            let found = Found::of(bwrap_on(folder.as_os_str()).map(Way::Bubblewrap));
            let why = "this computer cannot keep its credentials from the checks, so it runs \
                       none: `bwrap` is missing from sluice's PATH; the system's package \
                       `bubblewrap` installs it, and sluice's NixOS module does";
            assert_eq!(found.why(), Some(why));
            let file = kit.state().join("credentials.sb");
            let kept = kept(Path::new("/no-such-folder/me"));
            let hold = |found: &Found, machine| kept.hold_as(found, machine, &file, None);
            let refused = hold(&found, Machine::Shared).unwrap_err();
            assert_eq!(refused.to_string(), why);
            assert!(hold(&found, Machine::RunsOwn).unwrap().is_empty());

            // Once it is there, a run is held by it.
            std::fs::write(folder.join("bwrap"), "").unwrap();
            let found = Found::of(bwrap_on(folder.as_os_str()).map(Way::Bubblewrap));
            assert_eq!(found.why(), None);
            let words = hold(&found, Machine::Shared).unwrap();
            assert_eq!(words[0], folder.join("bwrap").to_string_lossy());
        })
    }

    fn refusal(operation: &str, target: &str) -> Refusal {
        Refusal {
            process: "cat".into(),
            operation: operation.into(),
            target: target.into(),
        }
    }

    /// The computer's settings add a place for every repository, and tell one
    /// repository's runs alone where a file made for them is. Every open run
    /// is kept from the same places, and none is told where an agent is.
    #[test]
    fn a_given_file_is_told_to_one_repository_and_every_run_is_kept_from_the_same() {
        let home = Path::new("/no-such-folder/me");
        let instance = Instance::from_text(
            "[credentials]\ndeny = [\"~/.acme/deploy\"]\n\n[[credentials.give]]\n\
             repository = \"~/code/one\"\nfile = \"~/.acme/reads\"\nvariable = \"ACME_FILE\"\n",
            None,
            4,
            4,
            crate::instance::HostMemory::all(1 << 30),
            Some(home),
        )
        .unwrap();
        let of = |common: &str| {
            Kept::of(
                &Homes::one(Some(home)),
                |_| None,
                &instance,
                &home.join(common),
            )
        };
        let given = |kept: &Kept| {
            let mut env = BTreeMap::from([
                ("PATH".to_string(), "/bin".to_string()),
                ("SSH_AUTH_SOCK".to_string(), "/agents/ssh.sock".to_string()),
            ]);
            kept.environment(&mut env);
            env.into_iter().collect::<Vec<_>>()
        };
        let path = ("PATH".to_string(), "/bin".to_string());
        let file = home.join(".acme/reads");
        let reads = refusal("file-read-data", &file.to_string_lossy());
        for one in [of("code/one/.git"), of("code/one")] {
            assert_eq!(
                given(&one),
                [
                    ("ACME_FILE".to_string(), file.to_string_lossy().into_owned()),
                    path.clone()
                ]
            );
            assert_eq!(one.name_of(&reads), None);
            assert!(!one.seatbelt(None, false).contains("/.acme/reads"));
        }
        let two = of("code/two/.git");
        assert_eq!(given(&two), [path]);
        assert_eq!(
            two.seatbelt(None, false),
            of("code/one/.git").seatbelt(None, false)
        );
        for kept in [of("code/one/.git"), two] {
            let deploys = refusal("file-read-data", "/no-such-folder/me/.acme/deploy");
            assert_eq!(kept.name_of(&deploys), Some("~/.acme/deploy"));
        }
    }

    /// A refusal is named by the credential that it kept the run from, and
    /// one of anything else by none.
    #[test]
    fn a_refusal_names_the_credential_that_it_kept() {
        let kept = kept(Path::new("/no-such-folder/me"));
        for (operation, target, name) in [
            (
                "file-read-data",
                "/no-such-folder/me/.ssh/id_ed25519",
                Some("the keys of ssh"),
            ),
            ("mach-lookup", "com.apple.SecurityServer", Some(KEY_STORE)),
            ("mach-lookup", "com.example.other", None),
            ("mach-lookup", "com.apple.authd (xpc)", Some(RIGHTS)),
            ("process-exec*", "/usr/bin/sudo", Some(RIGHTS)),
            ("process-exec*", LAUNCHCTL, None),
            (
                "network-outbound",
                "/private/tmp/com.apple.launchd.a1/Listeners",
                Some(AGENT),
            ),
            (
                "network-outbound",
                "/private/tmp/ssh-a1/agent.12",
                Some(AGENT),
            ),
            (
                "network-outbound",
                "/private/var/folders/a/b/T/ssh-a1/agent.12",
                Some(AGENT),
            ),
            // An agent that a test starts in the run's own scratch folder.
            (
                "network-outbound",
                "/private/tmp/run/x/ssh-a1/agent.12",
                None,
            ),
            ("network-outbound", "/private/tmp/db/server.sock", None),
            ("file-write-create", "/no-such-folder/me/.cache/x", None),
        ] {
            assert_eq!(kept.name_of(&refusal(operation, target)), name, "{target}");
        }
    }

    /// bubblewrap hides a folder behind an empty one and a file or a socket
    /// behind an empty file, and is told of nothing that is not there, nor
    /// of what a hidden folder already holds.
    #[test]
    fn bubblewrap_hides_what_is_there() {
        crate::in_kit(|kit, _| {
            let root = kit.state().join("hides");
            std::fs::create_dir_all(root.join("a")).unwrap();
            std::fs::write(root.join("a/key"), "made").unwrap();
            std::fs::write(root.join("b"), "made").unwrap();
            std::fs::create_dir_all(root.join("ssh-1")).unwrap();
            let at = |p: &str| root.join(p).to_string_lossy().into_owned();
            let paths = ["a", "a/key", "b", "gone"].map(|p| root.join(p));
            let words = bubblewrap(Path::new("/bin/bwrap"), &paths);
            let want: Vec<String> = ["/bin/bwrap"]
                .into_iter()
                .chain(BUBBLEWRAP)
                .map(String::from)
                .chain(["--tmpfs".into(), at("a")])
                .chain(["--ro-bind".into(), "/dev/null".into(), at("b"), "--".into()])
                .collect();
            assert_eq!(words, want);
            assert!(!root.join("gone").exists());
            assert_eq!(agents_folders(&root), [root.join("ssh-1")]);
        })
    }
}
