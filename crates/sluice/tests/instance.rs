//! The host's settings as a command reads them (71, 91, 124, 136; ADR
//! 0012): the bound, its reserve, the forge's table and its discovery. How
//! the host process takes a change of them up is proven by the units of
//! `src/host_process/`.

#[path = "support/mod.rs"]
mod support;

use std::path::Path;

use sluice::instance::Instance;
use support::Scratch;

fn read(text: &str) -> anyhow::Result<Instance> {
    let dir = Scratch::new("instance-read");
    let path = dir.path().join("config.toml");
    std::fs::write(&path, text).unwrap();
    Instance::from_file(Some(&path), 16)
}

/// Session-runs-1 clause 91: with no `reserved`, session runs may hold
/// the whole bound.
#[test]
fn the_reserve_is_none_by_default() {
    assert_eq!(read("[runs]\nmax = 4\n").unwrap().reserved, 0);
    assert_eq!(Instance::from_file(None, 16).unwrap().reserved, 0);
    assert_eq!(
        Instance::from_file(Some(Path::new("/nonexistent/sluice.toml")), 16)
            .unwrap()
            .reserved,
        0
    );
}

/// 91: the host keeps `reserved` runs of its bound for submissions' runs.
#[test]
fn the_reserve_is_read_beside_the_bound() {
    let i = read("[runs]\nmax = 4\nreserved = 1\n").unwrap();
    assert_eq!((i.bound, i.reserved), (4, 1));
    // Beside the default bound, a quarter of the cores.
    assert_eq!(read("[runs]\nreserved = 3\n").unwrap().reserved, 3);
}

/// 91: a reserve at or above the bound leaves session runs nothing, and
/// is refused with the setting named.
#[test]
fn a_reserve_that_leaves_no_run_is_refused() {
    let e = read("[runs]\nmax = 2\nreserved = 2\n")
        .unwrap_err()
        .to_string();
    assert_eq!(
        e,
        "[runs] reserved = 2 leaves no run of [runs] max = 2 for session runs: \
         it must be less than the bound"
    );
    assert!(read("[runs]\nmax = 2\nreserved = 3\n").is_err());
    let e = read("[runs]\nmax = 2\nreserved = -1\n")
        .unwrap_err()
        .to_string();
    assert!(e.contains("[runs] reserved"), "{e}");
}

/// 124: branch protection reads only `[forge]` of the host's settings,
/// passing over a table, a field and a field of `[forge]` no sluice yet
/// reads, each of which every other command refuses.
#[test]
fn guarding_reads_only_the_forge() {
    use std::os::unix::fs::PermissionsExt;
    let dir = Scratch::new("instance-guarding");
    let key = dir.path().join("app.pem");
    std::fs::write(&key, "key").unwrap();
    std::fs::set_permissions(&key, std::fs::Permissions::from_mode(0o600)).unwrap();
    let path = dir.path().join("config.toml");
    std::fs::write(
        &path,
        format!(
            "[runs]\ncores = 12\n\n[later]\nx = 1\n\n[forge]\napp_id = 42\nkey = {:?}\nlater = 1\n",
            key.display().to_string()
        ),
    )
    .unwrap();
    let i = Instance::guarding_from(Some(&path)).unwrap();
    assert_eq!(
        i.forge,
        Some(sluice::instance::Forge {
            app_id: 42,
            source: sluice::instance::Source::Key(key.clone()),
            discovery: sluice::instance::DISCOVERY,
        })
    );
    assert_eq!((i.signing, i.bound), (None, 1));
    let e = format!("{:#}", Instance::from_file(Some(&path), 16).unwrap_err());
    assert!(e.contains(&path.display().to_string()), "{e}");

    // A forge guarding cannot read is an error naming the file.
    std::fs::write(&path, "[forge]\napp_id = \"42\"\nkey = \"k\"\n").unwrap();
    let e = format!("{:#}", Instance::guarding_from(Some(&path)).unwrap_err());
    assert!(e.contains(&path.display().to_string()), "{e}");
    std::fs::write(&path, "[forge]\nkey = \"k\"\n").unwrap();
    assert!(Instance::guarding_from(Some(&path)).is_err());

    // Settings that are not TOML are read by neither.
    std::fs::write(&path, "[runs\nnot toml").unwrap();
    let e = format!("{:#}", Instance::guarding_from(Some(&path)).unwrap_err());
    assert!(e.contains(&path.display().to_string()), "{e}");
    assert!(Instance::from_file(Some(&path), 16).is_err());

    // No file, no forge.
    assert_eq!(
        Instance::guarding_from(Some(&dir.path().join("none.toml")))
            .unwrap()
            .forge,
        None
    );
}

/// 136: a branch's open pull requests are asked for once a minute where
/// the host sets no `[forge] discovery`, at the interval it sets, and
/// never more often than every ten seconds.
#[test]
fn discovery_is_read_from_the_forge() {
    use std::os::unix::fs::PermissionsExt;
    use std::time::Duration;
    let dir = Scratch::new("instance-discovery");
    let key = dir.path().join("app.pem");
    std::fs::write(&key, "key").unwrap();
    std::fs::set_permissions(&key, std::fs::Permissions::from_mode(0o600)).unwrap();
    let forge = |lines: &str| {
        read(&format!(
            "[forge]\napp_id = 42\nkey = {:?}\n{lines}",
            key.display().to_string()
        ))
    };
    let discovery = |lines: &str| forge(lines).unwrap().forge.unwrap().discovery;
    assert_eq!(discovery(""), Duration::from_secs(60));
    assert_eq!(discovery("discovery = \"2m\"\n"), Duration::from_secs(120));
    assert_eq!(discovery("discovery = \"10s\"\n"), Duration::from_secs(10));
    let e = format!("{:#}", forge("discovery = \"5s\"\n").unwrap_err());
    assert!(
        e.contains("[forge] discovery = \"5s\" is shorter than ten seconds"),
        "{e}"
    );
    assert!(forge("discovery = \"soon\"\n").is_err());
}
