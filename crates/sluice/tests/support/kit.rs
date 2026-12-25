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
/// kit. A panic in the body fails the test with the body's own words.
pub fn in_kit<T: Send + 'static>(test: impl FnOnce(Kit) -> T + Send + 'static) -> T {
    weir_resident::kit::run(setup(), |kit| async move {
        let given = kit.clone();
        kit.tasks().core(move |_| test(given)).await
    })
}
