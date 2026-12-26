//! The form of what a lead ref names, and a late push over the units' way to
//! a remote. The refs against real git are in the end-to-end set.

use super::*;
use crate::profiles::pushed_refs::fake::World;

fn holder(host: &str, take: u64) -> Holder {
    Holder {
        client: format!("client-{host}"),
        host: host.into(),
        take,
    }
}

/// What the ref names is read as it was written, with a landing or none.
/// Every other form is refused, and so is a holder that no such form can
/// name.
#[test]
fn a_lead_is_read_as_written_and_any_other_form_is_refused() {
    let by = holder("box", 3);
    let landed = Rev::new("0123456789abcdef0123456789abcdef01234567");
    assert_eq!(read(&written(&by, None).unwrap()).unwrap(), by);
    assert_eq!(read(&written(&by, Some(&landed)).unwrap()).unwrap(), by);
    let form = |schema: &str, host: &str, take: u64, more: &str| {
        format!(
            r#"{{"schema":"{schema}","client":"c","host":"{host}","take":{take},"landed":null{more}}}"#
        )
    };
    assert!(read(form(SCHEMA, "box", 1, "").as_bytes()).is_ok());
    for (bad, why) in [
        (form("sluice/lead@2", "box", 1, ""), "its schema is"),
        (form(SCHEMA, "", 1, ""), "its host"),
        (form(SCHEMA, "a\\u001b[2J", 1, ""), "its host"),
        (form(SCHEMA, "box", 0, ""), "its take is 0"),
        (form(SCHEMA, "box", 1, r#","more":1"#), "not a lead's"),
        ("box".to_string(), "not a lead's"),
    ] {
        let e = format!("{:#}", read(bad.as_bytes()).unwrap_err());
        assert!(e.contains(why), "{bad}: {e}");
    }
    assert!(written(&holder("", 1), None).is_err());
}

/// A host that slept while another took the lead moves neither ref, and is
/// told who leads. Its push is sent once, and none is sent once it knows.
#[test]
fn a_former_lead_moves_nothing_and_is_told_who_leads() {
    crate::in_kit(|kit, _| {
        let world = World::new(&kit, "lead-late", &[("README", "scratch\n")]);
        let base = world.on_origin("refs/heads/main").unwrap();
        let (box_repo, studio_repo) = (world.clone("box"), world.clone("studio"));
        let (a, b) = (world.pushed(&box_repo), world.pushed(&studio_repo));
        let store = ["client-box".to_string(), "client-studio".to_string()];
        let (slept, now) = (holder("box", 1), holder("studio", 2));
        for (host, by) in [(&a, &slept), (&b, &now)] {
            let took = LeadRefs::new(host).take("main", by, Over::Store(&store));
            assert_eq!(took.unwrap(), Taken::Named);
        }
        let late = box_repo.commit(&[&base], &[("u", "1\n")]);
        for _ in 0..2 {
            let landed = LeadRefs::new(&a).land("main", &slept, &base, &late);
            assert_eq!(landed.unwrap(), Landed::Lost(Some(now.clone())));
        }
        assert_eq!(world.remotes.made("push"), 3, "two takes, one landing");
        assert_eq!(world.on_origin("refs/heads/main"), Some(base));
    })
}
