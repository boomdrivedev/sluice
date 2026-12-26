//! `sluice branch lead` over the fakes: who leads a branch, and the move of
//! its lead from a host whose store does not sync with this one's
//! (`one-lead-advances-a-branch-at-a-time@49c042012573`).

use clap::Parser;
use sluice::{run, Cli, CONFLICT};
use sluice_fakes::Fakes;
use sluice_seams::Holder;

use crate::support;

const POLICY: &str = "[branches.main]\nrequire = [\"#gate\"]\nremote = \"origin\"\n";

/// `main` on its remote, led by `box`, whose store is another.
fn led_by_box() -> (Fakes, Holder) {
    let f = Fakes::new();
    f.world.init("main", &[(".config/sluice.toml", POLICY)]);
    f.world.on_remote("main");
    let theirs = Holder {
        client: "another-store".into(),
        host: "box".into(),
        take: 3,
    };
    f.world.set_lead_ref("main", Some(theirs.clone()));
    (f, theirs)
}

fn sluice(f: &Fakes, args: &[&str]) -> (i32, String) {
    let cli = Cli::try_parse_from(std::iter::once("sluice").chain(args.iter().copied())).unwrap();
    let mut out = Vec::new();
    let host = support::FakeHost::new(f.world.clone(), 0);
    let code = run(
        cli,
        f.seams(),
        &host,
        &(),
        &(),
        &f.clock,
        &sluice::Sleep(std::time::Duration::ZERO),
        &mut out,
    )
    .unwrap();
    (code, String::from_utf8(out).unwrap())
}

/// A submit is refused, and names who leads and the command that moves the
/// lead. A move from a host that does not lead is refused. The move names
/// each submission that stays behind, and then this host leads.
#[test]
fn a_move_of_the_lead_names_what_stays_behind() {
    let (f, theirs) = led_by_box();
    f.world.keeps_store("main", &theirs.client, &[4, 5]);
    let (code, out) = sluice(&f, &["branch", "lead", "main"]);
    assert_eq!((code, out.trim_end()), (0, "box leads main, by take 3"));

    let head = f.world.work(&f.world.tip("main"), &[("a", Some("1"))]);
    f.world.session("unit/a", "agent-a", &head);
    let submit = ["submit", "main", "--worktree", "unit/a", "--no-wait"];
    let (code, out) = sluice(&f, &submit);
    assert_eq!(code, CONFLICT, "{out}");
    assert!(out.contains("box leads main"), "{out}");
    assert!(out.contains("sluice branch lead main --from box"), "{out}");

    let (code, out) = sluice(&f, &["branch", "lead", "main", "--from", "studio"]);
    assert_eq!(code, CONFLICT, "{out}");
    assert!(out.contains("box leads main"), "{out}");
    assert_eq!(f.world.lead_ref("main"), Some(theirs));

    let (code, out) = sluice(&f, &["branch", "lead", "main", "--from", "box"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("#4") && out.contains("#5"), "{out}");
    assert!(out.contains("stay in box's store"), "{out}");
    assert_eq!(f.world.lead_ref("main").map(|h| h.take), Some(4));
    let (code, out) = sluice(&f, &submit);
    assert_eq!(code, 0, "{out}");
}

/// Where this computer keeps no copy of the other store, the move says where
/// what stays behind is named.
#[test]
fn a_move_says_where_to_read_what_it_cannot() {
    let (f, _) = led_by_box();
    let (code, out) = sluice(&f, &["branch", "lead", "main", "--from", "box"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("`sluice status main` on box"), "{out}");
    let (_, out) = sluice(&f, &["branch", "lead", "main", "--json"]);
    let doc: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(doc["lead"]["take"], 4, "{out}");
}
