//! What the core reads of the tables: the state of a branch as its
//! [`Snapshot`], what became of an event, the acts with no end, the results of
//! checks and the numbers of submissions.
//!
//! A decision reads the live records ([`snapshot`]). A status reads what
//! lives and the last lines of the log ([`recent`]), so what it reads does
//! not grow with what is finished. Only an ask for history reads the
//! documents of the finished submissions ([`finished`]).
//!
//! What the branch's document leaves to tables of their own, its outcomes, its
//! leases and its launches, is put back into it for whoever reads a branch
//! whole.

use std::collections::{BTreeMap, BTreeSet};

use livestore_schema::SqlValue;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use sluice_core::line::Line;
use sluice_core::machine::log::{Highest, Newest};
use sluice_core::records::{
    finished_file, to_document, BranchDoc, FinishedLine, OutboxItem, Submission, BRANCH_FILE,
    FINISHED_INDEX, LOG_FILE,
};
use sluice_events::Event;
use sluice_seams::{OpenAct, ResultAsk, SignedRun, Snapshot};
use weir_resident::queues::Tables;

use crate::branch::BranchKey;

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

fn integer(row: &Row, name: &str) -> Result<i64, String> {
    let value = row.get(name).and_then(Value::as_i64);
    value.ok_or_else(|| format!("a row's `{name}` is no number"))
}

/// Each branch of `repository` that an event counts on, one that is gone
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

/// Whether an event counts on `branch`, gone or not.
pub(crate) fn holds(rows: &impl Rows, branch: &BranchKey) -> Result<bool, String> {
    let found = rows.rows(
        r#"select 1 as "found" from "queue_documents"
           where "repository" = ? and "owner" = ? and "branch" = ? limit 1"#,
        &key(branch),
    )?;
    Ok(!found.is_empty())
}

/// Each repository that the store holds a branch of.
pub fn repositories(rows: &impl Rows) -> Result<Vec<String>, String> {
    let found = rows.rows(
        r#"select distinct "repository" from "queue_documents" order by "repository""#,
        &[],
    )?;
    found.iter().map(|row| string(row, "repository")).collect()
}

/// The version of a branch's state.
pub(crate) const VERSION: &str = r#"select "applied" from "branch_versions"
    where "repository" = ? and "owner" = ? and "branch" = ?"#;

/// The event of a branch that counts and has an id.
pub(crate) const BY_ID: &str = r#"select "id", "n", "name", "body" from "branch_events"
    where "id" = ?
    and "repository" = ? and "owner" = ? and "branch" = ? and "applied" = 1"#;

/// The events of a branch that count and name a cause. The `+` keeps SQLite
/// from the index of the branch's events, which it would walk whole.
pub(crate) const BY_CAUSE: &str = r#"select "id", "n", "name", "body" from "branch_events"
    where "cause" = ?
    and +"repository" = ? and +"owner" = ? and +"branch" = ? and +"applied" = 1"#;

/// How many events of `branch` count, the version of its state.
pub fn version(rows: &impl Rows, branch: &BranchKey) -> Result<u64, String> {
    let found = rows.rows(VERSION, &key(branch))?;
    let applied = found.first().map_or(Ok(0), |row| integer(row, "applied"))?;
    Ok(applied.unsigned_abs())
}

/// The live documents of `branch` as each event reads and writes them: with
/// neither the log nor the index of the finished submissions, and with none
/// of its outcomes, leases and launches.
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

/// Puts the outcomes of `branch` that are still owed back into its document
/// among `files`, and where `launches` is set each lease and each launch.
fn put_back(
    rows: &impl Rows,
    branch: &BranchKey,
    files: &mut BTreeMap<String, Vec<u8>>,
    launches: bool,
) -> Result<(), String> {
    let Some(bytes) = files.get_mut(BRANCH_FILE) else {
        return Ok(());
    };
    let doc = serde_json::from_slice(bytes);
    let mut doc: BranchDoc = doc.map_err(|e| format!("{branch}'s document: {e}"))?;
    doc.outbox = owed(rows, branch)?;
    if launches {
        doc.named.leases = leases(rows, branch, None)?;
        doc.named.launches = self::launches(rows, branch, None)?;
    }
    *bytes = to_document(&doc);
    Ok(())
}

/// The outcomes of `branch` that nobody was handed, the oldest first.
fn owed(rows: &impl Rows, branch: &BranchKey) -> Result<Vec<OutboxItem>, String> {
    let found = rows.rows(
        r#"select "body" from "outcomes"
           where "repository" = ? and "owner" = ? and "branch" = ? and "handed" = 0
           order by "n", "place""#,
        &key(branch),
    )?;
    found.iter().map(body).collect()
}

/// The column `body` of `row`, one JSON document.
fn body<T: DeserializeOwned>(row: &Row) -> Result<T, String> {
    serde_json::from_str(&string(row, "body")?).map_err(|e| format!("a row's `body`: {e}"))
}

/// The columns `with` of the rows of `table` of `branch`, and where `of` names
/// a column and its value, of that value alone.
fn of_branch(
    rows: &impl Rows,
    branch: &BranchKey,
    (table, with): (&str, &str),
    of: Option<(&str, &str)>,
) -> Result<Vec<Row>, String> {
    let mut binds = key(branch);
    binds.extend(of.map(|(_, value)| text(value)));
    let of = of.map_or(String::new(), |(column, _)| {
        format!(r#" and "{column}" = ?"#)
    });
    rows.rows(
        &format!(
            r#"select {with} from "{table}"
               where "repository" = ? and "owner" = ? and "branch" = ?{of}"#
        ),
        &binds,
    )
}

/// The highest lease of `launch`, or of every launch of `branch`.
pub(crate) fn leases(
    rows: &impl Rows,
    branch: &BranchKey,
    launch: Option<&str>,
) -> Result<BTreeMap<String, Highest>, String> {
    let from = ("leases", r#""launch", "lease", "submission""#);
    let found = of_branch(rows, branch, from, launch.map(|id| ("launch", id)))?;
    let highest = |row: &Row| -> Result<_, String> {
        let highest = Highest {
            lease: integer(row, "lease")?.unsigned_abs(),
            submission: integer(row, "submission")?.unsigned_abs(),
        };
        Ok((string(row, "launch")?, highest))
    };
    found.iter().map(highest).collect()
}

/// The newest launch of each drive that work of the source branch `work`, or
/// of every one, came to `branch` from.
pub(crate) fn launches(
    rows: &impl Rows,
    branch: &BranchKey,
    work: Option<&str>,
) -> Result<BTreeMap<String, Vec<Newest>>, String> {
    let with = r#""work", "drive", "launch", "number", "submission""#;
    let of = work.map(|work| ("work", work));
    let mut all: BTreeMap<String, Vec<Newest>> = BTreeMap::new();
    for row in of_branch(rows, branch, ("launches", with), of)? {
        all.entry(string(&row, "work")?).or_default().push(Newest {
            launch: string(&row, "launch")?,
            drive: string(&row, "drive")?,
            number: integer(&row, "number")?.unsigned_abs(),
            submission: integer(&row, "submission")?.unsigned_abs(),
        });
    }
    Ok(all)
}

/// What the index of the finished submissions says of the submission `id` of
/// `branch`, read by its key; none for one that did not finish there. It
/// names no worktree, so that it counts as no attempt of one.
pub(crate) fn finished_line(
    rows: &impl Rows,
    branch: &BranchKey,
    id: u64,
) -> Result<Option<FinishedLine>, String> {
    let Some(bytes) = document(rows, branch, &finished_file(id))? else {
        return Ok(None);
    };
    let s: Submission =
        serde_json::from_slice(&bytes).map_err(|e| format!("the submission {id}: {e}"))?;
    Ok(Some(FinishedLine {
        id,
        state: s.state,
        worktree: String::new(),
        subject: None,
        uid: s.uid,
    }))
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
    put_back(rows, branch, &mut snapshot.files, true)?;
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
    put_back(rows, branch, &mut snapshot.files, false)?;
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

/// Whether each event of `ids` counts; one that the store does not hold does
/// not.
pub fn applied<'a>(
    rows: &impl Rows,
    ids: impl IntoIterator<Item = &'a str>,
) -> Result<bool, String> {
    for id in ids {
        let found = rows.rows(
            r#"select "applied" from "branch_events" where "id" = ?"#,
            &[text(id)],
        )?;
        let Some(row) = found.first() else {
            return Ok(false);
        };
        if integer(row, "applied")? != 1 {
            return Ok(false);
        }
    }
    Ok(true)
}

/// The events of `branch` that count and that are of the request `id`, in the
/// store's order: each that names it, or for a write of what was decided
/// beside the queue the last one, whose id the request has. Two reads by a
/// key, so that a request walks no other event of its branch.
pub(crate) fn answered(
    rows: &impl Rows,
    branch: &BranchKey,
    id: &str,
) -> Result<Vec<Event>, String> {
    let binds: Vec<SqlValue> = [text(id)].into_iter().chain(key(branch)).collect();
    // One can have the id and name it too.
    let mut found = BTreeMap::new();
    for sql in [BY_ID, BY_CAUSE] {
        for row in rows.rows(sql, &binds)? {
            found.insert((integer(&row, "n")?, string(&row, "id")?), row);
        }
    }
    let event = |row: &Row| {
        let body = serde_json::from_str(&string(row, "body")?);
        let body = body.map_err(|e| format!("a row's `body`: {e}"))?;
        Event::read(&string(row, "name")?, body).map_err(|e| format!("an event: {e}"))
    };
    found.values().map(event).collect()
}

/// The last events of `branch` that count for nothing, by their ids: as many
/// as one turn can still have to decide again.
pub fn last_passed_over(rows: &impl Rows, branch: &BranchKey) -> Result<Vec<String>, String> {
    let found = rows.rows(
        r#"select "id" from "branch_events"
           where "repository" = ? and "owner" = ? and "branch" = ? and "applied" = 0
           order by "n" desc limit 200"#,
        &key(branch),
    )?;
    found.iter().map(|row| string(row, "id")).collect()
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

/// The highest number of a submission that an older sluice recorded of any
/// branch of the repository of one of `names`, in any case; 0 where it
/// recorded none.
pub fn highest_recorded(rows: &impl Rows, names: [&str; 2]) -> Result<i64, String> {
    let found = rows.rows(
        r#"select max("submission") as "last" from "submissions" where lower("repository") in (?, ?)"#,
        &names.map(|name| text(&name.to_ascii_lowercase())),
    )?;
    match found.first().and_then(|row| row.get("last")) {
        None | Some(serde_json::Value::Null) => Ok(0),
        Some(_) => integer(&found[0], "last"),
    }
}

/// Each act of `branch` that began and has no recorded end, the oldest
/// first, which is looked at before it is tried again
/// (`an-act-with-no-recorded-end-is-looked-at-before-it-is-repeated@a7a4a351f5bc`).
pub fn open_acts(rows: &impl Rows, branch: &BranchKey) -> Result<Vec<OpenAct>, String> {
    Ok(doc(rows, branch)?.open_acts)
}

/// The document of `branch` itself.
pub fn doc(rows: &impl Rows, branch: &BranchKey) -> Result<BranchDoc, String> {
    let snapshot = Snapshot {
        version: 0,
        files: live_files(rows, branch)?,
    };
    let line = Line::load(&branch.branch, snapshot).map_err(|e| format!("{e:#}"))?;
    Ok(line.doc)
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
    found.first().map(|row| integer(row, "number")).transpose()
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
    found
        .first()
        .map(|row| string(row, "submission"))
        .transpose()
}

/// A result of a check, as the line that a gate reads, and by what its
/// signature is found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckResult {
    /// The event that ended its run, and the branch that it is of.
    pub event: String,
    pub branch: BranchKey,
    /// The copy of the store that wrote the event.
    pub client: String,
    /// The run that it is of.
    pub run: String,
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
                run: string(row, "run")?,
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

/// The signed results that bear out `results`: those of each one's run, each
/// once and in the store's order, with the run that it is of.
pub fn signed(
    rows: &impl Rows,
    results: &[CheckResult],
) -> Result<Vec<(String, SignedRun)>, String> {
    let mut of = BTreeSet::new();
    for result in results {
        of.insert((result.branch.clone(), result.run.clone()));
    }
    let mut found = BTreeMap::new();
    for (branch, id) in of {
        let mut binds = key(&branch);
        binds.push(text(&id));
        let rows = rows.rows(
            r#"select "event", "place", "n", "body" from "signed_results"
               where "repository" = ? and "owner" = ? and "branch" = ? and "run" = ?"#,
            &binds,
        )?;
        for row in &rows {
            let at = (integer(row, "n")?, integer(row, "place")?);
            let body = string(row, "body")?;
            let run: SignedRun =
                serde_json::from_str(&body).map_err(|e| format!("a row's `body`: {e}"))?;
            found.insert((at, string(row, "event")?), (id.clone(), run));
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
