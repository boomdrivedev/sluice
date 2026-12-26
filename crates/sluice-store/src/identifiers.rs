//! The fields of a branch's events that hold an identifier, in which a long
//! mixed word is no secret: a digest, a key, a signature or a name.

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
            "/check_results/*/check",
            "/check_results/*/cache_key",
            "/check_results/*/failed_dependencies/*",
            "/check_results/*/missing_input_file",
            "/check_results/*/failed_tests/*",
            "/check_results/*/quarantined_tests_passed/*",
            "/check_results/*/quarantined_tests_failed/*",
        ],
    ),
    ("v8.RunLost", &["/run_id", "/failed_step", "/file_host"]),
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

/// The fields of every event of version 8 but for `Decided` and the events of
/// a preview or a quarantined test, and those of `others`.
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

    /// The texts, which can hold a secret that somebody printed.
    const TEXTS: [&str; 3] = ["error_message", "title", "pool_job_url"];

    /// Each field of `schema` at `at` that takes any text.
    fn free(schema: &Value, at: &str, found: &mut Vec<String>) {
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

    /// A field that is in neither list would have the store refuse an event for
    /// a long name in it.
    #[test]
    fn each_field_of_an_event_is_an_identifier_or_a_text() {
        let schemas = Path::new(env!("CARGO_MANIFEST_DIR")).join("../sluice-events/schemas/v8");
        let known = with(&[]);
        for (name, _) in OWN {
            let file = schemas.join(format!("{}.schema.json", &name[3..]));
            let schema = serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
            let mut found = Vec::new();
            free(&schema, "", &mut found);
            for field in found {
                let text = TEXTS.iter().any(|t| field.ends_with(&format!("/{t}")));
                let listed = known.iter().any(|(of, at)| of == name && *at == field);
                assert!(text != listed, "{name}{field}");
            }
        }
    }
}
