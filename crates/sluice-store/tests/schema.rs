//! The store's schema and the Rust weir writes from it (the change
//! `sluice-keeps-a-store-for-each-drive-its-host-serves`, design D9).

use std::path::{Path, PathBuf};

use weir_schema::{check, Difference, How, Outputs};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn schema() -> PathBuf {
    root().join("schema")
}

fn events() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src/events")
}

fn checked(schema: &Path) -> Vec<Difference> {
    let events = events();
    check(
        schema,
        &Outputs {
            rust: Some(&events),
            typescript: None,
        },
    )
    .unwrap_or_else(|failure| panic!("weir could not check the schema: {failure}"))
}

/// Spec: "The committed Rust is what weir writes from the schema".
#[test]
fn the_generated_rust_is_what_weir_writes() {
    let differences = checked(&schema());
    assert!(
        differences.is_empty(),
        "the committed Rust is not what `weir schema gen schema --rust crates/sluice-store/src/events` writes:\n{}",
        differences
            .iter()
            .map(Difference::to_string)
            .collect::<Vec<_>>()
            .join("\n")
    );
}

/// Spec: "An event added to the schema alone".
#[test]
fn an_event_added_to_the_schema_alone_fails_the_check() {
    let copy = tempfile::tempdir().unwrap();
    let v1 = copy.path().join("v1");
    std::fs::create_dir(&v1).unwrap();
    for entry in std::fs::read_dir(schema().join("v1")).unwrap() {
        let entry = entry.unwrap();
        std::fs::copy(entry.path(), v1.join(entry.file_name())).unwrap();
    }
    std::fs::write(
        v1.join("Withdrawn.schema.json"),
        r##"{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "description": "A submission was withdrawn.",
  "x-permission": "sluice.submit",
  "type": "object",
  "additionalProperties": false,
  "required": ["submission"],
  "properties": {
    "submission": { "$ref": "shared.schema.json#/$defs/submission" }
  }
}
"##,
    )
    .unwrap();
    let differences = checked(copy.path());
    assert_eq!(
        differences
            .iter()
            .map(|d| (d.path.file_name().unwrap().to_str().unwrap(), d.how))
            .collect::<Vec<_>>(),
        [("v1.rs", How::Differs)],
        "{differences:?}"
    );
}
