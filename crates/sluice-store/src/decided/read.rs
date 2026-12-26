//! What the core reads of the tables: the state of a branch as its
//! [`Snapshot`], what became of a decision, the last event of each thing
//! that a decision names, the acts with no end, the results of checks, the
//! count of numbers and the facts of computers.
//!
//! A decision reads the live records ([`snapshot`]). A status reads what
//! lives and the last lines of the log ([`recent`]), so what it reads does
//! not grow with what is finished. Only an ask for history reads the
//! documents of the finished submissions ([`finished`]).

use std::collections::{BTreeMap, BTreeSet};

use livestore_schema::SqlValue;
use serde_json::{Map, Value};
use sluice_core::records::{FINISHED_INDEX, LOG_FILE};
use sluice_events::v8;
use sluice_seams::{ResultAsk, SignedRun, Snapshot};
use weir_resident::queues::Tables;

use super::guard::{BranchKey, Changed, Thing};

/// A row of the tables, by its columns.
pub type Row = Map<String, Value>;

/// What gives the rows of the tables: an open store's, or those that a
/// materializer reads.
pub trait Rows {
    /// The rows that `sql` reads with `binds`, or why it does not read.
    fn rows(&self, sql: &str, binds: &[SqlValue]) -> Result<Vec<Row>, String>;
}

impl Rows for Tables {
    fn rows(&self, sql: &str, binds: &[SqlValue]) -> Result<Vec<Row>, String> {
        Tables::rows(self, sql, binds)
    }
}

pub(crate) fn text(text: &str) -> SqlValue {
    SqlValue::Text(text.into())
}

/// The first three columns of a branch's rows.
fn key(branch: &BranchKey) -> Vec<SqlValue> {
    vec![
        text(&branch.repository),
        text(branch.owner.as_deref().unwrap_or_default()),
        text(&branch.branch),
    ]
}

/// The column `name` of `row`, which holds a text.
fn string(row: &Row, name: &str) -> Result<String, String> {
    let value = row.get(name).and_then(Value::as_str);
    let value = value.ok_or_else(|| format!("a row's `{name}` is no text"))?;
    Ok(value.into())
}

fn string_or_none(row: &Row, name: &str) -> Option<String> {
    row.get(name).and_then(Value::as_str).map(Into::into)
}

fn integer(row: &Row, name: &str) -> Result<i64, String> {
    let value = row.get(name).and_then(Value::as_i64);
    value.ok_or_else(|| format!("a row's `{name}` is no number"))
}

/// The change that a row holds as its event said it.
fn change(row: &Row, name: &str) -> Result<v8::Change, String> {
    serde_json::from_str(&string(row, name)?).map_err(|e| format!("a row's `{name}`: {e}"))
}

/// Each branch of `repository` that a decision stands on, one that is gone
/// among them.
pub fn branches(rows: &impl Rows, repository: &str) -> Result<Vec<BranchKey>, String> {
    let found = rows.rows(
        r#"select distinct "owner", "branch" from "queue_documents"
           where "repository" = ? and "finished" = 0 order by "owner", "branch""#,
        &[text(repository)],
    )?;
    let branch = |row: &Row| -> Result<BranchKey, String> {
        Ok(BranchKey {
            repository: repository.into(),
            owner: Some(string(row, "owner")?).filter(|owner| !owner.is_empty()),
            branch: string(row, "branch")?,
        })
    };
    found.iter().map(branch).collect()
}

/// Each repository that the store holds a branch of.
pub fn repositories(rows: &impl Rows) -> Result<Vec<String>, String> {
    let found = rows.rows(
        r#"select distinct "repository" from "queue_documents" order by "repository""#,
        &[],
    )?;
    found.iter().map(|row| string(row, "repository")).collect()
}

/// How many decisions of `branch` were applied, the version of its state.
pub fn version(rows: &impl Rows, branch: &BranchKey) -> Result<u64, String> {
    let found = rows.rows(
        r#"select count(*) as "applied" from "decisions"
           where "repository" = ? and "owner" = ? and "branch" = ? and "applied" = 1"#,
        &key(branch),
    )?;
    let applied = found.first().map_or(Ok(0), |row| integer(row, "applied"))?;
    Ok(applied.unsigned_abs())
}

/// The live documents of `branch`, with neither the log nor the index of
/// the finished submissions.
pub(crate) fn live_files(
    rows: &impl Rows,
    branch: &BranchKey,
) -> Result<BTreeMap<String, Vec<u8>>, String> {
    documents(rows, branch, 0)
}

fn documents(
    rows: &impl Rows,
    branch: &BranchKey,
    finished: i64,
) -> Result<BTreeMap<String, Vec<u8>>, String> {
    let mut binds = key(branch);
    binds.push(SqlValue::Integer(finished));
    let found = rows.rows(
        r#"select "name", "body" from "queue_documents"
           where "repository" = ? and "owner" = ? and "branch" = ? and "finished" = ?"#,
        &binds,
    )?;
    let mut files = BTreeMap::new();
    for row in &found {
        files.insert(string(row, "name")?, string(row, "body")?.into_bytes());
    }
    Ok(files)
}

/// The last `most` lines of `name` of `branch`, or all of them, the oldest
/// first, as the bytes of their file. None where there is no line.
fn lines(
    rows: &impl Rows,
    branch: &BranchKey,
    name: &str,
    most: Option<usize>,
) -> Result<Option<Vec<u8>>, String> {
    let mut binds = key(branch);
    binds.push(text(name));
    // SQLite reads a limit below 0 as none.
    let most = most.map_or(-1, |most| i64::try_from(most).unwrap_or(i64::MAX));
    binds.push(SqlValue::Integer(most));
    let found = rows.rows(
        r#"select "line" from "queue_log"
           where "repository" = ? and "owner" = ? and "branch" = ? and "name" = ?
           order by "at_event" desc, "n" desc limit ?"#,
        &binds,
    )?;
    let mut bytes = Vec::new();
    for row in found.iter().rev() {
        bytes.extend(string(row, "line")?.into_bytes());
        bytes.push(b'\n');
    }
    Ok((!bytes.is_empty()).then_some(bytes))
}

/// The live records of `branch`, whole, as the core decides on them: its
/// live documents, its log and the index of its finished submissions.
pub fn snapshot(rows: &impl Rows, branch: &BranchKey) -> Result<Snapshot, String> {
    let mut snapshot = Snapshot {
        version: version(rows, branch)?,
        files: live_files(rows, branch)?,
    };
    for name in [LOG_FILE, FINISHED_INDEX] {
        if let Some(bytes) = lines(rows, branch, name, None)? {
            snapshot.files.insert(name.into(), bytes);
        }
    }
    Ok(snapshot)
}

/// What a status shows of `branch`: its live documents and the last `most`
/// lines of its log.
pub fn recent(rows: &impl Rows, branch: &BranchKey, most: usize) -> Result<Snapshot, String> {
    let mut snapshot = Snapshot {
        version: version(rows, branch)?,
        files: live_files(rows, branch)?,
    };
    if let Some(bytes) = lines(rows, branch, LOG_FILE, Some(most))? {
        snapshot.files.insert(LOG_FILE.into(), bytes);
    }
    Ok(snapshot)
}

/// [`recent`], with the index of the finished submissions: one short line
/// for each.
pub(crate) fn held(rows: &impl Rows, branch: &BranchKey, most: usize) -> Result<Snapshot, String> {
    let mut snapshot = recent(rows, branch, most)?;
    if let Some(bytes) = lines(rows, branch, FINISHED_INDEX, None)? {
        snapshot.files.insert(FINISHED_INDEX.into(), bytes);
    }
    Ok(snapshot)
}

/// The document of each finished submission of `branch`, by its whole name.
pub fn finished(rows: &impl Rows, branch: &BranchKey) -> Result<BTreeMap<String, Vec<u8>>, String> {
    documents(rows, branch, 1)
}

/// The document `name` of `branch`, live or finished, by its whole name.
pub fn document(
    rows: &impl Rows,
    branch: &BranchKey,
    name: &str,
) -> Result<Option<Vec<u8>>, String> {
    let mut binds = key(branch);
    binds.push(text(name));
    let found = rows.rows(
        r#"select "body" from "queue_documents"
           where "repository" = ? and "owner" = ? and "branch" = ? and "name" = ?"#,
        &binds,
    )?;
    let body = found.first().map(|row| string(row, "body")).transpose()?;
    Ok(body.map(String::into_bytes))
}

/// What became of a decision.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Became {
    pub id: String,
    /// Its place in the store's order, which can still change while the
    /// store has not ordered it.
    pub n: i64,
    pub computer: String,
    pub at: String,
    /// Each thing that had changed, for a decision that was passed over.
    /// Empty for one that was applied, and for one that the reader passed
    /// over.
    pub why: Vec<Changed>,
    applied: bool,
}

impl Became {
    pub fn applied(&self) -> bool {
        self.applied
    }

    fn of(row: &Row) -> Result<Became, String> {
        let why = string_or_none(row, "why");
        let why = why.map(|why| serde_json::from_str(&why).map_err(|e| format!("a why: {e}")));
        Ok(Became {
            id: string(row, "id")?,
            n: integer(row, "n")?,
            computer: string(row, "computer")?,
            at: string(row, "at")?,
            why: why.transpose()?.unwrap_or_default(),
            applied: integer(row, "applied")? == 1,
        })
    }
}

/// What became of the decision `id`, or none where the store holds none.
pub fn became(rows: &impl Rows, id: &str) -> Result<Option<Became>, String> {
    let found = rows.rows(
        r#"select "id", "n", "computer", "at", "applied", "why" from "decisions" where "id" = ?"#,
        &[text(id)],
    )?;
    found.first().map(Became::of).transpose()
}

/// Whether every decision of `ids` was applied.
pub fn applied<'a>(
    rows: &impl Rows,
    ids: impl IntoIterator<Item = &'a str>,
) -> Result<bool, String> {
    for id in ids {
        if !became(rows, id)?.is_some_and(|became| became.applied()) {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Each decision of `branch` that was passed over, in the store's order.
pub fn passed_over(rows: &impl Rows, branch: &BranchKey) -> Result<Vec<Became>, String> {
    let found = rows.rows(
        r#"select "id", "n", "computer", "at", "applied", "why" from "decisions"
           where "repository" = ? and "owner" = ? and "branch" = ? and "applied" = 0
           order by "n""#,
        &key(branch),
    )?;
    found.iter().map(Became::of).collect()
}

/// The last decisions of `branch` that were passed over, by their ids: as
/// many as one turn can still have to decide again.
pub(crate) fn last_passed_over(
    rows: &impl Rows,
    branch: &BranchKey,
) -> Result<Vec<String>, String> {
    let found = rows.rows(
        r#"select "id" from "decisions"
           where "repository" = ? and "owner" = ? and "branch" = ? and "applied" = 0
           order by "n" desc limit 200"#,
        &key(branch),
    )?;
    found.iter().map(|row| string(row, "id")).collect()
}

/// The `read` of a decision of `branch` that rests on `things`: each with
/// its last event, or null where it has none.
pub fn reads(
    rows: &impl Rows,
    branch: &BranchKey,
    things: &[Thing],
) -> Result<Vec<v8::Read>, String> {
    let read = |thing: &Thing| -> Result<v8::Read, String> {
        let key = thing.key_in(branch);
        let found = rows.rows(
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
        let event = found.first().map(|row| string(row, "event")).transpose()?;
        Ok(thing.read(event))
    };
    things.iter().map(read).collect()
}

/// The last number that a submission to `branch` has, none before the first.
/// The branches of a repository that have a remote share one count, and those
/// with none count apart for their owner.
pub fn last_number(rows: &impl Rows, branch: &BranchKey) -> Result<Option<i64>, String> {
    let found = rows.rows(
        r#"select "last" from "numbers" where "repository" = ? and "owner" = ?"#,
        &[
            text(&branch.repository),
            text(branch.owner.as_deref().unwrap_or_default()),
        ],
    )?;
    found.first().map(|row| integer(row, "last")).transpose()
}

/// An act that began and has no recorded end.
#[derive(Clone, Debug)]
pub struct OpenAct {
    pub act: String,
    /// The computer that began it, and when.
    pub computer: String,
    pub at: String,
    /// Its `ActStarted`.
    pub started: v8::Change,
}

/// Each act of `branch` that began and has no recorded end, the oldest
/// first, which is looked at before it is tried again
/// (`an-act-with-no-recorded-end-is-looked-at-before-it-is-repeated@a7a4a351f5bc`).
pub fn open_acts(rows: &impl Rows, branch: &BranchKey) -> Result<Vec<OpenAct>, String> {
    let found = rows.rows(
        r#"select "act", "computer", "at", "body" from "open_acts"
           where "repository" = ? and "owner" = ? and "branch" = ? order by "n", "act""#,
        &key(branch),
    )?;
    let act = |row: &Row| -> Result<OpenAct, String> {
        Ok(OpenAct {
            act: string(row, "act")?,
            computer: string(row, "computer")?,
            at: string(row, "at")?,
            started: change(row, "body")?,
        })
    };
    found.iter().map(act).collect()
}

/// A result of a check, as the line that a gate reads, and by what its
/// signature is found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckResult {
    /// The decision that recorded it, and the branch that it is of.
    pub event: String,
    pub branch: BranchKey,
    /// The copy of the store that wrote the decision.
    pub client: String,
    /// The run of the queue that it is of; none for an agent's own run.
    pub run: Option<String>,
    /// The [`sluice_core::records::ResultLine`], as one JSON document.
    pub line: String,
}

/// Each result of a check of `repository`, on every branch, that `ask` names,
/// the oldest first.
pub fn results(
    rows: &impl Rows,
    repository: &str,
    ask: &ResultAsk,
) -> Result<Vec<CheckResult>, String> {
    let mut found = BTreeMap::new();
    let mut find = |matching: &str, binds: &[&str]| -> Result<(), String> {
        let all: Vec<SqlValue> = [repository].iter().chain(binds).map(|b| text(b)).collect();
        let rows = rows.rows(
            &format!(
                r#"select "event", "place", "n", "owner", "branch", "client", "run", "line"
                   from "check_results" where "repository" = ?{matching}"#
            ),
            &all,
        )?;
        for row in &rows {
            let at = (integer(row, "n")?, integer(row, "place")?);
            let result = CheckResult {
                event: string(row, "event")?,
                branch: BranchKey {
                    repository: repository.into(),
                    owner: Some(string(row, "owner")?).filter(|owner| !owner.is_empty()),
                    branch: string(row, "branch")?,
                },
                client: string(row, "client")?,
                run: string_or_none(row, "run"),
                line: string(row, "line")?,
            };
            found.insert((at, result.event.clone()), result);
        }
        Ok(())
    };
    if ask.is_every() {
        find("", &[])?;
    } else {
        for (task, hash) in &ask.keys {
            find(r#" and "key" = ? and "check" = ?"#, &[hash, task])?;
        }
        for combination in &ask.combinations {
            find(r#" and "revision" = ?"#, &[combination.as_str()])?;
        }
        for task in &ask.tasks {
            find(r#" and "check" = ?"#, &[task])?;
        }
    }
    Ok(found.into_values().collect())
}

/// The signed results that bear out `results`: those of each one's run, or
/// of the decision that says it, each once and in the store's order.
pub fn signed(rows: &impl Rows, results: &[CheckResult]) -> Result<Vec<SignedRun>, String> {
    let mut of = BTreeSet::new();
    for result in results {
        let (matching, by) = match &result.run {
            Some(run) => (r#""run" = ?"#, run),
            None => (r#""run" is null and "event" = ?"#, &result.event),
        };
        of.insert((result.branch.clone(), matching, by.clone()));
    }
    let mut found = BTreeMap::new();
    for (branch, matching, by) in of {
        let mut binds = key(&branch);
        binds.push(text(&by));
        let rows = rows.rows(
            &format!(
                r#"select "event", "place", "n", "body" from "signed_results"
                   where "repository" = ? and "owner" = ? and "branch" = ? and {matching}"#
            ),
            &binds,
        )?;
        for row in &rows {
            let at = (integer(row, "n")?, integer(row, "place")?);
            let body = string(row, "body")?;
            let run: SignedRun =
                serde_json::from_str(&body).map_err(|e| format!("a row's `body`: {e}"))?;
            found.insert((at, string(row, "event")?), run);
        }
    }
    Ok(found.into_values().collect())
}

/// What a run printed, by its file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Output {
    pub run: String,
    pub digest: String,
}

/// The output of each run of `branch` that `host` keeps, the newest first.
pub fn outputs(rows: &impl Rows, branch: &BranchKey, host: &str) -> Result<Vec<Output>, String> {
    let mut binds = key(branch);
    binds.push(text(host));
    let found = rows.rows(
        r#"select "run", "digest" from "outputs"
           where "repository" = ? and "owner" = ? and "branch" = ? and "host" = ?
           order by "n" desc, "run" desc"#,
        &binds,
    )?;
    let output = |row: &Row| -> Result<Output, String> {
        Ok(Output {
            run: string(row, "run")?,
            digest: string(row, "digest")?,
        })
    };
    found.iter().map(output).collect()
}

/// Each submitter that the store of the host keeps for a branch of the name
/// `branch`, in whichever clone it was submitted from.
pub fn submitters(rows: &impl Rows, branch: &str) -> Result<Vec<v8::SubmitterKept>, String> {
    let found = rows.rows(
        r#"select "body" from "submitters" where "branch" = ? order by "submission""#,
        &[text(branch)],
    )?;
    let kept = |row: &Row| {
        let body = string(row, "body")?;
        serde_json::from_str(&body).map_err(|e| format!("a row's `body`: {e}"))
    };
    found.iter().map(kept).collect()
}

/// A fact of a computer that stands.
#[derive(Clone, Debug)]
pub struct ComputerFact {
    pub host: String,
    /// The decision that says it.
    pub event: String,
    pub at: String,
    /// The change that says it.
    pub said: v8::Change,
}

/// Each fact of the computers of `repository` that stands and is of no
/// branch, each one's last sign of life among them.
pub fn computer_facts(rows: &impl Rows, repository: &str) -> Result<Vec<ComputerFact>, String> {
    let found = rows.rows(
        r#"select "host", "event", "at", "body" from "computer_facts"
           where "repository" = ? order by "host", "matter", "detail""#,
        &[text(repository)],
    )?;
    let fact = |row: &Row| -> Result<ComputerFact, String> {
        Ok(ComputerFact {
            host: string(row, "host")?,
            event: string(row, "event")?,
            at: string(row, "at")?,
            said: change(row, "body")?,
        })
    };
    found.iter().map(fact).collect()
}
