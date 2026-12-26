//! The published schema of the computer's own store, and the Rust weir writes
//! from it.

use std::path::Path;

use crate::published;

use sluice_events::host;
use weir_schema::{check, Form, Outputs};

/// The committed Rust is what weir writes from the pinned set.
#[test]
fn the_generated_rust_of_the_hosts_store_is_what_weir_writes() {
    let rust = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/generated-host");
    let outputs = Outputs {
        form: Form::Store,
        rust: Some(&rust),
        typescript: None,
    };
    let differences = check(&published::store("sluice-host-store"), &outputs)
        .unwrap_or_else(|failure| panic!("weir could not check the schema: {failure}"));
    assert!(
        differences.is_empty(),
        "the committed Rust is not what `weir schema gen \
         \"$SLUICE_PUBLISHED_SCHEMAS/stores/sluice-host-store\" --rust \
         crates/sluice-events/src/generated-host` writes: {differences:?}"
    );
}

/// The store has six events of its own, and each example reads as its schema
/// gives it and writes back the same. None has the name of an event of a
/// drive's store, since the claims and the deliveries of those stand in the
/// same file.
#[test]
fn each_event_of_the_hosts_store_reads_back() {
    assert_eq!(
        host::NAMES,
        [
            "v1.CheckoutReleaseFailed",
            "v1.CheckoutReleased",
            "v1.HostProblemFixed",
            "v1.HostProblemFound",
            "v1.RefWriteRefused",
            "v1.SubmitterRecorded",
        ]
    );
    for name in host::NAMES {
        assert!(!sluice_events::NAMES.contains(name), "{name}");
        let event = name.strip_prefix("v1.").unwrap();
        let file = published::file_of("sluice-host-store", 1, event);
        let examples = file["examples"].as_array().unwrap();
        assert!(!examples.is_empty(), "{name}");
        for example in examples {
            let event = host::Event::write(name, example.clone()).unwrap();
            assert_eq!(&event.args(), example, "{name}");
        }
    }
}
