//! The events of a branch, each named for the one thing that happened
//! (`each-thing-that-happens-on-a-branch-is-one-event@3c31686ac9bd`), and
//! what the tables hold of them. The core's one reader says which of them
//! count and what they change; what does not count changes nothing.
//!
//! LiveStore keeps one materializer for each event, the last that is given,
//! so what another table keeps of one of these events is written from here.

use std::collections::BTreeSet;
use std::sync::Arc;

use livestore_schema::{
    MaterializeContext, MaterializeError, SchemaBuilder, SqlStatement, SqlValue,
    UnknownEventHandling,
};
use serde_json::json;
use sluice_core::deliveries::StoreKey;
use sluice_core::line::Line;
use sluice_core::machine::log::{read, results};
pub use sluice_core::machine::BranchKey;
use sluice_core::machine::Files;
use sluice_events::{v4, v6, v7, v8, Event};
use sluice_seams::{Changes, Snapshot, FINISHED};
use weir_resident::queues::Confirm;

use crate::branch_tables::{
    BRANCH_EVENTS, BRANCH_VERSIONS, CHECK_RESULTS, LAUNCHES, LEASES, NUMBERS, OUTCOMES, OUTPUTS,
    QUEUE_DOCUMENTS, QUEUE_LOG, SIGNED_RESULTS, SUBMISSION_NUMBERS,
};
use crate::read::{
    finished_line, last_number, launches, leases, live_files, number_of, text, Row, Rows,
};
use crate::tables::passes_counted;

/// Whose an event is.
struct Of<'a> {
    id: &'a str,
    at: &'a str,
    host: &'a str,
    cause: Option<&'a str>,
    branch: BranchKey,
}

impl Of<'_> {
    fn key(&self) -> [SqlValue; 3] {
        [
            text(&self.branch.repository),
            text(self.branch.owner.as_deref().unwrap_or_default()),
            text(&self.branch.branch),
        ]
    }
}

/// Calls `$with` with every event of a branch's queue.
macro_rules! events_of_a_branch {
    ($with:ident) => {
        $with!(
            AgentRunFinished,
            BranchArchived,
            BranchCreated,
            BranchDeleted,
            BranchGatesChanged,
            BranchMoved,
            BranchProblemFixed,
            BranchProblemFound,
            CheckRequestDelayed,
            CheckRequested,
            CheckResultsRecorded,
            ChecksSkipped,
            CombinationDiscarded,
            CombinationFailed,
            CombinationFormed,
            ExternalCallFinished,
            ExternalCallStarted,
            LandingCancelled,
            LandingCompleted,
            LandingMissing,
            LandingPushRejected,
            LandingStarted,
            LeadAcquired,
            MergeConflictFound,
            MissingLandingAcceptRequested,
            MissingLandingAccepted,
            MissingLandingRestored,
            ReorderRefused,
            ReorderRequested,
            RequiredChecksRemoved,
            RunClaimed,
            RunDeclined,
            RunFinished,
            RunLost,
            RunPlanned,
            RunResultSigned,
            RunStarted,
            SettingsErrorFound,
            SubmissionAlreadyLanded,
            SubmissionNumberingStarted,
            SubmissionRejected,
            SubmissionReordered,
            SubmissionWithdrawn,
            WithdrawalRequested,
            WorkSubmitted
        )
    };
}

/// Whose `event`, which the copy `client` wrote, is; none for one of no
/// branch's queue.
fn of<'a>(event: &'a Event, client: &str) -> Option<Of<'a>> {
    macro_rules! each {
        ($($name:ident),*) => {
            match event {
                $(Event::$name(e) => Some(Of {
                    id: &e.event_id,
                    at: &e.at,
                    host: &e.host,
                    cause: e.cause.as_deref(),
                    branch: BranchKey {
                        repository: e.repository.clone(),
                        owner: (!e.branch_has_remote).then(|| client.into()),
                        branch: e.branch.clone(),
                    },
                }),)*
                _ => None,
            }
        };
    }
    events_of_a_branch!(each)
}

/// The branch that `event`, which the copy `client` wrote, is of, and its id.
pub fn branch_of(event: &Event, client: &str) -> Option<(BranchKey, String)> {
    let of = of(event, client)?;
    Some((of.branch, of.id.into()))
}

/// The host that wrote `event` of a branch's queue, by its name.
pub(crate) fn written_by(event: &Event) -> Option<&str> {
    Some(of(event, "")?.host)
}

/// When `event` of a branch's queue was written.
pub(crate) fn written_at(event: &Event) -> Option<&str> {
    Some(of(event, "")?.at)
}

/// `event` is of the branch `on`, by the name that its store has the
/// repository under.
pub(crate) fn place(event: &mut Event, on: &BranchKey) {
    macro_rules! each {
        ($($name:ident),*) => {
            match event {
                $(Event::$name(e) => {
                    e.repository.clone_from(&on.repository);
                    e.branch_has_remote = on.owner.is_none();
                })*
                _ => {}
            }
        };
    }
    events_of_a_branch!(each);
}

/// When an event of `branch` stands: at its commit for a branch with no
/// remote, which one host alone writes, and once the store's order has it for
/// every other.
pub fn stands(branch: &BranchKey) -> Confirm {
    match branch.owner {
        Some(_) => Confirm::OnCommit,
        None => Confirm::OnSync,
    }
}

/// `builder` with the tables of the branches and the materializer of each
/// event of a branch's queue, which reads the files that an event names from
/// `files`. The store stops at an event that this sluice does not know, and
/// applies nothing after it
/// (`each-event-is-critical-unless-its-schema-marks-it-skippable@1784b1d74f9f`).
/// LiveStore then stops at a known event with no materializer too, so the
/// events of versions 6 and 7 that write no row have one that writes nothing.
pub fn branches(
    builder: SchemaBuilder,
    files: impl Files + Send + Sync + 'static,
) -> SchemaBuilder {
    let files = Arc::new(files);
    let mut builder = builder
        .table(BRANCH_EVENTS.clone())
        .table(BRANCH_VERSIONS.clone())
        .table(QUEUE_DOCUMENTS.clone())
        .table(OUTCOMES.clone())
        .table(LEASES.clone())
        .table(LAUNCHES.clone())
        .table(QUEUE_LOG.clone())
        .table(NUMBERS.clone())
        .table(SUBMISSION_NUMBERS.clone())
        .table(CHECK_RESULTS.clone())
        .table(SIGNED_RESULTS.clone())
        .table(OUTPUTS.clone())
        .materialize::<v4::Handover, _>(|e, context| Ok(handed(&e.key, context)))
        .materialize::<v4::Confirmation, _>(|e, context| Ok(handed(&e.key, context)))
        .materialize::<v6::HostAlive, _>(|_, _| Ok(()))
        .materialize::<v6::RecordsWritten, _>(|_, _| Ok(()))
        .materialize::<v6::RunsSigned, _>(|_, _| Ok(()))
        .materialize::<v7::GatesRecorded, _>(|_, _| Ok(()))
        .unknown_event_handling(UnknownEventHandling::Fail);
    macro_rules! each {
        ($($name:ident),*) => {
            $({
                let files = files.clone();
                builder = builder.materialize::<v8::$name, _>(move |event, context| {
                    materialize(&Event::$name(event), context, &*files)
                        .map_err(MaterializeError::Other)
                });
            })*
        };
    }
    events_of_a_branch!(each);
    builder
}

fn materialize(
    event: &Event,
    context: &MaterializeContext<'_>,
    files: &dyn Files,
) -> Result<Vec<SqlStatement>, String> {
    let before = Before(context);
    let client = &context.event.client_id;
    let of = of(event, client).ok_or("an event of no branch")?;
    // An event that was seen before changes nothing.
    let seen = before.rows(
        r#"select 1 as "seen" from "branch_events" where "id" = ?"#,
        &[text(of.id)],
    )?;
    if !seen.is_empty() {
        return Ok(Vec::new());
    }
    let mut out = Out {
        of,
        client,
        n: context.event.seq_num.global,
        statements: Vec::new(),
    };
    let stands = out.event(event, &before, files)?;
    let entry = [
        text(out.of.id),
        SqlValue::Integer(out.n),
        text(out.of.host),
        text(out.of.at),
        SqlValue::Integer(i64::from(stands)),
        or_null(out.of.cause),
        text(&context.event.name),
        text(&context.event.args.to_string()),
    ];
    out.push(
        r#"insert into "branch_events"
           ("repository", "owner", "branch", "id", "n", "host", "at", "applied", "cause",
            "name", "body")
           values (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)"#,
        entry,
    );
    if stands {
        out.push(
            r#"insert into "branch_versions" ("repository", "owner", "branch", "applied")
               values (?, ?, ?, 1)
               on conflict ("repository", "owner", "branch")
               do update set "applied" = "applied" + 1"#,
            [],
        );
    }
    Ok(out.statements)
}

/// The rows that an event writes, in their order.
struct Out<'a> {
    of: Of<'a>,
    /// The copy of the store that wrote it.
    client: &'a str,
    n: i64,
    statements: Vec<SqlStatement>,
}

impl Out<'_> {
    /// `sql`, whose first three binds are the event's repository, owner and
    /// branch, and whose others are `binds`.
    fn push(&mut self, sql: &str, binds: impl IntoIterator<Item = SqlValue>) {
        let binds: Vec<SqlValue> = self.of.key().into_iter().chain(binds).collect();
        self.statements.push(SqlStatement::new(sql, binds));
    }

    /// What `event` changes, and whether it counts.
    fn event(&mut self, event: &Event, before: &Before, files: &dyn Files) -> Result<bool, String> {
        match event {
            // They are of no queue: each stands by itself.
            Event::AgentRunFinished(e) => {
                self.results(&e.run_id, results::of_agent(e, files));
                return Ok(true);
            }
            Event::RunResultSigned(e) if e.claim_event_id.is_none() => {
                self.signed(e);
                return Ok(true);
            }
            Event::BranchGatesChanged(_) => return Ok(true),
            Event::SubmissionNumberingStarted(e) => {
                let first = e.first_submission_number;
                return Ok(match self.last_number(before)? {
                    Some(_) => false,
                    None => {
                        self.last_number_is(first - 1);
                        true
                    }
                });
            }
            _ => {}
        }
        // What one event reads does not grow with what is finished: of that
        // it reads by their keys the rows that it needs.
        let snapshot = Snapshot {
            version: 0,
            files: live_files(before, &self.of.branch)?,
        };
        let branch = &self.of.branch.branch;
        let mut line = Line::load(branch, snapshot).map_err(|e| format!("{e:#}"))?;
        self.needs(event, before, &mut line)?;
        let next = self.last_number(before)?.unwrap_or(0) + 1;
        let new = match event {
            Event::WorkSubmitted(e) => {
                let known = number_of(before, &self.of.branch, &e.submission_id)?;
                known.is_none().then_some(&e.submission_id)
            }
            _ => None,
        };
        // The numbers that the reader asks for are read before it reads, so
        // that a failure to read them is no answer.
        let failed = std::cell::RefCell::new(None);
        let known = |id: &str| {
            let found = number_of(before, &self.of.branch, id);
            let found = found.map_err(|why| *failed.borrow_mut() = Some(why));
            u64::try_from(found.ok()??).ok()
        };
        let ends = match event {
            Event::RunFinished(e) => results::of_run(&line, e, files),
            _ => None,
        };
        // What the whole end says of the quarantined tests, its earlier parts
        // too, which the reader forgets. No gate reads the list for a check
        // that was asked for.
        let of_a_combination = |id: &str| {
            let planned = line.doc.named.runs.get(id);
            planned.is_some_and(|run| line.candidate(&run.combination).is_some())
        };
        let on_the_list = match event {
            Event::RunFinished(e) if of_a_combination(&e.run_id) => {
                let results = results::all_of(&line, e);
                let whole = usize::try_from(e.check_result_count) == Ok(results.len());
                passes_counted(&self.of.branch, (&e.run_id, &e.event_id), &results, whole)
            }
            _ => Vec::new(),
        };
        let place = read::Place {
            client: self.client,
            number: &known,
            next: next.unsigned_abs(),
            files,
        };
        let counts = read::read(&mut line, event, place);
        if let Some(why) = failed.into_inner() {
            return Err(why);
        }
        if let Some(id) = new {
            let [repository, owner, _] = self.of.key();
            self.statements.push(SqlStatement::new(
                r#"insert into "submission_numbers"
                   ("repository", "owner", "submission", "number") values (?, ?, ?, ?)"#,
                vec![repository, owner, text(id), SqlValue::Integer(next)],
            ));
            self.last_number_is(next);
        }
        if !counts {
            return Ok(false);
        }
        self.statements.extend(on_the_list);
        self.apart(event, &mut line);
        let key = self.of.key();
        log_and_documents(line.changes(), &key, self.n, &mut self.statements)?;
        match event {
            Event::RunResultSigned(e) => self.signed(e),
            Event::RunFinished(e) => {
                if let Some(run) = ends {
                    let name = run.name.clone();
                    self.results(&e.run_id, run);
                    let printed = e.output_sha256.as_ref().zip(e.file_host.as_ref());
                    if let Some((name, (digest, host))) = name.zip(printed) {
                        self.printed(&name, digest, host);
                    }
                }
            }
            _ => {}
        }
        Ok(true)
    }

    /// Puts into `line` what the reader reads `event` against and what no live
    /// document holds: how each submission ended that waiting work lands
    /// after, and for work that comes the leases and the launches before it.
    fn needs(&self, event: &Event, before: &Before, line: &mut Line) -> Result<(), String> {
        let branch = &self.of.branch;
        let after = match event {
            Event::WorkSubmitted(e) => e.land_after_submission_ids.as_slice(),
            Event::SubmissionReordered(e) => e.land_after_submission_ids.as_slice(),
            _ => &[],
        };
        let live = line.subs.values().flat_map(|s| &s.after);
        let mut numbers: BTreeSet<u64> = live.copied().collect();
        for id in after {
            numbers.extend(number_of(before, branch, id)?.map(i64::unsigned_abs));
        }
        for number in numbers {
            if !line.subs.contains_key(&number) {
                let ended = finished_line(before, branch, number)?;
                line.finished.extend(ended.map(|ended| (number, ended)));
            }
        }
        if let Event::WorkSubmitted(e) = event {
            let named = &mut line.doc.named;
            if let Some(launch) = &e.launch_id {
                named.leases = leases(before, branch, Some(launch))?;
            }
            named.launches = launches(before, branch, Some(&work_of(e)))?;
        }
        Ok(())
    }

    /// Takes out of the document of `line`, as `event` left it, what has a
    /// table of its own, and writes it there.
    fn apart(&mut self, event: &Event, line: &mut Line) {
        let owed = std::mem::take(&mut line.doc.outbox);
        for (place, item) in (0_i64..).zip(owed) {
            let binds = [
                text(&item.id),
                SqlValue::Integer(self.n),
                SqlValue::Integer(place),
                text(&json!(item).to_string()),
            ];
            self.push(
                r#"insert into "outcomes"
                   ("repository", "owner", "branch", "key", "n", "place", "handed", "body")
                   values (?, ?, ?, ?, ?, ?, 0, ?)
                   on conflict ("repository", "owner", "branch", "key") do nothing"#,
                binds,
            );
        }
        let named = &mut line.doc.named;
        let leases = std::mem::take(&mut named.leases);
        let launches = std::mem::take(&mut named.launches);
        if !matches!(event, Event::WorkSubmitted(_)) {
            return;
        }
        for (launch, highest) in leases {
            let binds = [
                text(&launch),
                number(highest.lease),
                number(highest.submission),
            ];
            self.push(
                r#"insert or replace into "leases"
                   ("repository", "owner", "branch", "launch", "lease", "submission")
                   values (?, ?, ?, ?, ?, ?)"#,
                binds,
            );
        }
        for (work, newest) in launches {
            for newest in newest {
                let binds = [
                    text(&work),
                    text(&newest.drive),
                    text(&newest.launch),
                    number(newest.number),
                    number(newest.submission),
                ];
                self.push(
                    r#"insert or replace into "launches"
                       ("repository", "owner", "branch", "work", "drive", "launch", "number",
                        "submission")
                       values (?, ?, ?, ?, ?, ?, ?, ?)"#,
                    binds,
                );
            }
        }
    }

    /// The last number that a submission has here.
    fn last_number(&self, before: &Before) -> Result<Option<i64>, String> {
        last_number(before, &self.of.branch)
    }

    fn last_number_is(&mut self, last: i64) {
        let [repository, owner, _] = self.of.key();
        self.statements.push(SqlStatement::new(
            r#"insert into "numbers" ("repository", "owner", "last") values (?, ?, ?)
               on conflict ("repository", "owner") do update set "last" = excluded."last""#,
            vec![repository, owner, SqlValue::Integer(last)],
        ));
    }

    fn printed(&mut self, run: &str, digest: &str, host: &str) {
        let binds = [
            text(run),
            SqlValue::Integer(self.n),
            text(digest),
            text(host),
        ];
        self.push(
            r#"insert or replace into "outputs"
               ("repository", "owner", "branch", "run", "n", "digest", "host")
               values (?, ?, ?, ?, ?, ?, ?)"#,
            binds,
        );
    }

    /// The results of the run `id`, by which its signatures are found too.
    fn results(&mut self, id: &str, run: results::OfRun) {
        for (place, line) in (0_i64..).zip(&run.lines) {
            let at = Some(line.combination.0.as_str()).filter(|at| !at.is_empty());
            let binds = [
                text(self.of.id),
                SqlValue::Integer(place),
                SqlValue::Integer(self.n),
                text(self.client),
                text(&line.hash),
                text(&line.task),
                or_null(at),
                text(id),
                text(&json!(line).to_string()),
            ];
            self.push(
                r#"insert into "check_results"
                   ("repository", "owner", "branch", "event", "place", "n", "client", "key",
                    "check", "revision", "run", "line")
                   values (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)"#,
                binds,
            );
        }
    }

    fn signed(&mut self, e: &v8::RunResultSigned) {
        let binds = [
            text(self.of.id),
            SqlValue::Integer(0),
            SqlValue::Integer(self.n),
            text(&e.run_id),
            text(&json!(results::signed_of(e)).to_string()),
        ];
        self.push(
            r#"insert into "signed_results"
               ("repository", "owner", "branch", "event", "place", "n", "run", "body")
               values (?, ?, ?, ?, ?, ?, ?, ?)"#,
            binds,
        );
    }
}

/// The source of the work of `e`, by which the reader names its launches: its
/// branch, or the pull request that it comes from.
fn work_of(e: &v8::WorkSubmitted) -> String {
    let pull = e.pull_request.map(|n| u64::try_from(n).unwrap_or_default());
    pull.map_or_else(|| e.source_branch.clone(), |n| format!("pull/{n}"))
}

fn number(n: u64) -> SqlValue {
    SqlValue::Integer(i64::try_from(n).unwrap_or(i64::MAX))
}

/// The outcome under the delivery's `key` was handed over by the copy of the
/// store that `context` names, so its branch owes it no more. The key spells
/// the repository as that copy's clone does, in any case, and says nothing of
/// whose the branch is: a branch with no remote is that copy's.
fn handed(key: &str, context: &MaterializeContext<'_>) -> Vec<SqlStatement> {
    let update = |key: StoreKey| {
        SqlStatement::new(
            r#"update "outcomes" set "handed" = 1
               where "branch" = ? and "key" = ? and lower("repository") = lower(?)
               and "owner" in ('', ?)"#,
            vec![
                text(&key.branch),
                text(&key.printed()),
                text(&key.repository),
                text(&context.event.client_id),
            ],
        )
    };
    StoreKey::read(key).map(update).into_iter().collect()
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

fn or_null(value: Option<&str>) -> SqlValue {
    value.map_or(SqlValue::Null, text)
}

/// The statements that write `changes`, made by the event at `n` of the
/// store's order, to the state of the branch of `key`: its repository, its
/// owner and its name.
fn log_and_documents(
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

#[cfg(test)]
mod tests;
