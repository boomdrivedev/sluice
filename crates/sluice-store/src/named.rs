//! The events of a branch, each named for the one thing that happened
//! (`each-thing-that-happens-on-a-branch-is-one-event@3c31686ac9bd`), and
//! what the tables hold of them. The core's one reader says which of them
//! count and what they change; what does not count changes nothing.
//!
//! LiveStore keeps one materializer for each event, the last that is given,
//! so what another table keeps of one of these events is written from here.

use std::sync::Arc;

use livestore_schema::{
    Column, MaterializeContext, MaterializeError, SchemaBuilder, SqlStatement, SqlValue, Table,
};
use serde_json::json;
use sluice_core::line::Line;
use sluice_core::machine::log::{read, results};
use sluice_core::machine::Files;
use sluice_events::{v8, Event};
use sluice_seams::Snapshot;

use crate::decided::materialize::{log_and_documents, or_null, Before};
use crate::decided::read::{live_files, text, Rows};
use crate::decided::BranchKey;

/// The number of each submission, by its id: one count for the branches of a
/// repository that have a remote, and one for each copy's own branches. The
/// store's order gives the numbers, so two hosts never give the same one.
pub static SUBMISSION_NUMBERS: std::sync::LazyLock<Table> = std::sync::LazyLock::new(|| {
    Table::new("submission_numbers")
        .column(Column::text("repository").primary_key())
        .column(Column::text("owner").primary_key())
        .column(Column::text("submission").primary_key())
        .column(Column::integer("number"))
        .index("submissions_by_number", &["repository", "owner", "number"])
});

/// Whose an event is.
struct Of<'a> {
    id: &'a str,
    at: &'a str,
    host: &'a str,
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

/// `builder` with the materializer of each event of a branch's queue, which
/// reads the files that an event names from `files`.
pub fn named(builder: SchemaBuilder, files: impl Files + Send + Sync + 'static) -> SchemaBuilder {
    let files = Arc::new(files);
    let mut builder = builder.table(SUBMISSION_NUMBERS.clone());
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
        r#"select 1 as "seen" from "decisions" where "id" = ?"#,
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
        SqlValue::Null,
    ];
    out.push(
        r#"insert into "decisions"
           ("repository", "owner", "branch", "id", "n", "computer", "at", "applied", "why")
           values (?, ?, ?, ?, ?, ?, ?, ?, ?)"#,
        entry,
    );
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
        // The reader uses neither the log nor the index of the finished
        // submissions, so what one event reads does not grow with them.
        let snapshot = Snapshot {
            version: 0,
            files: live_files(before, &self.of.branch)?,
        };
        let branch = &self.of.branch.branch;
        let mut line = Line::load(branch, snapshot).map_err(|e| format!("{e:#}"))?;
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

    /// The last number that a submission has here.
    fn last_number(&self, before: &Before) -> Result<Option<i64>, String> {
        crate::decided::read::last_number(before, &self.of.branch)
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

/// The number of the submission `id` of the repository of `branch`; none for
/// one that no event brought.
pub fn number_of(rows: &impl Rows, branch: &BranchKey, id: &str) -> Result<Option<i64>, String> {
    let owner = branch.owner.as_deref().unwrap_or_default();
    let found = rows.rows(
        r#"select "number" from "submission_numbers"
           where "repository" = ? and "owner" = ? and "submission" = ?"#,
        &[text(&branch.repository), text(owner), text(id)],
    )?;
    Ok(found.first().and_then(|row| row["number"].as_i64()))
}

/// The id of the submission `number` of the repository of `branch`.
pub fn id_of(rows: &impl Rows, branch: &BranchKey, number: u64) -> Result<Option<String>, String> {
    let owner = branch.owner.as_deref().unwrap_or_default();
    let number = i64::try_from(number).unwrap_or(i64::MAX);
    let found = rows.rows(
        r#"select "submission" from "submission_numbers"
           where "repository" = ? and "owner" = ? and "number" = ?"#,
        &[
            text(&branch.repository),
            text(owner),
            SqlValue::Integer(number),
        ],
    )?;
    let id = found.first().and_then(|row| row["submission"].as_str());
    Ok(id.map(Into::into))
}
