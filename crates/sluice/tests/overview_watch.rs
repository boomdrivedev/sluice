//! `sluice overview --json --watch` of one folder over the fakes: what each
//! line it prints holds, and the policy read again once the branch moves.
//! The watch of the folders on its input, through the real `sluice host`,
//! is `tests/end_to_end/commands.rs`'s.

/// The parts of the tests' support that these tests take.
mod support {
    pub mod fake_host;

    pub use fake_host::*;
}

use std::cell::Cell;

use clap::Parser;
use sluice::{run, Cli, Pause};
use sluice_fakes::Fakes;

const BRANCH: &str = "bolt/concurrent-units";

/// The policy of `bolt/*`, testing up to `parallel` at once.
fn policy(parallel: usize) -> String {
    format!("[branches.\"bolt/*\"]\nrequired = [\"#gate\"]\nparallel = {parallel}\n")
}

fn setup(parallel: usize) -> Fakes {
    let f = Fakes::new();
    f.world.init(
        BRANCH,
        &[
            (".config/sluice.toml", &policy(parallel)),
            ("plugin/lib/plan.py", "plan"),
        ],
    );
    f.world.task("plugin:test", "plugin/");
    f
}

/// A pause that does `between(n)` before the `n`th wait, and stops after
/// `rounds` of them.
struct Between<'a> {
    n: Cell<usize>,
    rounds: usize,
    between: &'a dyn Fn(usize),
}

impl Pause for Between<'_> {
    fn pause(&self) -> bool {
        let n = self.n.get() + 1;
        self.n.set(n);
        if n > self.rounds {
            return false;
        }
        (self.between)(n);
        true
    }
}

/// `sluice <args>` over the fakes, pausing as `pause` says: its exit and
/// what it printed.
fn sluice(f: &Fakes, pause: &dyn Pause, args: &[&str]) -> (i32, String) {
    let cli = Cli::try_parse_from(std::iter::once("sluice").chain(args.iter().copied())).unwrap();
    let mut out = Vec::new();
    let host = support::FakeHost::new(f.world.clone(), 0);
    let code = run(cli, f.seams(), &host, &(), &(), &f.clock, pause, &mut out).unwrap();
    (code, String::from_utf8(out).unwrap())
}

fn lines(out: &str) -> Vec<serde_json::Value> {
    out.lines()
        .map(|l| serde_json::from_str(l).unwrap_or_else(|e| panic!("{e}: {l}")))
        .collect()
}

/// A watch of one folder: with no `--stdin`, each line is the overview as
/// `sluice host` serves it, with no `folder`, naming its tick, and, in a
/// repository that has sluice, with no `set_up`.
#[test]
fn a_watch_of_one_folder_prints_as_before() {
    let f = setup(2);
    let pause = Between {
        n: Cell::new(0),
        rounds: 1,
        between: &|_| {},
    };
    let (code, out) = sluice(&f, &pause, &["overview", "--json", "--watch"]);
    assert_eq!(code, sluice::STOPPED, "{out}");
    let first = &lines(&out)[0];
    assert_eq!(first["schema"], "sluice/overview@1", "{first}");
    assert!(first.get("folder").is_none(), "{first}");
    assert_eq!(first["tick"], 1, "{first}");
    assert!(first.get("set_up").is_none(), "{first}");
}

/// The policy read again once the branch moves
/// (`a-branchs-policy-is-one-toml-file-read-at-the-branchs-revision`): the
/// branch lands a revision whose policy tests up to 4 at once while a watch
/// runs; its next line shows the branch testing up to 4.
#[test]
fn a_watch_reads_the_policy_again_once_the_branch_moves() {
    let f = setup(2);
    let head = f
        .world
        .work(&f.world.tip(BRANCH), &[("plugin/lib/plan.py", Some("p2"))]);
    f.world.session("unit/a", "agent-a", &head);
    let never = Between {
        n: Cell::new(0),
        rounds: 0,
        between: &|_| {},
    };
    sluice(
        &f,
        &never,
        &["submit", BRANCH, "--worktree", "unit/a", "--no-wait"],
    );
    let between = |n: usize| {
        if n == 1 {
            f.world
                .hand_commit(BRANCH, &[(".config/sluice.toml", Some(&policy(4)))]);
        }
    };
    let pause = Between {
        n: Cell::new(0),
        rounds: 3,
        between: &between,
    };
    let (_, out) = sluice(&f, &pause, &["overview", "--json", "--watch"]);
    let lines = lines(&out);
    assert_eq!(lines[0]["branches"][0]["branch"], BRANCH, "{out}");
    assert_eq!(lines[0]["branches"][0]["parallel"], 2, "{out}");
    let last = lines.last().unwrap();
    assert_eq!(last["branches"][0]["parallel"], 4, "{out}");
}
