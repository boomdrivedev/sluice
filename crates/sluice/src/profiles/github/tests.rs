//! sluice's identity on GitHub, against a fake of GitHub's API that
//! answers each call in this process, with no connection. Nothing here
//! starts a process or binds a socket.
use std::sync::{Arc, Mutex};

use crate::identity::{CredentialCommand, Identity};
use crate::profiles::github::check::{check, Finding};
use crate::profiles::github::fake::api::{json, Answer, Answering, Api as Fake, Request};
use crate::profiles::github::{App, Repo};
use crate::retry::Policy;
use chrono::{DateTime, TimeDelta, Utc};
use serde_json::json;

const KEY: &[u8] = include_bytes!("../../../tests/profiles/forge/test-key.pem");

/// The kit's clock, as a counting command reads the time.
type Now = Arc<dyn Fn() -> DateTime<Utc> + Send + Sync>;

/// A folder of the test's own, `name` under the kit's state folder, and
/// the kit's clock.
struct Scratch {
    path: std::path::PathBuf,
    now: Now,
}

impl Scratch {
    fn new(kit: &weir_resident::kit::Kit, name: &str) -> Scratch {
        let path = kit.state().join(name);
        std::fs::create_dir_all(&path).unwrap();
        Scratch {
            path,
            now: Arc::new(crate::kit_clock(kit)),
        }
    }

    fn path(&self) -> &std::path::Path {
        &self.path
    }
}
const APP: u64 = 4242;
const INSTALLATION: u64 = 7;
/// The user id GitHub gives the app's bot.
const BOT: u64 = 900042;

fn repo() -> Repo {
    Repo::from_url("https://github.com/o/r.git").unwrap()
}

/// A clock the test moves.
#[derive(Clone)]
struct Clock(Arc<Mutex<DateTime<Utc>>>);

impl Clock {
    fn new() -> Clock {
        Clock(Arc::new(Mutex::new(
            DateTime::parse_from_rfc3339("2026-10-14T12:00:00Z")
                .unwrap()
                .with_timezone(&Utc),
        )))
    }

    fn now(&self) -> DateTime<Utc> {
        *self.0.lock().unwrap()
    }

    fn set(&self, t: DateTime<Utc>) {
        *self.0.lock().unwrap() = t;
    }
}

/// What the fake's GitHub holds for the app: its installation's
/// permissions, the repositories a token it gives reaches, each ruleset's
/// bypass actors on `main`, the id it gives the app `sluice-test`, what it
/// answers git's push to `o/r`, the status it answers the app's bot's
/// user with, and whom it names a token's `viewer`; the last two told
/// while it answers.
#[derive(Clone)]
struct Forge {
    permissions: serde_json::Value,
    /// The permissions of each token it gives.
    gives: serde_json::Value,
    reaches: serde_json::Value,
    rulesets: Vec<(u64, serde_json::Value)>,
    app: u64,
    push: u16,
    user: Arc<Mutex<u16>>,
    viewer: Arc<Mutex<String>>,
    clock: Clock,
}

impl Forge {
    fn new(clock: &Clock) -> Forge {
        Forge {
            permissions: json!({
                "contents": "write", "workflows": "write", "checks": "write",
                "pull_requests": "write", "metadata": "read"
            }),
            gives: json!({ "contents": "write", "metadata": "read" }),
            reaches: json!([{ "full_name": "o/r" }]),
            rulesets: vec![(
                11,
                json!([{ "actor_id": APP, "actor_type": "Integration", "bypass_mode": "always" }]),
            )],
            app: APP,
            push: 200,
            user: Arc::new(Mutex::new(200)),
            viewer: Arc::new(Mutex::new("sluice-test[bot]".into())),
            clock: clock.clone(),
        }
    }

    /// Answer `GET /users/sluice-test%5Bbot%5D` with `status` from now on.
    fn user_answers(&self, status: u16) {
        *self.user.lock().unwrap() = status;
    }

    /// Name `login` as GraphQL's `viewer` from now on.
    fn viewer_is(&self, login: &str) {
        *self.viewer.lock().unwrap() = login.into();
    }

    /// The fake API; each token it gives is `token-<n>`, good for an hour.
    fn start(self) -> Fake {
        let minted = Mutex::new(0);
        Fake::start(move |r: &Request| self.answer(r, &minted))
    }

    /// The fake API's answer to `r`, `minted` the tokens it gave so far.
    fn answer(&self, r: &Request, minted: &Mutex<usize>) -> Answer {
        let path = r.path.as_str();
        if path == "/repos/o/r/installation" && r.method == "GET" {
            return json(
                200,
                json!({ "id": INSTALLATION, "app_id": APP, "permissions": self.permissions }),
            );
        }
        if path == format!("/app/installations/{INSTALLATION}/access_tokens") && r.method == "POST"
        {
            let mut n = minted.lock().unwrap();
            *n += 1;
            let ends = self.clock.now() + TimeDelta::hours(1);
            return json(
                201,
                json!({
                    "token": format!("token-{n}"), "expires_at": ends.to_rfc3339(),
                    "permissions": self.gives,
                    "repository_selection": "selected", "repositories": self.reaches
                }),
            );
        }
        if path == "/app" && r.method == "GET" {
            return json(200, json!({ "id": APP, "slug": "sluice-test" }));
        }
        if path == "/apps/sluice-test" && r.method == "GET" {
            return json(200, json!({ "id": self.app, "slug": "sluice-test" }));
        }
        // The app's bot, as GitHub answers a token of the app's.
        if path == "/users/sluice-test%5Bbot%5D" && r.method == "GET" {
            return match *self.user.lock().unwrap() {
                200 => json(
                    200,
                    json!({ "login": "sluice-test[bot]", "id": BOT, "type": "Bot" }),
                ),
                404 => json(404, json!({ "message": "Not Found" })),
                status => json(status, json!({ "message": "Server Error" })),
            };
        }
        // git's first ask of a push: its answer to any token sent as git
        // sends one.
        if path == "/o/r.git/info/refs?service=git-receive-pack" && r.method == "GET" {
            use base64::Engine;
            let given = r
                .header("Authorization")
                .and_then(|a| a.strip_prefix("Basic "))
                .and_then(|b| base64::engine::general_purpose::STANDARD.decode(b).ok())
                .map(|b| String::from_utf8_lossy(&b).to_string())
                .unwrap_or_default();
            let status = if given.starts_with("x-access-token:") {
                self.push
            } else {
                401
            };
            return (status, vec![], String::new());
        }
        // Who a token is, as GitHub answers its holder.
        if path == "/graphql" && r.method == "POST" && r.body.contains("viewer") {
            let login = self.viewer.lock().unwrap().clone();
            return json(200, json!({ "data": { "viewer": { "login": login } } }));
        }
        // What a token reaches, as GitHub answers its holder.
        if path.starts_with("/installation/repositories") && r.method == "GET" {
            let total = self.reaches.as_array().map_or(0, Vec::len);
            return json(
                200,
                json!({
                    "total_count": total, "repository_selection": "selected",
                    "repositories": self.reaches
                }),
            );
        }
        if path == "/repos/o/r/rules/branches/main" {
            let rules: Vec<_> = self
                .rulesets
                .iter()
                .map(|(id, _)| json!({ "type": "update", "ruleset_id": id }))
                .collect();
            return json(200, json!(rules));
        }
        // Who may bypass a ruleset is shown to its admins alone.
        for (id, actors) in &self.rulesets {
            if path.starts_with(&format!("/repos/o/r/rulesets/{id}")) {
                let mut set = json!({ "id": id, "name": format!("ruleset {id}") });
                if r.header("Authorization") == Some("Bearer operator") {
                    set["bypass_actors"] = actors.clone();
                }
                return json(200, set);
            }
        }
        json(404, json!({ "message": "Not Found" }))
    }
}

/// The retry policy, its pauses skipped.
fn policy() -> Arc<Policy> {
    Arc::new(Policy::command().recording())
}

fn app(fake: &Fake, clock: &Clock) -> App {
    let clock = clock.clone();
    App::new(
        APP,
        KEY,
        fake.url(),
        Box::new(move || clock.now()),
        policy(),
    )
    .unwrap()
    .answered_by(fake.answerer())
}

/// A credential command of the test's own, and the child call that answers
/// it in this process as a helper script would answer it, keeping what it
/// counts and logs in the test's scratch directory, `here`.
fn credential_script(scratch: &Scratch, answers: Answers) -> Helper {
    Helper {
        command: CredentialCommand::new(scratch.path().join("token-helper"), Vec::new()),
        programs: crate::programs::Programs::new(
            std::sync::Arc::new(Script {
                here: scratch.path().to_path_buf(),
                answers,
                now: scratch.now.clone(),
            }),
            None,
            crate::runs::fake::Unscripted::given(),
        ),
    }
}

/// A test's credential command and the child call that answers it.
#[derive(Clone)]
struct Helper {
    command: CredentialCommand,
    programs: crate::programs::Programs,
}

/// What a test's credential command answers.
enum Answers {
    /// `get` answers `token-<n>`, `n` counting its runs in `runs`, with
    /// the token's end its [`End`] gives; each operation is logged in
    /// `log`, an erase with its password.
    Counting(End),
    /// Every operation answers this token alone.
    Fixed(String),
}

/// The end a counting command gives its token: none, `n` hours after the
/// time in `base`, a number of seconds after it, or after now on the kit's
/// clock.
enum End {
    None,
    Hourly,
    After(i64),
    FromNow(i64),
}

/// A counting command, its tokens given with `end`.
fn counting(end: End) -> Answers {
    Answers::Counting(end)
}

struct Script {
    here: std::path::PathBuf,
    answers: Answers,
    now: Now,
}

/// The child call that stands in for the helper's program: it answers by
/// the operation, its call's last argument, and what is asked on its
/// standard input.
impl weir_resident::children::Run for Script {
    fn output(
        &self,
        call: weir_resident::children::Call,
        _: &weir_bounded::Halt,
    ) -> std::io::Result<weir_bounded::Ended> {
        use std::io::Write as _;
        let operation = call
            .command()
            .get_args()
            .last()
            .map(|a| a.to_string_lossy().into_owned())
            .unwrap_or_default();
        let operation = operation.as_str();
        let input = String::from_utf8_lossy(call.input().unwrap_or_default()).into_owned();
        let input = input.as_str();
        let mut out = String::new();
        let log = |line: String| {
            let mut f = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(self.here.join("log"))
                .unwrap();
            writeln!(f, "{line}").unwrap();
        };
        match (&self.answers, operation) {
            (Answers::Fixed(token), _) => out.push_str(&format!("password={token}\n")),
            (Answers::Counting(end), "get") => {
                let n = runs_in(&self.here) + 1;
                std::fs::write(self.here.join("runs"), format!("{n}\n")).unwrap();
                log("get".into());
                out.push_str(&format!("username=x-access-token\npassword=token-{n}\n"));
                let base = || -> i64 {
                    std::fs::read_to_string(self.here.join("base"))
                        .unwrap()
                        .trim()
                        .parse()
                        .unwrap()
                };
                let ends = match end {
                    End::None => None,
                    End::Hourly => Some(base() + n as i64 * 3600),
                    End::After(s) => Some(base() + s),
                    End::FromNow(s) => Some((self.now)().timestamp() + s),
                };
                if let Some(at) = ends {
                    out.push_str(&format!("password_expiry_utc={at}\n"));
                }
            }
            (Answers::Counting(_), "erase") => {
                let password = input
                    .lines()
                    .find_map(|l| l.strip_prefix("password="))
                    .unwrap_or_default();
                log(format!("erase {password}"));
            }
            (Answers::Counting(_), _) => {}
        }
        use std::os::unix::process::ExitStatusExt as _;
        Ok(weir_bounded::Ended {
            status: Some(std::process::ExitStatus::from_raw(0)),
            stopped: None,
            stdout: out.into_bytes(),
            stderr: Vec::new(),
            stdout_cut: false,
            stderr_cut: false,
        })
    }
}

/// How many times the counting command in `here` gave a token.
fn runs_in(here: &std::path::Path) -> usize {
    std::fs::read_to_string(here.join("runs")).map_or(0, |n| n.trim().parse().unwrap())
}

/// How many times a counting script gave a token.
fn runs(scratch: &Scratch) -> usize {
    std::fs::read_to_string(scratch.path().join("runs")).map_or(0, |n| n.trim().parse().unwrap())
}

/// A counting script's log: each operation, an erase with its password.
fn script_log(scratch: &Scratch) -> Vec<String> {
    std::fs::read_to_string(scratch.path().join("log"))
        .unwrap_or_default()
        .lines()
        .map(String::from)
        .collect()
}

/// The app whose tokens `command` gives, on the fake API, its clock `now`.
fn commanded(fake: &Fake, command: Helper, now: crate::profiles::github::app::Now) -> App {
    App::commanded(
        APP,
        command.command,
        command.programs,
        fake.url(),
        now,
        policy(),
    )
    .answered_by(fake.answerer())
}

fn minted(fake: &Fake) -> usize {
    fake.requests()
        .iter()
        .filter(|r| r.path.ends_with("/access_tokens"))
        .count()
}

/// The app's login is its bot user, named after the slug GitHub gives
/// the app's own JWT, read once however often it is asked for.
#[test]
fn the_apps_login_is_read_once() {
    use crate::profiles::github::forge::Forge as _;
    let clock = Clock::new();
    let fake = Forge::new(&clock).start();
    let app = app(&fake, &clock);
    assert_eq!(app.login(&repo()).unwrap(), "sluice-test[bot]");
    assert_eq!(app.login(&repo()).unwrap(), "sluice-test[bot]");
    let reads: Vec<_> = fake
        .requests()
        .into_iter()
        .filter(|r| r.path == "/app")
        .collect();
    assert_eq!(reads.len(), 1);
    let auth = reads[0].header("Authorization").unwrap_or_default();
    assert!(
        auth.starts_with("Bearer ") && !auth.starts_with("Bearer token-"),
        "{auth}"
    );
    assert_eq!(minted(&fake), 0);
}

/// Under a credential command the app's bot is GraphQL's `viewer`, read
/// once with the command's token, and the app's own record, which takes
/// its key, is never asked.
#[test]
fn the_bot_under_a_command_is_the_viewers() {
    crate::in_kit(|kit, _| {
        use crate::profiles::github::forge::Forge as _;
        let clock = Clock::new();
        let fake = Forge::new(&clock).start();
        let scratch = Scratch::new(&kit, "command-bot");
        let command = credential_script(&scratch, counting(End::None));
        let app = commanded(&fake, command, ticking(&clock));
        assert_eq!(app.login(&repo()).unwrap(), "sluice-test[bot]");
        assert_eq!(app.login(&repo()).unwrap(), "sluice-test[bot]");
        let asked: Vec<String> = fake
            .requests()
            .into_iter()
            .filter(|r| r.path == "/graphql")
            .map(|r| r.header("Authorization").unwrap_or_default().to_string())
            .collect();
        assert_eq!(asked, ["Bearer token-1"]);
        assert!(
            fake.requests().iter().all(|r| r.path != "/app"),
            "{:?}",
            fake.requests()
        );
    })
}

/// The author a commit pushed as the fake's app names.
const AUTHOR: &str = "sluice-test[bot] <900042+sluice-test[bot]@users.noreply.github.com>";

/// The calls the fake took to `path` by `method`.
fn took(fake: &Fake, method: &str, path: &str) -> usize {
    fake.requests()
        .iter()
        .filter(|r| r.method == method && r.path == path)
        .count()
}

/// The app on `fake` under its key, its clock `clock`, keeping its answers
/// in `state` as each process on one host does.
fn kept_on(fake: &Fake, clock: &Clock, state: &std::path::Path) -> App {
    app(fake, clock).keeping(crate::profiles::github::kept::Kept::new(state))
}

/// The app's author is its bot, the slug GitHub gives its JWT followed by
/// `[bot]` at the address GitHub links to the bot's user, read once for
/// every process on the host and read again a day after.
#[test]
fn the_apps_author_is_its_bot_kept_on_the_host() {
    crate::in_kit(|kit, _| {
        let clock = Clock::new();
        let fake = Forge::new(&clock).start();
        let state = Scratch::new(&kit, "author-kept");
        let first = kept_on(&fake, &clock, state.path());
        let second = kept_on(&fake, &clock, state.path());
        assert_eq!(first.author(&repo()).unwrap().to_string(), AUTHOR);
        assert_eq!(second.author(&repo()).unwrap().to_string(), AUTHOR);
        let user = "/users/sluice-test%5Bbot%5D";
        assert_eq!(took(&fake, "GET", "/app"), 1);
        assert_eq!(took(&fake, "GET", user), 1);
        assert!(state.path().join("forge/authors/4242.json").is_file());

        clock.set(clock.now() + TimeDelta::days(1) + TimeDelta::minutes(1));
        let third = kept_on(&fake, &clock, state.path());
        assert_eq!(third.author(&repo()).unwrap().to_string(), AUTHOR);
        assert_eq!(took(&fake, "GET", "/app"), 2);
        assert_eq!(took(&fake, "GET", user), 2);
    })
}

/// Under a credential command the app's author is the bot GraphQL's
/// `viewer` names the command's token, its user read with that token, and
/// the app's own record, which takes its key, is never asked.
#[test]
fn the_apps_author_under_a_command_is_the_viewers_bot() {
    crate::in_kit(|kit, _| {
        let clock = Clock::new();
        let fake = Forge::new(&clock).start();
        let scratch = Scratch::new(&kit, "author-command");
        let command = credential_script(&scratch, counting(End::None));
        let app = commanded(&fake, command, ticking(&clock));
        assert_eq!(app.author(&repo()).unwrap().to_string(), AUTHOR);
        let asked: Vec<String> = fake
            .requests()
            .into_iter()
            .filter(|r| r.method == "GET" && r.path == "/users/sluice-test%5Bbot%5D")
            .map(|r| r.header("Authorization").unwrap_or_default().to_string())
            .collect();
        assert_eq!(asked, ["Bearer token-1"]);
        assert_eq!(took(&fake, "GET", "/app"), 0, "{:?}", fake.requests());
    })
}

/// Where nothing is kept and GitHub does not give the bot's user, or the
/// command's token is a person's, asking for the author fails in GitHub's
/// words, or naming the login that is no app's bot, and nothing is kept
/// of it, so the next asking reads GitHub again.
#[test]
fn an_author_github_did_not_give_is_kept_nowhere() {
    crate::in_kit(|kit, _| {
        let clock = Clock::new();
        let forge = Forge::new(&clock);
        let fake = forge.clone().start();
        let state = Scratch::new(&kit, "author-not-given");
        let user = "/users/sluice-test%5Bbot%5D";
        forge.user_answers(404);
        let app = kept_on(&fake, &clock, state.path());
        let e = format!("{:#}", app.author(&repo()).unwrap_err());
        assert!(e.contains(&format!("GET {user}: 404 Not Found")), "{e}");
        assert!(!state.path().join("forge/authors/4242.json").exists());
        assert!(app.author(&repo()).is_err());
        assert_eq!(took(&fake, "GET", user), 2);
        forge.user_answers(200);
        assert_eq!(app.author(&repo()).unwrap().to_string(), AUTHOR);
        assert_eq!(took(&fake, "GET", user), 3);
        assert!(state.path().join("forge/authors/4242.json").is_file());

        let clock = Clock::new();
        let forge = Forge::new(&clock);
        let fake = forge.clone().start();
        forge.viewer_is("octocat");
        let scratch = Scratch::new(&kit, "author-a-persons");
        let command = credential_script(&scratch, counting(End::None));
        let app = commanded(&fake, command, ticking(&clock));
        let e = format!("{:#}", app.author(&repo()).unwrap_err());
        assert!(e.contains("octocat, who is no app's bot"), "{e}");
        assert!(
            fake.requests()
                .iter()
                .all(|r| !r.path.starts_with("/users/")),
            "{:?}",
            fake.requests()
        );
    })
}

/// A kept bot stands while GitHub cannot be read: a day after the author
/// was kept, GitHub answering 500 until the retry policy gives up, the
/// kept author is given and nothing kept changes; once GitHub answers, the
/// next asking reads it and keeps it with its new time.
#[test]
fn a_kept_author_stands_while_github_cannot_be_read() {
    crate::in_kit(|kit, _| {
        let clock = Clock::new();
        let forge = Forge::new(&clock);
        let fake = forge.clone().start();
        let state = Scratch::new(&kit, "author-stands");
        let user = "/users/sluice-test%5Bbot%5D";
        let file = state.path().join("forge/authors/4242.json");
        assert_eq!(
            kept_on(&fake, &clock, state.path())
                .author(&repo())
                .unwrap()
                .to_string(),
            AUTHOR
        );
        let kept = std::fs::read(&file).unwrap();

        clock.set(clock.now() + TimeDelta::days(1) + TimeDelta::minutes(1));
        forge.user_answers(500);
        let app = kept_on(&fake, &clock, state.path());
        assert_eq!(app.author(&repo()).unwrap().to_string(), AUTHOR);
        assert!(took(&fake, "GET", user) > 2, "{:?}", fake.requests());
        assert_eq!(std::fs::read(&file).unwrap(), kept);

        forge.user_answers(200);
        let read = took(&fake, "GET", user);
        assert_eq!(app.author(&repo()).unwrap().to_string(), AUTHOR);
        assert_eq!(took(&fake, "GET", user), read + 1);
        let now: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        let read_at = DateTime::parse_from_rfc3339(now["read_at"].as_str().unwrap()).unwrap();
        assert_eq!(read_at, clock.now());
    })
}

/// A token is bought once and kept until five minutes before its hour
/// ends: over two hours, one is bought at 0, 56 and 112 minutes.
#[test]
fn a_token_is_bought_once_an_hour() {
    let clock = Clock::new();
    let fake = Forge::new(&clock).start();
    let app = app(&fake, &clock);
    let start = clock.now();
    let mut seen = Vec::new();
    for minute in 0..=120 {
        clock.set(start + TimeDelta::minutes(minute));
        let t = app.token(&repo()).unwrap();
        if seen.last() != Some(&t) {
            seen.push(t);
        }
    }
    assert_eq!(seen, ["token-1", "token-2", "token-3"]);
    assert_eq!(minted(&fake), 3);
    let bearer = fake.requests()[0]
        .header("Authorization")
        .unwrap()
        .to_string();
    assert!(bearer.starts_with("Bearer ey"), "{bearer}");
}

/// The right to change workflows is read from what GitHub gave with the token
/// held, not from what the installation was granted. An answer that names no
/// permissions, and a command's token, say nothing of it.
#[test]
fn a_token_says_whether_it_may_change_workflows() {
    let says = |gives: serde_json::Value| {
        let clock = Clock::new();
        let mut forge = Forge::new(&clock);
        forge.gives = gives;
        let fake = forge.start();
        let app = app(&fake, &clock);
        let may = Identity::may_write_workflows(&app, "https://github.com/o/r.git").unwrap();
        assert_eq!(minted(&fake), 1);
        may
    };
    let write = json!({ "contents": "write", "workflows": "write" });
    assert_eq!(says(write), Some(true));
    assert_eq!(says(json!({ "contents": "write" })), Some(false));
    assert_eq!(says(json!(null)), None);
    crate::in_kit(|kit, _| {
        let clock = Clock::new();
        let fake = Forge::new(&clock).start();
        let scratch = Scratch::new(&kit, "command-workflows");
        let command = credential_script(&scratch, counting(End::None));
        let app = commanded(&fake, command, Box::new(move || clock.now()));
        assert_eq!(app.may_write_workflows(&repo()).unwrap(), None);
    })
}

/// A command's token is held until five minutes before the end the command
/// gave, and got again then; over two hours, at 0, 55 and 115 minutes, and
/// nothing of the app's key is asked
/// (`the-host-process-keeps-a-repositorys-token-until-five-minutes-before-its-end`).
#[test]
fn a_commands_token_is_got_once_before_each_end() {
    crate::in_kit(|kit, _| {
        let clock = Clock::new();
        let fake = Forge::new(&clock).start();
        let scratch = Scratch::new(&kit, "command-hourly");
        let start = clock.now();
        std::fs::write(scratch.path().join("base"), start.timestamp().to_string()).unwrap();
        let command = credential_script(&scratch, counting(End::Hourly));
        let at = clock.clone();
        let app = commanded(&fake, command, Box::new(move || at.now()));
        let mut seen = Vec::new();
        for minute in 0..=120 {
            clock.set(start + TimeDelta::minutes(minute));
            let t = app.token(&repo()).unwrap();
            if seen.last() != Some(&t) {
                seen.push(t);
            }
        }
        assert_eq!(seen, ["token-1", "token-2", "token-3"]);
        assert_eq!(runs(&scratch), 3);
        let asked: Vec<String> = fake.requests().into_iter().map(|r| r.path).collect();
        assert!(
            asked.iter().all(|p| !p.ends_with("/access_tokens")
                && p != "/app"
                && p != "/repos/o/r/installation"),
            "{asked:?}"
        );
    })
}

/// A token the command gives with no end is held until GitHub refuses it.
#[test]
fn a_commands_token_with_no_end_is_held_until_refused() {
    crate::in_kit(|kit, _| {
        let clock = Clock::new();
        let fake = Forge::new(&clock).start();
        let scratch = Scratch::new(&kit, "command-no-end");
        let command = credential_script(&scratch, counting(End::None));
        let at = clock.clone();
        let app = commanded(&fake, command, Box::new(move || at.now()));
        let start = clock.now();
        for minute in 0..=120 {
            clock.set(start + TimeDelta::minutes(minute));
            assert_eq!(app.token(&repo()).unwrap(), "token-1");
        }
        assert_eq!(runs(&scratch), 1);
    })
}

/// The credentials a command's token gives say whose it is, for what, from
/// which command, what GitHub says it reaches, its age and its end, read
/// once with the token, and never the token
/// (`a-standing-refusal-names-each-credential-the-remote-refused`).
#[test]
fn a_commands_credentials_say_what_their_token_is() {
    crate::in_kit(|kit, _| {
        let clock = Clock::new();
        let fake = Forge::new(&clock).start();
        let scratch = Scratch::new(&kit, "command-about");
        let start = clock.now();
        std::fs::write(scratch.path().join("base"), start.timestamp().to_string()).unwrap();
        let command = credential_script(&scratch, counting(End::After(3600)));
        let program = command.command.program().display().to_string();
        let app = commanded(&fake, command, ticking(&clock));
        let c = app.credentials("https://github.com/o/r.git").unwrap();
        assert_eq!(c.password, "token-1");
        assert!(
            c.about
                .starts_with("app 4242's token for o/r from [forge] credential "),
            "{}",
            c.about
        );
        assert!(c.about.contains(&program), "{}", c.about);
        assert!(c.about.contains("reaching o/r"), "{}", c.about);
        let end = (start + TimeDelta::hours(1)).to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        assert!(c.about.ends_with(&format!("ending {end}")), "{}", c.about);
        assert!(!c.about.contains("token-1"), "{}", c.about);
        let reads: Vec<String> = fake
            .requests()
            .into_iter()
            .filter(|r| r.path.starts_with("/installation/repositories"))
            .map(|r| r.header("Authorization").unwrap_or_default().to_string())
            .collect();
        assert_eq!(reads, ["Bearer token-1"]);
    })
}

/// A token the command gives that GitHub says reaches another repository
/// alone is refused, naming the command and both, and nothing is called
/// with it.
#[test]
fn a_commands_token_for_another_repository_is_refused() {
    crate::in_kit(|kit, _| {
        let clock = Clock::new();
        let mut forge = Forge::new(&clock);
        forge.reaches = json!([{ "full_name": "o/other" }]);
        let fake = forge.start();
        let scratch = Scratch::new(&kit, "command-other");
        let command = credential_script(&scratch, counting(End::None));
        let program = command.command.program().display().to_string();
        let app = commanded(&fake, command, ticking(&clock));
        let err = format!("{:#}", app.token(&repo()).unwrap_err());
        assert!(err.contains(&program), "{err}");
        assert!(
            err.contains("gave a token for o/r that GitHub says reaches o/other, not o/r"),
            "{err}"
        );
        let asked: Vec<String> = fake
            .requests()
            .into_iter()
            .filter(|r| r.header("Authorization") == Some("Bearer token-1"))
            .map(|r| r.path)
            .collect();
        assert_eq!(asked, ["/installation/repositories?per_page=100"]);
    })
}

/// A failure GitHub reports is an error that names it.
#[test]
fn a_refused_token_says_why() {
    let fake = Fake::start(|_| {
        json(
            401,
            json!({ "message": "A JSON web token could not be decoded" }),
        )
    });
    let app = app(&fake, &Clock::new());
    let err = format!("{:#}", app.token(&repo()).unwrap_err());
    assert!(
        err.contains("401 A JSON web token could not be decoded"),
        "{err}"
    );
}

/// A clock that moves ten seconds on at each reading.
fn ticking(clock: &Clock) -> crate::profiles::github::app::Now {
    let clock = clock.clone();
    Box::new(move || {
        let t = clock.now();
        clock.set(t + TimeDelta::seconds(10));
        t
    })
}

/// The credentials for a remote on GitHub say what their token is: the
/// app, the repository, the installation it was bought from, the scope
/// GitHub gave it, and its age; renewed, they are a token bought then,
/// which the next call is given too.
#[test]
fn credentials_say_what_their_token_is_and_renew_buys_one() {
    let clock = Clock::new();
    let fake = Forge::new(&clock).start();
    let app = App::new(APP, KEY, fake.url(), ticking(&clock), policy())
        .unwrap()
        .answered_by(fake.answerer());
    let url = "https://github.com/o/r.git";
    let c = app.credentials(url).unwrap();
    assert_eq!(c.password, "token-1");
    let scope = "scoped to o/r with contents: write, metadata: read";
    assert!(
        c.about
            .starts_with("app 4242's token for o/r from installation 7"),
        "{}",
        c.about
    );
    assert!(c.about.contains(scope), "{}", c.about);
    assert!(c.about.ends_with("s ago"), "{}", c.about);
    assert!(!c.about.contains("token-1"), "{}", c.about);
    assert_eq!(app.credentials(url).unwrap().password, "token-1");
    let fresh = app.renew(url, "token-1").unwrap();
    assert_eq!(fresh.password, "token-2");
    assert!(fresh.about.contains(scope), "{}", fresh.about);
    assert_eq!(app.credentials(url).unwrap().password, "token-2");
    assert_eq!(minted(&fake), 2);
    let asked: Vec<_> = fake
        .requests()
        .into_iter()
        .filter(|r| r.path.ends_with("/access_tokens"))
        .map(|r| serde_json::from_str::<serde_json::Value>(&r.body).unwrap())
        .collect();
    let alone = json!({ "repositories": ["r"] });
    assert_eq!(asked, [alone.clone(), alone], "for o/r alone");
}

/// A token GitHub gives that does not reach the repository is refused.
#[test]
fn a_token_for_another_repository_is_refused() {
    let clock = Clock::new();
    let mut forge = Forge::new(&clock);
    forge.reaches = json!([{ "full_name": "o/other" }]);
    let fake = forge.start();
    let err = format!("{:#}", app(&fake, &clock).token(&repo()).unwrap_err());
    assert!(
        err.contains("GitHub gave a token for o/r that reaches o/other, not o/r"),
        "{err}"
    );
}

/// deneb, 2026-11-05: GitHub finds no installation of the app on a
/// repository's old address once it is renamed. The credentials for it
/// are withheld in GitHub's words, with what to do beside them, so a read
/// that needed them is a refused read; the answer is asked once.
#[test]
fn no_installation_withholds_the_credentials_and_says_what_to_do() {
    let fake = Fake::start(|_| json(404, json!({ "message": "Not Found" })));
    let app = app(&fake, &Clock::new());
    let Err(e) = app.credentials("https://github.com/o/r.git") else {
        panic!("credentials given");
    };
    let w = crate::identity::withheld(&e).expect("withheld");
    assert_eq!(w.said, "GET /repos/o/r/installation: 404 Not Found");
    let note = w.note.as_deref().unwrap_or_default();
    assert!(
        note.starts_with("GitHub finds no installation of app 4242 on o/r: if the repository was renamed or transferred, point the remote that names it at its new address"),
        "{note}"
    );
    assert_eq!(fake.requests().len(), 1);
}

fn failures(found: &[Finding]) -> Vec<&str> {
    found
        .iter()
        .filter(|f| !f.ok)
        .map(|f| f.what.as_str())
        .collect()
}

/// All set: the app is installed to write contents, workflows, checks and
/// pull requests and is the only bypass of the branch's ruleset.
#[test]
fn forge_check_all_set() {
    let clock = Clock::new();
    let fake = Forge::new(&clock).start();
    let found = check(&app(&fake, &clock), &repo(), "main", Some("operator"));
    assert!(failures(&found).is_empty(), "{found:?}");
    assert_eq!(found.len(), 6, "{found:?}");
}

/// A ruleset that lets the operator's role through beside the app fails,
/// naming the extra bypass.
#[test]
fn forge_check_names_an_extra_bypass() {
    let clock = Clock::new();
    let mut forge = Forge::new(&clock);
    forge.rulesets[0].1 = json!([
        { "actor_id": APP, "actor_type": "Integration", "bypass_mode": "always" },
        { "actor_id": 5, "actor_type": "RepositoryRole", "bypass_mode": "always" },
    ]);
    let fake = forge.start();
    let found = check(&app(&fake, &clock), &repo(), "main", Some("operator"));
    let f = failures(&found);
    assert_eq!(f.len(), 1, "{found:?}");
    assert!(
        f[0].contains("lets more than the app through: RepositoryRole 5"),
        "{}",
        f[0]
    );
}

/// Each other failure is named: a ruleset without the app, contents the
/// app may only read, workflows it may not write, no ruleset at all, and no token of the operator's
/// or one that cannot see the bypass list.
#[test]
fn forge_check_names_each_failure() {
    let clock = Clock::new();
    let one = |forge: Forge, operator: Option<&str>| -> Vec<String> {
        let fake = forge.start();
        let found = check(&app(&fake, &clock), &repo(), "main", operator);
        failures(&found).into_iter().map(String::from).collect()
    };

    let mut f = Forge::new(&clock);
    f.rulesets[0].1 =
        json!([{ "actor_id": 5, "actor_type": "RepositoryRole", "bypass_mode": "always" }]);
    let got = one(f, Some("operator"));
    assert!(got[0].contains("does not let app 4242 through"), "{got:?}");

    let mut f = Forge::new(&clock);
    f.permissions = json!({
        "contents": "read", "workflows": "write", "checks": "write", "pull_requests": "write"
    });
    let got = one(f, Some("operator"));
    assert_eq!(got.len(), 1, "{got:?}");
    assert!(
        got[0].contains("may not write o/r's contents (contents: read)"),
        "{got:?}"
    );

    let mut f = Forge::new(&clock);
    f.permissions = json!({ "contents": "write", "checks": "write", "pull_requests": "write" });
    let got = one(f, Some("operator"));
    assert_eq!(got.len(), 1, "{got:?}");
    assert!(
        got[0].contains(
            "may not write o/r's workflows (workflows: none): give it Workflows read and write"
        ),
        "{got:?}"
    );

    // No permission to post checks, which a pull request's report needs.
    let mut f = Forge::new(&clock);
    f.permissions = json!({
        "contents": "write", "workflows": "write", "checks": "read", "pull_requests": "write"
    });
    let got = one(f, Some("operator"));
    assert_eq!(got.len(), 1, "{got:?}");
    assert!(
        got[0].contains("may not write o/r's checks (checks: read): give it Checks read and write"),
        "{got:?}"
    );

    let mut f = Forge::new(&clock);
    f.rulesets.clear();
    let got = one(f, Some("operator"));
    assert!(
        got[0].contains("no ruleset on GitHub protects main"),
        "{got:?}"
    );

    let got = one(Forge::new(&clock), None);
    assert!(got[0].contains("set GH_TOKEN"), "{got:?}");

    let got = one(Forge::new(&clock), Some("not-an-admin"));
    assert!(got[0].contains("cannot see who may bypass"), "{got:?}");

    let fake = Fake::start(|_| json(404, json!({ "message": "Not Found" })));
    let found = check(&app(&fake, &clock), &repo(), "main", Some("operator"));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].what.contains("makes no token for o/r"),
        "{found:?}"
    );
}

/// The app on `fake` whose tokens a script the test writes gives, each
/// `token-<n>`, reaching the fake's git there too.
fn commanded_on(
    kit: &weir_resident::kit::Kit,
    fake: &Fake,
    name: &str,
    clock: &Clock,
) -> (Scratch, App) {
    let scratch = Scratch::new(kit, name);
    let command = credential_script(&scratch, counting(End::None));
    let app = commanded(fake, command, ticking(clock)).serving_git(fake.url());
    (scratch, app)
}

/// Under a credential command, all set: the check finds a token comes,
/// it is the app's and may push, and the ruleset lets only the app
/// through, naming no key, installation or permission.
#[test]
fn forge_check_with_a_command_all_set() {
    crate::in_kit(|kit, _| {
        let clock = Clock::new();
        let fake = Forge::new(&clock).start();
        let (_scratch, app) = commanded_on(&kit, &fake, "forge-check-command", &clock);
        let found = check(&app, &repo(), "main", Some("operator"));
        assert!(failures(&found).is_empty(), "{found:?}");
        let said: Vec<&str> = found.iter().map(|f| f.what.as_str()).collect();
        assert_eq!(said.len(), 4, "{said:?}");
        assert!(
            said[0].starts_with("[forge] credential ")
                && said[0].ends_with(" gives a token for o/r"),
            "{said:?}"
        );
        assert_eq!(said[1], "the token is app 4242's");
        assert_eq!(said[2], "the token may push to o/r");
        assert!(said[3].contains("lets only app 4242 through"), "{said:?}");
        for word in ["key", "installation", "permission"] {
            assert!(said.iter().all(|s| !s.contains(word)), "{word}: {said:?}");
        }
    })
}

/// A credential command that gives another app's token, one that may not
/// push: the check fails naming both apps, and says the token may not
/// push and the app needs Contents read and write.
#[test]
fn forge_check_with_a_command_names_each_failure() {
    crate::in_kit(|kit, _| {
        let clock = Clock::new();
        let mut forge = Forge::new(&clock);
        forge.app = 99;
        forge.push = 403;
        let fake = forge.start();
        let (_scratch, app) = commanded_on(&kit, &fake, "forge-check-command-fails", &clock);
        let found = check(&app, &repo(), "main", Some("operator"));
        let f = failures(&found);
        assert_eq!(f.len(), 2, "{found:?}");
        assert!(
            f[0].contains("is app 99's (sluice-test), not app 4242's"),
            "{f:?}"
        );
        assert!(
            f[1].contains("the token may not push to o/r")
                && f[1].contains("give the app Contents read and write"),
            "{f:?}"
        );
    })
}

/// The same calls against GitHub itself, as a scratch app on a scratch
/// repository: opt in with `SLUICE_GITHUB_TEST_REPO` (`owner/name`),
/// `SLUICE_GITHUB_TEST_APP` (the app's id), `SLUICE_GITHUB_TEST_KEY` (its
/// key) and `SLUICE_GITHUB_TEST_HEAD` (a branch of the repository with a
/// commit its default branch `SLUICE_GITHUB_TEST_BASE`, `main` if unset,
/// lacks). It opens a pull request from that branch, or uses the one
/// open, posts sluice's check run on its head twice and comments once.
/// Skipped when unset.
#[test]
fn live_pull_request_calls() {
    use crate::profiles::github::forge::{Forge as _, Posting, Status};
    let Ok(name) = std::env::var("SLUICE_GITHUB_TEST_REPO") else {
        return;
    };
    let var = |k: &str| std::env::var(k).unwrap_or_else(|_| panic!("{k} is unset"));
    let r = Repo::from_url(&format!("https://github.com/{name}.git")).unwrap();
    let key = std::fs::read(var("SLUICE_GITHUB_TEST_KEY")).unwrap();
    let app = App::new(
        var("SLUICE_GITHUB_TEST_APP").parse().unwrap(),
        &key,
        crate::profiles::github::app::API,
        Box::new(Utc::now),
        Arc::new(Policy::command()),
    )
    .unwrap();
    let base = std::env::var("SLUICE_GITHUB_TEST_BASE").unwrap_or_else(|_| "main".into());
    let head = var("SLUICE_GITHUB_TEST_HEAD");
    let pull = match app
        .pulls(&r, &base)
        .unwrap()
        .into_iter()
        .find(|p| p.head_ref == head)
    {
        Some(p) => p,
        None => app
            .open(
                &r,
                &base,
                &head,
                "sluice live test",
                "opened by sluice's live test",
                false,
            )
            .unwrap(),
    };
    app.reviews(&r, pull.number).unwrap();
    app.checks(&r, &pull.head).unwrap();
    app.readied(&r, pull.number).unwrap();
    let existing = app.posted(&r, &pull.head).unwrap().map(|p| p.id);
    let waiting = Posting {
        status: Status::Queued,
        title: "waiting".into(),
        summary: "sluice's live test".into(),
        text: None,
    };
    app.post(&r, &pull.head, existing, &waiting).unwrap();
    let posted = app.posted(&r, &pull.head).unwrap().unwrap();
    assert_eq!(posted.posting, waiting);
    let landed = Posting {
        status: Status::Success,
        title: "landed".into(),
        summary: String::new(),
        text: Some("## sluice: landed\n| | Check |".into()),
    };
    app.post(&r, &pull.head, Some(posted.id), &landed).unwrap();
    assert_eq!(app.posted(&r, &pull.head).unwrap().unwrap().posting, landed);
    app.comment(&r, pull.number, "sluice's live test").unwrap();
    assert!(app
        .comments(&r, pull.number)
        .unwrap()
        .iter()
        .any(|c| c == "sluice's live test"));
    app.edit(&r, pull.number, None, "edited by sluice's live test")
        .unwrap();
}

/// A call the forge's API answers 401 on the token held is made again on one
/// bought afresh, which sluice holds after
/// (`every-call-to-a-remote-runs-under-one-retry-policy`).
#[test]
fn a_call_refused_its_token_is_made_on_a_fresh_one() {
    use crate::profiles::github::forge::Forge as _;
    let clock = Clock::new();
    let forge = Forge::new(&clock);
    let sold = Mutex::new(0);
    let fake = Fake::start(move |r: &Request| {
        if r.path != "/repos/o/r/pulls/7" {
            return forge.answer(r, &sold);
        }
        if r.header("Authorization") == Some("Bearer token-1") {
            return json(401, json!({ "message": "Bad credentials" }));
        }
        json(
            200,
            json!({ "number": 7, "state": "open", "head": { "ref": "unit/a" }, "base": { "ref": "main" } }),
        )
    });
    // A clock that moves on at each reading, so the fresh token is
    // settled at once.
    let app = App::new(APP, KEY, fake.url(), ticking(&clock), policy())
        .unwrap()
        .answered_by(fake.answerer());
    assert_eq!(app.pull(&repo(), 7).unwrap().unwrap().number, 7);
    let asked: Vec<_> = fake
        .requests()
        .into_iter()
        .filter(|r| r.path == "/repos/o/r/pulls/7")
        .map(|r| r.header("Authorization").unwrap().to_string())
        .collect();
    assert_eq!(asked, ["Bearer token-1", "Bearer token-2"]);
    assert_eq!(app.token(&repo()).unwrap(), "token-2");
    assert_eq!(minted(&fake), 2);
}

/// The fake API answering `/repos/o/r/pulls/7` with 401 to `refused` and
/// with the pull request to any other token; every other call as `forge`
/// answers it.
fn refusing(forge: Forge, refused: &'static str) -> Fake {
    let sold = Mutex::new(0);
    Fake::start(move |r: &Request| {
        if r.path != "/repos/o/r/pulls/7" {
            return forge.answer(r, &sold);
        }
        if r.header("Authorization") == Some(refused) {
            return json(401, json!({ "message": "Bad credentials" }));
        }
        json(
            200,
            json!({ "number": 7, "state": "open", "head": { "ref": "unit/a" }, "base": { "ref": "main" } }),
        )
    })
}

/// The `Authorization` each read of `/repos/o/r/pulls/7` carried.
fn pull_reads(fake: &Fake) -> Vec<String> {
    fake.requests()
        .into_iter()
        .filter(|r| r.path == "/repos/o/r/pulls/7")
        .map(|r| r.header("Authorization").unwrap().to_string())
        .collect()
}

/// A read GitHub refuses on the command's token is made again on one the
/// command gives afresh, after it was told to erase the refused one, and
/// sluice holds the fresh one after
/// (`every-call-to-a-remote-runs-under-one-retry-policy`).
#[test]
fn a_call_refused_a_commands_token_is_made_on_one_got_afresh() {
    crate::in_kit(|kit, _| {
        use crate::profiles::github::forge::Forge as _;
        let clock = Clock::new();
        let fake = refusing(Forge::new(&clock), "Bearer token-1");
        let scratch = Scratch::new(&kit, "command-renew");
        let command = credential_script(&scratch, counting(End::None));
        // A clock that moves on at each reading, so the fresh token is
        // settled at once.
        let app = commanded(&fake, command, ticking(&clock));
        assert_eq!(app.pull(&repo(), 7).unwrap().unwrap().number, 7);
        assert_eq!(pull_reads(&fake), ["Bearer token-1", "Bearer token-2"]);
        assert_eq!(script_log(&scratch), ["get", "erase token-1", "get"]);
        assert_eq!(app.token(&repo()).unwrap(), "token-2");
    })
}

/// Bindings on several threads share one token: apps opened on eight
/// threads at once, holding one store as the host process's bindings do,
/// get `o/r`'s token from the command once, asked once what it reaches,
/// and each takes it; an app of another id holding the same store gets
/// its own.
#[test]
fn apps_holding_one_store_get_a_repositorys_token_once() {
    crate::in_kit(|kit, _| {
        use crate::profiles::Tokens;
        let now = crate::kit_clock(&kit);
        let clock = Clock::new();
        let fake = Forge::new(&clock).start();
        let scratch = Scratch::new(&kit, "command-shared");
        let command = credential_script(&scratch, counting(End::FromNow(3600)));
        let tokens = Tokens::default();
        let start = Arc::new(std::sync::Barrier::new(8));
        let threads: Vec<_> = (0..8)
            .map(|_| {
                let (command, tokens, start) = (command.clone(), tokens.clone(), start.clone());
                let (url, answerer) = (fake.url().to_string(), fake.answerer());
                std::thread::spawn(move || {
                    let app = App::commanded(
                        APP,
                        command.command,
                        command.programs,
                        &url,
                        Box::new(now),
                        policy(),
                    )
                    .answered_by(answerer)
                    .holding(tokens);
                    start.wait();
                    app.token(&repo()).unwrap()
                })
            })
            .collect();
        let got: Vec<String> = threads.into_iter().map(|t| t.join().unwrap()).collect();
        assert_eq!(got, vec!["token-1"; 8]);
        assert_eq!(script_log(&scratch), ["get"]);
        let reaches = || {
            fake.requests()
                .iter()
                .filter(|r| r.path.starts_with("/installation/repositories"))
                .count()
        };
        assert_eq!(reaches(), 1);
        let again = App::commanded(
            APP,
            command.command.clone(),
            command.programs.clone(),
            fake.url(),
            Box::new(now),
            policy(),
        )
        .answered_by(fake.answerer())
        .holding(tokens.clone());
        assert_eq!(again.token(&repo()).unwrap(), "token-1");
        let other = App::commanded(
            APP + 1,
            command.command,
            command.programs,
            fake.url(),
            Box::new(now),
            policy(),
        )
        .answered_by(fake.answerer())
        .holding(tokens);
        assert_eq!(other.token(&repo()).unwrap(), "token-2");
        assert_eq!(script_log(&scratch), ["get", "get"]);
    })
}

/// A token got afresh by one binding is the one another binding refused
/// takes: two apps hold one store; GitHub refuses the first token to one,
/// which erases it and gets a second; the other, refused the first token
/// too, takes the second, and the command is not asked again.
#[test]
fn a_token_got_afresh_is_the_one_another_refused_takes() {
    crate::in_kit(|kit, _| {
        use crate::profiles::github::forge::Forge as _;
        use crate::profiles::Tokens;
        let clock = Clock::new();
        let fake = refusing(Forge::new(&clock), "Bearer token-1");
        let scratch = Scratch::new(&kit, "command-shared-renew");
        let command = credential_script(&scratch, counting(End::None));
        let tokens = Tokens::default();
        let one = commanded(&fake, command.clone(), ticking(&clock)).holding(tokens.clone());
        let two = commanded(&fake, command, ticking(&clock)).holding(tokens);
        let url = "https://github.com/o/r.git";
        assert_eq!(two.credentials(url).unwrap().password, "token-1");
        assert_eq!(one.pull(&repo(), 7).unwrap().unwrap().number, 7);
        assert_eq!(pull_reads(&fake), ["Bearer token-1", "Bearer token-2"]);
        assert_eq!(two.renew(url, "token-1").unwrap().password, "token-2");
        assert_eq!(script_log(&scratch), ["get", "erase token-1", "get"]);
    })
}

/// A command that gives again the token GitHub refused gives none afresh,
/// and the read is not made again
/// (`every-call-to-a-remote-runs-under-one-retry-policy`).
#[test]
fn a_command_that_gives_the_refused_token_back_gives_none_afresh() {
    crate::in_kit(|kit, _| {
        use crate::profiles::github::forge::Forge as _;
        let clock = Clock::new();
        let fake = refusing(Forge::new(&clock), "Bearer token-1");
        let scratch = Scratch::new(&kit, "command-same");
        let command = credential_script(&scratch, Answers::Fixed("token-1".into()));
        let app = commanded(&fake, command, ticking(&clock));
        let err = format!("{:#}", app.pull(&repo(), 7).unwrap_err());
        assert!(err.contains("401 Bad credentials"), "{err}");
        assert!(err.contains("no token could be got afresh"), "{err}");
        assert!(
            err.contains("gave again the token GitHub refused for o/r"),
            "{err}"
        );
        assert_eq!(pull_reads(&fake), ["Bearer token-1"]);
    })
}

// Keyless bundles verified against the roots sluice carries, from the
// records alone (`a-run-counts-only-through-a-signer-the-gate-trusts`).

/// A recorded bundle under `tests/profiles/forge/`: `public-good`, a
/// GitHub Actions workflow's signature on the public-good instance, from
/// sigstore-rust's tests (prefix-dev/sigstore-example's `action.yaml`);
/// `github`, a signature of GitHub's own instance, timestamped with no log
/// entry; `staging`, one of Sigstore's staging instance, which sluice
/// carries no root of. Its envelope, as a signed run's.
fn recorded(name: &str) -> crate::signing::dsse::Envelope {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/profiles/forge")
        .join(format!("{name}.sigstore.json"));
    crate::profiles::github::keyless::envelope_of("forge", &std::fs::read(path).unwrap()).unwrap()
}

/// The identity of the workflow the public-good bundle was signed by, run
/// from `git_ref`.
fn signers_workflow(git_ref: &str) -> crate::profiles::github::keyless::Identity {
    crate::profiles::github::keyless::Identity::workflow(
        "prefix-dev",
        "sigstore-example",
        ".github/workflows/action.yaml",
        git_ref,
    )
}

/// A bundle the signer's workflow signed on its ref, logged on the
/// public-good instance, verifies against the root sluice carries, and
/// holds its statement.
#[test]
fn a_bundle_from_the_signers_workflow_counts() {
    let envelope = recorded("public-good");
    let identity = signers_workflow("refs/heads/main");
    crate::profiles::github::keyless::verify(&envelope, &identity).unwrap();
    let statement: serde_json::Value = serde_json::from_slice(&envelope.body().unwrap()).unwrap();
    assert_eq!(
        statement["predicateType"],
        "https://schemas.conda.org/attestations-publish-1.schema.json"
    );
    assert_eq!(
        statement["subject"][0]["name"],
        "signed-package-2.1.0-hb0f4dca_0.conda"
    );
}

/// A bundle of GitHub's own instance, with an RFC 3161 timestamp and no
/// transparency log entry, verifies against GitHub's root, which sluice
/// carries, by the identity it was issued.
#[test]
fn a_bundle_of_githubs_own_instance_counts() {
    use crate::profiles::github::keyless::{verify, Identity};
    let identity = Identity {
        uri: "https://dotcom.releases.github.com".into(),
        issuer: None,
    };
    let envelope = recorded("github");
    verify(&envelope, &identity).unwrap();
    let statement: serde_json::Value = serde_json::from_slice(&envelope.body().unwrap()).unwrap();
    assert_eq!(
        statement["predicateType"],
        "https://in-toto.io/attestation/release/v0.2"
    );
    let other = Identity {
        uri: "https://github.com/o/r/.github/workflows/sluice.yml@refs/heads/main".into(),
        issuer: Some(crate::profiles::github::keyless::GITHUB_ISSUER.into()),
    };
    assert!(verify(&envelope, &other).is_err());
}

/// A bundle signed by the workflow on any ref but the signer's, a pull
/// request's among them, counts for nothing, naming the identity it
/// carried (`a-run-counts-only-through-a-signer-the-gate-trusts`).
#[test]
fn a_bundle_from_a_pull_requests_ref_counts_for_nothing() {
    use crate::profiles::github::keyless::verify;
    let err = verify(
        &recorded("public-good"),
        &signers_workflow("refs/pull/7/merge"),
    )
    .unwrap_err();
    let said = format!("{err:#}");
    assert!(said.contains("does not verify"), "{said}");
    assert!(said.contains("refs/pull/7/merge"), "{said}");
    assert!(
        said.contains("prefix-dev/sigstore-example/.github/workflows/action.yaml@refs/heads/main"),
        "the identity it carried: {said}"
    );
}

/// A bundle no root sluice carries verifies, one of Sigstore's staging
/// instance, counts for nothing, with why.
#[test]
fn a_bundle_no_carried_root_verifies_counts_for_nothing() {
    use crate::profiles::github::keyless::{verify, Identity};
    let identity = Identity {
        uri: "https://github.com/sigstore-conformance/extremely-dangerous-public-oidc-beacon/.github/workflows/extremely-dangerous-oidc-beacon.yml@refs/heads/main".into(),
        issuer: None,
    };
    let said = format!("{:#}", verify(&recorded("staging"), &identity).unwrap_err());
    assert!(said.contains("does not verify"), "{said}");
}

/// `main`'s pool on GitHub Actions and its signer, as `sluice init actions`
/// appends them. A policy naming a pool on GitHub Actions, `forge`, and its
/// signer, for `main` and for feature branches made from it.
const POOL_POLICY: &str = "[tests]\nrunner = \"moon\"\n\n[branches.main]\nrequire = [\"#gate\"]\nremote = \"origin\"\n\
     \n[branches.\"feature/*\"]\nrequire = [\"#gate\"]\nremote = \"origin\"\n\
     \n[systems]\nlinux-x64 = { os = \"linux\", arch = \"x86_64\" }\n\
     \n[signers.forge]\ngithub = { workflow = \".github/workflows/sluice.yml\", ref = \"refs/heads/main\" }\n\
     \n[pools.forge]\ngithub = { workflow = \".github/workflows/sluice.yml\" }\nsigner = \"forge\"\n\
     runners = { linux-x64 = \"ubuntu-24.04\" }\n";

fn actions_pool() -> (sluice_core::policy::Pool, (String, sluice_seams::Setting)) {
    let p = sluice_core::policy::Policy::parse(POOL_POLICY).expect("the policy parses");
    (p.pools[0].clone(), p.signers["forge"].identity.clone())
}

/// The fake API answering for the pool's workflow on `main` with
/// `workflow`, `None` for none, and for a `sluice` environment with
/// `environment`, `None` for none, that any branch may use; the app may
/// run workflows. With it, the paths asked of it, in turn.
fn pool_forge(
    clock: &Clock,
    workflow: Option<&str>,
    environment: Option<serde_json::Value>,
) -> (Fake, std::sync::Arc<Mutex<Vec<String>>>) {
    use base64::Engine;
    let mut forge = Forge::new(clock);
    forge.permissions["actions"] = json!("write");
    let workflow = workflow.map(|w| base64::engine::general_purpose::STANDARD.encode(w));
    let asked = std::sync::Arc::new(Mutex::new(Vec::new()));
    let log = asked.clone();
    let minted = Mutex::new(0);
    let fake = Fake::start(move |r: &Request| {
        log.lock().unwrap().push(r.path.clone());
        match (r.path.as_str(), &environment) {
            ("/repos/o/r/contents/.github/workflows/sluice.yml?ref=main", _) => match &workflow {
                Some(w) => json(
                    200,
                    json!({ "type": "file", "encoding": "base64", "content": w }),
                ),
                None => json(404, json!({ "message": "Not Found" })),
            },
            ("/repos/o/r/environments/sluice", Some(e)) => json(200, e.clone()),
            ("/repos/o/r/environments/sluice", None) => {
                json(404, json!({ "message": "Not Found" }))
            }
            _ => forge.answer(r, &minted),
        }
    });
    (fake, asked)
}

/// `sluice forge check` names what a pool on GitHub Actions lacks, such
/// as a workflow its branch does not hold, and says all is set once the
/// workflow is as `sluice init actions` writes it.
#[test]
fn forge_check_names_a_pools_missing_workflow() {
    let clock = Clock::new();
    let (pool, signer) = actions_pool();
    let wants = crate::profiles::github::workflows::sluice();
    let (fake, _) = pool_forge(&clock, None, None);
    let found = crate::profiles::github::check::pool(
        &app(&fake, &clock),
        &repo(),
        &pool,
        Some(&signer),
        &wants,
    );
    assert_eq!(
        failures(&found),
        vec!["main holds no .github/workflows/sluice.yml: sluice init actions writes it, to land on main"],
        "{found:?}"
    );
    assert!(found.iter().any(|f| f.ok
        && f.what == "the signer forge verifies .github/workflows/sluice.yml at refs/heads/main"));
    assert!(found
        .iter()
        .any(|f| f.ok && f.what == "the app may run o/r's workflows"));

    // As init writes it: all set. One that differs is named.
    let (fake, _) = pool_forge(&clock, Some(&wants), None);
    let found = crate::profiles::github::check::pool(
        &app(&fake, &clock),
        &repo(),
        &pool,
        Some(&signer),
        &wants,
    );
    assert!(failures(&found).is_empty(), "{found:?}");
    let (fake, _) = pool_forge(&clock, Some("name: ours\n"), None);
    let found = crate::profiles::github::check::pool(
        &app(&fake, &clock),
        &repo(),
        &pool,
        Some(&signer),
        &wants,
    );
    let f = failures(&found);
    assert_eq!(f.len(), 1, "{found:?}");
    assert!(
        f[0].contains("is not as this sluice's init actions writes it"),
        "{}",
        f[0]
    );
}

/// `sluice forge check` asks for no `sluice` environment, since the pool's
/// sign job holds no key of the app's: a repository with none, or with one
/// any branch may use, passes the pool, and the check reads no environment
/// (`sluice-runs-in-a-workflow-by-its-own-action`).
#[test]
fn forge_check_asks_for_no_environment() {
    let clock = Clock::new();
    let (pool, signer) = actions_pool();
    let wants = crate::profiles::github::workflows::sluice();
    for environment in [
        None,
        Some(json!({ "name": "sluice", "deployment_branch_policy": null })),
    ] {
        let (fake, asked) = pool_forge(&clock, Some(&wants), environment.clone());
        let found = crate::profiles::github::check::pool(
            &app(&fake, &clock),
            &repo(),
            &pool,
            Some(&signer),
            &wants,
        );
        assert!(failures(&found).is_empty(), "{environment:?}: {found:?}");
        assert!(
            found.iter().all(|f| !f.what.contains("environment")),
            "{found:?}"
        );
        let asked = asked.lock().unwrap();
        assert!(
            asked.iter().all(|p| !p.contains("/environments")),
            "{asked:?}"
        );
    }
}
