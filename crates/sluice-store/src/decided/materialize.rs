//! The one materializer of `v8.Decided`. It asks the guard whether the
//! decision stands, and writes what became of it. One that does not stand
//! changes nothing else. One that stands becomes the last event of the
//! things that its changes name, and the core's reader reads it into the
//! branch's state.

use std::sync::Arc;

use livestore_schema::{
    MaterializeContext, MaterializeError, SchemaBuilder, SqlStatement, SqlValue,
    UnknownEventHandling,
};
use serde_json::json;
use sluice_core::line::Line;
use sluice_core::machine::results::{lines_of, run_of, signed_of, Stood};
use sluice_core::machine::{read_event, Files};
use sluice_events::{v6, v7, v8};
use sluice_seams::{Changes, Snapshot, FINISHED};

use super::guard::{advanced, changed, BranchKey};
use super::read::{live_files, text, Row, Rows};
use super::tables::{
    CHECK_RESULTS, COMPUTER_FACTS, DECISIONS, LAST_EVENTS, NUMBERS, OPEN_ACTS, OUTPUTS,
    QUEUE_DOCUMENTS, QUEUE_LOG, SIGNED_RESULTS, SUBMITTERS,
};

/// `builder` with the tables of the decisions and the materializer of the
/// event of version 8, which reads the files that an event names from
/// `files`. The store stops at an event that this sluice does not know, and
/// applies nothing after it
/// (`each-event-is-critical-unless-its-schema-marks-it-skippable@1784b1d74f9f`).
/// LiveStore then stops at a known event with no materializer too, so the
/// events of versions 6 and 7 that write no row have one that writes
/// nothing.
pub fn decided(builder: SchemaBuilder, files: impl Files + Send + Sync + 'static) -> SchemaBuilder {
    let files = Arc::new(files);
    builder
        .table(DECISIONS.clone())
        .table(LAST_EVENTS.clone())
        .table(QUEUE_DOCUMENTS.clone())
        .table(QUEUE_LOG.clone())
        .table(NUMBERS.clone())
        .table(OPEN_ACTS.clone())
        .table(CHECK_RESULTS.clone())
        .table(COMPUTER_FACTS.clone())
        .table(SIGNED_RESULTS.clone())
        .table(OUTPUTS.clone())
        .table(SUBMITTERS.clone())
        .materialize::<v8::Decided, _>(move |decided, context| {
            materialize(&decided, context, &*files).map_err(MaterializeError::Other)
        })
        .materialize::<v8::SubmitterKept, _>(|kept, _| Ok(vec![submitter(&kept)]))
        .materialize::<v6::HostAlive, _>(|_, _| Ok(()))
        .materialize::<v6::RecordsWritten, _>(|_, _| Ok(()))
        .materialize::<v6::RunsSigned, _>(|_, _| Ok(()))
        .materialize::<v7::GatesRecorded, _>(|_, _| Ok(()))
        .unknown_event_handling(UnknownEventHandling::Fail)
}

/// The row of what one computer keeps of a submission that was made on it.
fn submitter(kept: &v8::SubmitterKept) -> SqlStatement {
    SqlStatement::new(
        r#"insert or replace into "submitters"
           ("clone", "branch", "submission", "head", "body") values (?, ?, ?, ?, ?)"#,
        vec![
            text(&kept.repository.0),
            text(&kept.branch.0),
            SqlValue::Integer(kept.submission.0),
            text(&kept.head.0),
            text(&json!(kept).to_string()),
        ],
    )
}

/// The tables as a materializer reads them.
pub(crate) struct Before<'a, 'b>(pub(crate) &'a MaterializeContext<'b>);

impl Rows for Before<'_, '_> {
    fn rows(&self, sql: &str, binds: &[SqlValue]) -> Result<Vec<Row>, String> {
        let rows = self.0.query(sql, binds).map_err(|e| e.to_string())?;
        rows.into_iter()
            .map(|row| match row {
                serde_json::Value::Object(row) => Ok(row),
                _ => Err("a row of the tables is no object".to_string()),
            })
            .collect()
    }
}

fn materialize(
    decided: &v8::Decided,
    context: &MaterializeContext<'_>,
    files: &dyn Files,
) -> Result<Vec<SqlStatement>, String> {
    let before = Before(context);
    // An event that was seen before changes nothing.
    let seen = before.rows(
        r#"select 1 as "seen" from "decisions" where "id" = ?"#,
        &[text(&decided.id.0)],
    )?;
    if !seen.is_empty() {
        return Ok(Vec::new());
    }
    let n = context.event.seq_num.global;
    let changed = changed(decided, |key| {
        let rows = before.rows(
            r#"select "event" from "last_events"
               where "repository" = ? and "owner" = ? and "branch" = ? and "entity" = ?
               and "key" = ?"#,
            &[
                text(&key.repository),
                text(&key.owner),
                text(&key.branch),
                text(key.entity),
                text(&key.name),
            ],
        )?;
        let last = rows.first().and_then(|row| row["event"].as_str());
        Ok::<_, String>(last.map(Into::into))
    })?;
    let stands = changed.is_empty();
    let mut out = Out {
        decided,
        client: &context.event.client_id,
        files,
        n,
        statements: Vec::new(),
    };
    out.push(
        r#"insert into "decisions"
           ("repository", "owner", "branch", "id", "n", "computer", "at", "applied", "why")
           values (?, ?, ?, ?, ?, ?, ?, ?, ?)"#,
        [
            text(&decided.id.0),
            SqlValue::Integer(n),
            text(&decided.computer.0),
            text(&decided.at.0),
            SqlValue::Integer(i64::from(stands)),
            match stands {
                true => SqlValue::Null,
                false => text(&json!(changed).to_string()),
            },
        ],
    );
    if !stands {
        return Ok(out.statements);
    }
    out.advance();
    let Some(branch) = BranchKey::of(decided) else {
        out.computers();
        return Ok(out.statements);
    };
    // The reader uses neither the log nor the index of the finished
    // submissions, so what one decision reads does not grow with them.
    let snapshot = Snapshot {
        version: 0,
        files: live_files(&before, &branch)?,
    };
    let mut line = Line::load(&branch.branch, snapshot).map_err(|e| format!("{e:#}"))?;
    let revisions = Revisions::of(&line, decided);
    read_event(&mut line, decided, &context.event.client_id, files);
    let revisions = revisions.and(Revisions::of(&line, decided));
    out.state(line.changes())?;
    out.rows_beside(&revisions);
    out.computers();
    Ok(out.statements)
}

/// The revision of each owner of runs whose results a decision records,
/// looked for before and after its changes: a decision can form a
/// combination or drop it.
struct Revisions(Vec<(String, String)>);

impl Revisions {
    fn of(line: &Line, decided: &v8::Decided) -> Revisions {
        let owner = run_of(decided).and_then(|run| line.owner(&run.owner));
        Revisions(owner.map(|o| (o.id, o.revision.0)).into_iter().collect())
    }

    fn and(mut self, later: Revisions) -> Revisions {
        self.0.extend(later.0);
        self
    }

    fn get(&self, owner: Option<&str>) -> Option<&str> {
        let found = self.0.iter().find(|(id, _)| Some(id.as_str()) == owner);
        found.map(|(_, revision)| revision.as_str())
    }
}

pub(crate) fn or_null(value: Option<&str>) -> SqlValue {
    value.map_or(SqlValue::Null, text)
}

/// The rows that a decision writes, in their order.
struct Out<'a> {
    decided: &'a v8::Decided,
    /// The copy of the store that wrote it.
    client: &'a str,
    files: &'a dyn Files,
    n: i64,
    statements: Vec<SqlStatement>,
}

impl Out<'_> {
    /// `sql`, whose first three binds are the decision's repository, owner
    /// and branch, and whose others are `binds`.
    fn push(&mut self, sql: &str, binds: impl IntoIterator<Item = SqlValue>) {
        let key = [
            text(&self.decided.repository.0),
            text(self.decided.owner.0.as_deref().unwrap_or_default()),
            text(self.decided.branch.0.as_deref().unwrap_or_default()),
        ];
        let binds: Vec<SqlValue> = key.into_iter().chain(binds).collect();
        self.statements.push(SqlStatement::new(sql, binds));
    }

    /// The decision is the last event of each thing that its changes name.
    fn advance(&mut self) {
        for key in advanced(self.decided) {
            self.statements.push(SqlStatement::new(
                r#"insert into "last_events"
                   ("repository", "owner", "branch", "entity", "key", "event")
                   values (?, ?, ?, ?, ?, ?)
                   on conflict ("repository", "owner", "branch", "entity", "key")
                   do update set "event" = excluded."event""#,
                vec![
                    text(&key.repository),
                    text(&key.owner),
                    text(&key.branch),
                    text(key.entity),
                    text(&key.name),
                    text(&self.decided.id.0),
                ],
            ));
        }
    }

    /// What the decision changed of the branch's state.
    fn state(&mut self, changes: Changes) -> Result<(), String> {
        let key = [
            text(&self.decided.repository.0),
            text(self.decided.owner.0.as_deref().unwrap_or_default()),
            text(self.decided.branch.0.as_deref().unwrap_or_default()),
        ];
        log_and_documents(changes, &key, self.n, &mut self.statements)
    }

    /// What the decision says that is read across branches, or that the
    /// branch's state does not hold: the count of numbers, each act with no
    /// end and each result.
    fn rows_beside(&mut self, revisions: &Revisions) {
        let decided = self.decided;
        // The run whose results they are, by the claim that it read.
        let of = run_of(decided);
        let run = of.as_ref().map(|run| format!("{}/{}", run.owner, run.run));
        let owner = of.as_ref().map(|run| run.owner.as_str());
        let revision = revisions.get(owner);
        for (place, change) in (0_i64..).zip(&decided.changes) {
            // A change is as the schema gives it, so it always is JSON.
            let body = || text(&json!(change).to_string());
            match change {
                v8::Change::Submitted { submission, .. } => {
                    self.statements.push(SqlStatement::new(
                        r#"insert into "numbers" ("repository", "owner", "last")
                           values (?, ?, ?)
                           on conflict ("repository", "owner")
                           do update set "last" = max("last", excluded."last")"#,
                        vec![
                            text(&decided.repository.0),
                            text(decided.owner.0.as_deref().unwrap_or_default()),
                            SqlValue::Integer(submission.0),
                        ],
                    ));
                }
                v8::Change::ActStarted { act, .. } => self.push(
                    r#"insert or replace into "open_acts"
                       ("repository", "owner", "branch", "act", "n", "computer", "at", "body")
                       values (?, ?, ?, ?, ?, ?, ?, ?)"#,
                    [
                        text(&act.0),
                        SqlValue::Integer(self.n),
                        text(&decided.computer.0),
                        text(&decided.at.0),
                        body(),
                    ],
                ),
                v8::Change::ActEnded { act, .. } => self.push(
                    r#"delete from "open_acts"
                       where "repository" = ? and "owner" = ? and "branch" = ? and "act" = ?"#,
                    [text(&act.0)],
                ),
                v8::Change::RunEnded { run, output, .. } => {
                    let file = output.0.as_ref();
                    let host = file.and_then(|file| file.host.0.as_deref());
                    if let Some((file, host)) = file.zip(host) {
                        self.push(
                            r#"insert or replace into "outputs"
                               ("repository", "owner", "branch", "run", "n", "digest", "host")
                               values (?, ?, ?, ?, ?, ?, ?)"#,
                            [
                                text(&run.0),
                                SqlValue::Integer(self.n),
                                text(&file.digest.0),
                                text(host),
                            ],
                        );
                    }
                }
                v8::Change::ResultRecorded { .. } | v8::Change::SessionChecked { .. } => {
                    self.results(place, change, revision, run.as_deref());
                }
                v8::Change::ResultSigned { run, .. } => self.push(
                    r#"insert into "signed_results"
                       ("repository", "owner", "branch", "event", "place", "n", "run", "body")
                       values (?, ?, ?, ?, ?, ?, ?, ?)"#,
                    [
                        text(&decided.id.0),
                        SqlValue::Integer(place),
                        SqlValue::Integer(self.n),
                        or_null(run.0.as_deref()),
                        text(&json!(signed_of(change)).to_string()),
                    ],
                ),
                _ => {}
            }
        }
    }

    /// Each result that `change`, at `place`, records of `run`, which tested
    /// `revision`. An event of an agent's own run holds each of its own at
    /// one place, so a row's place is told apart by a thousand of them.
    fn results(
        &mut self,
        place: i64,
        change: &v8::Change,
        revision: Option<&str>,
        run: Option<&str>,
    ) {
        let decided = self.decided;
        let stood = Stood {
            at: &decided.at.0,
            branch: decided.branch.0.as_deref().unwrap_or_default(),
            revision: revision.unwrap_or_default(),
        };
        for (of, line) in (0_i64..).zip(lines_of(change, stood, self.files)) {
            let at = Some(line.combination.0.as_str()).filter(|at| !at.is_empty());
            self.push(
                r#"insert into "check_results"
                   ("repository", "owner", "branch", "event", "place", "n", "client", "key",
                    "check", "revision", "run", "line")
                   values (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)"#,
                [
                    text(&decided.id.0),
                    SqlValue::Integer(place * 1000 + of),
                    SqlValue::Integer(self.n),
                    text(self.client),
                    text(&line.hash),
                    text(&line.task),
                    or_null(at),
                    or_null(run),
                    text(&json!(line).to_string()),
                ],
            );
        }
    }

    /// The facts of a computer that are of no branch. A sign of life is one
    /// whatever branch its event names.
    fn computers(&mut self) {
        use v8::Change as C;
        let of_no_branch = self.decided.branch.0.is_none();
        for change in &self.decided.changes {
            let (host, matter, detail, stands) = match change {
                C::HostAlive { host, .. } => (host, "alive", String::new(), true),
                _ if !of_no_branch => continue,
                C::StartFailed { host, step, .. } => (host, "start", step.0.clone(), true),
                C::StartedAgain { host, step, .. } => (host, "start", step.0.clone(), false),
                C::ReadRefused {
                    host, of, remote, ..
                } => (host, "read", json!([remote.0, of]).to_string(), true),
                C::ReadAgain {
                    host, of, remote, ..
                } => (host, "read", json!([remote.0, of]).to_string(), false),
                C::ProofMissing { host, why, .. } => (host, "proof", why.0.clone(), true),
                C::ProofKept { host, why, .. } => (host, "proof", why.0.clone(), false),
                // Each other change is of a branch, and a decision that names
                // none is refused before its commit
                // ([`super::write::NotWritten::NoBranch`]).
                _ => continue,
            };
            let mut binds = vec![
                text(&self.decided.repository.0),
                text(&host.0),
                text(matter),
                text(&detail),
            ];
            let sql = match stands {
                true => {
                    binds.extend([
                        SqlValue::Integer(self.n),
                        text(&self.decided.id.0),
                        text(&self.decided.at.0),
                        text(&json!(change).to_string()),
                    ]);
                    r#"insert or replace into "computer_facts"
                       ("repository", "host", "matter", "detail", "n", "event", "at", "body")
                       values (?, ?, ?, ?, ?, ?, ?, ?)"#
                }
                false => {
                    r#"delete from "computer_facts"
                       where "repository" = ? and "host" = ? and "matter" = ?
                       and "detail" = ?"#
                }
            };
            self.statements.push(SqlStatement::new(sql, binds));
        }
    }
}

/// The statements that write `changes`, made by the event at `n` of the
/// store's order, to the state of the branch of `key`: its repository, its
/// owner and its name.
pub(crate) fn log_and_documents(
    changes: Changes,
    key: &[SqlValue; 3],
    n: i64,
    statements: &mut Vec<SqlStatement>,
) -> Result<(), String> {
    let mut push = |sql: &str, binds: Vec<SqlValue>| {
        let binds: Vec<SqlValue> = key.iter().cloned().chain(binds).collect();
        statements.push(SqlStatement::new(sql, binds));
    };
    let finished = format!("{FINISHED}/");
    for (name, body) in changes.put {
        let body = String::from_utf8(body).map_err(|e| format!("{name} is no text: {e}"))?;
        push(
            r#"insert into "queue_documents"
               ("repository", "owner", "branch", "name", "finished", "body")
               values (?, ?, ?, ?, ?, ?)
               on conflict ("repository", "owner", "branch", "name")
               do update set "body" = excluded."body""#,
            vec![
                text(&name),
                SqlValue::Integer(i64::from(name.starts_with(&finished))),
                text(&body),
            ],
        );
    }
    for name in changes.remove {
        push(
            r#"delete from "queue_documents"
               where "repository" = ? and "owner" = ? and "branch" = ? and "name" = ?"#,
            vec![text(&name)],
        );
    }
    for (name, lines) in changes.append {
        let lines = String::from_utf8(lines).map_err(|e| format!("{name} is no text: {e}"))?;
        let lines = lines.lines().filter(|line| !line.trim().is_empty());
        for (place, line) in (0_i64..).zip(lines) {
            push(
                r#"insert into "queue_log"
                   ("repository", "owner", "branch", "name", "at_event", "n", "line")
                   values (?, ?, ?, ?, ?, ?, ?)"#,
                vec![
                    text(&name),
                    SqlValue::Integer(n),
                    SqlValue::Integer(place),
                    text(line),
                ],
            );
        }
    }
    Ok(())
}
