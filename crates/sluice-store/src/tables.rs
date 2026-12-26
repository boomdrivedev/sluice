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
//! row holds no end (`a-worktree-names-its-one-submitter`). A quarantine's
//! four events, of version 7, write `quarantine`, the repository's list of
//! flaky and quarantined tests: one row for each repository, task and test
//! a `v7.TestFlaky` named, holding its state, `flaky`, `quarantined` or
//! `released`, when and on which branch it was found, when it was
//! quarantined and by the approvers of which approvals, which the event
//! keeps whole, its passes in a row toward its
//! release, and when it was released. A found test writes its row where
//! none is, or where its row is released, which it makes `flaky` with no
//! passes; a quarantine sets a `flaky` row's; a quarantined test's result
//! counts toward its release only where the host marked it so, a run of the
//! default branch, adding one to its passes on a pass, setting them to 0 on
//! a failure or a flake and leaving them where its report did not hold it;
//! and a release closes a `quarantined` row
//! (`a-flaky-test-is-quarantined-by-the-gate-and-keeps-running@5fbb3f7f0039`).
//! Only the events are shared, and each side keeps its own tables
//! (`each-stores-events-have-one-schema-and-one-generator`).

use std::sync::LazyLock;

use livestore_schema::query_builder::{Filter, OnConflict, QueryBuilderError, SqlQuery};
use livestore_schema::{
    Column, MaterializeError, Schema, SchemaBuilder, SqlStatement, SqlValue, Table,
};
use serde_json::{json, Value};

use sluice_events::{v1, v4, v5, v7, v8};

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

/// Each test on a repository's list, by its repository, task and test: its
/// state, `flaky`, `quarantined` or `released`; the branch and the
/// combination whose run found it, and when; when it was quarantined and by
/// which approvers, empty under an auto gate; its passes in a row toward its
/// release; and when it was released. The quarantine's and the release's
/// columns are empty until then.
pub static QUARANTINE: LazyLock<Table> = LazyLock::new(|| {
    Table::new("quarantine")
        .column(Column::text("repository").primary_key())
        .column(Column::text("task").primary_key())
        .column(Column::text("test").primary_key())
        .column(Column::text("state"))
        .column(Column::text("branch"))
        .column(Column::text("combination"))
        .column(Column::text("found_at"))
        .column(Column::text("quarantined_at").nullable())
        .column(Column::json("approvers").nullable())
        .column(Column::integer("passes"))
        .column(Column::text("released_at").nullable())
});

/// The store's LiveStore schema: its nine tables, the materializer of
/// each event of version 1, of a preview and of versions 5 and 7, and the
/// four events of version 4, which write no row. It is not yet built: weir adds its table of the
/// build to it, and builds it, at the opening
/// (`a-copy-names-its-build-by-the-default-of-an-empty-build-table`).
pub fn schema() -> SchemaBuilder {
    quarantine(claims(deliveries(asks(previews(
        records(Schema::builder()),
        Some(&PREVIEW_ASKS),
    )))))
}

/// The schema of a store that sluice made before version 7: that of
/// [`schema`] but the quarantine's table and its materializers.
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

/// The table of the repository's list, and the materializer of each
/// quarantine event of version 7, each keyed by the repository, the task
/// and the test. A
/// found test writes its row where none is, and makes a released row
/// `flaky` with no passes; one found again while it is `flaky` or
/// `quarantined` changes nothing. A quarantine sets a `flaky` row's; a
/// quarantined test's result toward its release counts its passes; and a
/// release closes a `quarantined` row.
fn quarantine(builder: SchemaBuilder) -> SchemaBuilder {
    let list = &*QUARANTINE;
    builder
        .table(list.clone())
        .materialize::<v7::TestFlaky, _>(move |e, _| {
            let found = sql(list
                .query()
                .insert([
                    ("repository", json!(e.repository.0)),
                    ("task", json!(e.task.0)),
                    ("test", json!(e.test.0)),
                    ("state", json!("flaky")),
                    ("branch", json!(e.branch.0)),
                    ("combination", json!(e.combination.0)),
                    ("found_at", json!(e.found_at.0)),
                    ("passes", json!(0)),
                ])
                .on_conflict(&["repository", "task", "test"], OnConflict::Ignore)
                .as_sql())?;
            let again = sql(keyed(
                list.query().update([
                    ("state", json!("flaky")),
                    ("branch", json!(e.branch.0)),
                    ("combination", json!(e.combination.0)),
                    ("found_at", json!(e.found_at.0)),
                    ("quarantined_at", Value::Null),
                    ("approvers", Value::Null),
                    ("passes", json!(0)),
                    ("released_at", Value::Null),
                ]),
                (&e.repository.0, &e.task.0, &e.test.0),
                "released",
            ))?;
            Ok(vec![found, again])
        })
        .materialize::<v7::TestQuarantined, _>(move |e, _| {
            sql(keyed(
                list.query().update([
                    ("state", json!("quarantined")),
                    ("quarantined_at", json!(e.quarantined_at.0)),
                    (
                        "approvers",
                        json!(e
                            .approvals
                            .iter()
                            .map(|a| a.approver.0.as_str())
                            .collect::<Vec<_>>()),
                    ),
                    ("passes", json!(0)),
                ]),
                (&e.repository.0, &e.task.0, &e.test.0),
                "flaky",
            ))
        })
        .materialize::<v7::QuarantinedTestRan, _>(move |e, _| {
            use v7::QuarantinedTestRanResult as Ran;
            if !e.toward_release {
                return Ok(vec![]);
            }
            let passes = match e.result {
                Ran::Passed => "\"passes\" + 1",
                Ran::Failed | Ran::Flaky => "0",
                Ran::Absent => return Ok(vec![]),
            };
            Ok(vec![SqlStatement::new(
                format!(
                    "UPDATE \"{}\" SET \"passes\" = {passes} \
                     WHERE \"repository\" = ? AND \"task\" = ? AND \"test\" = ? \
                     AND \"state\" = 'quarantined'",
                    list.name
                ),
                [
                    SqlValue::Text(e.repository.0.clone()),
                    SqlValue::Text(e.task.0.clone()),
                    SqlValue::Text(e.test.0.clone()),
                ],
            )])
        })
        .materialize::<v7::TestReleased, _>(move |e, _| {
            sql(keyed(
                list.query().update([
                    ("state", json!("released")),
                    ("passes", json!(e.passes)),
                    ("released_at", json!(e.released_at.0)),
                ]),
                (&e.repository.0, &e.task.0, &e.test.0),
                "quarantined",
            ))
        })
}

/// `update` of the row of `(repository, task, test)` on the list, where its
/// state is `state`.
fn keyed<'a>(
    update: livestore_schema::query_builder::Update<'a>,
    (repository, task, test): (&str, &str, &str),
    state: &str,
) -> Result<SqlQuery, QueryBuilderError> {
    update
        .where_eq("repository", json!(repository))
        .where_eq("task", json!(task))
        .where_eq("test", json!(test))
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

    const COMBINATION: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";

    /// A field of an event of `app:test`'s `app::cli::a_refund_is_refused`
    /// on `acme/shop`'s list.
    fn quarantine_event<T: serde::de::DeserializeOwned>(more: Value) -> T {
        let mut fields = json!({
            "repository": "acme/shop",
            "task": "app:test",
            "test": "app::cli::a_refund_is_refused",
        });
        fields
            .as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        serde_json::from_value(fields).unwrap()
    }

    fn found(branch: &str, at: &str) -> Event {
        Event::TestFlaky(quarantine_event(json!({
            "branch": branch, "combination": COMBINATION, "found_at": at,
        })))
    }

    fn quarantined(approvers: &[&str], at: &str) -> Event {
        let approvals: Vec<Value> = approvers
            .iter()
            .map(|approver| {
                json!({
                    "artifact": "d55f56422e921adf4736b543f5ddc6e764df36889332f378f5aaac5ad5e0ba71",
                    "approver": approver,
                    "at": at,
                    "signature": "-----BEGIN SSH SIGNATURE-----\nU1NIU0lHAAAAAQ==\n-----END SSH SIGNATURE-----\n",
                })
            })
            .collect();
        Event::TestQuarantined(quarantine_event(json!({
            "approvals": approvals, "quarantined_at": at,
        })))
    }

    fn ran(result: &str, toward_release: bool) -> Event {
        Event::QuarantinedTestRan(quarantine_event(json!({
            "branch": if toward_release { "main" } else { "bolt/x" },
            "combination": COMBINATION,
            "result": result,
            "toward_release": toward_release,
            "ran_at": "2026-12-14T10:10:00Z",
        })))
    }

    fn released_test(passes: u32, at: &str) -> Event {
        Event::TestReleased(quarantine_event(json!({
            "passes": passes, "released_at": at,
        })))
    }

    /// The one row of the list, which each test of the list's events here
    /// keeps.
    fn listed(store: &OpenStore) -> Value {
        let rows = rows(store, "quarantine");
        assert_eq!(rows.len(), 1, "{rows:?}");
        rows.into_iter().next().unwrap()
    }

    /// A test found flaky, quarantined and released makes one row of the
    /// list, which holds the time of each; an event read twice leaves it.
    #[test]
    fn found_quarantined_and_released_make_one_row() {
        crate::drive::tests::run(|kit| async move {
            let store = host_store(&kit).await;
            commit(&store, vec![found("bolt/x", "2026-12-14T10:00:00Z")]).await;
            let mut row = json!({
                "repository": "acme/shop",
                "task": "app:test",
                "test": "app::cli::a_refund_is_refused",
                "state": "flaky",
                "branch": "bolt/x",
                "combination": COMBINATION,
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
            commit(&store, vec![released_test(20, "2026-12-20T09:00:00Z")]).await;
            row["state"] = json!("released");
            row["passes"] = json!(20);
            row["released_at"] = json!("2026-12-20T09:00:00Z");
            assert_eq!(listed(&store), row);
        });
    }

    /// A released test found flaky again is `flaky`, with no passes and no
    /// quarantine or release.
    #[test]
    fn a_released_test_found_again_is_flaky_with_no_passes() {
        crate::drive::tests::run(|kit| async move {
            let store = host_store(&kit).await;
            commit(
                &store,
                vec![
                    found("bolt/x", "2026-12-14T10:00:00Z"),
                    quarantined(&[], "2026-12-14T10:00:00Z"),
                    released_test(20, "2026-12-20T09:00:00Z"),
                ],
            )
            .await;
            assert_eq!(listed(&store)["passes"], 20);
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
    /// run of the default branch, and a failure or a flake there sets them to
    /// 0 with the test still quarantined.
    #[test]
    fn a_failure_toward_release_starts_the_passes_again() {
        crate::drive::tests::run(|kit| async move {
            let store = host_store(&kit).await;
            commit(
                &store,
                vec![
                    found("bolt/x", "2026-12-14T10:00:00Z"),
                    quarantined(&[], "2026-12-14T10:00:00Z"),
                    ran("passed", true),
                    ran("passed", true),
                ],
            )
            .await;
            assert_eq!(listed(&store)["passes"], 2);
            commit(&store, vec![ran("failed", true)]).await;
            let row = listed(&store);
            assert_eq!(
                (row["passes"].clone(), row["state"].clone()),
                (json!(0), json!("quarantined"))
            );
            commit(&store, vec![ran("passed", true), ran("flaky", true)]).await;
            assert_eq!(listed(&store)["passes"], 0);
        });
    }

    /// A run of another branch than the default counts nothing toward a
    /// release, whatever its result; nor does a run of a test not
    /// quarantined.
    #[test]
    fn a_run_of_another_branch_counts_nothing() {
        crate::drive::tests::run(|kit| async move {
            let store = host_store(&kit).await;
            commit(
                &store,
                vec![
                    found("bolt/x", "2026-12-14T10:00:00Z"),
                    ran("passed", true),
                    quarantined(&[], "2026-12-14T10:00:00Z"),
                    ran("passed", true),
                    ran("passed", true),
                ],
            )
            .await;
            assert_eq!(listed(&store)["passes"], 2);
            for result in ["failed", "flaky", "passed"] {
                commit(&store, vec![ran(result, false)]).await;
                assert_eq!(listed(&store)["passes"], 2, "{result}");
            }
        });
    }

    /// A run whose report did not hold the quarantined test leaves its
    /// passes as they were.
    #[test]
    fn an_absent_result_leaves_the_passes() {
        crate::drive::tests::run(|kit| async move {
            let store = host_store(&kit).await;
            commit(
                &store,
                vec![
                    found("bolt/x", "2026-12-14T10:00:00Z"),
                    quarantined(&[], "2026-12-14T10:00:00Z"),
                    ran("passed", true),
                    ran("absent", true),
                    ran("passed", true),
                ],
            )
            .await;
            assert_eq!(listed(&store)["passes"], 2);
        });
    }
}
