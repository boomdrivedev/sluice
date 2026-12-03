//! The store's tables, sluice's own (design D7 of the change
//! `sluice-keeps-a-store-for-each-drive-its-host-serves`): one for each
//! event, each keyed by what names its record, and a materializer for each
//! event that writes its row by its key, replacing the row it finds, so an
//! event read twice leaves one row. Only the events are shared; no command
//! reads these tables yet.

use std::sync::{Arc, LazyLock};

use livestore_schema::query_builder::{OnConflict, QueryBuilderError, SqlQuery};
use livestore_schema::{Column, MaterializeError, Schema, SqlStatement, Table};
use serde_json::{json, Value};

use crate::events::v1;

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

/// The store's LiveStore schema: its five tables, and the materializer of
/// each event.
pub fn schema() -> Arc<Schema> {
    let (submissions, combinations, results, blames, landings) = (
        &*SUBMISSIONS,
        &*COMBINATIONS,
        &*RESULTS,
        &*BLAMES,
        &*LANDINGS,
    );
    Schema::builder()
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
        .build()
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
    use serde_json::{json, Value};

    use crate::drive::{Drive, Stores};
    use crate::events::v1;
    use crate::written::Event;

    /// The drive `local`'s store, opened as sluice host opens it, in a
    /// scratch host folder.
    struct Open {
        stores: Stores,
        _host: tempfile::TempDir,
        runtime: tokio::runtime::Runtime,
    }

    impl Open {
        fn new() -> Open {
            let runtime = tokio::runtime::Runtime::new().unwrap();
            let host = tempfile::tempdir().unwrap();
            Open {
                stores: {
                    let _entered = runtime.enter();
                    Stores::new(host.path(), &weir_resident::tasks::Tasks::new())
                },
                _host: host,
                runtime,
            }
        }

        fn commit(&self, events: Vec<Event>) {
            self.stores.commit(&Drive::local(), events).unwrap();
        }

        fn shut(&self) {
            self.runtime.block_on(self.stores.shut());
        }
    }

    fn example<T: serde::de::DeserializeOwned>(event: &str, n: usize) -> T {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("../../schema/v1/{event}.schema.json"));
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

    fn rows(store: &Open, table: &str) -> Vec<Value> {
        store
            .stores
            .rows(&Drive::local(), &format!("select * from \"{table}\""))
            .unwrap()
            .into_iter()
            .map(Value::Object)
            .collect()
    }

    #[test]
    fn each_event_writes_its_row() {
        let store = Open::new();
        store.commit(each_event());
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
        store.shut();
    }

    #[test]
    fn an_event_read_twice_leaves_one_row() {
        let store = Open::new();
        let landed: v1::Landed = example("Landed", 0);
        store.commit(vec![Event::Landed(landed.clone())]);
        store.commit(vec![Event::Landed(landed)]);
        for event in each_event() {
            store.commit(vec![event.clone(), event]);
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
        store.shut();
    }
}
