//! The store's tables, sluice's own: one for each event of a branch's
//! records, each keyed by what names its record, and a materializer for
//! each event that writes its row by its key, replacing the row it finds,
//! so an event read twice leaves one row; one of previews, whose start
//! writes its row and whose up and end set their columns of it; and one of
//! the asks of a preview, `preview_asks`, keyed by the preview's id. An
//! ask's row is written by its `v3.PreviewAsked` and holds what became of
//! the ask: its stop's time, its decline's time and words, and its
//! preview's start and end, each fact keeping its first write, as the
//! cloud's tables do. An event of a preview that no ask named writes no
//! row of the asks. A delivery's four events, of version 4, have no table:
//! the delivery calls read them from the store's log, in its order
//! (`sluices-outcomes-are-events-of-its-store`), so each is named with a
//! materializer that writes nothing, and the store neither warns of them
//! as unknown nor keeps a row of them. Only the events are shared, and
//! each side keeps its own tables
//! (`each-stores-events-have-one-schema-and-one-generator`).

use std::sync::{Arc, LazyLock};

use livestore_schema::query_builder::{Filter, OnConflict, QueryBuilderError, SqlQuery};
use livestore_schema::{Column, MaterializeError, Schema, SchemaBuilder, SqlStatement, Table};
use serde_json::{json, Value};

use crate::events::{v1, v2, v3, v4};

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

/// Each preview, by its id: where it started, when it came up and how it
/// ended, the last three empty until its up and its end.
pub static PREVIEWS: LazyLock<Table> = LazyLock::new(|| {
    Table::new("previews")
        .column(Column::text("preview").primary_key())
        .column(Column::text("repository"))
        .column(Column::text("branch"))
        .column(Column::text("revision"))
        .column(Column::json("addresses"))
        .column(Column::text("started_at"))
        .column(Column::text("up_at").nullable())
        .column(Column::text("ended_at").nullable())
        .column(Column::text("how").nullable())
});

/// Each ask of a preview that a drive's store holds, by the preview's id:
/// what it asks for, and once their events come, when it was stopped, when
/// it was declined and for what, and when its preview started and ended,
/// those last five empty until then. An ask is open while it holds no
/// decline and no end.
pub static PREVIEW_ASKS: LazyLock<Table> = LazyLock::new(|| {
    Table::new("preview_asks")
        .column(Column::text("preview").primary_key())
        .column(Column::text("repository"))
        .column(Column::text("branch"))
        .column(Column::text("revision"))
        .column(Column::text("host"))
        .column(Column::text("member"))
        .column(Column::text("asked_at"))
        .column(Column::text("expires_at"))
        .column(Column::text("stop_asked_at").nullable())
        .column(Column::text("declined_at").nullable())
        .column(Column::text("lacks").nullable())
        .column(Column::text("started_at").nullable())
        .column(Column::text("ended_at").nullable())
});

/// The store's LiveStore schema: its seven tables, the materializer of
/// each event of versions 1 to 3, and the four events of version 4, which
/// write no row.
pub fn schema() -> Arc<Schema> {
    deliveries(asks(previews(
        records(Schema::builder()),
        Some(&PREVIEW_ASKS),
    )))
    .build()
}

/// The schema of a store that sluice made before version 4: the tables of
/// a branch's records, of previews and of asks, and their materializers.
#[cfg(test)]
pub(crate) fn schema_of_version_3() -> Arc<Schema> {
    asks(previews(records(Schema::builder()), Some(&PREVIEW_ASKS))).build()
}

/// The schema of a store that sluice made before version 3: the tables of
/// a branch's records and of previews, and their materializers.
#[cfg(test)]
pub(crate) fn schema_of_version_2() -> Arc<Schema> {
    previews(records(Schema::builder()), None).build()
}

/// The schema of a store that sluice made before version 2: the five
/// tables of a branch's records, and their materializers.
#[cfg(test)]
pub(crate) fn schema_of_version_1() -> Arc<Schema> {
    records(Schema::builder()).build()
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

/// The table of previews, and the materializer of each event of version 2,
/// whose start and end also set their columns of the row of an ask in
/// `asks`, where it is given.
fn previews(builder: SchemaBuilder, asks: Option<&'static Table>) -> SchemaBuilder {
    let previews = &*PREVIEWS;
    builder
        .table(previews.clone())
        // A start writes its row by its key, and a start read again keeps
        // the row's up and end.
        .materialize::<v2::PreviewStarted, _>(move |e, _| {
            let started = [
                ("repository", json!(e.repository.0)),
                ("branch", json!(e.branch.0)),
                ("revision", json!(e.revision.0)),
                ("addresses", json!(e.addresses)),
                ("started_at", json!(e.started_at)),
            ];
            let update = started
                .iter()
                .map(|(column, value)| ((*column).to_owned(), value.clone()))
                .collect();
            let row = sql(previews
                .query()
                .insert(std::iter::once(("preview", json!(e.preview.0))).chain(started))
                .on_conflict(&["preview"], OnConflict::Update(update))
                .as_sql())?;
            statements(row, asks, &e.preview.0, "started_at", &e.started_at)
        })
        // An up and an end set their columns of the row of their preview,
        // and write nothing where no start wrote one.
        .materialize::<v2::PreviewUp, _>(move |e, _| {
            sql(previews
                .query()
                .update([("up_at", json!(e.up_at))])
                .where_eq("preview", json!(e.preview.0))
                .as_sql())
        })
        .materialize::<v2::PreviewEnded, _>(move |e, _| {
            let row = sql(previews
                .query()
                .update([("ended_at", json!(e.ended_at)), ("how", json!(e.how))])
                .where_eq("preview", json!(e.preview.0))
                .as_sql())?;
            statements(row, asks, &e.preview.0, "ended_at", &e.ended_at)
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

/// The table of the asks of a preview, and the materializer of each event
/// of version 3. An ask writes its row where none has its key, and a stop
/// and a decline set their columns of it where they hold nothing, so each
/// fact keeps its first write.
fn asks(builder: SchemaBuilder) -> SchemaBuilder {
    let asks = &*PREVIEW_ASKS;
    builder
        .table(asks.clone())
        .materialize::<v3::PreviewAsked, _>(move |e, _| {
            sql(asks
                .query()
                .insert([
                    ("preview", json!(e.preview.0)),
                    ("repository", json!(e.repository.0)),
                    ("branch", json!(e.branch.0)),
                    ("revision", json!(e.revision.0)),
                    ("host", json!(e.host.0)),
                    ("member", json!(e.member.0)),
                    ("asked_at", json!(e.asked_at)),
                    ("expires_at", json!(e.expires_at)),
                ])
                .on_conflict(&["preview"], OnConflict::Ignore)
                .as_sql())
        })
        .materialize::<v3::PreviewStopAsked, _>(move |e, _| {
            first(asks, &e.preview.0, [("stop_asked_at", json!(e.asked_at))])
        })
        .materialize::<v3::PreviewDeclined, _>(move |e, _| {
            first(
                asks,
                &e.preview.0,
                [
                    ("declined_at", json!(e.declined_at)),
                    ("lacks", json!(e.lacks)),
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
    use weir_resident::kit::{self, Setup};
    use weir_resident::store::OpenStore;

    use crate::events::{v1, v2, v3};
    use crate::written::Event;

    /// `events` committed to `store`, once its leader holds them.
    async fn commit(store: &OpenStore, events: Vec<Event>) {
        let inputs: Vec<EventInput> = events.into_iter().map(EventInput::from).collect();
        store.commit(inputs).await.unwrap();
    }

    fn example<T: serde::de::DeserializeOwned>(event: &str, n: usize) -> T {
        example_of(1, event, n)
    }

    fn example_of<T: serde::de::DeserializeOwned>(version: u32, event: &str, n: usize) -> T {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("../../schema/v{version}/{event}.schema.json"));
        let file: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        serde_json::from_value(file["examples"][n].clone()).unwrap()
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
            .leader()
            .expect("the store is open")
            .query(&format!("select * from \"{table}\""))
            .unwrap()
            .into_iter()
            .map(Value::Object)
            .collect()
    }

    /// The kit's store of sluice's schema takes each event and writes its
    /// row.
    #[test]
    fn each_event_writes_its_row() {
        kit::run(Setup::default(), |kit| async move {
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
        kit::run(Setup::default(), |kit| async move {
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

    /// A preview's start, up and end make one row, which the up and the
    /// end fill in.
    #[test]
    fn a_previews_events_make_one_row() {
        kit::run(Setup::default(), |kit| async move {
            let store = kit.store(super::schema(), crate::drive::SPOKEN).await;
            let started: v2::PreviewStarted = example_of(2, "PreviewStarted", 0);
            commit(&store, vec![Event::PreviewStarted(started.clone())]).await;
            let row = json!({
                "preview": "7c9e6679-7425-40de-944b-e07fc1f90ae7",
                "repository": "o/r",
                "branch": "main",
                "revision": "9e8d7c6b5a4f3e2d1c0b9a8f7e6d5c4b3a2f1e0d",
                "addresses": "{\"api\":\"http://localhost:20001/docs\",\"web\":\"https://web-9e8d7c6--main--r.localhost\"}",
                "started_at": "2026-11-30T09:26:10Z",
                "up_at": null,
                "ended_at": null,
                "how": null,
            });
            assert_eq!(rows(&store, "previews"), std::slice::from_ref(&row));
            commit(
                &store,
                vec![Event::PreviewUp(example_of(2, "PreviewUp", 0))],
            )
            .await;
            commit(
                &store,
                vec![Event::PreviewEnded(example_of(2, "PreviewEnded", 0))],
            )
            .await;
            let mut ended = row;
            ended["up_at"] = json!("2026-11-30T09:26:48Z");
            ended["ended_at"] = json!("2026-11-30T11:40:02Z");
            ended["how"] = json!("released");
            assert_eq!(rows(&store, "previews"), [ended.clone()]);
            // A start read again keeps the row's up and end.
            commit(&store, vec![Event::PreviewStarted(started)]).await;
            assert_eq!(rows(&store, "previews"), [ended]);
        });
    }

    /// An up or an end of a preview with no start writes no row.
    #[test]
    fn an_up_or_an_end_with_no_start_writes_no_row() {
        kit::run(Setup::default(), |kit| async move {
            let store = kit.store(super::schema(), crate::drive::SPOKEN).await;
            commit(
                &store,
                vec![
                    Event::PreviewUp(example_of(2, "PreviewUp", 1)),
                    Event::PreviewEnded(example_of(2, "PreviewEnded", 1)),
                ],
            )
            .await;
            assert_eq!(rows(&store, "previews"), Vec::<Value>::new());
        });
    }

    /// The row of the ask of version 3's first examples, as its ask alone
    /// writes it.
    fn asked_row() -> Value {
        json!({
            "preview": "7c9e6679-7425-40de-944b-e07fc1f90ae7",
            "repository": "o/r",
            "branch": "main",
            "revision": "9e8d7c6b5a4f3e2d1c0b9a8f7e6d5c4b3a2f1e0d",
            "host": "hst-0123456789abcdef0123456789abcdef",
            "member": "mbr-3f2b8c1e-5d4a-4c6b-9e7f-1a2b3c4d5e6f",
            "asked_at": "2026-12-08T10:00:00Z",
            "expires_at": "2026-12-08T12:00:00Z",
            "stop_asked_at": null,
            "declined_at": null,
            "lacks": null,
            "started_at": null,
            "ended_at": null,
        })
    }

    /// An ask, its preview's start, its stop and its preview's end make
    /// one row of the asks, which each fills in.
    #[test]
    fn an_asks_events_make_one_row() {
        kit::run(Setup::default(), |kit| async move {
            let store = kit.store(super::schema(), crate::drive::SPOKEN).await;
            let asked: v3::PreviewAsked = example_of(3, "PreviewAsked", 0);
            commit(&store, vec![Event::PreviewAsked(asked)]).await;
            assert_eq!(rows(&store, "preview_asks"), [asked_row()]);
            commit(
                &store,
                vec![
                    Event::PreviewStarted(example_of(2, "PreviewStarted", 0)),
                    Event::PreviewStopAsked(example_of(3, "PreviewStopAsked", 0)),
                    Event::PreviewEnded(example_of(2, "PreviewEnded", 0)),
                ],
            )
            .await;
            let mut row = asked_row();
            row["started_at"] = json!("2026-11-30T09:26:10Z");
            row["stop_asked_at"] = json!("2026-12-08T10:30:00Z");
            row["ended_at"] = json!("2026-11-30T11:40:02Z");
            assert_eq!(rows(&store, "preview_asks"), [row]);
            assert_eq!(rows(&store, "previews").len(), 1);
        });
    }

    /// Each fact of an ask keeps its first write: a second ask, stop,
    /// decline, start or end of one preview changes nothing of its row.
    #[test]
    fn each_fact_of_an_ask_keeps_its_first_write() {
        kit::run(Setup::default(), |kit| async move {
            let store = kit.store(super::schema(), crate::drive::SPOKEN).await;
            let asked: v3::PreviewAsked = example_of(3, "PreviewAsked", 0);
            let mut again = asked.clone();
            again.expires_at = "2026-12-08T13:00:00Z".into();
            let stop: v3::PreviewStopAsked = example_of(3, "PreviewStopAsked", 0);
            let mut later = stop.clone();
            later.asked_at = "2026-12-08T10:40:00Z".into();
            let declined: v3::PreviewDeclined = example_of(3, "PreviewDeclined", 0);
            let mut declined_again = declined.clone();
            declined_again.declined_at = "2026-12-08T10:41:00Z".into();
            declined_again.lacks = "another thing".into();
            let started: v2::PreviewStarted = example_of(2, "PreviewStarted", 0);
            let mut started_again = started.clone();
            started_again.started_at = "2026-12-08T10:42:00Z".into();
            let ended: v2::PreviewEnded = example_of(2, "PreviewEnded", 0);
            let mut ended_again = ended.clone();
            ended_again.ended_at = "2026-12-08T10:43:00Z".into();
            commit(
                &store,
                vec![
                    Event::PreviewAsked(asked),
                    Event::PreviewAsked(again),
                    Event::PreviewStopAsked(stop),
                    Event::PreviewStopAsked(later),
                    Event::PreviewDeclined(declined),
                    Event::PreviewDeclined(declined_again),
                    Event::PreviewStarted(started),
                    Event::PreviewStarted(started_again),
                    Event::PreviewEnded(ended),
                    Event::PreviewEnded(ended_again),
                ],
            )
            .await;
            let mut row = asked_row();
            row["stop_asked_at"] = json!("2026-12-08T10:30:00Z");
            row["declined_at"] = json!("2026-12-08T10:00:02Z");
            row["lacks"] = json!("no repository named o/studio is held with sluice on this host");
            row["started_at"] = json!("2026-11-30T09:26:10Z");
            row["ended_at"] = json!("2026-11-30T11:40:02Z");
            assert_eq!(rows(&store, "preview_asks"), [row]);
        });
    }

    /// A preview that no ask named writes its row of previews, and no row
    /// of the asks; a stop or a decline of no ask writes none either.
    #[test]
    fn a_preview_no_ask_named_writes_no_ask() {
        kit::run(Setup::default(), |kit| async move {
            let store = kit.store(super::schema(), crate::drive::SPOKEN).await;
            commit(
                &store,
                vec![
                    Event::PreviewStarted(example_of(2, "PreviewStarted", 1)),
                    Event::PreviewUp(example_of(2, "PreviewUp", 1)),
                    Event::PreviewEnded(example_of(2, "PreviewEnded", 1)),
                    Event::PreviewStopAsked(example_of(3, "PreviewStopAsked", 1)),
                    Event::PreviewDeclined(example_of(3, "PreviewDeclined", 1)),
                ],
            )
            .await;
            assert_eq!(rows(&store, "previews").len(), 1);
            assert_eq!(rows(&store, "preview_asks"), Vec::<Value>::new());
        });
    }
}
