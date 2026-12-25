//! The tables of the decisions. Each has a primary key with no empty
//! column, since SQLite's changesets, by which LiveStore takes back an
//! event that the store orders again, leave out a row without one. So a
//! branch with a remote has the owner `""`, and a thing of no branch the
//! branch `""`: the schema gives neither an id nor a branch that is empty.

use std::sync::LazyLock;

use livestore_schema::{Column, Table};

/// Each decision of the store by its id, those that were passed over among
/// them: its place in the store's order, whether it was applied, and for one
/// that was not, why: each thing that it read and that had changed
/// ([`super::guard::Changed`]).
pub static DECISIONS: LazyLock<Table> = LazyLock::new(|| {
    Table::new("decisions")
        .column(Column::text("id").primary_key())
        .column(Column::integer("n"))
        .column(Column::text("repository"))
        .column(Column::text("owner"))
        .column(Column::text("branch"))
        .column(Column::text("computer"))
        .column(Column::text("at"))
        .column(Column::integer("applied"))
        .column(Column::text("why").nullable())
        .index(
            "decisions_of_a_branch",
            &["repository", "owner", "branch", "applied", "n"],
        )
});

/// The last event of each thing ([`super::guard::Key`]).
pub static LAST_EVENTS: LazyLock<Table> = LazyLock::new(|| {
    Table::new("last_events")
        .column(Column::text("repository").primary_key())
        .column(Column::text("owner").primary_key())
        .column(Column::text("branch").primary_key())
        .column(Column::text("entity").primary_key())
        .column(Column::text("key").primary_key())
        .column(Column::text("event"))
});

/// The documents of each branch's state, by the names that the core gives
/// them. `finished` is 1 for the document of a finished submission, which
/// only an ask for it reads.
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
/// the store's order of the decision that added it, and `n` its place among
/// that decision's.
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

/// Each act that began and has no recorded end, with its beginning as the
/// event says it.
pub static OPEN_ACTS: LazyLock<Table> = LazyLock::new(|| {
    Table::new("open_acts")
        .column(Column::text("repository").primary_key())
        .column(Column::text("owner").primary_key())
        .column(Column::text("branch").primary_key())
        .column(Column::text("act").primary_key())
        .column(Column::integer("n"))
        .column(Column::text("computer"))
        .column(Column::text("at"))
        .column(Column::text("body"))
});

/// Each result of a check, by its decision and its place there: what it is
/// found by, the line that a gate reads of it, and `client`, the copy of the
/// store that recorded it. The revision is the one that its combination or
/// its ask is made at, empty where the branch no longer holds that. `run` is
/// the run that it is of, by which its signature is found, and empty for an
/// agent's own run.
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

/// The signed results of each run, by their decision and their place there,
/// with the change that holds them: of a run of the queue, or, with no run,
/// of the agent's own run that the same decision says.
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

/// Each fact of a computer that stands and is of no branch, by the matter
/// and what tells it from the computer's others: its last sign of life with
/// its room, a start that fails, a read that is refused. A fact that ended
/// has no row. `event` is the decision that says it.
pub static COMPUTER_FACTS: LazyLock<Table> = LazyLock::new(|| {
    Table::new("computer_facts")
        .column(Column::text("repository").primary_key())
        .column(Column::text("host").primary_key())
        .column(Column::text("matter").primary_key())
        .column(Column::text("detail").primary_key())
        .column(Column::integer("n"))
        .column(Column::text("event"))
        .column(Column::text("at"))
        .column(Column::text("body"))
});
