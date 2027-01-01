//! The kit that each of sluice's tests runs in: its setup, and the run of
//! a test's synchronous body on the kit's pool for blocking work (the
//! change `sluice-runs-on-the-residents-skeleton`, design "Each test takes
//! the kit").

use weir_resident::kit::Kit;

/// The setup of sluice's tests: the kit's, its pool for blocking work
/// bounded as `sluice host` bounds its own (the change
/// `sluice-runs-on-the-residents-skeleton`).
pub fn setup() -> weir_resident::kit::Setup {
    weir_resident::kit::Setup {
        blocking: sluice::host_process::BLOCKING_THREADS,
        ..weir_resident::kit::Setup::default()
    }
}

/// Runs `test`, a test's synchronous body, in the kit, on the kit's pool
/// for blocking work, as sluice host runs its core's calls, given the
/// kit. A panic in the body fails the test with the body's own words. The
/// process is told of an account's home and of a settings folder that are not
/// there before the first of its tests starts, so neither it nor a program
/// that it starts reads those of the person who runs it
/// (`a-test-reads-no-file-of-its-hosts-home@ca9854ac7889`).
pub fn in_kit<T: Send + 'static>(test: impl FnOnce(Kit) -> T + Send + 'static) -> T {
    static TOLD: std::sync::Once = std::sync::Once::new();
    TOLD.call_once(|| {
        let var = sluice::instance::TESTS_ACCOUNT_HOME_VAR;
        std::env::set_var(var, account_home());
        std::env::set_var("XDG_CONFIG_HOME", "/no-such-folder/config");
    });
    weir_resident::kit::run(setup(), |kit| async move {
        let given = kit.clone();
        kit.tasks().core(move |_| test(given)).await
    })
}

/// The home of the account of each sluice that a test starts, for
/// [`sluice::instance::TESTS_ACCOUNT_HOME_VAR`]: the one that the test gave
/// its own process, else a folder that is not there.
pub fn account_home() -> std::ffi::OsString {
    std::env::var_os(sluice::instance::TESTS_ACCOUNT_HOME_VAR)
        .unwrap_or_else(|| "/no-such-folder/account".into())
}
