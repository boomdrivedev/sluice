//! The harness with the previews' ends recorded as `sluice host` records
//! them: each in the preview's own record until the store of its drive holds
//! its `v8.PreviewEnded`. A branch keeps nothing of a preview's release.

use std::sync::Arc;

use sluice_conformance::{Harness, Rig};
use sluice_core::{Seams, Sluice};
use sluice_events::Event;
use sluice_fakes::{FakeCheckout, Fakes};
use sluice_seams::Checkout;
use sluice_store::drive::{Drive, Stores, SPOKEN};
use sluice_store::Previewed;
use weir_resident::kit::{self, Setup};
use weir_resident::store::Build;

/// A harness whose previews' acts are events of the store of `local`.
pub struct Recorded {
    pub h: Harness,
    checkout: Previewed<FakeCheckout>,
    stores: Arc<Stores>,
}

/// `test` over the harness that `make` gives, in weir's kit, off its runtime
/// as sluice's core runs.
pub fn recorded(
    make: impl FnOnce() -> Harness + Send + 'static,
    test: impl FnOnce(&Recorded) + Send + 'static,
) {
    kit::run(Setup::default(), |kit| async move {
        let folder = kit.state().join("host");
        std::fs::create_dir_all(&folder).unwrap();
        let build = Build::new("a test", "a test");
        let stores = Stores::new(&folder, kit.tasks(), SPOKEN, build);
        let given = kit.tasks().clone();
        given
            .core(move |_| {
                let h = make();
                let stores = Arc::new(stores.named(h.host()));
                let fakes = Fakes::of(h.w().clone());
                let on_a_remote = Arc::new(|_: &str| Ok(true));
                let checkout = Previewed::new(fakes.checkout, "o/r", stores.clone(), on_a_remote);
                test(&Recorded {
                    h,
                    checkout,
                    stores,
                });
            })
            .await;
    });
}

impl Recorded {
    pub fn sluice(&self) -> Sluice<'_> {
        let seams = Seams {
            checkout: &self.checkout,
            ..self.h.f.seams()
        };
        Sluice::new(seams, &self.h.f.clock)
    }

    /// How each preview ended, by its id and the reason, in order. This host
    /// wrote each end, and no ended record waits for the store any more.
    pub fn ends(&self) -> Vec<(String, String)> {
        assert!(self.checkout.ended_previews().unwrap().is_empty());
        let events = self.stores.events(&Drive::local()).unwrap();
        let events = events.into_iter().map(|(name, args)| {
            let read = Event::read(&name, args);
            read.expect("the store's event reads")
        });
        events
            .filter_map(|event| match event {
                Event::V8PreviewEnded(e) => {
                    assert_eq!(e.host, self.h.host());
                    let reason = serde_json::to_value(&e.reason).unwrap();
                    Some((e.preview_id, reason.as_str().unwrap().to_owned()))
                }
                _ => None,
            })
            .collect()
    }
}
