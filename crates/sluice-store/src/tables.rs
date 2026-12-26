//! The store's tables, sluice's own: one for each event of a branch's
//! records, each keyed by what names its record, and a materializer for
//! each event that writes its row by its key, replacing the row it finds,
//! so an event read twice leaves one row; one of previews, whose
//! `v8.PreviewStarted` writes its row and whose `v8.PreviewReady` and
//! `v8.PreviewEnded` set their columns of it; and one of the asks of a
//! preview, `preview_asks`, keyed by the preview's id. An ask's row is
//! written by its `v8.PreviewRequested` and holds what became of
//! the ask: its stop's time, its decline's time and words, and its
//! preview's start and end, each fact keeping its first write, as the
//! cloud's tables do. An event of a preview that no ask named writes no
//! row of the asks. A delivery's four events, of version 4, have no table:
//! the delivery calls read them from the store's log, in its order
//! (`sluices-outcomes-are-events-of-its-store`), so each is named with a
//! materializer that writes nothing, and the store neither warns of them
//! as unknown nor keeps a row of them. A worktree's claim and its release,
//! of version 5, write `claims`, one row for each worktree a claim named,
//! keyed by the worktree: a claim writes its row, replacing the row it
//! finds, so a new claim clears an end, and a release sets the end of the
//! row of its worktree only where the row names the release's socket, so a
//! late release for another socket ends no claim. A claim stands while its
//! row holds no end (`a-worktree-names-its-one-submitter`). `quarantine` is
//! the repository's list of flaky and quarantined tests, one row for each
//! repository, task and test: its state, `flaky`, `quarantined` or
//! `released`, when it was found, when it was quarantined and by which
//! approvers, its passes in a row toward its release, and when it was
//! released. A test found flaky, or whose quarantine was asked for, writes its
//! row where none is, or where its row is released, which it makes `flaky`
//! with no passes; a quarantine sets a `flaky` row's; the end of a run of the
//! default branch adds one to the passes of each quarantined test that passed
//! in it, and sets those of each that failed to 0; and a release closes a
//! `quarantined` row
//! (`a-flaky-test-is-quarantined-by-the-gate-and-keeps-running@5fbb3f7f0039`).
//! Each of these events but the ask and a run's end counts only from the host
//! that leads the default branch, which the branch's own document names. Each
//! names a test by [`told::name`]. The four events of version 7 write nothing:
//! a list that they made is left behind.
//! Only the events are shared, and each side keeps its own tables
//! (`each-stores-events-have-one-schema-and-one-generator`).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use livestore_schema::query_builder::{Filter, OnConflict, Op, QueryBuilderError, SqlQuery};
use livestore_schema::{
    Column, MaterializeContext, MaterializeError, Schema, SchemaBuilder, SqlStatement, SqlValue,
    Table,
};
use serde_json::{json, Value};

use sluice_core::line::Line;
use sluice_core::machine::BranchKey;
use sluice_core::told;
use sluice_events::{v1, v4, v5, v7, v8};
use sluice_seams::Snapshot;

use crate::branch::Before;
use crate::read::live_files;

/// Each submission, by its repository, branch and number.
pub static SUBMISSIONS: LazyLock<Table> = LazyLock::new(|| {
    Table::new("submissions")
        .column(Column::text("repository").primary_key())
        .column(Column::text("branch").primary_key())
        .column(Column::integer("submission").primary_key())
        .column(Column::text("head"))
        .column(Column::text("work"))
        .column(Column::text("agent"))
        .column(Column::text("subject").nullable())
        .column(Column::json("after"))
        .column(Column::integer("priority"))
        .column(Column::integer("attempt"))
        .column(Column::text("submitted_at"))
});

/// Each combination put under test, by its repository, branch and commit.
pub static COMBINATIONS: LazyLock<Table> = LazyLock::new(|| {
    Table::new("combinations")
        .column(Column::text("repository").primary_key())
        .column(Column::text("branch").primary_key())
        .column(Column::text("combination").primary_key())
        .column(Column::json("submissions"))
        .column(Column::text("combined_at"))
});

/// Each combination's result, by its repository, branch and commit.
pub static RESULTS: LazyLock<Table> = LazyLock::new(|| {
    Table::new("results")
        .column(Column::text("repository").primary_key())
        .column(Column::text("branch").primary_key())
        .column(Column::text("combination").primary_key())
        .column(Column::text("result"))
        .column(Column::json("failed"))
        .column(Column::text("judged_at"))
});

/// Each submission blamed, by its repository, branch and number: a
/// submission is blamed once, and lands nothing after.
pub static BLAMES: LazyLock<Table> = LazyLock::new(|| {
    Table::new("blames")
        .column(Column::text("repository").primary_key())
        .column(Column::text("branch").primary_key())
        .column(Column::integer("submission").primary_key())
        .column(Column::text("combination"))
        .column(Column::text("blamed_at"))
});

/// Each landing, by its repository, branch and the branch's revision after
/// it.
pub static LANDINGS: LazyLock<Table> = LazyLock::new(|| {
    Table::new("landings")
        .column(Column::text("repository").primary_key())
        .column(Column::text("branch").primary_key())
        .column(Column::text("revision").primary_key())
        .column(Column::json("submissions"))
        .column(Column::text("how"))
        .column(Column::text("landed_at"))
});

/// Each preview, by its id: where it started, when it was ready and why it
/// ended, with what its command said last, the last three empty until it is ready and its end.
pub static PREVIEWS: LazyLock<Table> = LazyLock::new(|| {
    Table::new("previews")
        .column(Column::text("preview").primary_key())
        .column(Column::text("repository"))
        .column(Column::text("branch"))
        .column(Column::integer("branch_has_remote"))
        .column(Column::text("revision"))
        .column(Column::json("addresses"))
        .column(Column::text("started_at"))
        .column(Column::text("ready_at").nullable())
        .column(Column::text("ended_at").nullable())
        .column(Column::text("reason").nullable())
        .column(Column::text("error_message").nullable())
});

/// Each ask of a preview that a drive's store holds, by the preview's id:
/// its event's id and what it asks for, and once their events come, when it
/// was stopped and by which event, when it was declined and why, and when
/// its preview started and ended, those last six empty until then. An ask is open while it holds no
/// decline and no end.
pub static PREVIEW_ASKS: LazyLock<Table> = LazyLock::new(|| {
    Table::new("preview_asks")
        .column(Column::text("preview").primary_key())
        .column(Column::text("event_id"))
        .column(Column::text("repository"))
        .column(Column::text("branch"))
        .column(Column::integer("branch_has_remote"))
        .column(Column::text("revision"))
        .column(Column::text("host"))
        .column(Column::text("member"))
        .column(Column::text("asked_at"))
        .column(Column::text("expires_at"))
        .column(Column::text("stop_asked_at").nullable())
        .column(Column::text("stop_event_id").nullable())
        .column(Column::text("declined_at").nullable())
        .column(Column::text("error_message").nullable())
        .column(Column::text("started_at").nullable())
        .column(Column::text("ended_at").nullable())
});

/// Each worktree a claim named, by the top of the worktree: the branch and
/// the socket its claim gives and when it was claimed, and once the claim
/// ends, when and why, `released` or `removed`, those two empty until
/// then. A claim stands while its row holds no end.
pub static CLAIMS: LazyLock<Table> = LazyLock::new(|| {
    Table::new("claims")
        .column(Column::text("worktree").primary_key())
        .column(Column::text("branch"))
        .column(Column::text("socket"))
        .column(Column::text("claimed_at"))
        .column(Column::text("released_at").nullable())
        .column(Column::text("released_why").nullable())
});

/// Each test on a repository's list, by its repository, task and test, and by
/// `owner`: empty where the default branch has a remote, and else the copy of
/// the store whose computer alone has that branch, so that what one decides
/// for its own branch changes no other's. The rest is its
/// state, `flaky`, `quarantined` or `released`; the default branch, whose lead
/// decides on it; the branch and the combination whose run found it, empty
/// where a person asked for its quarantine, and when; when it was quarantined
/// and by which approvers, empty under an auto gate; its passes in a row
/// toward its release; when it was released; and the event that the next
/// decision on it follows, the one that put it on the list or the last end of a
/// run that counted. The quarantine's and the release's columns are empty until
/// then.
pub static QUARANTINE: LazyLock<Table> = LazyLock::new(|| {
    Table::new("quarantine")
        .column(Column::text("repository").primary_key())
        .column(Column::text("owner").primary_key())
        .column(Column::text("task").primary_key())
        .column(Column::text("test").primary_key())
        .column(Column::text("state"))
        .column(Column::text("default_branch"))
        .column(Column::text("branch").nullable())
        .column(Column::text("combination").nullable())
        .column(Column::text("found_at"))
        .column(Column::text("quarantined_at").nullable())
        .column(Column::json("approvers").nullable())
        .column(Column::integer("passes"))
        .column(Column::text("released_at").nullable())
        .column(Column::text("cause").nullable())
});

/// Each run whose end was counted on the list, so that it counts once.
static QUARANTINE_RUNS: LazyLock<Table> = LazyLock::new(|| {
    Table::new("quarantine_runs")
        .column(Column::text("repository").primary_key())
        .column(Column::text("owner").primary_key())
        .column(Column::text("run").primary_key())
});

/// The store's LiveStore schema: its ten tables, the materializer of
/// each event of version 1, of a preview, of version 5 and of the list of
/// quarantined tests, and the
/// four events of version 4, which write no row. It is not yet built: weir adds its table of the
/// build to it, and builds it, at the opening
/// (`a-copy-names-its-build-by-the-default-of-an-empty-build-table`).
pub fn schema() -> SchemaBuilder {
    quarantine(claims(deliveries(asks(previews(
        records(Schema::builder()),
        Some(&PREVIEW_ASKS),
    )))))
}

/// The schema of a store that sluice made before the list of quarantined
/// tests: that of [`schema`] but the list's two tables and their
/// materializers.
#[cfg(test)]
pub(crate) fn schema_of_version_5() -> SchemaBuilder {
    claims(deliveries(asks(previews(
        records(Schema::builder()),
        Some(&PREVIEW_ASKS),
    ))))
}

/// The schema of a store that sluice made before version 5: the tables of
/// a branch's records, of previews and of asks, their materializers, and
/// the four events of version 4.
#[cfg(test)]
pub(crate) fn schema_of_version_4() -> SchemaBuilder {
    deliveries(asks(previews(
        records(Schema::builder()),
        Some(&PREVIEW_ASKS),
    )))
}

/// The schema of a store that sluice made before version 4: the tables of
/// a branch's records, of previews and of asks, and their materializers.
#[cfg(test)]
pub(crate) fn schema_of_version_3() -> SchemaBuilder {
    asks(previews(records(Schema::builder()), Some(&PREVIEW_ASKS)))
}

/// The schema of a store that sluice made before asks: the tables of
/// a branch's records and of previews, and their materializers.
#[cfg(test)]
pub(crate) fn schema_of_version_2() -> SchemaBuilder {
    previews(records(Schema::builder()), None)
}

/// The schema of a store that sluice made before version 2: the five
/// tables of a branch's records, and their materializers.
#[cfg(test)]
pub(crate) fn schema_of_version_1() -> SchemaBuilder {
    records(Schema::builder())
}

/// The five tables of a branch's records, and the materializer of each
/// event of version 1.
fn records(builder: SchemaBuilder) -> SchemaBuilder {
    let (submissions, combinations, results, blames, landings) = (
        &*SUBMISSIONS,
        &*COMBINATIONS,
        &*RESULTS,
        &*BLAMES,
        &*LANDINGS,
    );
    builder
        .table(submissions.clone())
        .table(combinations.clone())
        .table(results.clone())
        .table(blames.clone())
        .table(landings.clone())
        .materialize::<v1::Submitted, _>(move |e, _| {
            row(
                submissions,
                &["repository", "branch", "submission"],
                [
                    ("repository", json!(e.repository.0)),
                    ("branch", json!(e.branch.0)),
                    ("submission", json!(e.submission.0)),
                    ("head", json!(e.head.0)),
                    ("work", json!(e.work)),
                    ("agent", json!(e.agent)),
                    ("subject", json!(e.subject)),
                    ("after", numbers(&e.after)),
                    ("priority", json!(e.priority)),
                    ("attempt", json!(e.attempt)),
                    ("submitted_at", json!(e.submitted_at)),
                ],
            )
        })
        .materialize::<v1::Combined, _>(move |e, _| {
            row(
                combinations,
                &["repository", "branch", "combination"],
                [
                    ("repository", json!(e.repository.0)),
                    ("branch", json!(e.branch.0)),
                    ("combination", json!(e.combination.0)),
                    ("submissions", numbers(&e.submissions)),
                    ("combined_at", json!(e.combined_at)),
                ],
            )
        })
        .materialize::<v1::Judged, _>(move |e, _| {
            row(
                results,
                &["repository", "branch", "combination"],
                [
                    ("repository", json!(e.repository.0)),
                    ("branch", json!(e.branch.0)),
                    ("combination", json!(e.combination.0)),
                    ("result", json!(e.result)),
                    ("failed", json!(e.failed)),
                    ("judged_at", json!(e.judged_at)),
                ],
            )
        })
        .materialize::<v1::Blamed, _>(move |e, _| {
            row(
                blames,
                &["repository", "branch", "submission"],
                [
                    ("repository", json!(e.repository.0)),
                    ("branch", json!(e.branch.0)),
                    ("submission", json!(e.submission.0)),
                    ("combination", json!(e.combination.0)),
                    ("blamed_at", json!(e.blamed_at)),
                ],
            )
        })
        .materialize::<v1::Landed, _>(move |e, _| {
            row(
                landings,
                &["repository", "branch", "revision"],
                [
                    ("repository", json!(e.repository.0)),
                    ("branch", json!(e.branch.0)),
                    ("revision", json!(e.revision.0)),
                    ("submissions", numbers(&e.submissions)),
                    ("how", json!(e.how)),
                    ("landed_at", json!(e.landed_at)),
                ],
            )
        })
}

/// The table of previews, and the materializer of each event of a preview
/// that a host makes, whose start and end also set their columns of the row of an ask in
/// `asks`, where it is given.
fn previews(builder: SchemaBuilder, asks: Option<&'static Table>) -> SchemaBuilder {
    let previews = &*PREVIEWS;
    builder
        .table(previews.clone())
        // A start writes its row by its key, and a start read again keeps
        // when it was ready and its end.
        .materialize::<v8::PreviewStarted, _>(move |e, _| {
            let started = [
                ("repository", json!(e.repository)),
                ("branch", json!(e.branch)),
                ("branch_has_remote", json!(i64::from(e.branch_has_remote))),
                ("revision", json!(e.revision)),
                ("addresses", json!(e.addresses)),
                ("started_at", json!(e.at)),
            ];
            let update = started
                .iter()
                .map(|(column, value)| ((*column).to_owned(), value.clone()))
                .collect();
            let row = sql(previews
                .query()
                .insert(std::iter::once(("preview", json!(e.preview_id))).chain(started))
                .on_conflict(&["preview"], OnConflict::Update(update))
                .as_sql())?;
            statements(row, asks, &e.preview_id, "started_at", &e.at)
        })
        // A preview that is ready and an end set their columns of the row of their preview,
        // and write nothing where no start wrote one.
        .materialize::<v8::PreviewReady, _>(move |e, _| {
            sql(previews
                .query()
                .update([("ready_at", json!(e.at))])
                .where_eq("preview", json!(e.preview_id))
                .as_sql())
        })
        .materialize::<v8::PreviewEnded, _>(move |e, _| {
            let row = sql(previews
                .query()
                .update([
                    ("ended_at", json!(e.at)),
                    ("reason", json!(e.reason)),
                    ("error_message", json!(e.error_message)),
                ])
                .where_eq("preview", json!(e.preview_id))
                .as_sql())?;
            statements(row, asks, &e.preview_id, "ended_at", &e.at)
        })
}

/// `row`, and where `asks` is given, the statement that sets `column` of
/// the row of the ask of `preview` to `at`, where the row exists and the
/// column holds nothing.
fn statements(
    row: SqlStatement,
    asks: Option<&Table>,
    preview: &str,
    column: &str,
    at: &str,
) -> Result<Vec<SqlStatement>, MaterializeError> {
    let mut statements = vec![row];
    if let Some(asks) = asks {
        statements.push(first(asks, preview, [(column, json!(at))])?);
    }
    Ok(statements)
}

/// The table of the asks of a preview, and the materializer of an ask, its
/// stop and its decline. An ask writes its row where none has its key, and a stop
/// and a decline set their columns of it where they hold nothing, so each
/// fact keeps its first write.
fn asks(builder: SchemaBuilder) -> SchemaBuilder {
    let asks = &*PREVIEW_ASKS;
    builder
        .table(asks.clone())
        .materialize::<v8::PreviewRequested, _>(move |e, _| {
            sql(asks
                .query()
                .insert([
                    ("preview", json!(e.preview_id)),
                    ("event_id", json!(e.event_id)),
                    ("repository", json!(e.repository)),
                    ("branch", json!(e.branch)),
                    ("branch_has_remote", json!(i64::from(e.branch_has_remote))),
                    ("revision", json!(e.revision)),
                    ("host", json!(e.requested_host_id)),
                    ("member", json!(e.requested_by_member_id)),
                    ("asked_at", json!(e.at)),
                    ("expires_at", json!(e.expires_at)),
                ])
                .on_conflict(&["preview"], OnConflict::Ignore)
                .as_sql())
        })
        .materialize::<v8::PreviewStopRequested, _>(move |e, _| {
            first(
                asks,
                &e.preview_id,
                [
                    ("stop_asked_at", json!(e.at)),
                    ("stop_event_id", json!(e.event_id)),
                ],
            )
        })
        .materialize::<v8::PreviewDeclined, _>(move |e, _| {
            first(
                asks,
                &e.preview_id,
                [
                    ("declined_at", json!(e.at)),
                    ("error_message", json!(e.error_message)),
                ],
            )
        })
}

/// A delivery's four events, of version 4, each with a materializer that
/// writes nothing: no table holds them, and the delivery calls read them
/// from the store's log.
fn deliveries(builder: SchemaBuilder) -> SchemaBuilder {
    builder
        .materialize::<v4::Delivery, _>(|_, _| Ok(()))
        .materialize::<v4::Handover, _>(|_, _| Ok(()))
        .materialize::<v4::Confirmation, _>(|_, _| Ok(()))
        .materialize::<v4::Known, _>(|_, _| Ok(()))
}

/// The table of claims, and the materializer of each event of version 5. A
/// claim writes its row by its worktree, replacing the row it finds, so a
/// new claim clears an end; a release sets the end of the row of its
/// worktree whose socket is the release's.
fn claims(builder: SchemaBuilder) -> SchemaBuilder {
    let claims = &*CLAIMS;
    builder
        .table(claims.clone())
        .materialize::<v5::WorktreeClaimed, _>(move |e, _| {
            row(
                claims,
                &["worktree"],
                [
                    ("worktree", json!(e.worktree.0)),
                    ("branch", json!(e.branch.0)),
                    ("socket", json!(e.socket.0)),
                    ("claimed_at", json!(e.claimed_at)),
                    ("released_at", Value::Null),
                    ("released_why", Value::Null),
                ],
            )
        })
        .materialize::<v5::WorktreeReleased, _>(move |e, _| {
            sql(claims
                .query()
                .update([
                    ("released_at", json!(e.released_at)),
                    ("released_why", json!(e.why)),
                ])
                .where_eq("worktree", json!(e.worktree.0))
                .where_eq("socket", json!(e.socket.0))
                .as_sql())
        })
}

/// Whose list an event of it is of.
struct List<'a> {
    key: BranchKey,
    client: &'a str,
}

impl List<'_> {
    /// The repository and the owner of its rows.
    fn of(&self) -> (&str, &str) {
        let owner = self.key.owner.as_deref();
        (&self.key.repository, owner.unwrap_or_default())
    }

    /// Whether the copy that wrote a decision in `term` leads the default
    /// branch in it.
    fn decides(
        &self,
        context: &MaterializeContext<'_>,
        term: i64,
    ) -> Result<bool, MaterializeError> {
        let snapshot = Snapshot {
            version: 0,
            files: live_files(&Before(context), &self.key).map_err(MaterializeError::Other)?,
        };
        let line = Line::load(&self.key.branch, snapshot);
        let line = line.map_err(|e| MaterializeError::Other(format!("{e:#}")))?;
        let term = u64::try_from(term).unwrap_or_default();
        Ok(line.doc.named.leads(self.client, term))
    }
}

/// The list that the event `$e` is of.
macro_rules! list_of {
    ($e:ident, $context:ident) => {{
        let client = $context.event.client_id.as_str();
        List {
            key: BranchKey {
                repository: $e.repository.clone(),
                owner: (!$e.branch_has_remote).then(|| client.into()),
                branch: $e.branch.clone(),
            },
            client,
        }
    }};
}

/// The table of the repository's list, and the materializer of each event that
/// it is made from but the end of a run ([`passes_counted`]). LiveStore stops
/// at an event with no materializer, so those of version 7 have one that
/// writes nothing.
fn quarantine(builder: SchemaBuilder) -> SchemaBuilder {
    builder
        .table(QUARANTINE.clone())
        .table(QUARANTINE_RUNS.clone())
        .materialize::<v7::TestFlaky, _>(|_, _| Ok(()))
        .materialize::<v7::TestQuarantined, _>(|_, _| Ok(()))
        .materialize::<v7::QuarantinedTestRan, _>(|_, _| Ok(()))
        .materialize::<v7::TestReleased, _>(|_, _| Ok(()))
        .materialize::<v8::FlakyTestFound, _>(|e, context| {
            let list = list_of!(e, context);
            if !list.decides(context, e.lead_term)? {
                return Ok(vec![]);
            }
            let found_in = (Some(&*e.found_on_branch), e.combination_id.as_deref());
            listed_flaky(&list, (&e.check, &e.test), found_in, (&e.at, &e.event_id))
        })
        .materialize::<v8::TestQuarantineRequested, _>(|e, context| {
            let list = list_of!(e, context);
            let found_in = (e.found_on_branch.as_deref(), e.combination_id.as_deref());
            listed_flaky(&list, (&e.check, &e.test), found_in, (&e.at, &e.event_id))
        })
        .materialize::<v8::TestQuarantined, _>(|e, context| {
            let list = list_of!(e, context);
            if !list.decides(context, e.lead_term)? {
                return Ok(vec![]);
            }
            let approvers: Vec<_> = e.approvals.iter().map(|a| &a.approved_by).collect();
            // One that another default branch's lead quarantined is so anew.
            let quarantined = |state: &str| {
                let update = QUARANTINE.query().update([
                    ("state", json!("quarantined")),
                    ("default_branch", json!(e.branch)),
                    ("quarantined_at", json!(e.at)),
                    ("approvers", json!(approvers)),
                    ("passes", json!(0)),
                ]);
                let update = match state {
                    "flaky" => update,
                    _ => update.where_op("default_branch", Op::Ne, json!(e.branch)),
                };
                sql(keyed(update, &list, (&e.check, &e.test), state))
            };
            Ok(vec![quarantined("quarantined")?, quarantined("flaky")?])
        })
        .materialize::<v8::TestReleased, _>(|e, context| {
            let list = list_of!(e, context);
            if !list.decides(context, e.lead_term)? {
                return Ok(vec![]);
            }
            let (repository, owner) = list.of();
            // The ends that it was decided from may have fallen since, or a
            // failure may stand before it in the order.
            Ok(vec![SqlStatement::new(
                "UPDATE \"quarantine\" SET \"state\" = 'released', \"released_at\" = ? \
                 WHERE \"repository\" = ? AND \"owner\" = ? AND \"task\" = ? AND \"test\" = ? \
                 AND \"state\" = 'quarantined' AND \"passes\" >= ?",
                vec![
                    SqlValue::Text(e.at.clone()),
                    SqlValue::Text(repository.into()),
                    SqlValue::Text(owner.into()),
                    SqlValue::Text(told::name(&e.check)),
                    SqlValue::Text(told::name(&e.test)),
                    SqlValue::Integer(e.passes_in_a_row),
                ],
            )])
        })
}

/// How many names each list of a check's record holds. A list that holds as
/// many can have been cut.
const NAMES: usize = 50;

/// What the end `end` of the run `run` of `branch` writes to the list, from its
/// `results`, those of every part of it: one more pass of each quarantined test
/// that passed in it, and none for each that failed in any of them. `whole` is
/// false where a part is missing.
///
/// Where a list of those that failed can have been cut, a test of the check
/// that no list names may have failed, so its count starts again too; where a
/// part is missing, so does that of every test which that part may name, and no
/// pass counts. A row names the default branch, so a run of another counts
/// nothing. The end of a run that was counted before counts nothing, whoever
/// asks.
pub(crate) fn passes_counted(
    branch: &BranchKey,
    (run, end): (&str, &str),
    results: &[v8::RunFinishedCheckResultsItem],
    whole: bool,
) -> Vec<SqlStatement> {
    let owner = branch.owner.as_deref().unwrap_or_default();
    let of = [&branch.repository, owner, &branch.branch];
    let once = [&branch.repository, owner, run];
    let set = |passes: &str, which: &str, tests: &[&str]| {
        let binds = [end].into_iter().chain(of).chain(once);
        let binds = binds.chain(tests.iter().copied());
        let binds: Vec<SqlValue> = binds.map(|text| SqlValue::Text(text.into())).collect();
        SqlStatement::new(
            format!(
                "UPDATE \"quarantine\" SET \"passes\" = {passes}, \"cause\" = ? \
                 WHERE \"repository\" = ? AND \"owner\" = ? AND \"default_branch\" = ? \
                 AND \"state\" = 'quarantined' AND NOT EXISTS (SELECT 1 FROM \"quarantine_runs\" \
                 WHERE \"repository\" = ? AND \"owner\" = ? AND \"run\" = ?){which}"
            ),
            binds,
        )
    };
    let mut named: BTreeMap<(&str, &str), bool> = BTreeMap::new();
    let mut cut: BTreeSet<&str> = BTreeSet::new();
    for r in results {
        if r.quarantined_tests_failed.len() >= NAMES {
            cut.insert(&r.check);
        }
        if r.not_counted_reason.is_none() {
            for test in &r.quarantined_tests_passed {
                named.entry((&r.check, test)).or_insert(true);
            }
        }
        for test in &r.quarantined_tests_failed {
            named.insert((&r.check, test), false);
        }
    }
    let mut statements = Vec::new();
    if !whole {
        // It is of the default branch or changes no row.
        statements.push(set("0", "", &[]));
    }
    for check in cut {
        let passed = named
            .iter()
            .filter(|((c, _), passed)| *c == check && **passed);
        let passed: Vec<&str> = passed.map(|((_, test), _)| *test).collect();
        let places = vec!["?"; passed.len()].join(", ");
        let which = format!(" AND \"task\" = ? AND \"test\" NOT IN ({places})");
        let binds: Vec<&str> = std::iter::once(check).chain(passed).collect();
        statements.push(set("0", &which, &binds));
    }
    for ((check, test), passed) in named {
        let passes = match passed && whole {
            true => "\"passes\" + 1",
            false => "0",
        };
        let which = " AND \"task\" = ? AND \"test\" = ?";
        statements.push(set(passes, which, &[check, test]));
    }
    if !statements.is_empty() {
        statements.push(SqlStatement::new(
            "INSERT OR IGNORE INTO \"quarantine_runs\" (\"repository\", \"owner\", \"run\") \
             VALUES (?, ?, ?)",
            once.map(|text| SqlValue::Text(text.into())),
        ));
    }
    statements
}

/// Puts `test` of `task` on the list as `flaky` where no row of it is, or where
/// its row is released; one that is `flaky` or `quarantined` stays as it is. It
/// names the branch and the combination that it was found in, where a run
/// found it.
fn listed_flaky(
    list: &List<'_>,
    (task, test): (&str, &str),
    (branch, combination): (Option<&str>, Option<&str>),
    (at, event): (&str, &str),
) -> Result<Vec<SqlStatement>, MaterializeError> {
    let (repository, owner) = list.of();
    let found = sql(QUARANTINE
        .query()
        .insert([
            ("repository", json!(repository)),
            ("owner", json!(owner)),
            ("task", json!(told::name(task))),
            ("test", json!(told::name(test))),
            ("state", json!("flaky")),
            ("default_branch", json!(list.key.branch)),
            ("branch", json!(branch)),
            ("combination", json!(combination)),
            ("found_at", json!(at)),
            ("cause", json!(event)),
            ("passes", json!(0)),
        ])
        .on_conflict(&["repository", "owner", "task", "test"], OnConflict::Ignore)
        .as_sql())?;
    let again = sql(keyed(
        QUARANTINE.query().update([
            ("state", json!("flaky")),
            ("default_branch", json!(list.key.branch)),
            ("branch", json!(branch)),
            ("combination", json!(combination)),
            ("found_at", json!(at)),
            ("cause", json!(event)),
            ("quarantined_at", Value::Null),
            ("approvers", Value::Null),
            ("passes", json!(0)),
            ("released_at", Value::Null),
        ]),
        list,
        (task, test),
        "released",
    ))?;
    Ok(vec![found, again])
}

/// `update` of the row of `test` of `task` on the list, where its state is
/// `state`.
fn keyed<'a>(
    update: livestore_schema::query_builder::Update<'a>,
    list: &List<'_>,
    (task, test): (&str, &str),
    state: &str,
) -> Result<SqlQuery, QueryBuilderError> {
    let (repository, owner) = list.of();
    update
        .where_eq("repository", json!(repository))
        .where_eq("owner", json!(owner))
        .where_eq("task", json!(told::name(task)))
        .where_eq("test", json!(told::name(test)))
        .where_eq("state", json!(state))
        .as_sql()
}

/// The statement that sets `values` of the row of the ask of `preview`,
/// where the row exists and the first of them holds nothing.
fn first<const N: usize>(
    asks: &Table,
    preview: &str,
    values: [(&str, Value); N],
) -> Result<SqlStatement, MaterializeError> {
    let column = values[0].0.to_owned();
    sql(asks
        .query()
        .update(values)
        .where_eq("preview", json!(preview))
        .where_eq(&column, Value::Null)
        .as_sql())
}

/// The statement that writes `values` as `table`'s row under `key`,
/// replacing the row it finds there.
fn row<const N: usize>(
    table: &Table,
    key: &[&str],
    values: [(&str, Value); N],
) -> Result<SqlStatement, MaterializeError> {
    sql(table
        .query()
        .insert(values)
        .on_conflict(key, OnConflict::Replace)
        .as_sql())
}

fn numbers(submissions: &[v1::Submission]) -> Value {
    json!(submissions.iter().map(|s| s.0).collect::<Vec<_>>())
}

fn sql(query: Result<SqlQuery, QueryBuilderError>) -> Result<SqlStatement, MaterializeError> {
    query
        .map(SqlStatement::from)
        .map_err(|e| MaterializeError::Other(e.to_string()))
}

#[cfg(test)]
mod tests {
    use livestore_schema::EventInput;
    use serde_json::{json, Value};
    use weir_resident::store::OpenStore;

    use sluice_core::machine::{new_id, BranchKey};
    use sluice_events::Event;
    use sluice_events::{v1, v5, v8};

    /// `events` committed to `store`, once its leader holds them.
    async fn commit(store: &OpenStore, events: Vec<Event>) {
        let inputs: Vec<EventInput> = events.iter().map(|e| e.input().unwrap()).collect();
        store.commit(inputs).await.unwrap();
    }

    fn example<T: serde::de::DeserializeOwned>(event: &str, n: usize) -> T {
        example_of(1, event, n)
    }

    fn example_of<T: serde::de::DeserializeOwned>(version: u32, event: &str, n: usize) -> T {
        let file = crate::published::file(version, event);
        serde_json::from_value(file["examples"][n].clone()).unwrap()
    }

    /// The example of the preview event `event`, at `at`.
    fn of_preview<T: serde::de::DeserializeOwned>(event: &str, at: &str) -> T {
        let mut example = crate::published::file(8, event)["examples"][0].clone();
        example["at"] = json!(at);
        serde_json::from_value(example).unwrap()
    }

    fn started(at: &str) -> v8::PreviewStarted {
        of_preview("PreviewStarted", at)
    }

    fn ready(at: &str) -> Event {
        Event::PreviewReady(of_preview("PreviewReady", at))
    }

    fn ended(at: &str) -> Event {
        Event::V8PreviewEnded(of_preview("PreviewEnded", at))
    }

    fn asked() -> v8::PreviewRequested {
        of_preview("PreviewRequested", "2026-12-25T10:00:00Z")
    }

    fn stop(at: &str) -> v8::PreviewStopRequested {
        of_preview("PreviewStopRequested", at)
    }

    fn declined(at: &str) -> v8::PreviewDeclined {
        of_preview("PreviewDeclined", at)
    }

    fn each_event() -> Vec<Event> {
        vec![
            Event::Submitted(example("Submitted", 0)),
            Event::Combined(example("Combined", 0)),
            Event::Judged(example("Judged", 1)),
            Event::Blamed(example("Blamed", 0)),
            Event::Landed(example("Landed", 0)),
        ]
    }

    fn rows(store: &OpenStore, table: &str) -> Vec<Value> {
        store
            .tables()
            .expect("the store is open")
            .rows(&format!("select * from \"{table}\""), &[])
            .unwrap()
            .into_iter()
            .map(Value::Object)
            .collect()
    }

    /// The kit's store of sluice's schema takes each event and writes its
    /// row.
    #[test]
    fn each_event_writes_its_row() {
        crate::drive::tests::run(|kit| async move {
            let store = kit.store(super::schema(), crate::drive::SPOKEN).await;
            commit(&store, each_event()).await;
            assert_eq!(
                rows(&store, "submissions"),
                [json!({
                    "repository": "o/r",
                    "branch": "main",
                    "submission": 4,
                    "head": "3f2a9c1e5b7d4f6a8c0e2b4d6f8a0c2e4b6d8f0a",
                    "work": "feature/store",
                    "agent": "claude",
                    "subject": "feat(store): keep a store for each drive",
                    "after": "[]",
                    "priority": 0,
                    "attempt": 1,
                    "submitted_at": "2026-11-30T09:15:00Z",
                })]
            );
            assert_eq!(
                rows(&store, "combinations"),
                [json!({
                    "repository": "o/r",
                    "branch": "main",
                    "combination": "9e8d7c6b5a4f3e2d1c0b9a8f7e6d5c4b3a2f1e0d",
                    "submissions": "[4,5]",
                    "combined_at": "2026-11-30T09:16:03Z",
                })]
            );
            assert_eq!(
                rows(&store, "results"),
                [json!({
                    "repository": "o/r",
                    "branch": "main",
                    "combination": "0f1e2d3c4b5a69788796a5b4c3d2e1f00f1e2d3c",
                    "result": "failed",
                    "failed": "[\"cli:test\"]",
                    "judged_at": "2026-11-30T09:40:12Z",
                })]
            );
            assert_eq!(
                rows(&store, "blames"),
                [json!({
                    "repository": "o/r",
                    "branch": "main",
                    "submission": 6,
                    "combination": "0f1e2d3c4b5a69788796a5b4c3d2e1f00f1e2d3c",
                    "blamed_at": "2026-11-30T09:40:12Z",
                })]
            );
            assert_eq!(
                rows(&store, "landings"),
                [json!({
                    "repository": "o/r",
                    "branch": "main",
                    "revision": "9e8d7c6b5a4f3e2d1c0b9a8f7e6d5c4b3a2f1e0d",
                    "submissions": "[4,5]",
                    "how": "tested",
                    "landed_at": "2026-11-30T09:25:07Z",
                })]
            );
        });
    }

    #[test]
    fn an_event_read_twice_leaves_one_row() {
        crate::drive::tests::run(|kit| async move {
            let store = kit.store(super::schema(), crate::drive::SPOKEN).await;
            let landed: v1::Landed = example("Landed", 0);
            commit(&store, vec![Event::Landed(landed.clone())]).await;
            commit(&store, vec![Event::Landed(landed)]).await;
            for event in each_event() {
                commit(&store, vec![event.clone(), event]).await;
            }
            for table in [
                "submissions",
                "combinations",
                "results",
                "blames",
                "landings",
            ] {
                assert_eq!(rows(&store, table).len(), 1, "{table}");
            }
        });
    }

    /// A preview's start, its being ready and its end make one row, which the
    /// last two fill in.
    #[test]
    fn a_previews_events_make_one_row() {
        crate::drive::tests::run(|kit| async move {
            let store = kit.store(super::schema(), crate::drive::SPOKEN).await;
            let started = started("2026-12-25T10:00:05Z");
            commit(&store, vec![Event::V8PreviewStarted(started.clone())]).await;
            let row = json!({
                "preview": "pv4",
                "repository": "acme/shop",
                "branch": "main",
                "branch_has_remote": 1,
                "revision": "9b2d7c1e0f3a4b5c6d7e8f901a2b3c4d5e6f7a8b",
                "addresses": "[{\"label\":\"web\",\"url\":\"http://localhost:20001\"}]",
                "started_at": "2026-12-25T10:00:05Z",
                "ready_at": null,
                "ended_at": null,
                "reason": null,
                "error_message": null,
            });
            assert_eq!(rows(&store, "previews"), std::slice::from_ref(&row));
            commit(&store, vec![ready("2026-12-25T10:00:48Z")]).await;
            commit(&store, vec![ended("2026-12-25T11:40:02Z")]).await;
            let mut whole = row;
            whole["ready_at"] = json!("2026-12-25T10:00:48Z");
            whole["ended_at"] = json!("2026-12-25T11:40:02Z");
            whole["reason"] = json!("stopped");
            assert_eq!(rows(&store, "previews"), [whole.clone()]);
            // A start read again keeps when the row was ready and its end.
            commit(&store, vec![Event::V8PreviewStarted(started)]).await;
            assert_eq!(rows(&store, "previews"), [whole]);
        });
    }

    /// A preview ready or ended with no start writes no row.
    #[test]
    fn a_ready_or_an_end_with_no_start_writes_no_row() {
        crate::drive::tests::run(|kit| async move {
            let store = kit.store(super::schema(), crate::drive::SPOKEN).await;
            commit(
                &store,
                vec![ready("2026-12-25T10:00:48Z"), ended("2026-12-25T11:40:02Z")],
            )
            .await;
            assert_eq!(rows(&store, "previews"), Vec::<Value>::new());
        });
    }

    /// The row of [`asked`], as its ask alone writes it.
    fn asked_row() -> Value {
        json!({
            "preview": "pv4",
            "event_id": "0190b1c2-005e-7c3e-9e21-4f0d6b7c8a91",
            "repository": "acme/shop",
            "branch": "main",
            "branch_has_remote": 1,
            "revision": "9b2d7c1e0f3a4b5c6d7e8f901a2b3c4d5e6f7a8b",
            "host": "hst-0123456789abcdef0123456789abcdef",
            "member": "mbr-3f2b8c1e-5d4a-4c6b-9e7f-1a2b3c4d5e6f",
            "asked_at": "2026-12-25T10:00:00Z",
            "expires_at": "2026-12-25T11:20:04Z",
            "stop_asked_at": null,
            "stop_event_id": null,
            "declined_at": null,
            "error_message": null,
            "started_at": null,
            "ended_at": null,
        })
    }

    /// An ask, its preview's start, its stop and its preview's end make
    /// one row of the asks, which each fills in.
    #[test]
    fn an_asks_events_make_one_row() {
        crate::drive::tests::run(|kit| async move {
            let store = kit.store(super::schema(), crate::drive::SPOKEN).await;
            commit(&store, vec![Event::PreviewRequested(asked())]).await;
            assert_eq!(rows(&store, "preview_asks"), [asked_row()]);
            commit(
                &store,
                vec![
                    Event::V8PreviewStarted(started("2026-12-25T10:00:05Z")),
                    Event::PreviewStopRequested(stop("2026-12-25T10:30:00Z")),
                    ended("2026-12-25T11:40:02Z"),
                ],
            )
            .await;
            let mut row = asked_row();
            row["started_at"] = json!("2026-12-25T10:00:05Z");
            row["stop_asked_at"] = json!("2026-12-25T10:30:00Z");
            row["stop_event_id"] = json!("0190b1c2-0066-7c3e-9e21-4f0d6b7c8a91");
            row["ended_at"] = json!("2026-12-25T11:40:02Z");
            assert_eq!(rows(&store, "preview_asks"), [row]);
            assert_eq!(rows(&store, "previews").len(), 1);
        });
    }

    /// Each fact of an ask keeps its first write: a second ask, stop,
    /// decline, start or end of one preview changes nothing of its row.
    #[test]
    fn each_fact_of_an_ask_keeps_its_first_write() {
        crate::drive::tests::run(|kit| async move {
            let store = kit.store(super::schema(), crate::drive::SPOKEN).await;
            let mut again = asked();
            again.expires_at = "2026-12-25T13:00:00Z".into();
            again.event_id = "0190b1c2-0160-7c3e-9e21-4f0d6b7c8a91".into();
            let mut later = stop("2026-12-25T10:40:00Z");
            later.event_id = "0190b1c2-0168-7c3e-9e21-4f0d6b7c8a91".into();
            let mut declined_again = declined("2026-12-25T10:41:00Z");
            declined_again.error_message = "another thing".into();
            commit(
                &store,
                vec![
                    Event::PreviewRequested(asked()),
                    Event::PreviewRequested(again),
                    Event::PreviewStopRequested(stop("2026-12-25T10:30:00Z")),
                    Event::PreviewStopRequested(later),
                    Event::V8PreviewDeclined(declined("2026-12-25T10:00:02Z")),
                    Event::V8PreviewDeclined(declined_again),
                    Event::V8PreviewStarted(started("2026-12-25T10:00:05Z")),
                    Event::V8PreviewStarted(started("2026-12-25T10:42:00Z")),
                    ended("2026-12-25T11:40:02Z"),
                    ended("2026-12-25T11:43:00Z"),
                ],
            )
            .await;
            let mut row = asked_row();
            row["stop_asked_at"] = json!("2026-12-25T10:30:00Z");
            row["stop_event_id"] = json!("0190b1c2-0066-7c3e-9e21-4f0d6b7c8a91");
            row["declined_at"] = json!("2026-12-25T10:00:02Z");
            row["error_message"] = json!("The host does not have this repository.");
            row["started_at"] = json!("2026-12-25T10:00:05Z");
            row["ended_at"] = json!("2026-12-25T11:40:02Z");
            assert_eq!(rows(&store, "preview_asks"), [row]);
        });
    }

    /// A preview that no ask named writes its row of previews, and no row
    /// of the asks; a stop or a decline of no ask writes none either.
    #[test]
    fn a_preview_no_ask_named_writes_no_ask() {
        crate::drive::tests::run(|kit| async move {
            let store = kit.store(super::schema(), crate::drive::SPOKEN).await;
            commit(
                &store,
                vec![
                    Event::V8PreviewStarted(started("2026-12-25T10:00:05Z")),
                    ready("2026-12-25T10:00:48Z"),
                    ended("2026-12-25T11:40:02Z"),
                    Event::PreviewStopRequested(stop("2026-12-25T10:30:00Z")),
                    Event::V8PreviewDeclined(declined("2026-12-25T10:00:02Z")),
                ],
            )
            .await;
            assert_eq!(rows(&store, "previews").len(), 1);
            assert_eq!(rows(&store, "preview_asks"), Vec::<Value>::new());
        });
    }

    /// The claim of version 5's first examples, `W` for `S` on `change/x`.
    fn claimed() -> v5::WorktreeClaimed {
        example_of(5, "WorktreeClaimed", 0)
    }

    /// The release of `claimed()`'s claim by its submitter.
    fn released() -> v5::WorktreeReleased {
        example_of(5, "WorktreeReleased", 0)
    }

    /// A store of the host, whose events hold paths of this computer.
    async fn host_store(kit: &weir_resident::kit::Kit) -> OpenStore {
        let fields = crate::drive::host_fields();
        kit.store_with(super::schema(), crate::drive::SPOKEN, fields)
            .await
    }

    /// A claim and its release make one row of `claims`, which names the
    /// claim's socket, branch and time, and holds the release's time and
    /// why.
    #[test]
    fn a_claim_and_its_release_make_one_row() {
        crate::drive::tests::run(|kit| async move {
            let store = host_store(&kit).await;
            commit(&store, vec![Event::WorktreeClaimed(claimed())]).await;
            let row = json!({
                "worktree": "/w/change--x",
                "branch": "change/x",
                "socket": "/tmp/flume-501/host-0a1b2c3d4e.sock",
                "claimed_at": "2026-12-08T10:00:00Z",
                "released_at": null,
                "released_why": null,
            });
            assert_eq!(rows(&store, "claims"), std::slice::from_ref(&row));
            commit(&store, vec![Event::WorktreeReleased(released())]).await;
            let mut ended = row;
            ended["released_at"] = json!("2026-12-08T11:00:00Z");
            ended["released_why"] = json!("released");
            assert_eq!(rows(&store, "claims"), [ended]);
        });
    }

    /// A worktree and a socket whose folder is named by its branch, with
    /// capitals, small letters and a digit, is no secret.
    #[test]
    fn a_claim_of_a_worktree_with_a_long_mixed_name_is_taken() {
        crate::drive::tests::run(|kit| async move {
            let store = host_store(&kit).await;
            let folder = "/w/fix--PROJ-1234-the-queue-forgets-a-branch";
            let (mut claimed, mut released) = (claimed(), released());
            claimed.worktree = v5::Path(folder.into());
            claimed.socket = v5::Path(format!("{folder}/host.sock"));
            released.worktree = claimed.worktree.clone();
            released.socket = claimed.socket.clone();
            let events = vec![
                Event::WorktreeClaimed(claimed),
                Event::WorktreeReleased(released),
            ];
            commit(&store, events).await;
            let rows = rows(&store, "claims");
            assert_eq!(rows.len(), 1);
            assert_eq!(rows[0]["worktree"], folder);
            assert_eq!(rows[0]["released_why"], "released");
        });
    }

    /// A release that names another socket than the claim's ends no claim.
    #[test]
    fn a_release_for_another_socket_ends_no_claim() {
        crate::drive::tests::run(|kit| async move {
            let store = host_store(&kit).await;
            let mut other = released();
            other.socket = v5::Path("/tmp/flume-501/host-ffffffffff.sock".into());
            commit(
                &store,
                vec![
                    Event::WorktreeClaimed(claimed()),
                    Event::WorktreeReleased(other),
                ],
            )
            .await;
            let rows = rows(&store, "claims");
            assert_eq!(rows.len(), 1);
            assert_eq!(rows[0]["socket"], "/tmp/flume-501/host-0a1b2c3d4e.sock");
            assert_eq!(rows[0]["released_at"], Value::Null);
            assert_eq!(rows[0]["released_why"], Value::Null);
        });
    }

    /// A claim after a release of the same worktree, on another branch,
    /// replaces the row: it names the later branch and holds no end.
    #[test]
    fn a_new_claim_clears_its_end() {
        crate::drive::tests::run(|kit| async move {
            let store = host_store(&kit).await;
            let mut again = claimed();
            again.branch = v5::Branch("change/y".into());
            again.claimed_at = "2026-12-08T12:00:00Z".into();
            commit(
                &store,
                vec![
                    Event::WorktreeClaimed(claimed()),
                    Event::WorktreeReleased(released()),
                    Event::WorktreeClaimed(again),
                ],
            )
            .await;
            assert_eq!(
                rows(&store, "claims"),
                [json!({
                    "worktree": "/w/change--x",
                    "branch": "change/y",
                    "socket": "/tmp/flume-501/host-0a1b2c3d4e.sock",
                    "claimed_at": "2026-12-08T12:00:00Z",
                    "released_at": null,
                    "released_why": null,
                })]
            );
        });
    }

    /// An event of `main` of `acme/shop`, on a remote, with the fields `more`.
    fn on_main<T: serde::de::DeserializeOwned>(at: &str, more: Value) -> T {
        let mut fields = json!({
            "event_id": new_id("studio", "main"),
            "repository": "acme/shop",
            "branch": "main",
            "branch_has_remote": true,
            "host": "studio",
            "cause": null,
            "at": at,
        });
        fields
            .as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        serde_json::from_value(fields).unwrap()
    }

    /// The term that the store's own host leads `main` in.
    const TERM: i64 = 7;

    fn led(term: i64) -> Event {
        Event::LeadAcquired(on_main("2026-12-14T09:00:00Z", json!({"lead_term": term})))
    }

    /// A store with the branches' tables, which name the lead. The end of a run
    /// is counted as one that the reader of a branch accepts, whose results are
    /// all in it unless it counts more.
    async fn list_store(kit: &weir_resident::kit::Kit) -> OpenStore {
        let schema = crate::branch::branches(super::schema(), sluice_seams::Brought::default());
        let schema = schema.materialize::<v8::RunFinished, _>(|e, context| {
            let whole = usize::try_from(e.check_result_count) == Ok(e.check_results.len());
            let client = &context.event.client_id;
            let key = BranchKey {
                repository: e.repository.clone(),
                owner: (!e.branch_has_remote).then(|| client.clone()),
                branch: e.branch.clone(),
            };
            Ok(super::passes_counted(
                &key,
                (&e.run_id, &e.event_id),
                &e.check_results,
                whole,
            ))
        });
        let fields = crate::drive::fields();
        kit.store_with(schema, crate::drive::SPOKEN, fields).await
    }

    /// The store of a host that leads `main` in [`TERM`].
    async fn leading(kit: &weir_resident::kit::Kit) -> OpenStore {
        let store = list_store(kit).await;
        commit(&store, vec![led(TERM)]).await;
        store
    }

    const CHECK: &str = "app:test";
    const TEST: &str = "app::cli::a_refund_is_refused";

    fn found(branch: &str, at: &str) -> Event {
        found_in(TERM, branch, at)
    }

    fn found_in(term: i64, branch: &str, at: &str) -> Event {
        Event::FlakyTestFound(on_main(
            at,
            json!({
                "check": CHECK, "test": TEST, "found_on_branch": branch,
                "revision": "4b825dc642cb6eb9a060e54bf8d69288fbee4904",
                "combination_id": "c1", "lead_term": term,
            }),
        ))
    }

    fn requested(at: &str) -> Event {
        Event::TestQuarantineRequested(on_main(
            at,
            json!({
                "check": CHECK, "test": TEST, "requested_by": "ada",
                "found_on_branch": null, "revision": null, "combination_id": null,
            }),
        ))
    }

    fn quarantined(approvers: &[&str], at: &str) -> Event {
        quarantined_in(TERM, approvers, at)
    }

    fn quarantined_in(term: i64, approvers: &[&str], at: &str) -> Event {
        let approvals: Vec<Value> = approvers
            .iter()
            .map(|approver| {
                json!({
                    "approved_by": approver,
                    "approved_at": at,
                    "approved_entry_sha256": "d55f56422e921adf4736b543f5ddc6e764df36889332f378f5aaac5ad5e0ba71",
                    "signature": "-----BEGIN SSH SIGNATURE-----\nU1NIU0lHAAAAAQ==\n-----END SSH SIGNATURE-----\n",
                })
            })
            .collect();
        Event::V8TestQuarantined(on_main(
            at,
            json!({
                "check": CHECK, "test": TEST, "approvals": approvals, "lead_term": term,
            }),
        ))
    }

    /// The end of a run of `branch` that gives the test in `list`, one of the
    /// two lists of its check's result, or in neither.
    fn ran(list: &str, branch: &str) -> Event {
        let mut run = crate::published::file(8, "RunFinished")["examples"][0].clone();
        run["branch"] = json!(branch);
        run["event_id"] = json!(new_id("studio", branch));
        run["run_id"] = run["event_id"].clone();
        run["check_results"][0]["check"] = json!(CHECK);
        if !list.is_empty() {
            run["check_results"][0][list] = json!([TEST]);
        }
        Event::RunFinished(serde_json::from_value(run).unwrap())
    }

    const PASSED: &str = "quarantined_tests_passed";
    const FAILED: &str = "quarantined_tests_failed";

    fn released_test(passes: i64, at: &str) -> Event {
        released_in(TERM, passes, at)
    }

    fn released_in(term: i64, passes: i64, at: &str) -> Event {
        Event::V8TestReleased(on_main(
            at,
            json!({
                "check": CHECK, "test": TEST, "passes_in_a_row": passes, "lead_term": term,
            }),
        ))
    }

    /// The one row of the list, which each test of the list's events here
    /// keeps.
    fn listed(store: &OpenStore) -> Value {
        let rows = rows(store, "quarantine");
        assert_eq!(rows.len(), 1, "{rows:?}");
        let mut row = rows.into_iter().next().unwrap();
        let cause = row.as_object_mut().unwrap().remove("cause");
        assert!(cause.is_some_and(|cause| cause.is_string()));
        row
    }

    /// A test found flaky, quarantined and released makes one row of the
    /// list, which holds the time of each; an event read twice leaves it.
    #[test]
    fn found_quarantined_and_released_make_one_row() {
        crate::drive::tests::run(|kit| async move {
            let store = leading(&kit).await;
            commit(&store, vec![found("bolt/x", "2026-12-14T10:00:00Z")]).await;
            let mut row = json!({
                "repository": "acme/shop",
                "owner": "",
                "task": "app:test",
                "test": "app::cli::a_refund_is_refused",
                "state": "flaky",
                "default_branch": "main",
                "branch": "bolt/x",
                "combination": "c1",
                "found_at": "2026-12-14T10:00:00Z",
                "quarantined_at": null,
                "approvers": null,
                "passes": 0,
                "released_at": null,
            });
            assert_eq!(listed(&store), row);
            commit(
                &store,
                vec![quarantined(&["member-7f3a"], "2026-12-14T10:05:00Z")],
            )
            .await;
            row["state"] = json!("quarantined");
            row["quarantined_at"] = json!("2026-12-14T10:05:00Z");
            row["approvers"] = json!("[\"member-7f3a\"]");
            assert_eq!(listed(&store), row);
            // Found again while it is quarantined, it stays as it is.
            commit(&store, vec![found("main", "2026-12-14T10:06:00Z")]).await;
            assert_eq!(listed(&store), row);
            let passes = [ran(PASSED, "main"), ran(PASSED, "main")];
            commit(&store, passes.into()).await;
            // A release that the passes do not bear out changes nothing.
            commit(&store, vec![released_test(3, "2026-12-20T08:00:00Z")]).await;
            row["passes"] = json!(2);
            assert_eq!(listed(&store), row);
            commit(&store, vec![released_test(2, "2026-12-20T09:00:00Z")]).await;
            row["state"] = json!("released");
            row["released_at"] = json!("2026-12-20T09:00:00Z");
            assert_eq!(listed(&store), row);
        });
    }

    /// A released test found flaky again is `flaky`, with no passes and no
    /// quarantine or release.
    #[test]
    fn a_released_test_found_again_is_flaky_with_no_passes() {
        crate::drive::tests::run(|kit| async move {
            let store = leading(&kit).await;
            commit(
                &store,
                vec![
                    found("bolt/x", "2026-12-14T10:00:00Z"),
                    quarantined(&[], "2026-12-14T10:00:00Z"),
                    ran(PASSED, "main"),
                    released_test(1, "2026-12-20T09:00:00Z"),
                ],
            )
            .await;
            assert_eq!(listed(&store)["state"], "released");
            commit(&store, vec![found("main", "2026-12-21T08:00:00Z")]).await;
            let row = listed(&store);
            assert_eq!(row["state"], "flaky");
            assert_eq!(row["passes"], 0);
            assert_eq!(row["branch"], "main");
            assert_eq!(row["found_at"], "2026-12-21T08:00:00Z");
            assert_eq!(row["quarantined_at"], Value::Null);
            assert_eq!(row["released_at"], Value::Null);
        });
    }

    /// A quarantined test's passes toward its release count each pass of a
    /// run of the default branch, and a failure there sets them to 0 with the
    /// test still quarantined.
    #[test]
    fn a_failure_toward_release_starts_the_passes_again() {
        crate::drive::tests::run(|kit| async move {
            let store = leading(&kit).await;
            commit(
                &store,
                vec![
                    found("bolt/x", "2026-12-14T10:00:00Z"),
                    quarantined(&[], "2026-12-14T10:00:00Z"),
                    ran(PASSED, "main"),
                    ran(PASSED, "main"),
                ],
            )
            .await;
            assert_eq!(listed(&store)["passes"], 2);
            commit(&store, vec![ran(FAILED, "main")]).await;
            let row = listed(&store);
            assert_eq!(
                (row["passes"].clone(), row["state"].clone()),
                (json!(0), json!("quarantined"))
            );
            commit(&store, vec![ran(PASSED, "main"), ran(FAILED, "main")]).await;
            assert_eq!(listed(&store)["passes"], 0);
        });
    }

    /// A run of another branch than the default counts nothing toward a
    /// release, whatever its result; nor does a run of a test not
    /// quarantined.
    #[test]
    fn a_run_of_another_branch_counts_nothing() {
        crate::drive::tests::run(|kit| async move {
            let store = leading(&kit).await;
            commit(
                &store,
                vec![
                    found("bolt/x", "2026-12-14T10:00:00Z"),
                    ran(PASSED, "main"),
                    quarantined(&[], "2026-12-14T10:00:00Z"),
                    ran(PASSED, "main"),
                    ran(PASSED, "main"),
                ],
            )
            .await;
            assert_eq!(listed(&store)["passes"], 2);
            for result in [FAILED, PASSED] {
                commit(&store, vec![ran(result, "bolt/x")]).await;
                assert_eq!(listed(&store)["passes"], 2, "{result}");
            }
        });
    }

    /// A run whose report did not hold the quarantined test leaves its
    /// passes as they were.
    #[test]
    fn an_absent_result_leaves_the_passes() {
        crate::drive::tests::run(|kit| async move {
            let store = leading(&kit).await;
            commit(
                &store,
                vec![
                    found("bolt/x", "2026-12-14T10:00:00Z"),
                    quarantined(&[], "2026-12-14T10:00:00Z"),
                    ran(PASSED, "main"),
                    ran("", "main"),
                    ran(PASSED, "main"),
                ],
            )
            .await;
            assert_eq!(listed(&store)["passes"], 2);
        });
    }

    /// A result that the gate does not count, such as one of a signer that it
    /// does not trust, counts nothing toward a release.
    #[test]
    fn a_result_that_does_not_count_leaves_the_passes() {
        crate::drive::tests::run(|kit| async move {
            let store = leading(&kit).await;
            let Event::RunFinished(mut run) = ran(PASSED, "main") else {
                unreachable!("a run's end")
            };
            run.check_results[0].not_counted_reason = Some("untrusted_signer".into());
            commit(
                &store,
                vec![
                    found("bolt/x", "2026-12-14T10:00:00Z"),
                    quarantined(&[], "2026-12-14T10:00:00Z"),
                    ran(PASSED, "main"),
                    Event::RunFinished(run),
                ],
            )
            .await;
            assert_eq!(listed(&store)["passes"], 1);
        });
    }

    /// The list of a check's failed tests holds 50 names at most, so where it
    /// is full a quarantined test that is in neither list may have failed: it
    /// counts no pass, and its passes in a row start again. One that the run
    /// names as passed counts its pass, and one that both lists name does not.
    #[test]
    fn a_failure_that_a_cut_list_may_hold_starts_the_passes_again() {
        crate::drive::tests::run(|kit| async move {
            let store = leading(&kit).await;
            commit(
                &store,
                vec![
                    found("bolt/x", "2026-12-14T10:00:00Z"),
                    quarantined(&[], "2026-12-14T10:00:00Z"),
                ],
            )
            .await;
            // The test's two passes, then a run with `failed` failures of
            // others, that gives the test in `list`.
            let after = |list: &'static str, failed: usize| {
                let Event::RunFinished(mut run) = ran(list, "main") else {
                    unreachable!("a run's end")
                };
                let others = (0..failed).map(|n| format!("app::cli::other_{n}"));
                let failures = &mut run.check_results[0].quarantined_tests_failed;
                failures.extend(others);
                failures.truncate(super::NAMES);
                let two = [
                    ran(FAILED, "main"),
                    ran(PASSED, "main"),
                    ran(PASSED, "main"),
                ];
                two.into_iter().chain([Event::RunFinished(run)]).collect()
            };
            for (list, failed, passes) in
                [("", 49, 2), ("", 50, 0), (PASSED, 49, 3), (PASSED, 50, 3)]
            {
                commit(&store, after(list, failed)).await;
                assert_eq!(listed(&store)["passes"], passes, "{list} {failed}");
            }
            let Event::RunFinished(mut both) = ran(PASSED, "main") else {
                unreachable!("a run's end")
            };
            both.check_results[0].quarantined_tests_failed = vec![TEST.into()];
            commit(&store, vec![Event::RunFinished(both)]).await;
            assert_eq!(listed(&store)["passes"], 0);
        });
    }

    /// A person's ask for a test's quarantine puts it on the list as `flaky`,
    /// from any host, and names no branch and no combination; it changes nothing of a test that is
    /// quarantined.
    #[test]
    fn an_ask_puts_a_test_on_the_list_from_any_host() {
        crate::drive::tests::run(|kit| async move {
            // This host leads nothing yet.
            let store = list_store(&kit).await;
            commit(&store, vec![requested("2026-12-14T10:00:00Z")]).await;
            let row = listed(&store);
            assert_eq!(
                (
                    &row["state"],
                    &row["branch"],
                    &row["combination"],
                    &row["found_at"]
                ),
                (
                    &json!("flaky"),
                    &Value::Null,
                    &Value::Null,
                    &json!("2026-12-14T10:00:00Z")
                )
            );
            commit(
                &store,
                vec![
                    led(TERM),
                    quarantined(&["member-7f3a"], "2026-12-14T10:01:00Z"),
                    requested("2026-12-14T10:02:00Z"),
                ],
            )
            .await;
            let row = listed(&store);
            assert_eq!(
                (&row["state"], &row["found_at"]),
                (&json!("quarantined"), &json!("2026-12-14T10:00:00Z"))
            );
        });
    }

    /// A decision on the list counts only in the term that its host leads the
    /// default branch in: one of a host that leads nothing, or of an earlier
    /// term, changes nothing, and a take of a term that is not above the last
    /// gives no lead.
    #[test]
    fn a_decision_on_the_list_counts_only_from_the_lead() {
        crate::drive::tests::run(|kit| async move {
            let store = list_store(&kit).await;
            let at = "2026-12-14T10:00:00Z";
            commit(&store, vec![found("bolt/x", at)]).await;
            assert!(rows(&store, "quarantine").is_empty());
            commit(&store, vec![led(TERM), led(TERM + 1), led(TERM)]).await;
            commit(&store, vec![found("bolt/x", at)]).await;
            assert!(rows(&store, "quarantine").is_empty());
            let now = TERM + 1;
            commit(
                &store,
                vec![found_in(now, "bolt/x", at), quarantined(&[], at)],
            )
            .await;
            assert_eq!(listed(&store)["state"], "flaky");
            commit(
                &store,
                vec![quarantined_in(now, &[], at), released_test(3, at)],
            )
            .await;
            assert_eq!(listed(&store)["state"], "quarantined");
            let passes = [
                ran(PASSED, "main"),
                ran(PASSED, "main"),
                ran(PASSED, "main"),
            ];
            commit(&store, passes.into()).await;
            commit(&store, vec![released_in(now, 3, at)]).await;
            assert_eq!(listed(&store)["state"], "released");
        });
    }

    /// The lead of a branch that one computer alone has is that computer's
    /// own, so it decides nothing for the branch of that name on the remote.
    #[test]
    fn a_lead_of_a_branch_with_no_remote_decides_for_that_alone() {
        crate::drive::tests::run(|kit| async move {
            let store = list_store(&kit).await;
            let Event::LeadAcquired(mut own) = led(TERM) else {
                unreachable!("a take of the lead")
            };
            own.branch_has_remote = false;
            let at = "2026-12-14T10:00:00Z";
            commit(&store, vec![Event::LeadAcquired(own), found("bolt/x", at)]).await;
            assert!(rows(&store, "quarantine").is_empty());
            let Event::FlakyTestFound(mut local) = found("bolt/x", at) else {
                unreachable!("a flaky test")
            };
            local.branch_has_remote = false;
            commit(&store, vec![Event::FlakyTestFound(local)]).await;
            assert_eq!(listed(&store)["state"], "flaky");
        });
    }

    /// The end of one run counts once, though it is told again as another
    /// event, and a failure in any part of it counts, whatever another part
    /// says of the test.
    #[test]
    fn an_end_counts_once_and_with_a_failure_in_any_part() {
        crate::drive::tests::run(|kit| async move {
            let store = leading(&kit).await;
            let end = |list: &str| match ran(list, "main") {
                Event::RunFinished(run) => run,
                _ => unreachable!("a run's end"),
            };
            let first = end(PASSED);
            let again = v8::RunFinished {
                event_id: new_id("studio", "main"),
                ..first.clone()
            };
            let at = "2026-12-14T10:00:00Z";
            let start = vec![found("bolt/x", at), quarantined(&[], at)];
            commit(&store, start).await;
            let twice = [first, again].map(Event::RunFinished);
            commit(&store, twice.into()).await;
            assert_eq!(listed(&store)["passes"], 1);

            let mut parts = end(PASSED);
            parts.check_results.extend(end(FAILED).check_results);
            parts.check_results.extend(end(PASSED).check_results);
            parts.check_result_count = 3;
            commit(&store, vec![Event::RunFinished(parts)]).await;
            assert_eq!(listed(&store)["passes"], 0);

            // A part that is missing may hold a failure.
            let mut missing = end("");
            missing.check_result_count = 2;
            commit(
                &store,
                vec![ran(PASSED, "main"), Event::RunFinished(missing)],
            )
            .await;
            assert_eq!(listed(&store)["passes"], 0);
        });
    }

    /// The passes toward a release are those of the branch whose lead decided
    /// last: a test that was asked for under another branch, or that the lead
    /// of an earlier default branch quarantined, is counted on `main` once the
    /// lead of `main` quarantined it.
    #[test]
    fn a_quarantine_counts_the_runs_of_its_own_default_branch() {
        crate::drive::tests::run(|kit| async move {
            let store = list_store(&kit).await;
            let at = "2026-12-14T10:00:00Z";
            let Event::TestQuarantineRequested(mut asked) = requested(at) else {
                unreachable!("an ask")
            };
            asked.branch = "bolt/x".into();
            let asked = Event::TestQuarantineRequested(asked);
            commit(&store, vec![asked, led(TERM), quarantined(&[], at)]).await;
            commit(&store, vec![ran(PASSED, "main")]).await;
            let row = listed(&store);
            assert_eq!(
                (&row["default_branch"], &row["passes"]),
                (&json!("main"), &json!(1))
            );
            // Told again by the same lead, it starts nothing anew.
            commit(&store, vec![quarantined(&[], at)]).await;
            assert_eq!(listed(&store)["passes"], 1);

            let Event::LeadAcquired(mut master) = led(TERM) else {
                unreachable!("a take of the lead")
            };
            master.branch = "trunk".into();
            let Event::V8TestQuarantined(mut renamed) = quarantined(&[], at) else {
                unreachable!("a quarantine")
            };
            renamed.branch = "trunk".into();
            let renamed = Event::V8TestQuarantined(renamed);
            commit(&store, vec![Event::LeadAcquired(master), renamed]).await;
            let ends = [
                ran(PASSED, "main"),
                ran(PASSED, "trunk"),
                ran(PASSED, "trunk"),
            ];
            commit(&store, ends.into()).await;
            let row = listed(&store);
            assert_eq!(
                (&row["state"], &row["passes"]),
                (&json!("quarantined"), &json!(2))
            );
        });
    }
}
