//! The published schema of sluice's store, at the commit the devenv shell
//! pins, and the Rust weir writes from it, checked through weir's library,
//! so the gate needs no weir binary.

use crate::published;

use std::path::{Path, PathBuf};

use livestore_schema::Event;
use serde_json::Value;
use sluice_events::{v1, v2, v3, v4, v5, v6, v7, v8};
use weir_schema::{check, Difference, Form, How, Outputs};

fn events() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src/generated")
}

fn checked(schema: &Path) -> Vec<Difference> {
    let events = events();
    check(
        schema,
        &Outputs {
            form: Form::Store,
            rust: Some(&events),
            typescript: None,
        },
    )
    .unwrap_or_else(|failure| panic!("weir could not check the schema: {failure}"))
}

/// Outside the devenv shell, where the variable is unset or empty, the
/// read names the variable and the shell.
#[test]
fn outside_the_shell_the_read_names_the_variable() {
    for value in [None, Some("".into())] {
        let lacks = published::store_in(value.clone(), "sluice").unwrap_err();
        for named in ["SLUICE_PUBLISHED_SCHEMAS", "devenv shell"] {
            assert!(lacks.contains(named), "{value:?}: {lacks}");
        }
    }
    assert_eq!(
        published::store_in(Some("/nix/store/schemas".into()), "sluice"),
        Ok(PathBuf::from("/nix/store/schemas/stores/sluice"))
    );
}

/// The committed Rust is what weir writes from the pinned set.
#[test]
fn the_generated_rust_is_what_weir_writes() {
    let differences = checked(&published::store("sluice"));
    assert!(
        differences.is_empty(),
        "the committed Rust is not what `weir schema gen \"$SLUICE_PUBLISHED_SCHEMAS/stores/sluice\" --rust crates/sluice-events/src/generated` writes:\n{}",
        differences
            .iter()
            .map(Difference::to_string)
            .collect::<Vec<_>>()
            .join("\n")
    );
}

/// `sluice host` speaks each event of each version that the pinned set
/// holds, and no other.
#[test]
fn sluice_speaks_each_event_of_the_pinned_set() {
    let mut names: Vec<String> = Vec::new();
    for version in std::fs::read_dir(published::store("sluice")).unwrap() {
        let version = version.unwrap();
        if !version.file_type().unwrap().is_dir() {
            continue;
        }
        let folder = version.file_name().into_string().unwrap();
        for entry in std::fs::read_dir(version.path()).unwrap() {
            let file = entry.unwrap().file_name().into_string().unwrap();
            if let Some(name) = file.strip_suffix(".schema.json") {
                if name != "shared" {
                    names.push(format!("{folder}.{name}"));
                }
            }
        }
    }
    names.sort_unstable();
    assert!(names.iter().any(|n| n == "v6.HostAlive"), "{names:?}");
    let mut spoken = sluice_events::NAMES.to_vec();
    spoken.sort_unstable();
    assert_eq!(spoken, names);
}

/// An event added to a copy of the pinned set alone, with no Rust written for it,
/// fails the check: its version's file lacks its type, and `mod.rs`,
/// which names each version's events, lacks its name.
#[test]
fn an_event_added_to_the_schema_alone_fails_the_check() {
    let copy = tempfile::tempdir().unwrap();
    for version in std::fs::read_dir(published::store("sluice")).unwrap() {
        let version = version.unwrap();
        let to = copy.path().join(version.file_name());
        if version.file_type().unwrap().is_file() {
            std::fs::write(&to, std::fs::read(version.path()).unwrap()).unwrap();
            continue;
        }
        std::fs::create_dir(&to).unwrap();
        for entry in std::fs::read_dir(version.path()).unwrap() {
            let entry = entry.unwrap();
            std::fs::write(
                to.join(entry.file_name()),
                std::fs::read(entry.path()).unwrap(),
            )
            .unwrap();
        }
    }
    let v1 = copy.path().join("v1");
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
        [("mod.rs", How::Differs), ("v1.rs", How::Differs)],
        "{differences:?}"
    );
}

/// An event's file of version 1, read as JSON.
fn file(event: &str) -> Value {
    published::file(1, event)
}

/// The events of version 1, by the names of their files.
fn files() -> Vec<String> {
    let mut events: Vec<String> = std::fs::read_dir(published::store("sluice").join("v1"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter_map(|name| name.strip_suffix(".schema.json").map(str::to_owned))
        .filter(|name| name != "shared")
        .collect();
    events.sort();
    events
}

/// Reads each of an event's examples through `T` and writes it back.
fn reads_and_writes_back<T: Event>(event: &str) {
    reads_and_writes_back_of::<T>(1, event);
}

/// Reads each of an event's examples of version `version` through `T`
/// and writes it back.
fn reads_and_writes_back_of<T: Event>(version: u32, event: &str) {
    let examples = published::file(version, event)["examples"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert!(!examples.is_empty(), "{event} gives no example");
    for example in examples {
        let read: T = serde_json::from_value(example.clone())
            .unwrap_or_else(|error| panic!("{} refuses {example}: {error}", T::NAME));
        assert_eq!(serde_json::to_value(&read).unwrap(), example, "{}", T::NAME);
    }
}

/// Holds an event's LiveStore name to its file, and its fields to the
/// file's properties.
fn defines<T: Event>(event: &str) {
    let definition = T::def();
    assert_eq!(T::NAME, format!("v1.{event}"));
    assert_eq!(definition.name, T::NAME);
    let mut properties: Vec<String> = file(event)["properties"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect();
    properties.sort();
    let mut fields: Vec<String> = definition
        .schema
        .as_ref()
        .unwrap()
        .fields()
        .iter()
        .map(|(name, _)| name.clone())
        .collect();
    fields.sort();
    assert_eq!(fields, properties, "{}", T::NAME);
}

/// Each event's examples read as its schema gives them, and write back
/// the same.
#[test]
fn each_example_reads_and_writes_back() {
    reads_and_writes_back::<v1::Blamed>("Blamed");
    reads_and_writes_back::<v1::Combined>("Combined");
    reads_and_writes_back::<v1::Judged>("Judged");
    reads_and_writes_back::<v1::Landed>("Landed");
    reads_and_writes_back::<v1::Submitted>("Submitted");
}

/// Each preview event's examples, in version 2, read as its schema gives
/// them, and write back the same.
#[test]
fn each_preview_events_examples_read_back() {
    reads_and_writes_back_of::<v2::PreviewStarted>(2, "PreviewStarted");
    reads_and_writes_back_of::<v2::PreviewUp>(2, "PreviewUp");
    reads_and_writes_back_of::<v2::PreviewEnded>(2, "PreviewEnded");
}

#[test]
fn each_event_defines_its_name() {
    assert_eq!(
        files(),
        ["Blamed", "Combined", "Judged", "Landed", "Submitted"],
        "each event's file has its type here"
    );
    defines::<v1::Blamed>("Blamed");
    defines::<v1::Combined>("Combined");
    defines::<v1::Judged>("Judged");
    defines::<v1::Landed>("Landed");
    defines::<v1::Submitted>("Submitted");
}

/// Each ask event's examples, in version 3, read as its schema gives them,
/// and write back the same.
#[test]
fn each_ask_events_examples_read_back() {
    reads_and_writes_back_of::<v3::PreviewAsked>(3, "PreviewAsked");
    reads_and_writes_back_of::<v3::PreviewStopAsked>(3, "PreviewStopAsked");
    reads_and_writes_back_of::<v3::PreviewDeclined>(3, "PreviewDeclined");
}

/// The fields each event of version 3 requires, and the permission it
/// names: the drive's for the ask and the stop, a host's for the decline.
#[test]
fn an_asks_fields() {
    let fields = |event: &str| -> (Vec<String>, String) {
        let file = published::file(3, event);
        let required = file["required"]
            .as_array()
            .unwrap()
            .iter()
            .map(|field| field.as_str().unwrap().to_owned())
            .collect();
        (required, file["x-permission"].as_str().unwrap().to_owned())
    };
    assert_eq!(
        fields("PreviewAsked"),
        (
            [
                "preview",
                "repository",
                "branch",
                "revision",
                "host",
                "member",
                "asked_at",
                "expires_at"
            ]
            .map(String::from)
            .to_vec(),
            "boomdrive.preview.ask".to_owned()
        )
    );
    assert_eq!(
        fields("PreviewStopAsked"),
        (
            ["preview", "repository", "member", "asked_at"]
                .map(String::from)
                .to_vec(),
            "boomdrive.preview.ask".to_owned()
        )
    );
    assert_eq!(
        fields("PreviewDeclined"),
        (
            ["preview", "repository", "lacks", "declined_at"]
                .map(String::from)
                .to_vec(),
            "sluice.preview".to_owned()
        )
    );
}

/// Each delivery event's examples, in version 4, read as its schema gives
/// them, through its generated type and through `weir-delivery`'s JSON
/// spelling, and write back the same both ways.
#[test]
fn each_delivery_events_examples_read_back() {
    reads_and_writes_back_of::<v4::Delivery>(4, "Delivery");
    reads_and_writes_back_of::<v4::Handover>(4, "Handover");
    reads_and_writes_back_of::<v4::Confirmation>(4, "Confirmation");
    reads_and_writes_back_of::<v4::Known>(4, "Known");
    for event in ["Delivery", "Handover", "Confirmation", "Known"] {
        let examples = published::file(4, event)["examples"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        for example in examples {
            let read = weir_delivery::json::read(&example.to_string())
                .unwrap_or_else(|refused| panic!("weir refuses {example}: {refused}"));
            assert_eq!(read.name(), event);
            let written: Value = serde_json::from_str(&weir_delivery::json::write(&read)).unwrap();
            assert_eq!(written, example, "{event}");
        }
    }
}

/// The fields each event of version 4 requires, weir-delivery's in their
/// order with `format` first, the permission each names, and that none
/// names a number.
#[test]
fn a_delivery_events_fields() {
    let fields = |event: &str| -> (Vec<String>, String) {
        let file = published::file(4, event);
        assert!(
            file["properties"].get("number").is_none(),
            "{event} names `number`"
        );
        let required = file["required"]
            .as_array()
            .unwrap()
            .iter()
            .map(|field| field.as_str().unwrap().to_owned())
            .collect();
        (required, file["x-permission"].as_str().unwrap().to_owned())
    };
    let deliver = || "sluice.deliver".to_owned();
    assert_eq!(
        fields("Delivery"),
        (
            [
                "format",
                "key",
                "readers",
                "message",
                "recorded_at",
                "expires_at"
            ]
            .map(String::from)
            .to_vec(),
            deliver()
        )
    );
    assert_eq!(
        fields("Handover"),
        (
            ["format", "key", "reader", "by", "at"]
                .map(String::from)
                .to_vec(),
            deliver()
        )
    );
    assert_eq!(
        fields("Confirmation"),
        (
            ["format", "key", "reader", "at"].map(String::from).to_vec(),
            deliver()
        )
    );
    assert_eq!(
        fields("Known"),
        (
            ["format", "reader", "known_at"].map(String::from).to_vec(),
            deliver()
        )
    );
}

/// Each claim event's examples, in version 5, read as its schema gives
/// them, and write back the same.
#[test]
fn each_claim_events_examples_read_back() {
    reads_and_writes_back_of::<v5::WorktreeClaimed>(5, "WorktreeClaimed");
    reads_and_writes_back_of::<v5::WorktreeReleased>(5, "WorktreeReleased");
}

/// The fields each event of version 5 requires, the values of a
/// release's `why`, and the permission each names, one no member holds.
#[test]
fn a_claims_fields() {
    let fields = |event: &str| -> (Vec<String>, String) {
        let file = published::file(5, event);
        let required = file["required"]
            .as_array()
            .unwrap()
            .iter()
            .map(|field| field.as_str().unwrap().to_owned())
            .collect();
        (required, file["x-permission"].as_str().unwrap().to_owned())
    };
    let claim = || "sluice.claim".to_owned();
    assert_eq!(
        fields("WorktreeClaimed"),
        (
            ["worktree", "branch", "socket", "claimed_at"]
                .map(String::from)
                .to_vec(),
            claim()
        )
    );
    assert_eq!(
        fields("WorktreeReleased"),
        (
            ["worktree", "socket", "why", "released_at"]
                .map(String::from)
                .to_vec(),
            claim()
        )
    );
    assert_eq!(
        published::file(5, "WorktreeReleased")["properties"]["why"]["enum"],
        serde_json::json!(["released", "removed"])
    );
}

/// Each event of version 6's examples read as its schema gives them, and
/// write back the same.
#[test]
fn version_6s_examples_read_back() {
    reads_and_writes_back_of::<v6::RecordsWritten>(6, "RecordsWritten");
    reads_and_writes_back_of::<v6::HostAlive>(6, "HostAlive");
    reads_and_writes_back_of::<v6::RunsSigned>(6, "RunsSigned");
}

/// The fields each event of version 6 requires, and the permission it
/// names. Each is closed.
#[test]
fn version_6s_fields() {
    for (event, required, permission) in [
        (
            "RecordsWritten",
            &[
                "repository",
                "branch",
                "write",
                "put",
                "append",
                "remove",
                "written_at",
            ][..],
            "sluice.record",
        ),
        (
            "HostAlive",
            &["repository", "host", "held", "bound", "at"],
            "sluice.alive",
        ),
        (
            "RunsSigned",
            &["repository", "signer", "signed_at", "records"],
            "sluice.sign",
        ),
    ] {
        let file = published::file(6, event);
        assert_eq!(file["required"], serde_json::json!(required), "{event}");
        assert_eq!(file["x-permission"], permission, "{event}");
        assert_eq!(file["additionalProperties"], false, "{event} is closed");
    }
}

/// Each quarantine event's examples, in version 7, read as its schema
/// gives them, and write back the same.
#[test]
fn each_quarantine_events_examples_read_back() {
    reads_and_writes_back_of::<v7::TestFlaky>(7, "TestFlaky");
    reads_and_writes_back_of::<v7::TestQuarantined>(7, "TestQuarantined");
    reads_and_writes_back_of::<v7::QuarantinedTestRan>(7, "QuarantinedTestRan");
    reads_and_writes_back_of::<v7::TestReleased>(7, "TestReleased");
}

/// The fields each quarantine event of version 7 requires, the values of
/// a quarantined test's `result`, the fields of each approval a
/// quarantine keeps, and the permission each names.
#[test]
fn the_quarantines_fields() {
    let fields = |event: &str| -> (Vec<String>, String) {
        let file = published::file(7, event);
        let required = file["required"]
            .as_array()
            .unwrap()
            .iter()
            .map(|field| field.as_str().unwrap().to_owned())
            .collect();
        (required, file["x-permission"].as_str().unwrap().to_owned())
    };
    let of = |names: &[&str]| -> (Vec<String>, String) {
        (
            names.iter().map(|n| n.to_string()).collect(),
            "sluice.judge".to_owned(),
        )
    };
    assert_eq!(
        fields("TestFlaky"),
        of(&[
            "repository",
            "task",
            "test",
            "branch",
            "combination",
            "found_at"
        ])
    );
    assert_eq!(
        fields("TestQuarantined"),
        of(&["repository", "task", "test", "approvals", "quarantined_at"])
    );
    assert_eq!(
        published::file(7, "TestQuarantined")["properties"]["approvals"]["items"]["$ref"],
        "shared.schema.json#/$defs/approval"
    );
    assert_eq!(
        published::file(7, "shared")["$defs"]["approval"]["required"],
        serde_json::json!(["artifact", "approver", "at", "signature"])
    );
    assert_eq!(
        fields("QuarantinedTestRan"),
        of(&[
            "repository",
            "task",
            "test",
            "branch",
            "combination",
            "result",
            "toward_release",
            "ran_at"
        ])
    );
    assert_eq!(
        fields("TestReleased"),
        of(&["repository", "task", "test", "passes", "released_at"])
    );
    let ran = published::file(7, "QuarantinedTestRan");
    assert_eq!(
        ran["properties"]["result"]["enum"],
        serde_json::json!(["passed", "failed", "flaky", "absent"])
    );
    assert_eq!(ran["properties"]["toward_release"]["type"], "boolean");
    for event in [
        "TestFlaky",
        "TestQuarantined",
        "QuarantinedTestRan",
        "TestReleased",
    ] {
        let file = published::file(7, event);
        assert_eq!(file["additionalProperties"], false, "{event} is closed");
        assert!(file["title"].is_string(), "{event} has a title");
        assert!(
            file["examples"].as_array().is_some_and(|e| e.len() >= 2),
            "{event} gives two examples or more"
        );
        for (name, field) in file["properties"].as_object().unwrap() {
            assert!(
                field["description"].is_string(),
                "{event}'s {name} has a description"
            );
        }
    }
}

/// Each example of the three events that version 8 grew reads back, and an
/// event with no word of the field that was added reads and leaves it unsaid.
#[test]
fn an_event_without_the_added_fields_reads() {
    reads_and_writes_back_of::<v8::RunFinished>(8, "RunFinished");
    reads_and_writes_back_of::<v8::CheckRequested>(8, "CheckRequested");
    reads_and_writes_back_of::<v8::RunLost>(8, "RunLost");
    let without = |event: &str, field: &str| {
        let mut example = published::file(8, event)["examples"][0].clone();
        example.as_object_mut().unwrap().remove(field);
        example
    };
    let run = without("RunFinished", "files_pushed");
    let read: v8::RunFinished = serde_json::from_value(run.clone()).unwrap();
    assert_eq!(read.files_pushed, None);
    assert_eq!(serde_json::to_value(&read).unwrap(), run);
    let ask = without("CheckRequested", "run_again");
    let read: v8::CheckRequested = serde_json::from_value(ask.clone()).unwrap();
    assert_eq!(read.run_again, None);
    assert_eq!(serde_json::to_value(&read).unwrap(), ask);
    let mut lost = without("RunLost", "none");
    lost["reason"] = "push_failed".into();
    let read: v8::RunLost = serde_json::from_value(lost.clone()).unwrap();
    assert!(matches!(read.reason, v8::RunLostReason::PushFailed));
    assert_eq!(serde_json::to_value(&read).unwrap(), lost);
}
