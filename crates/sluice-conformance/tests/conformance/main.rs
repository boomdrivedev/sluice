//! sluice-conformance's integration tests, one program, so that a change links
//! them once: each file is a module of it.
//!
//! The tests share a process under `cargo test` and run side by side, so a
//! test gives what it sets of a process to the child that it starts. A test
//! that must own its whole process is a program of its own, which says why
//! at its head
//! (`logic-is-tested-as-units-and-few-tests-run-the-binary@9ba7a748b86b`).

mod acts;
mod after_merge;
mod approvals;
mod asked;
mod asked_again;
mod beside;
mod branches;
mod confirm;
mod copies;
mod could_not_run;
mod could_not_start;
mod delivered;
mod deliveries;
mod engine;
mod failed_dependency;
mod hold;
mod host_facts;
mod inbox;
mod key_hold;
mod landing;
mod landing_proof;
mod landing_takes;
mod lead_ref;
mod match_head_commit;
mod number_on_two_branches;
mod peers;
mod places;
mod previews;
mod progress;
mod pushes;
mod quarantine;
mod queue;
mod reading;
mod recorded;
mod records;
mod refused;
mod refused_alone;
mod refused_writes;
mod reports;
mod run_life;
mod runs_end;
mod scenarios;
mod settings_check;
mod settings_faults;
mod signed_results;
mod unkept_proof;
mod unsigned_pass;
mod verdicts;
mod workflows;

/// `words` as the store holds them, every copy of which gets them: with a
/// stand-in for each path of a computer.
fn stored(words: &str) -> String {
    let words = words.split(' ').map(|word| match word.starts_with('/') {
        true if word.ends_with(':') => "<path>:",
        true => "<path>",
        false => word,
    });
    words.collect::<Vec<_>>().join(" ")
}
