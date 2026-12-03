//! See the module's line in `main.rs`.
//!
//! The GitHub seam's contract: sluice's real client, hyper over a
//! connection, against the fake GitHub served over HTTP. The main paths of
//! `sluice forge check`, of a `sluice submit` to a branch that takes pull
//! requests, and of the binary's command line. What sluice decides of
//! GitHub's answers is proven by the units in `src/profiles/github/`, over
//! the same fake in the test's own process.

#[path = "../profiles/forge/github.rs"]
mod github;

use std::process::{Command, Output};

use chrono::{TimeDelta, Utc};
use serde_json::json;
use sluice::profiles::github::forge::Forge as _;
use sluice::profiles::github::kept::Kept;
use sluice::profiles::github::{App, Bearer};
use sluice::profiles::Tokens;
use sluice::retry::Policy;

use crate::support;

const KEY: &[u8] = include_bytes!("../profiles/forge/test-key.pem");

fn text(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

/// The `Authorization` of each call the fake took to `path`.
fn authorized(gh: &github::GitHub, path: &str) -> Vec<String> {
    gh.api
        .requests()
        .into_iter()
        .filter(|r| r.path == path)
        .map(|r| r.header("Authorization").unwrap_or_default().to_string())
        .collect()
}

/// The GitHub seam's contract over HTTP: sluice's real client against the
/// fake GitHub on a port of its own, each step what the client does over a
/// connection. A read sent with the installation's token, its JSON read
/// whole; a write's body sent whole; a list read by its page; a second
/// read sent with the ETag the host keeps and GitHub's 304 read as the
/// kept answer; the allowance GitHub's headers name read from them; a
/// redirect taken as GitHub's answer and never followed; a connection
/// never made judged never sent; and a connection cut once the call was
/// sent judged as maybe taken, so it is read back before it is made again.
#[test]
fn the_github_seam_over_http() {
    support::in_kit(|kit| {
        let files = support::folder(&kit, "forge-contract");
        let state = support::folder(&kit, "forge-contract-state");
        let gh = github::GitHub::start(&github::file(&files), None);
        let repo = github::repo();
        let n = gh
            .forge
            .open_by("ann", "main", "unit/a", "aaa", false, None)
            .unwrap();
        let app = |policy: Policy| {
            App::new(
                github::APP,
                KEY,
                gh.url(),
                Box::new(Utc::now),
                std::sync::Arc::new(policy),
            )
            .unwrap()
            .keeping(Kept::new(&state))
        };
        let on = app(Policy::command().recording());

        // A read, with the installation's token bought by the app's JWT.
        let pull = on.pull(&repo, n).unwrap().unwrap();
        assert_eq!((pull.head.as_str(), pull.author.as_str()), ("aaa", "ann"));
        let path = format!("/repos/o/r/pulls/{n}");
        assert_eq!(
            authorized(&gh, &path),
            [format!("Bearer {}", github::TOKEN)]
        );
        let bought = format!("/app/installations/{}/access_tokens", github::INSTALLATION);
        let jwt = &authorized(&gh, &bought)[0];
        assert!(jwt.starts_with("Bearer ey"), "{jwt}");

        // A write, its body sent whole.
        on.comment(&repo, n, "posted over HTTP").unwrap();
        let comments = gh.forge.held().unwrap().comments[&n].clone();
        assert_eq!(comments.len(), 1);
        assert_eq!(comments[0].body, "posted over HTTP");

        // A list by its page, and its second read conditional on the first.
        let list = "/repos/o/r/pulls?state=open";
        let first = on.pulls(&repo, "main").unwrap();
        let again = on.pulls(&repo, "main").unwrap();
        assert_eq!(first, again);
        let sent: Vec<_> = gh
            .api
            .requests()
            .into_iter()
            .filter(|r| r.path.starts_with(list))
            .collect();
        assert_eq!(sent.len(), 2);
        assert!(
            sent[0].path.contains("per_page=100&page=1"),
            "{}",
            sent[0].path
        );
        assert_eq!(sent[0].header("If-None-Match"), None);
        assert!(sent[1].header("If-None-Match").is_some(), "{:?}", sent[1]);
        assert_eq!(gh.answered("GET", list, 304), 1);

        // The allowance GitHub's headers say is spent, read from them.
        let reset = Utc::now() + TimeDelta::minutes(20);
        gh.trouble(
            "GET",
            &path,
            1,
            github::Trouble::Limited {
                status: 403,
                headers: vec![
                    ("x-ratelimit-remaining".into(), "0".into()),
                    ("x-ratelimit-reset".into(), reset.timestamp().to_string()),
                    ("x-ratelimit-resource".into(), "core".into()),
                ],
                body: json!({ "message": "API rate limit exceeded for installation ID 7." }),
            },
        );
        let round = app(Policy::round().recording());
        let e = round.pull(&repo, n).unwrap_err();
        let limited = sluice::retry::limited(&e).expect("a spent allowance");
        assert_eq!(limited.until.timestamp(), reset.timestamp());
        std::fs::remove_dir_all(state.join("forge/pauses")).unwrap();

        // A redirect: GitHub's answer, never followed.
        let moved = format!("{}/repositories/42/pulls/{n}", gh.url());
        gh.trouble(
            "GET",
            &path,
            1,
            github::Trouble::Limited {
                status: 301,
                headers: vec![("Location".into(), moved)],
                body: json!({ "message": "Moved Permanently" }),
            },
        );
        let e = format!("{:#}", on.get(&path, Bearer::Repo(&repo)).unwrap_err());
        assert!(
            e.starts_with(&format!("GET {path}: 301 Moved Permanently")),
            "{e}"
        );
        assert_eq!(gh.calls("GET", "/repositories/"), 0);

        // A connection never made: judged never sent, so it is tried again
        // with no read first, and fails as never sent, not as maybe taken.
        let made = format!("/repos/o/r/issues/{n}/comments");
        let tokens = Tokens::default();
        app(Policy::command().recording())
            .holding(tokens.clone())
            .token(&repo)
            .unwrap();
        let nowhere = App::new(
            github::APP,
            KEY,
            "http://127.0.0.1:0",
            Box::new(Utc::now),
            std::sync::Arc::new(Policy::command().recording()),
        )
        .unwrap()
        .holding(tokens);
        let e = nowhere.comment(&repo, n, "never sent").unwrap_err();
        assert!(!sluice_seams::unanswered(&e), "{e:#}");
        let (posts, reads) = (gh.calls("POST", &made), gh.calls("GET", &made));

        // A connection cut once the call was sent: read back, and not made
        // again since GitHub took it.
        gh.trouble("POST", &made, 1, github::Trouble::Cut { taken: true });
        on.comment(&repo, n, "cut once sent").unwrap();
        assert_eq!(gh.calls("POST", &made), posts + 1);
        assert_eq!(gh.calls("GET", &made), reads + 1, "read back once");
        let bodies: Vec<String> = gh.forge.held().unwrap().comments[&n]
            .iter()
            .map(|c| c.body.clone())
            .collect();
        assert_eq!(bodies, ["posted over HTTP", "cut once sent"]);
    });
}

/// The binary's command line: help and the version exit 0 and print
/// them; a flag sluice cannot read exits 64, naming it on stderr and
/// printing nothing on stdout. The command line is read before any
/// repository is opened, so nothing else runs.
#[test]
fn the_command_line_is_read_before_anything_runs() {
    support::in_kit(|kit| {
        let programs = support::programs(&kit);
        let sluice = |args: &[&str]| {
            let mut c = Command::new(env!("CARGO_BIN_EXE_sluice"));
            support::isolated(&mut c, &kit).args(args);
            programs.output("sluice", c).unwrap()
        };
        for args in [&["--help"][..], &["submit", "--help"], &["--version"]] {
            let out = sluice(args);
            assert_eq!(out.status.code(), Some(0), "{args:?}: {}", text(&out));
            assert!(!out.stdout.is_empty(), "{args:?}");
        }
        let out = sluice(&["status", "--stat", "x"]);
        assert_eq!(out.status.code(), Some(sluice::USAGE), "{}", text(&out));
        assert!(out.stdout.is_empty(), "{}", text(&out));
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(err.contains("--stat"), "{err}");
    });
}

/// What needs git, in the check-tools tier.
#[cfg(feature = "tools")]
mod tools {
    use super::*;
    use std::path::Path;
    use std::process::Stdio;
    use support::Repo;
    use weir_resident::kit::Kit;

    /// GitHub as a credential command's token reaches it: the token is
    /// app 4242's bot's, reaches `o/r`, may push there, and `main`'s
    /// ruleset lets only the app through, which the operator's token
    /// alone is shown.
    fn reached_by_a_command() -> support::fake_http::Fake {
        use support::fake_http::json as answer;
        use support::http::Request;
        support::fake_http::Fake::start(|r: &Request| {
            let path = r.path.as_str();
            if path == "/graphql" {
                return answer(
                    200,
                    json!({ "data": { "viewer": { "login": "sluice-test[bot]" } } }),
                );
            }
            if path == "/apps/sluice-test" {
                return answer(200, json!({ "id": github::APP, "slug": "sluice-test" }));
            }
            if path.starts_with("/installation/repositories") {
                return answer(
                    200,
                    json!({ "total_count": 1, "repository_selection": "selected",
                            "repositories": [{ "full_name": "o/r" }] }),
                );
            }
            if path == "/o/r.git/info/refs?service=git-receive-pack" {
                return (200, vec![], String::new());
            }
            if path == "/repos/o/r/rules/branches/main" {
                return answer(200, json!([{ "type": "update", "ruleset_id": 11 }]));
            }
            if path.starts_with("/repos/o/r/rulesets/11") {
                let mut set = json!({ "id": 11, "name": "ruleset 11" });
                if r.header("Authorization") == Some("Bearer operator") {
                    set["bypass_actors"] = json!([{
                        "actor_id": github::APP, "actor_type": "Integration", "bypass_mode": "always"
                    }]);
                }
                return answer(200, set);
            }
            answer(404, json!({ "message": "Not Found" }))
        })
    }

    /// `sluice forge check main` on a host whose `[forge]` names, in place
    /// of the app's key, a credential command: the real command is started
    /// as git starts a credential helper, its operation after its
    /// arguments and what is asked on its standard input, and the check
    /// says the command gives a token for `o/r` and the ruleset lets only
    /// the app through, says nothing of a key, and exits 0 (record 0108).
    #[test]
    fn sluice_forge_check_starts_the_hosts_credential_command() {
        support::in_kit(|kit| {
            let repo = Repo::new(&kit, "forge-check");
            repo.write(
                ".config/sluice.toml",
                "[tests]\nrunner = \"command\"\ncommand = \"true\"\n\n[branches.main]\nremote = \"origin\"\n",
            );
            repo.git(&["add", "-A"]);
            repo.git(&["commit", "-q", "-m", "sluice's policy"]);
            let _bare = repo.bare_origin();
            repo.git(&["remote", "set-url", "origin", "https://github.com/o/r.git"]);
            let config = support::folder(&kit, "forge-check-config");
            let dir = config.join("sluice");
            std::fs::create_dir_all(&dir).unwrap();
            let script = dir.join("token-helper");
            {
                use std::io::Write;
                use std::os::unix::fs::OpenOptionsExt;
                let mut f = std::fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .mode(0o755)
                    .open(&script)
                    .unwrap();
                let body = format!(
                    "#!/bin/sh\necho \"$@\" > {d}/args\ncat > {d}/input\n\
                     case \"$*\" in *get) echo password=token-1 ;; esac\nexit 0\n",
                    d = dir.display()
                );
                f.write_all(body.as_bytes()).unwrap();
                f.sync_all().unwrap();
            }
            std::fs::write(
                dir.join("config.toml"),
                format!(
                    "[forge]\napp_id = {}\ncredential = [{:?}, \"--app\", \"sluice\"]\n",
                    github::APP,
                    script.display().to_string()
                ),
            )
            .unwrap();
            let fake = reached_by_a_command();
            let mut c = Command::new(env!("CARGO_BIN_EXE_sluice"));
            support::isolated(&mut c, &kit)
                .current_dir(repo.dir())
                .args(["forge", "check", "main"])
                .env("XDG_CONFIG_HOME", &config)
                .env("XDG_STATE_HOME", &config)
                .env("SLUICE_FORGE_API", fake.url())
                .env("GH_TOKEN", "operator")
                .env_remove("GITHUB_TOKEN")
                .env_remove("GIT_DIR");
            support::stops_host(&kit, &support::env_of(&c));
            let out = repo.programs().output("sluice", c).unwrap();
            let said = text(&out);
            assert_eq!(out.status.code(), Some(0), "{said}");
            assert!(said.contains("gives a token for o/r"), "{said}");
            assert!(
                said.contains(&format!("lets only app {} through", github::APP)),
                "{said}"
            );
            assert!(!said.contains("[forge] key"), "{said}");
            let args = std::fs::read_to_string(dir.join("args")).unwrap();
            let input = std::fs::read_to_string(dir.join("input")).unwrap();
            assert_eq!(args.trim_end(), "--app sluice get");
            assert_eq!(input, "protocol=https\nhost=github.com\npath=o/r\n\n");
        });
    }

    /// `sluice forge check` is a `forge-check` request (the change
    /// `sluices-clients-reach-sluice-host-alone`, design "The setup
    /// commands are asks of sluice host"): `sluice host` reads the branch,
    /// starts the host's credential command and calls the forge, and takes
    /// the operator's token from the command's `GH_TOKEN` alone. With a
    /// recording git, gh and credential command on the command's path, the
    /// command starts none of them, no `gh` starts at all, and the
    /// credential command runs under `sluice host`. A check from a command
    /// with no `GH_TOKEN` reads no token of the operator's, though the
    /// host's own environment holds one, and says to set `GH_TOKEN`.
    #[test]
    fn forge_check_runs_in_sluice_host() {
        support::in_kit(|kit| {
            let repo = Repo::new(&kit, "forge-in-host");
            repo.write(
                ".config/sluice.toml",
                "[tests]\nrunner = \"command\"\ncommand = \"true\"\n\n[branches.main]\nremote = \"origin\"\n",
            );
            repo.git(&["add", "-A"]);
            repo.git(&["commit", "-q", "-m", "sluice's policy"]);
            let _bare = repo.bare_origin();
            repo.git(&["remote", "set-url", "origin", "https://github.com/o/r.git"]);
            let config = support::folder(&kit, "forge-in-host-config");
            let dir = config.join("sluice");
            let bin = config.join("bin");
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::create_dir_all(&bin).unwrap();
            let log = config.join("started");
            let real_git = std::env::split_paths(&std::env::var_os("PATH").unwrap())
                .map(|d| d.join("git"))
                .find(|p| p.is_file())
                .unwrap();
            let script = |path: &Path, body: String| {
                std::fs::write(path, body).unwrap();
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
            };
            script(
                &bin.join("git"),
                format!(
                    "#!/bin/sh\nprintf 'git %s %s\\n' \"$PPID\" \"$*\" >> '{}'\nexec '{}' \"$@\"\n",
                    log.display(),
                    real_git.display()
                ),
            );
            script(
                &bin.join("gh"),
                format!(
                    "#!/bin/sh\nprintf 'gh %s %s\\n' \"$PPID\" \"$*\" >> '{}'\nexit 1\n",
                    log.display()
                ),
            );
            let helper = dir.join("token-helper");
            script(
                &helper,
                format!(
                    "#!/bin/sh\nprintf 'credential %s %s\\n' \"$PPID\" \"$*\" >> '{}'\n\
                     while IFS= read -r line && [ -n \"$line\" ]; do :; done\n\
                     case \"$*\" in *get) echo password=token-1 ;; esac\nexit 0\n",
                    log.display()
                ),
            );
            std::fs::write(
                dir.join("config.toml"),
                format!(
                    "[forge]\napp_id = {}\ncredential = [{:?}, \"--app\", \"sluice\"]\n",
                    github::APP,
                    helper.display().to_string()
                ),
            )
            .unwrap();
            let fake = reached_by_a_command();
            let path = std::env::join_paths(
                std::iter::once(bin.clone())
                    .chain(std::env::split_paths(&std::env::var_os("PATH").unwrap())),
            )
            .unwrap();
            let check = |token: Option<&str>| {
                let mut c = Command::new(env!("CARGO_BIN_EXE_sluice"));
                support::isolated(&mut c, &kit)
                    .current_dir(repo.dir())
                    .args(["forge", "check", "main"])
                    .env("PATH", &path)
                    .env("XDG_CONFIG_HOME", &config)
                    .env("XDG_STATE_HOME", &config)
                    .env("SLUICE_FORGE_API", fake.url())
                    .env_remove("GITHUB_TOKEN")
                    .env_remove("GIT_DIR")
                    .stdout(std::fs::File::create(config.join("said")).unwrap())
                    .stderr(std::fs::File::create(config.join("errors")).unwrap());
                match token {
                    Some(t) => c.env("GH_TOKEN", t),
                    None => c.env_remove("GH_TOKEN"),
                };
                support::stops_host(&kit, &support::env_of(&c));
                let mut child = support::started(&kit, "sluice", c);
                let pid = child.pid();
                let status = support::ended(&mut child);
                let said = std::fs::read_to_string(config.join("said")).unwrap()
                    + &std::fs::read_to_string(config.join("errors")).unwrap();
                (status, pid, said)
            };

            let (status, pid, said) = check(Some("operator"));
            assert_eq!(status.code(), Some(0), "{said}");
            assert!(said.contains("gives a token for o/r"), "{said}");
            assert!(
                said.contains(&format!("lets only app {} through", github::APP)),
                "{said}"
            );
            let started = std::fs::read_to_string(&log).unwrap_or_default();
            let starts: Vec<(&str, u32, &str)> = started
                .lines()
                .map(|l| {
                    let mut f = l.splitn(3, ' ');
                    (
                        f.next().unwrap_or(""),
                        f.next().and_then(|p| p.parse().ok()).unwrap_or(0),
                        f.next().unwrap_or(""),
                    )
                })
                .collect();
            assert!(starts.iter().all(|(what, _, _)| *what != "gh"), "{started}");
            assert!(
                starts.iter().all(|(_, parent, _)| *parent != pid),
                "the command started {started}"
            );
            assert!(
                starts.iter().any(|(what, _, _)| *what == "credential"),
                "the credential command ran: {started}"
            );

            let (status, _, said) = check(None);
            assert_eq!(status.code(), Some(1), "{said}");
            assert!(
                said.contains("no token of yours to read main's rulesets with")
                    && said.contains("set GH_TOKEN or GITHUB_TOKEN"),
                "{said}"
            );
            assert!(
                !std::fs::read_to_string(&log).unwrap().contains("gh "),
                "gh started"
            );
        });
    }

    /// `main` on GitHub, taking pull requests: a bare repository stands
    /// for GitHub's git, the fake GitHub on a port of its own for its API,
    /// and this host signs as `a`, one of the two signers the policy
    /// names, so it keeps `main` and takes its pull requests in (C.6; 137;
    /// design D28). Each is a folder of the kit's, and the kit holds the
    /// stop command of the host its commands start, which ends its runs.
    struct OnGitHub {
        repo: Repo,
        config: std::path::PathBuf,
        state: std::path::PathBuf,
        gh: github::GitHub,
    }

    /// The `[signing]` table of signer `name`, its key `key` written to
    /// `dir`.
    fn signing(name: &str, key: &ssh_key::PrivateKey, dir: &Path) -> String {
        let path = dir.join(format!("{name}.signing"));
        key.write_openssh_file(&path, ssh_key::LineEnding::LF)
            .unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
        format!(
            "[signing]\nsigner = \"{name}\"\nkey = {:?}\n",
            path.display().to_string()
        )
    }

    impl OnGitHub {
        fn new(kit: &Kit, name: &str) -> OnGitHub {
            use ssh_key::{Algorithm, PrivateKey};
            let keys = [
                PrivateKey::random(&mut rand_core::OsRng, Algorithm::Ed25519).unwrap(),
                PrivateKey::random(&mut rand_core::OsRng, Algorithm::Ed25519).unwrap(),
            ];
            let line =
                |p: &str, k: &PrivateKey| format!("{p} {}", k.public_key().to_openssh().unwrap());
            let policy = format!(
                "[tests]\nrunner = \"command\"\ncommand = \"true\"\n\n\
                 [signers.a]\nssh = \"{}\"\n\n[signers.b]\nssh = \"{}\"\n\n\
                 [branches.main]\nremote = \"origin\"\ntimeout = \"1m\"\ntrust = [\"a\", \"b\"]\n\n\
                 [branches.main.pull_requests]\n\n\
                 [branches.local]\ntimeout = \"1m\"\n",
                line("a", &keys[0]),
                line("b", &keys[1])
            );
            let repo = Repo::new(kit, name);
            repo.write(".config/sluice.toml", &policy);
            repo.git(&["add", "-A"]);
            repo.git(&["commit", "-q", "-m", "sluice's policy"]);
            repo.git(&["branch", "local", "main"]);
            let bare = repo.bare_origin();
            repo.git(&["remote", "set-url", "origin", "https://github.com/o/r.git"]);
            repo.git(&[
                "config",
                &format!("url.{}.insteadOf", bare.display()),
                "https://github.com/o/r.git",
            ]);
            let config = support::folder(kit, &format!("{name}-config"));
            let dir = config.join("sluice");
            std::fs::create_dir_all(&dir).unwrap();
            let key = dir.join("app.pem");
            std::fs::write(&key, KEY).unwrap();
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&key, std::fs::Permissions::from_mode(0o600)).unwrap();
            }
            std::fs::write(
                dir.join("config.toml"),
                format!(
                    "{}\n[runs]\nmax = 2\n\n[forge]\napp_id = {}\nkey = {:?}\n",
                    signing("a", &keys[0], &dir),
                    github::APP,
                    key.display().to_string()
                ),
            )
            .unwrap();
            let files = support::folder(kit, &format!("{name}-github"));
            let gh = github::GitHub::start(&github::file(&files), Some((&bare, &repo)));
            let g = OnGitHub {
                repo,
                config,
                state: support::folder(kit, &format!("{name}-state")),
                gh,
            };
            let command = g.command(env!("CARGO_BIN_EXE_sluice"), g.repo.dir());
            support::stops_host(kit, &support::env_of(&command));
            g
        }

        /// `program` in `dir`, this setup's host. The host process its
        /// commands start passes only when asked, so the rounds that run
        /// are the ones the test's commands ask for (design D14).
        fn command(&self, program: &str, dir: &Path) -> Command {
            let bin = Path::new(env!("CARGO_BIN_EXE_sluice")).parent().unwrap();
            let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
            let mut c = Command::new(program);
            support::isolated(&mut c, self.repo.kit())
                .current_dir(dir)
                .env("PATH", path)
                .env("SLUICE_ROUND_SLEEP", "record")
                .env("XDG_CONFIG_HOME", &self.config)
                .env("XDG_STATE_HOME", &self.state)
                .env("SLUICE_FORGE_API", self.gh.url())
                .env_remove("SLUICE_AGENT")
                .env_remove("GIT_DIR")
                .env_remove("GIT_WORK_TREE")
                .stdin(Stdio::null());
            c
        }

        /// `c`, a command of this setup's, run to its end through the
        /// kit's children.
        fn output(&self, c: Command) -> Output {
            self.repo.programs().output("sluice", c).unwrap()
        }

        /// A session's worktree on `unit/<name>` off `base`, with one
        /// commit of `file`.
        fn session(&self, name: &str, file: &str, base: &str) -> std::path::PathBuf {
            let dir = self.repo.dir().with_extension(format!("s-{name}"));
            let _ = std::fs::remove_dir_all(&dir);
            let branch = format!("unit/{name}");
            self.repo.git(&[
                "worktree",
                "add",
                "-q",
                "-b",
                &branch,
                dir.to_str().unwrap(),
                base,
            ]);
            std::fs::write(dir.join(file), "x\n").unwrap();
            let at = dir.to_str().unwrap();
            self.repo.git(&["-C", at, "add", "-A"]);
            self.repo
                .git(&["-C", at, "commit", "-q", "-m", &format!("Change {file}")]);
            dir
        }
    }

    /// An address that refuses each call: a command run with it as
    /// `SLUICE_FORGE_API` that read the forge itself would fail.
    const REFUSING: &str = "http://127.0.0.1:9";

    /// `sluice host`'s side of the forge: the resident's reads and writes
    /// to GitHub's fake over HTTP go through one store of tokens, which the
    /// host process hands every binding it makes, so across a submit and a
    /// wait it buys `o/r`'s token once (the forge-identity spec's "The host
    /// process gets a repository's token once for its hour"; record 0108 as
    /// amended 2026-11-19). The submit to a branch that takes pull requests
    /// and the wait on its request are each run with `SLUICE_FORGE_API`
    /// naming an address that refuses every call, so the host process
    /// alone reaches GitHub (the change `sluice-host-makes-each-change`,
    /// design D2): the submit opens the request, and the wait ends as the
    /// host process lands it. A submit started under a caller's
    /// `TRACEPARENT`, to the host process started under none, gives the
    /// submission the host process writes that trace (153; design D1).
    #[test]
    fn sluice_host_reaches_github_through_one_token_store() {
        support::in_kit(|kit| {
            let g = OnGitHub::new(&kit, "pr-submit");
            let w = g.session("nf", "nf.txt", "main");
            // `sluice host`, started on the test's forge and kept running by a
            // watch's connection, so the commands meet it and start none of
            // their own on the refusing address.
            let mut watch = g.command(env!("CARGO_BIN_EXE_sluice"), g.repo.dir());
            let (said, given) = std::io::pipe().unwrap();
            watch
                .args(["overview", "--json", "--watch"])
                .stdout(given)
                .stderr(Stdio::null());
            let watch = support::started(&kit, "sluice", watch);
            // Held open with the watch: a watch whose reader is gone ends
            // at its next line, and its host with it.
            let mut said = std::io::BufReader::new(said);
            let mut first = String::new();
            std::io::BufRead::read_line(&mut said, &mut first).unwrap();
            assert!(!first.is_empty(), "the watch saw no host process");

            let mut submit = g.command(env!("CARGO_BIN_EXE_sluice"), &w);
            submit
                .env("SLUICE_FORGE_API", REFUSING)
                .args(["submit", "main", "--no-wait"]);
            let out = g.output(submit);
            assert_eq!(out.status.code(), Some(0), "{}", text(&out));
            let pull = g.gh.forge.by_ref("unit/nf").unwrap().expect("a request");

            let mut wait = g.command(env!("CARGO_BIN_EXE_sluice"), g.repo.dir());
            wait.env("SLUICE_FORGE_API", REFUSING).args([
                "wait",
                "main",
                "--pull-request",
                &pull.number.to_string(),
                "--timeout",
                "2m",
            ]);
            let out = g.output(wait);
            assert_eq!(out.status.code(), Some(sluice::LANDED), "{}", text(&out));

            let traceparent = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01";
            let traced = g.session("traced", "traced.txt", "local");
            let mut submit = g.command(env!("CARGO_BIN_EXE_sluice"), &traced);
            submit
                .env("TRACEPARENT", traceparent)
                .args(["submit", "local", "--no-wait", "--json"]);
            let out = g.output(submit);
            assert_eq!(out.status.code(), Some(0), "{}", text(&out));
            let doc: serde_json::Value = serde_json::from_slice(&out.stdout)
                .unwrap_or_else(|e| panic!("{e}: {}", text(&out)));
            let id = doc["id"].as_u64().expect("a submission").to_string();
            let mut status = g.command(env!("CARGO_BIN_EXE_sluice"), g.repo.dir());
            status.args(["status", &id, "--branch", "local", "--json"]);
            let out = g.output(status);
            let doc: serde_json::Value = serde_json::from_slice(&out.stdout)
                .unwrap_or_else(|e| panic!("{e}: {}", text(&out)));
            assert_eq!(doc["trace"], traceparent, "{doc}");
            // Dropped, the watch's group is killed whole.
            drop(watch);
            drop(said);
            let bought = format!("/app/installations/{}/access_tokens", github::INSTALLATION);
            assert_eq!(g.gh.calls("POST", &bought), 1, "{:?}", g.gh.api.requests());
        });
    }
}
