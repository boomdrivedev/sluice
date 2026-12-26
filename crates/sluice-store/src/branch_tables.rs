//! The tables of what the events of the branches give. Each has a primary key
//! with no empty column, since SQLite's changesets, by which LiveStore takes
//! back an event that the store orders again, leave out a row without one. So
//! a branch with a remote has the owner `""`: the schema gives no id that is
//! empty.

use std::sync::LazyLock;

use livestore_schema::{Column, Table};

/// Each event of a branch's queue by its id, those that count for nothing
/// among them: its place in the store's order, whether it counts, the id of
/// the request or the event that made sluice write it, and the event itself,
/// by which a request that comes again is answered.
pub static BRANCH_EVENTS: LazyLock<Table> = LazyLock::new(|| {
    Table::new("branch_events")
        .column(Column::text("id").primary_key())
        .column(Column::integer("n"))
        .column(Column::text("repository"))
        .column(Column::text("owner"))
        .column(Column::text("branch"))
        .column(Column::text("host"))
        .column(Column::text("at"))
        .column(Column::integer("applied"))
        .column(Column::text("cause").nullable())
        .column(Column::text("name"))
        .column(Column::text("body"))
        .index(
            "events_of_a_branch",
            &["repository", "owner", "branch", "applied", "n"],
        )
        .index("events_by_cause", &["cause"])
});

/// How many events of each branch count: the version of its state, kept as a
/// row so that no reader counts them.
pub static BRANCH_VERSIONS: LazyLock<Table> = LazyLock::new(|| {
    Table::new("branch_versions")
        .column(Column::text("repository").primary_key())
        .column(Column::text("owner").primary_key())
        .column(Column::text("branch").primary_key())
        .column(Column::integer("applied"))
});

/// Each outcome of a branch that is owed to whoever asked for it, by the key
/// that it is told under, `<submission>:<outcome>`: the event that decided it
/// and its place among that event's, and whether it was handed over, after
/// which only its key is read, so that no outcome is owed twice.
pub static OUTCOMES: LazyLock<Table> = LazyLock::new(|| {
    Table::new("outcomes")
        .column(Column::text("repository").primary_key())
        .column(Column::text("owner").primary_key())
        .column(Column::text("branch").primary_key())
        .column(Column::text("key").primary_key())
        .column(Column::integer("n"))
        .column(Column::integer("place"))
        .column(Column::integer("handed"))
        .column(Column::text("body"))
        .index(
            "outcomes_by_life",
            &["repository", "owner", "branch", "handed", "n", "place"],
        )
        .index("outcomes_by_key", &["branch", "key"])
});

/// The highest lease of each launch that work was submitted under, with the
/// last submission under it. It holds for ever, also for a new branch of the
/// same name.
pub static LEASES: LazyLock<Table> = LazyLock::new(|| {
    Table::new("leases")
        .column(Column::text("repository").primary_key())
        .column(Column::text("owner").primary_key())
        .column(Column::text("branch").primary_key())
        .column(Column::text("launch").primary_key())
        .column(Column::integer("lease"))
        .column(Column::integer("submission"))
});

/// The newest launch of each drive that work of a source branch came from,
/// with its last submission. It holds for ever, as a lease does.
pub static LAUNCHES: LazyLock<Table> = LazyLock::new(|| {
    Table::new("launches")
        .column(Column::text("repository").primary_key())
        .column(Column::text("owner").primary_key())
        .column(Column::text("branch").primary_key())
        .column(Column::text("work").primary_key())
        .column(Column::text("drive").primary_key())
        .column(Column::text("launch"))
        .column(Column::integer("number"))
        .column(Column::integer("submission"))
});

/// The documents of each branch's state, by the names that the core gives
/// them. `finished` is 1 for the document of a finished submission, which
/// is read by its name, or by an ask for all of them. The document of the
/// branch itself holds no outcome, no lease and no launch: these have tables
/// of their own, since each event reads and writes that document whole.
pub static QUEUE_DOCUMENTS: LazyLock<Table> = LazyLock::new(|| {
    Table::new("queue_documents")
        .column(Column::text("repository").primary_key())
        .column(Column::text("owner").primary_key())
        .column(Column::text("branch").primary_key())
        .column(Column::text("name").primary_key())
        .column(Column::integer("finished"))
        .column(Column::text("body"))
        .index(
            "queue_documents_by_life",
            &["repository", "owner", "branch", "finished"],
        )
});

/// Each line that the state of a branch only ever adds to: `name` is the
/// log, or the index of the finished submissions, `at_event` the place in
/// the store's order of the event that added it, and `n` its place among that
/// event's.
pub static QUEUE_LOG: LazyLock<Table> = LazyLock::new(|| {
    Table::new("queue_log")
        .column(Column::text("repository").primary_key())
        .column(Column::text("owner").primary_key())
        .column(Column::text("branch").primary_key())
        .column(Column::text("name").primary_key())
        .column(Column::integer("at_event").primary_key())
        .column(Column::integer("n").primary_key())
        .column(Column::text("line"))
});

/// The last number of a submission: one count for the branches of a
/// repository that have a remote, and one for each owner of branches with
/// none.
pub static NUMBERS: LazyLock<Table> = LazyLock::new(|| {
    Table::new("numbers")
        .column(Column::text("repository").primary_key())
        .column(Column::text("owner").primary_key())
        .column(Column::integer("last"))
});

/// Each result of a check, by the event that ended its run and its place
/// there: what it is found by, the line that a gate reads of it, and `client`,
/// the copy of the store that recorded it. The revision is the one that its combination or
/// its ask is made at, empty where the branch no longer holds that. `run` is
/// the run that it is of, by which its signature is found.
pub static CHECK_RESULTS: LazyLock<Table> = LazyLock::new(|| {
    Table::new("check_results")
        .column(Column::text("event").primary_key())
        .column(Column::integer("place").primary_key())
        .column(Column::integer("n"))
        .column(Column::text("repository"))
        .column(Column::text("owner"))
        .column(Column::text("branch"))
        .column(Column::text("client"))
        .column(Column::text("key"))
        .column(Column::text("check"))
        .column(Column::text("revision").nullable())
        .column(Column::text("run").nullable())
        .column(Column::text("line"))
        .index("check_results_by_key", &["repository", "key", "n"])
        .index("check_results_by_check", &["repository", "check", "n"])
        .index(
            "check_results_by_revision",
            &["repository", "revision", "n"],
        )
});

/// The signed results of each run, by their event, with what verifies them.
pub static SIGNED_RESULTS: LazyLock<Table> = LazyLock::new(|| {
    Table::new("signed_results")
        .column(Column::text("event").primary_key())
        .column(Column::integer("place").primary_key())
        .column(Column::integer("n"))
        .column(Column::text("repository"))
        .column(Column::text("owner"))
        .column(Column::text("branch"))
        .column(Column::text("run").nullable())
        .column(Column::text("body"))
        .index(
            "signed_results_by_run",
            &["repository", "owner", "branch", "run"],
        )
});

/// The number of each submission, by its id: one count for the branches of a
/// repository that have a remote, and one for each copy's own branches. The
/// store's order gives the numbers, so two hosts never give the same one.
pub static SUBMISSION_NUMBERS: LazyLock<Table> = LazyLock::new(|| {
    Table::new("submission_numbers")
        .column(Column::text("repository").primary_key())
        .column(Column::text("owner").primary_key())
        .column(Column::text("submission").primary_key())
        .column(Column::integer("number"))
        .index("submissions_by_number", &["repository", "owner", "number"])
});

/// What each run that ended printed, by the run: the digest of its file and
/// the computer that holds it.
pub static OUTPUTS: LazyLock<Table> = LazyLock::new(|| {
    Table::new("outputs")
        .column(Column::text("repository").primary_key())
        .column(Column::text("owner").primary_key())
        .column(Column::text("branch").primary_key())
        .column(Column::text("run").primary_key())
        .column(Column::integer("n"))
        .column(Column::text("digest"))
        .column(Column::text("host"))
});

/// Where this computer tells the outcome of each submission that was made on
/// it, by the clone and the submission: a table of the store of the host
/// alone. `body` is the event.
pub static SUBMITTERS: LazyLock<Table> = LazyLock::new(|| {
    Table::new("submitters")
        .column(Column::text("clone").primary_key())
        .column(Column::text("branch").primary_key())
        .column(Column::integer("submission").primary_key())
        .column(Column::text("head"))
        .column(Column::text("body"))
        .index("submitters_of_a_branch", &["branch", "submission"])
});
