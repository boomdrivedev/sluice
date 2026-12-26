//! The fields of a branch's events that hold an identifier, in which a long
//! mixed word is no secret: a digest, a key, a signature, a name, an address,
//! an id or a path. Every field whose form is not words is one.

/// Those that each event of version 8 has.
const EACH: [&str; 4] = ["/repository", "/branch", "/host", "/cause"];

/// Those that an event has of its own.
const OWN: &[(&str, &[&str])] = &[
    (
        "v8.AgentRunFinished",
        &[
            "/run_id",
            "/platform",
            "/executor_grant",
            "/check_results/*/check",
            "/check_results/*/cache_key",
            "/check_results/*/failed_dependencies/*",
            "/check_results/*/missing_input_file",
            "/check_results/*/failed_tests/*",
            "/check_results/*/quarantined_tests_passed/*",
            "/check_results/*/quarantined_tests_failed/*",
            "/signature_event_ids/*",
        ],
    ),
    ("v8.BranchArchived", &["/archive_ref"]),
    ("v8.BranchCreated", &["/base_branch"]),
    (
        "v8.BranchGatesChanged",
        &[
            "/gates/*/branch_pattern",
            "/gates/*/required_checks/*",
            "/gates/*/approvers/*",
            "/check_platforms/*/branch_pattern",
            "/check_platforms/*/check",
            "/check_platforms/*/platform",
        ],
    ),
    ("v8.BranchProblemFixed", &["/problem_id"]),
    (
        "v8.BranchProblemFound",
        &[
            "/problem_id",
            "/check",
            "/file",
            "/waiting_submission_ids/*",
        ],
    ),
    ("v8.CheckRequestDelayed", &["/check_request_id"]),
    (
        "v8.CheckRequested",
        &[
            "/check_request_id",
            "/check",
            "/matching_checks/*",
            "/source_branch",
            "/launch_id",
            "/requested_by",
        ],
    ),
    (
        "v8.CheckResultsRecorded",
        &[
            "/run_id",
            "/check_results/*/check",
            "/check_results/*/cache_key",
            "/check_results/*/failed_dependencies/*",
            "/check_results/*/missing_input_file",
            "/check_results/*/failed_tests/*",
            "/check_results/*/quarantined_tests_passed/*",
            "/check_results/*/quarantined_tests_failed/*",
        ],
    ),
    ("v8.ChecksSkipped", &["/run_id", "/skipped_checks/*"]),
    ("v8.CombinationDiscarded", &["/combination_id"]),
    (
        "v8.CombinationFailed",
        &["/combination_id", "/failed_checks/*", "/unsigned_checks/*"],
    ),
    (
        "v8.CombinationFormed",
        &["/combination_id", "/submission_ids/*"],
    ),
    ("v8.ExternalCallFinished", &["/call_id", "/created_id"]),
    (
        "v8.ExternalCallStarted",
        &["/call_id", "/target", "/run_id", "/moved_to_ref"],
    ),
    (
        "v8.FlakyTestFound",
        &["/check", "/test", "/found_on_branch", "/combination_id"],
    ),
    ("v8.LandingCancelled", &["/landing_id"]),
    ("v8.LandingCompleted", &["/landing_id"]),
    ("v8.LandingPushRejected", &["/landing_id"]),
    (
        "v8.LandingStarted",
        &[
            "/landing_id",
            "/commits/*/submission_id",
            "/commits/*/combination_id",
        ],
    ),
    (
        "v8.MergeConflictFound",
        &[
            "/submission_id",
            "/conflicting_paths/*",
            "/conflicting_submission_ids/*",
        ],
    ),
    ("v8.MissingLandingAcceptRequested", &["/requested_by"]),
    ("v8.PreviewDeclined", &["/preview_id"]),
    ("v8.PreviewEnded", &["/preview_id"]),
    ("v8.PreviewReady", &["/preview_id"]),
    (
        "v8.PreviewRequested",
        &["/preview_id", "/requested_by_member", "/requested_host"],
    ),
    (
        "v8.PreviewStarted",
        &[
            "/preview_id",
            "/addresses/*",
            "/addresses/*/label",
            "/addresses/*/url",
        ],
    ),
    (
        "v8.PreviewStopRequested",
        &["/preview_id", "/requested_by_member"],
    ),
    ("v8.ReorderRefused", &["/submission_id"]),
    (
        "v8.ReorderRequested",
        &[
            "/submission_id",
            "/requested_by",
            "/land_after_submission_ids/*",
        ],
    ),
    (
        "v8.RequiredChecksRemoved",
        &["/combination_id", "/removed_checks/*"],
    ),
    ("v8.RunClaimed", &["/run_id", "/pool"]),
    ("v8.RunDeclined", &["/run_id"]),
    (
        "v8.RunFinished",
        &[
            "/run_id",
            "/platform",
            "/executor_grant",
            "/signature_event_ids/*",
            "/file_host",
            "/pool_job_url",
            "/check_results/*/check",
            "/check_results/*/cache_key",
            "/check_results/*/failed_dependencies/*",
            "/check_results/*/missing_input_file",
            "/check_results/*/failed_tests/*",
            "/check_results/*/quarantined_tests_passed/*",
            "/check_results/*/quarantined_tests_failed/*",
        ],
    ),
    (
        "v8.RunLost",
        &["/run_id", "/failed_step", "/file_host", "/pool_job_url"],
    ),
    (
        "v8.RunPlanned",
        &[
            "/run_id",
            "/combination_id",
            "/checks/*",
            "/platform",
            "/retry_of_run_id",
            "/check_request_id",
        ],
    ),
    (
        "v8.RunResultSigned",
        &[
            "/run_id",
            "/signer",
            "/payload_type",
            "/payload",
            "/key_id",
            "/signature",
        ],
    ),
    ("v8.RunStarted", &["/run_id"]),
    (
        "v8.SettingsErrorFound",
        &[
            "/combination_id",
            "/file",
            "/check",
            "/branch_pattern",
            "/broken_rule",
            "/sluice_version",
        ],
    ),
    ("v8.SubmissionAlreadyLanded", &["/submission_id"]),
    (
        "v8.SubmissionRejected",
        &["/submission_id", "/combination_id"],
    ),
    (
        "v8.SubmissionReordered",
        &["/submission_id", "/land_after_submission_ids/*"],
    ),
    ("v8.SubmissionWithdrawn", &["/submission_id"]),
    (
        "v8.TestQuarantineRequested",
        &[
            "/check",
            "/test",
            "/requested_by",
            "/found_on_branch",
            "/combination_id",
        ],
    ),
    (
        "v8.TestQuarantined",
        &[
            "/check",
            "/test",
            "/approved_by/*",
            "/approvals/*/approved_by",
            "/approvals/*/signature",
        ],
    ),
    ("v8.TestReleased", &["/check", "/test"]),
    (
        "v8.WithdrawalRequested",
        &["/submission_id", "/requested_by"],
    ),
    (
        "v8.WorkSubmitted",
        &[
            "/submission_id",
            "/source_branch",
            "/submitted_by",
            "/launch_id",
            "/drive_id",
            "/land_after_submission_ids/*",
            "/merges_base_branch",
            "/group_id",
        ],
    ),
];

/// The fields of every event of version 8 but for `Decided`, and those of
/// `others`.
pub(crate) fn with(others: &[(&'static str, &'static str)]) -> Vec<(&'static str, &'static str)> {
    let names = sluice_events::NAMES.iter();
    let names = names.filter(|name| name.starts_with("v8.") && **name != "v8.SubmitterKept");
    let each = names.flat_map(|name| EACH.map(|field| (*name, field)));
    let own = OWN.iter();
    let own = own.flat_map(|(name, fields)| fields.iter().map(|field| (*name, *field)));
    each.chain(own).chain(others.iter().copied()).collect()
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use serde_json::Value;

    use super::*;
    use crate::host_events;

    /// The words, which can hold a secret that somebody printed. A preview's
    /// `reason` is its decline's; every other reason is one of a few.
    const WORDS: [&str; 7] = [
        "error_message",
        "title",
        "command",
        "reason",
        "executor_refusal",
        "executor_report_error_message",
        "quarantine_list_error_message",
    ];

    /// Each field of `schema` at `at` that takes any text. The newest forms say
    /// each field in its place, so one that is said elsewhere, or in one of
    /// several ways, would be passed over here.
    fn free(schema: &Value, at: &str, found: &mut Vec<String>) {
        for key in ["$ref", "$defs", "oneOf", "anyOf", "allOf"] {
            assert!(schema[key].is_null(), "{at} has {key}, which is not read");
        }
        for (name, field) in schema["properties"].as_object().into_iter().flatten() {
            free(field, &format!("{at}/{name}"), found);
        }
        if schema["items"].is_object() {
            free(&schema["items"], &format!("{at}/*"), found);
        }
        let of = &schema["type"];
        let text = of == "string"
            || of
                .as_array()
                .is_some_and(|of| of.contains(&"string".into()));
        let any = ["pattern", "enum", "format"]
            .iter()
            .all(|k| schema[k].is_null());
        if text && any {
            found.push(at.into());
        }
    }

    /// Every field of the newest forms, those of a drive's store and those of
    /// the store of the host, is words or in its list. A field that is in
    /// neither would have the store refuse an event for a long name in it. It
    /// is read from the schemas, so a new field fails here until it is one.
    #[test]
    fn each_field_of_the_newest_forms_is_words_or_an_identifier() {
        let of_a_drive = ("schemas/v8", "v8", with(&[]));
        let of_the_host = ("schemas-host/v1", "v1", host_events::IDENTIFIERS.to_vec());
        for (folder, version, listed) in [of_a_drive, of_the_host] {
            let events = Path::new(env!("CARGO_MANIFEST_DIR")).join("../sluice-events");
            let mut read = 0;
            for file in std::fs::read_dir(events.join(folder)).unwrap() {
                let file = file.unwrap().path();
                let name = file.file_name().unwrap().to_str().unwrap();
                let name = name.strip_suffix(".schema.json").unwrap();
                // The old form goes with the rebuild's switch.
                if ["shared", "Decided", "SubmitterKept"].contains(&name) {
                    continue;
                }
                read += 1;
                let schema = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
                let mut found = Vec::new();
                free(&schema, "", &mut found);
                let of = format!("{version}.{name}");
                for field in found {
                    let words = WORDS.iter().any(|w| field.ends_with(&format!("/{w}")));
                    let listed = listed.iter().any(|(e, at)| *e == of && *at == field);
                    assert!(words != listed, "{of}{field}");
                }
            }
            assert!(read >= 6, "{folder} holds {read} events");
        }
    }
}
