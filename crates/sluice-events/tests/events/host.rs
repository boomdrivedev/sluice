//! The schema of the computer's own store, `schemas-host/` of this crate, and
//! the Rust weir writes from it.

use std::path::{Path, PathBuf};

use serde_json::Value;
use sluice_events::host;
use weir_schema::{check, Form, Outputs};

fn folder(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(name)
}

/// The committed Rust is what weir writes from the crate's own schema.
#[test]
fn the_generated_rust_of_the_hosts_store_is_what_weir_writes() {
    let rust = folder("src/generated-host");
    let outputs = Outputs {
        form: Form::Store,
        rust: Some(&rust),
        typescript: None,
    };
    let differences = check(&folder("schemas-host"), &outputs)
        .unwrap_or_else(|failure| panic!("weir could not check the schema: {failure}"));
    assert!(
        differences.is_empty(),
        "the committed Rust is not what `weir schema gen crates/sluice-events/schemas-host --rust \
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
        let file = format!("schemas-host/{}.schema.json", name.replace('.', "/"));
        let file: Value = serde_json::from_slice(&std::fs::read(folder(&file)).unwrap()).unwrap();
        let examples = file["examples"].as_array().unwrap();
        assert!(!examples.is_empty(), "{name}");
        for example in examples {
            let event = host::Event::write(name, example.clone()).unwrap();
            assert_eq!(&event.args(), example, "{name}");
        }
    }
}
