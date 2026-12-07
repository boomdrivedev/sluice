//! The store's tables, sluice's own: one for each event of a branch's
//! records, each keyed by what names its record, and a materializer for
//! each event that writes its row by its key, replacing the row it finds,
//! so an event read twice leaves one row; and one of previews, whose start
//! writes its row and whose up and end set their columns of it. Only the
//! events are shared, and each side keeps its own tables
//! (`each-stores-events-have-one-schema-and-one-generator`); no command
//! reads these tables yet.

use std::sync::{Arc, LazyLock};

use livestore_schema::query_builder::{Filter, OnConflict, QueryBuilderError, SqlQuery};
use livestore_schema::{Column, MaterializeError, Schema, SchemaBuilder, SqlStatement, Table};
use serde_json::{json, Value};

use crate::events::{v1, v2};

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

/// The store's LiveStore schema: its six tables, and the materializer of
/// each event.
pub fn schema() -> Arc<Schema> {
    previews(records(Schema::builder())).build()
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

/// The table of previews, and the materializer of each event of version 2.
fn previews(builder: SchemaBuilder) -> SchemaBuilder {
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
            sql(previews
                .query()
                .insert(std::iter::once(("preview", json!(e.preview.0))).chain(started))
                .on_conflict(&["preview"], OnConflict::Update(update))
                .as_sql())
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
            sql(previews
                .query()
                .update([("ended_at", json!(e.ended_at)), ("how", json!(e.how))])
                .where_eq("preview", json!(e.preview.0))
                .as_sql())
        })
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

    use crate::events::{v1, v2};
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
            let store = kit.store(super::schema()).await;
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
            let store = kit.store(super::schema()).await;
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
            let store = kit.store(super::schema()).await;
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
            let store = kit.store(super::schema()).await;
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
}
