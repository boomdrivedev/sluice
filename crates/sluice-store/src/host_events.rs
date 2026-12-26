//! What is so on this computer alone: the six events of `sluice-host-store`,
//! the tables of what they say, and the one reader of them. They stand in
//! `sluice_host` beside the claims of worktrees and the deliveries, and that
//! store never syncs, so they may hold paths of this computer
//! (`a-hosts-own-bookkeeping-stays-apart-from-every-drive@b134ed8b4a89`).
//!
//! What they say of a branch is one row, which the core's own reader makes of
//! them, so the store and the core never read them apart: the problems that
//! are open, the checkouts that are held, the refused writes of a day, and the
//! last lines of the log. Who made a submission stays, since no event of this store says
//! that its outcome was told. An event that is told again changes nothing.
//! Nothing here decides what is tested or landed.

use std::sync::LazyLock;

use livestore_schema::{
    Column, MaterializeContext, MaterializeError, SchemaBuilder, SqlStatement, SqlValue, Table,
};
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::Value;
use sluice_core::host_facts::HostFacts;
use sluice_events::host::{self, v1};
use weir_resident::check::{Fields, Spoken};

use crate::branch::Before;
use crate::drive;
use crate::read::{text, Row, Rows};

/// The id of each event that was applied.
static SEEN: LazyLock<Table> =
    LazyLock::new(|| Table::new("host_events_seen").column(Column::text("event").primary_key()));

/// Who made each submission from this computer, by the submission and its
/// commit. No row is removed.
static SUBMITTERS: LazyLock<Table> = LazyLock::new(|| {
    Table::new("recorded_submitters")
        .column(Column::text("submission").primary_key())
        .column(Column::text("head").primary_key())
        .column(Column::text("body"))
});

/// What is so of each branch of each clone on this computer alone, as the
/// core's one reader ([`HostFacts`]) makes it of the events, and whether a
/// problem of it is open and a write to it was refused.
static HOST_FACTS: LazyLock<Table> = LazyLock::new(|| {
    Table::new("host_facts")
        .column(Column::text("clone").primary_key())
        .column(Column::text("branch").primary_key())
        .column(Column::integer("open"))
        .column(Column::integer("refused"))
        .column(Column::text("body"))
});

/// What `event` writes, `rows`, with its id; nothing where the event was seen
/// before. An event can be told again after a stop, and later than the event
/// that ended what it says.
fn once(
    event: &str,
    context: &MaterializeContext<'_>,
    rows: Vec<SqlStatement>,
) -> Result<Vec<SqlStatement>, MaterializeError> {
    let seen = Before(context).rows(
        r#"select 1 as "seen" from "host_events_seen" where "event" = ?"#,
        &[text(event)],
    );
    if !seen.map_err(MaterializeError::Other)?.is_empty() {
        return Ok(Vec::new());
    }
    let mut all = vec![SqlStatement::new(
        r#"insert into "host_events_seen" ("event") values (?)"#,
        vec![text(event)],
    )];
    all.extend(rows);
    Ok(all)
}

/// The rows that `event` of `branch` in the clone at `clone` writes, read into
/// the facts that stand.
fn read_into(
    context: &MaterializeContext<'_>,
    (id, clone, branch): (&str, &str, &str),
    event: host::Event,
) -> Result<Vec<SqlStatement>, MaterializeError> {
    let found = facts(&Before(context), clone, branch).map_err(MaterializeError::Other)?;
    let mut facts = found.unwrap_or_default();
    facts.read(&event);
    let row = SqlStatement::new(
        r#"insert or replace into "host_facts" ("clone", "branch", "open", "refused", "body")
           values (?, ?, ?, ?, ?)"#,
        vec![
            text(clone),
            text(branch),
            SqlValue::Integer(i64::from(!facts.problems.is_empty())),
            SqlValue::Integer(i64::from(!facts.writes.is_empty())),
            body(&facts)?,
        ],
    );
    once(id, context, vec![row])
}

/// `builder` with the tables and the materializers of the six events.
pub fn host_events(builder: SchemaBuilder) -> SchemaBuilder {
    macro_rules! reads {
        ($builder:expr, $($name:ident),*) => {
            $builder$(.materialize::<v1::$name, _>(|e, context| {
                let of = (e.event_id.clone(), e.repository_path.clone(), e.branch.clone());
                read_into(context, (&of.0, &of.1, &of.2), host::Event::$name(e))
            }))*
        };
    }
    let builder = builder
        .table(SEEN.clone())
        .table(SUBMITTERS.clone())
        .table(HOST_FACTS.clone())
        .materialize::<v1::SubmitterRecorded, _>(|e, context| {
            let row = SqlStatement::new(
                r#"insert or replace into "recorded_submitters"
                   ("submission", "head", "body") values (?, ?, ?)"#,
                vec![text(&e.submission_id), text(&e.head_revision), body(&e)?],
            );
            once(&e.event_id, context, vec![row])
        });
    reads!(
        builder,
        CheckoutReleaseFailed,
        CheckoutReleased,
        HostProblemFound,
        HostProblemFixed,
        RefWriteRefused
    )
}

/// An event as its row keeps it.
fn body(event: &impl Serialize) -> Result<SqlValue, MaterializeError> {
    let body = serde_json::to_string(event);
    let body = body.map_err(|e| MaterializeError::Other(e.to_string()))?;
    Ok(SqlValue::Text(body))
}

/// The event that `row` keeps.
fn kept<T: DeserializeOwned>(row: &Row) -> Result<T, String> {
    let body = row.get("body").and_then(Value::as_str).unwrap_or_default();
    serde_json::from_str(body).map_err(|e| format!("a row's `body`: {e}"))
}

/// The clone, by its folder, and the branch that `event` is of.
pub(crate) fn place_of(event: &host::Event) -> (&str, &str) {
    macro_rules! of {
        ($($name:ident),*) => {
            match event {
                $(host::Event::$name(e) => (&e.repository_path, &e.branch),)*
            }
        };
    }
    of!(
        CheckoutReleaseFailed,
        CheckoutReleased,
        HostProblemFixed,
        HostProblemFound,
        RefWriteRefused,
        SubmitterRecorded
    )
}

/// Who made the submission `id` from this computer at the commit `head`. It
/// counts only for the submission that the branch's events name with that
/// commit, so both are asked for.
pub fn submitter(
    rows: &impl Rows,
    id: &str,
    head: &str,
) -> Result<Option<v1::SubmitterRecorded>, String> {
    let found = rows.rows(
        r#"select "body" from "recorded_submitters" where "submission" = ? and "head" = ?"#,
        &[text(id), text(head)],
    )?;
    found.first().map(kept).transpose()
}

/// What is so of `branch` in the clone at `clone` on this computer alone; none
/// where no event says anything of it. A problem's revisions are those of when
/// it was found, and old once the branch landed again: status reads where the
/// two stand from git.
pub fn facts(rows: &impl Rows, clone: &str, branch: &str) -> Result<Option<HostFacts>, String> {
    let found = rows.rows(
        r#"select "body" from "host_facts" where "clone" = ? and "branch" = ?"#,
        &[text(clone), text(branch)],
    )?;
    found.first().map(kept).transpose()
}

/// Each branch of the clone at `clone` that a problem is open of.
pub fn with_problems(rows: &impl Rows, clone: &str) -> Result<Vec<String>, String> {
    branches(rows, clone, "open")
}

/// Each branch of the clone at `clone` that a write to was refused.
pub fn with_writes(rows: &impl Rows, clone: &str) -> Result<Vec<String>, String> {
    branches(rows, clone, "refused")
}

fn branches(rows: &impl Rows, clone: &str, of: &str) -> Result<Vec<String>, String> {
    let sql = format!(
        r#"select "branch" from "host_facts" where "clone" = ? and "{of}" = 1
           order by "branch""#
    );
    let found = rows.rows(&sql, &[text(clone)])?;
    let name = |row: &Row| row.get("branch").and_then(Value::as_str).map(Into::into);
    Ok(found.iter().filter_map(name).collect())
}

/// The store of the host as it opens: the events of a drive's store, the
/// claims and the deliveries among them, with the six of its own. Each event
/// is held to the schema that has its name.
pub fn spoken() -> Spoken {
    static NAMES: LazyLock<Vec<&'static str>> =
        LazyLock::new(|| [drive::SPOKEN.names, host::NAMES].concat());
    Spoken {
        names: &NAMES,
        check: |name, args| match host::NAMES.contains(&name) {
            true => host::check(name, args),
            false => (drive::SPOKEN.check)(name, args),
        },
        makers: drive::SPOKEN.makers,
    }
}

/// The fields of the six events that may hold a path of this computer. The
/// name of a worktree's checkout is its path, and so may a session's be; a
/// command and what failed are said as they were.
const PATHS: &[(&str, &str)] = &[
    ("v1.CheckoutReleaseFailed", "/checkout_name"),
    ("v1.CheckoutReleaseFailed", "/error_message"),
    ("v1.CheckoutReleaseFailed", "/repository_path"),
    ("v1.CheckoutReleased", "/checkout_name"),
    ("v1.CheckoutReleased", "/error_message"),
    ("v1.CheckoutReleased", "/repository_path"),
    ("v1.HostProblemFixed", "/repository_path"),
    ("v1.HostProblemFound", "/error_message"),
    ("v1.HostProblemFound", "/repository_path"),
    ("v1.RefWriteRefused", "/command"),
    ("v1.RefWriteRefused", "/repository_path"),
    ("v1.SubmitterRecorded", "/repository_path"),
    ("v1.SubmitterRecorded", "/session"),
    ("v1.SubmitterRecorded", "/worktree_path"),
];

/// Those that hold an identifier, in which a long mixed word is no secret:
/// each whose form is not words, a path among them, since a folder is often
/// named by its branch.
pub(crate) const IDENTIFIERS: &[(&str, &str)] = &[
    ("v1.CheckoutReleaseFailed", "/branch"),
    ("v1.CheckoutReleaseFailed", "/checkout_name"),
    ("v1.CheckoutReleaseFailed", "/repository_path"),
    ("v1.CheckoutReleased", "/branch"),
    ("v1.CheckoutReleased", "/checkout_name"),
    ("v1.CheckoutReleased", "/let_go_by"),
    ("v1.CheckoutReleased", "/repository_path"),
    ("v1.HostProblemFixed", "/branch"),
    ("v1.HostProblemFixed", "/problem_id"),
    ("v1.HostProblemFixed", "/repository_path"),
    ("v1.HostProblemFound", "/asked_for"),
    ("v1.HostProblemFound", "/asked_of"),
    ("v1.HostProblemFound", "/branch"),
    ("v1.HostProblemFound", "/failed_step"),
    ("v1.HostProblemFound", "/problem_id"),
    ("v1.HostProblemFound", "/repository_path"),
    ("v1.RefWriteRefused", "/branch"),
    ("v1.RefWriteRefused", "/ref"),
    ("v1.RefWriteRefused", "/repository_path"),
    ("v1.RefWriteRefused", "/to_ref"),
    ("v1.SubmitterRecorded", "/branch"),
    ("v1.SubmitterRecorded", "/repository_path"),
    ("v1.SubmitterRecorded", "/session"),
    ("v1.SubmitterRecorded", "/span_id"),
    ("v1.SubmitterRecorded", "/submission_id"),
    ("v1.SubmitterRecorded", "/trace_id"),
    ("v1.SubmitterRecorded", "/worktree_path"),
];

/// `fields`, of the events that the store of the host shares with a drive's,
/// with those of its own six.
pub(crate) fn fields(fields: Fields) -> Fields {
    type Named = Vec<(&'static str, &'static str)>;
    static BOTH: LazyLock<(Named, Named)> = LazyLock::new(|| {
        let shared = drive::host_fields();
        (
            [shared.paths, PATHS].concat(),
            [shared.identifiers, IDENTIFIERS].concat(),
        )
    });
    Fields {
        paths: &BOTH.0,
        identifiers: &BOTH.1,
        ..fields
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};

    use serde_json::json;
    use sluice_core::records::RefusedWrite;
    use sluice_core::refused_writes::standing;
    use weir_resident::kit::Kit;
    use weir_resident::store::OpenStore;

    use super::*;

    /// The example of the event `name` with the fields of `more` and an id of
    /// its own.
    fn event(name: &str, more: Value) -> host::Event {
        let file = format!(
            "{}/../sluice-events/schemas-host/v1/{name}.schema.json",
            env!("CARGO_MANIFEST_DIR")
        );
        let file: Value = serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
        let mut args = file["examples"][0].clone();
        static EVENTS: AtomicU32 = AtomicU32::new(0);
        let n = EVENTS.fetch_add(1, Ordering::Relaxed);
        args["event_id"] = json!(format!("0190b1c3-{n:04x}-7c3e-9e21-4f0d6b7c8a91"));
        let more = more.as_object().unwrap().clone();
        args.as_object_mut().unwrap().extend(more);
        host::Event::write(&format!("v1.{name}"), args).unwrap()
    }

    async fn store(kit: &Kit) -> OpenStore {
        let schema = host_events(crate::tables::schema());
        kit.store_with(schema, spoken(), fields(drive::host_fields()))
            .await
    }

    async fn commit(store: &OpenStore, events: Vec<host::Event>) {
        let inputs = events.iter().map(|e| e.input().unwrap()).collect();
        store.commit(inputs).await.unwrap();
    }

    const CLONE: &str = "/Users/ada/shop";

    /// What the store holds of `main` in [`CLONE`].
    fn main(rows: &impl Rows) -> HostFacts {
        facts(rows, CLONE, "main").unwrap().unwrap()
    }

    fn rows_of(store: &OpenStore, table: &str) -> usize {
        let sql = format!(r#"select 1 as "one" from "{table}""#);
        Rows::rows(&store.tables().unwrap(), &sql, &[])
            .unwrap()
            .len()
    }

    /// The store takes every example, each with its paths, and a submitter
    /// is found by its submission at its commit alone.
    #[test]
    fn a_submitter_counts_for_its_submission_at_its_commit() {
        drive::tests::run(|kit| async move {
            let store = store(&kit).await;
            for name in host::NAMES {
                let name = name.strip_prefix("v1.").unwrap();
                commit(&store, vec![event(name, json!({}))]).await;
            }
            let rows = store.tables().unwrap();
            let head = "4e1f0a2c9d8b7a6f5e4d3c2b1a0f9e8d7c6b5a4f";
            let found = submitter(&rows, "s8f3k", head).unwrap().unwrap();
            assert_eq!(found.session.as_deref(), Some("herdr:w1:p3"));
            assert_eq!(
                found.worktree_path.as_deref(),
                Some("/Users/ada/shop/places/wrap-lines")
            );
            let other = "9b2d7c1e0f3a4b5c6d7e8f901a2b3c4d5e6f7a8b";
            assert!(submitter(&rows, "s8f3k", other).unwrap().is_none());
            assert!(submitter(&rows, "s8f3m", head).unwrap().is_none());
        });
    }

    /// A checkout reads with its last failure until it is let go, and a
    /// release of the same name in another clone leaves it.
    #[test]
    fn a_failed_release_stands_until_the_checkout_is_let_go() {
        drive::tests::run(|kit| async move {
            let store = store(&kit).await;
            let failed = |count: u64, retry: bool| {
                let more = json!({"failed_count": count, "will_retry": retry});
                event("CheckoutReleaseFailed", more)
            };
            commit(&store, vec![failed(1, true), failed(2, false)]).await;
            let elsewhere = json!({"repository_path": "/Users/ada/other"});
            commit(&store, vec![event("CheckoutReleased", elsewhere)]).await;
            let rows = store.tables().unwrap();
            let standing = main(&rows).releases;
            assert_eq!(standing.len(), 1, "{standing:?}");
            assert_eq!((standing[0].tries, standing[0].stopped), (2, true));
            commit(&store, vec![event("CheckoutReleased", json!({}))]).await;
            assert!(main(&rows).releases.is_empty());
        });
    }

    /// Where a cause gives way to another in one commit, the new problem
    /// alone is open.
    #[test]
    fn a_problem_is_open_until_it_is_fixed() {
        drive::tests::run(|kit| async move {
            let store = store(&kit).await;
            commit(&store, vec![event("HostProblemFound", json!({}))]).await;
            let next = json!({"problem_id": "h5", "error_message": "Permission denied."});
            commit(
                &store,
                vec![
                    event("HostProblemFixed", json!({})),
                    event("HostProblemFound", next),
                ],
            )
            .await;
            let rows = store.tables().unwrap();
            assert_eq!(with_problems(&rows, CLONE).unwrap(), ["main"]);
            let open = main(&rows).problems;
            let open: Vec<_> = open
                .iter()
                .map(|p| (p.id.as_str(), p.words.as_str()))
                .collect();
            assert_eq!(open, [("h5", "Permission denied.")]);
        });
    }

    /// A folder that is named by its branch, with capitals, small letters and
    /// a digit, is no secret, in a clone's path, a worktree's or a checkout's
    /// name.
    #[test]
    fn a_folder_with_a_long_mixed_name_is_taken() {
        drive::tests::run(|kit| async move {
            let store = store(&kit).await;
            let folder = "/Users/ada/shop/fix--PROJ-1234-the-queue-forgets-a-branch";
            for name in host::NAMES {
                let name = name.strip_prefix("v1.").unwrap();
                let mut more = json!({"repository_path": folder});
                match name {
                    "SubmitterRecorded" => more["worktree_path"] = json!(folder),
                    "CheckoutReleased" | "CheckoutReleaseFailed" => {
                        more["checkout_name"] = json!(folder)
                    }
                    _ => {}
                }
                commit(&store, vec![event(name, more)]).await;
            }
            assert_eq!(rows_of(&store, "host_events_seen"), host::NAMES.len());
        });
    }

    /// An event that is told again after what ended it changes nothing: the
    /// problem stays fixed, and the checkout let go.
    #[test]
    fn an_event_told_again_opens_nothing() {
        drive::tests::run(|kit| async move {
            let store = store(&kit).await;
            for (begun, ended) in [
                ("HostProblemFound", "HostProblemFixed"),
                ("CheckoutReleaseFailed", "CheckoutReleased"),
            ] {
                let (begun, ended) = (event(begun, json!({})), event(ended, json!({})));
                commit(&store, vec![begun.clone(), ended]).await;
                commit(&store, vec![begun]).await;
            }
            let rows = store.tables().unwrap();
            assert!(main(&rows).problems.is_empty());
            assert!(with_problems(&rows, CLONE).unwrap().is_empty());
            assert!(main(&rows).releases.is_empty());
        });
    }

    /// A problem that is open stays so once the store is opened again, and
    /// what was seen stays seen.
    #[test]
    fn a_problem_is_open_after_the_store_is_opened_again() {
        drive::tests::run(|kit| async move {
            let first = store(&kit).await;
            let found = event("HostProblemFound", json!({}));
            let release = event("CheckoutReleaseFailed", json!({}));
            let released = event("CheckoutReleased", json!({}));
            commit(&first, vec![found, release.clone(), released]).await;
            first.shut().await.unwrap();
            drop(first);

            let again = store(&kit).await;
            commit(&again, vec![release]).await;
            let rows = again.tables().unwrap();
            let open = main(&rows).problems;
            assert_eq!(open.len(), 1, "{open:?}");
            assert_eq!(open[0].id, "h4");
            assert!(main(&rows).releases.is_empty());
        });
    }

    /// The store of a drive takes none of the six, since each copy of it
    /// would get the paths of this computer.
    #[test]
    fn a_drives_store_refuses_the_events_of_the_host() {
        drive::tests::run(|kit| async move {
            let store = kit.store(crate::tables::schema(), drive::SPOKEN).await;
            for name in host::NAMES {
                let event = event(name.strip_prefix("v1.").unwrap(), json!({}));
                let refused = store.commit(vec![event.input().unwrap()]).await;
                let said = refused.unwrap_err().to_string();
                assert!(said.contains(name), "{name}: {said}");
            }
        });
    }

    /// The refused writes of one command count together, each event once
    /// whatever came after it, and stand for a day after the last; then the
    /// count starts again.
    #[test]
    fn refused_writes_of_one_command_count_for_a_day() {
        drive::tests::run(|kit| async move {
            let store = store(&kit).await;
            let write = |n: u8, at: &str| {
                let id = format!("0190b1c2-00{n:02}-7c3e-9e21-4f0d6b7c8a91");
                event("RefWriteRefused", json!({"event_id": id, "at": at}))
            };
            let one = write(1, "2026-12-25T09:20:00Z");
            let two = write(2, "2026-12-25T10:00:00Z");
            commit(&store, vec![one.clone(), two.clone()]).await;
            commit(&store, vec![one]).await;
            commit(&store, vec![two]).await;
            let rows = store.tables().unwrap();
            let read = |now: &str| {
                let found = standing(&main(&rows).writes, || now.to_string());
                let of = |w: RefusedWrite| (w.times, w.first, w.last);
                found.into_iter().map(of).collect::<Vec<_>>()
            };
            let (first, last) = ("2026-12-25T09:20:00Z", "2026-12-25T10:00:00Z");
            assert_eq!(
                read("2026-12-26T09:59:59Z"),
                [(2, first.to_string(), last.to_string())]
            );
            assert!(read("2026-12-26T10:00:00Z").is_empty());
            let again = "2026-12-26T10:00:00Z";
            commit(&store, vec![write(3, again)]).await;
            assert_eq!(read(again), [(1, again.to_string(), again.to_string())]);
        });
    }
}
