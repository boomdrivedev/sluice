//! A branch's queue's home, and a move between homes
//! (`a-queues-home-is-read-from-its-records-and-moves-in-written-steps`).
//!
//! The records seam's bindings route a branch by its `home.json` and carry
//! its live records from one home to another when the core asks
//! ([`sluice_seams::State::carry`]). What a carry writes is decided here,
//! once, so every binding carries alike: each binding reaches a home as a
//! [`HomeStore`] and calls [`carry`].

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{anyhow, bail, Context, Result};
use sluice_seams::{Carried, Rev, Snapshot, Written};

use crate::line::Line;
use crate::policy::Rules;
use crate::records::{
    finished_name, CameFrom, CarriedTo, Closed, Event, FinishedLine, HomeDoc, HomeState,
    OutboxItem, Submission, FINISHED_DELIVERIES, HERE,
};

/// The home the rules at a branch's head name for its queue: a branch
/// whose records the policy keeps on its remote, `signed` and with a
/// `remote`, that remote; any other the host's own files.
pub fn named(rules: &Rules) -> String {
    match (&rules.remote, rules.signed) {
        (Some(remote), true) => remote.clone(),
        _ => HERE.into(),
    }
}

/// Whether `a` and `b` are one submission as two homes hold it, told by
/// its work, its head and when it was submitted, whatever number each
/// gives it.
pub fn same_work(a: &Submission, b: &Submission) -> bool {
    a.head == b.head
        && a.submitted == b.submitted
        && a.from.worktree == b.from.worktree
        && a.from.host == b.from.host
}

/// Two homes of `branch`, both open or moving: one queue in two homes,
/// which every read, write and lock of it refuses, naming both, as a
/// branch that cannot be read is refused alone
/// (`a-branch-that-cannot-be-read-is-refused-alone`).
pub fn two_homes(branch: &str, one: &str, other: &str) -> anyhow::Error {
    anyhow!(
        "{branch}'s queue is open in two homes, {} and {}: each holds its \
         own lock and numbers, so nothing reads or writes {branch} until \
         one is closed",
        describe(one),
        describe(other)
    )
}

/// A home as a person reads it.
pub fn describe(home: &str) -> String {
    match home {
        HERE => "this host's own files".into(),
        remote => remote.to_string(),
    }
}

/// One home of a branch, as a binding reaches it for a carry.
pub trait HomeStore {
    /// Its name: [`HERE`] or a remote's.
    fn name(&self) -> String;
    /// The branch's live records there.
    fn read(&self) -> Result<Snapshot>;
    /// One file of its finished records there, by its name under
    /// [`sluice_seams::FINISHED`].
    fn read_finished(&self, name: &str) -> Result<Option<Vec<u8>>>;
    /// A write of its records, from the version read
    /// (`a-records-write-is-all-or-nothing-from-the-version-it-read`).
    fn write(&self, read_at: u64, changes: sluice_seams::Changes) -> Result<Written>;
    /// Raise its count past `number`, so it gives no number up to it
    /// (`a-carried-submission-keeps-its-number-where-the-new-home-holds-none`).
    fn raise_past(&self, number: u64) -> Result<()>;
    /// Its next number.
    fn next_number(&self) -> Result<u64>;
}

/// What a carry is asked to move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owed {
    /// Every live submission of a moving home.
    All,
    /// Only those the host `me` made, carried into its own files from a
    /// remote home coming home.
    Mine,
}

/// Carry `branch`'s live submissions from the home `from` to the home
/// `to`, under the caller's lock of the branch, then close `from` with its
/// pointer (`a-queues-home-is-read-from-its-records-and-moves-in-written-steps`).
///
/// Each submission goes under its number where `to`'s branch holds no
/// submission of that number, live or finished, and under `to`'s next
/// number otherwise, naming the one it had in `was` and the home it came
/// from in `carried_from`; `to`'s count is raised past every number kept
/// (`a-carried-submission-keeps-its-number-where-the-new-home-holds-none`).
/// Its owed deliveries and the outcomes still to tell go with it, under
/// the number it has now; a whole home's carry takes the whole feed, live
/// and finished, each delivery under its number, with the positions sluice
/// holds (`each-branchs-deliveries-are-one-feed`). `to` is opened, with
/// `came_from`, where it holds no home or a closed one. Then `from`'s
/// `home.json` is closed naming `to` and each submission carried, and
/// their live documents leave it; its finished submissions, its index and
/// its log stay.
///
/// The target's write logs `carried` there, with each number as it was and
/// as it is, so the line is written once with what it names.
///
/// Each write reads its target first and writes only what is not there, so
/// a carry stopped between its two writes is finished by the next, which
/// carries nothing twice (`a-stopped-lead-loses-no-entry`). With
/// [`Owed::Mine`], only what `me` made and `from` has not carried already
/// is carried, and `from` stays closed toward the hosts' own files,
/// listing it among what it carried. A carry that owes nothing writes
/// nothing and answers no home.
pub fn carry(
    branch: &str,
    from: &dyn HomeStore,
    to: &dyn HomeStore,
    me: &str,
    owed: Owed,
    chosen_at: Option<Rev>,
    now: &str,
    after_target: &dyn Fn() -> Result<()>,
) -> Result<Carried> {
    let from_name = from.name();
    let to_name = to.name();
    let mut source = Line::load(branch, from.read()?)
        .and_then(|l| l.with_finished(from.read_finished(FINISHED_DELIVERIES)?.as_deref()))
        .with_context(|| format!("reading {branch}'s records in {}", describe(&from_name)))?;
    let already: BTreeSet<u64> = source
        .home
        .as_ref()
        .and_then(|h| h.closed.as_ref())
        .map(|c| c.carried.keys().copied().collect())
        .unwrap_or_default();
    let carrying: Vec<Submission> = source
        .subs
        .values()
        .filter(|s| !already.contains(&s.id))
        .filter(|s| owed == Owed::All || s.from.host.as_deref() == Some(me))
        .cloned()
        .collect();
    let closing = match &source.home {
        Some(h) => h.state != HomeState::Closed,
        None => true,
    };
    if carrying.is_empty() && !closing {
        return Ok(Carried::default());
    }
    let mut target = Line::load(branch, to.read()?)
        .and_then(|l| l.with_finished(to.read_finished(FINISHED_DELIVERIES)?.as_deref()))
        .with_context(|| format!("reading {branch}'s records in {}", describe(&to_name)))?;

    // 1. What the target holds already, from a carry that stopped.
    let mut numbers: BTreeMap<u64, u64> = BTreeMap::new();
    let mut fresh: Vec<&Submission> = Vec::new();
    for s in &carrying {
        match holds(&target, s, to)? {
            Some(n) => {
                numbers.insert(s.id, n);
            }
            None => fresh.push(s),
        }
    }

    // 2. Each number kept, the count raised past them, and the rest given
    // the target's next.
    let (kept, taken): (Vec<&Submission>, Vec<&Submission>) =
        fresh.iter().partition(|s| !target.has(s.id));
    if let Some(top) = kept.iter().map(|s| s.id).max() {
        to.raise_past(top)?;
    }
    let mut given: BTreeMap<u64, u64> = kept.iter().map(|s| (s.id, s.id)).collect();
    for s in &taken {
        given.insert(s.id, to.next_number()?);
    }

    // 3. The target's write.
    if !fresh.is_empty() || target.home.as_ref().is_none_or(|h| !h.is_live()) {
        for s in &fresh {
            let n = given[&s.id];
            let mut carried = (*s).clone();
            carried.id = n;
            if n != s.id {
                carried.was = Some(s.id);
                carried.carried_from = Some(from_name.clone());
            }
            target.subs.insert(n, carried);
        }
        let renumbered: BTreeMap<u64, u64> = given
            .iter()
            .filter(|(old, new)| old != new)
            .map(|(o, n)| (*o, *n))
            .collect();
        let moving: BTreeSet<u64> = fresh.iter().map(|s| s.id).collect();
        let (live, finished) = carried_deliveries(&source, &target, &moving, owed, &renumbered)?;
        target.add_deliveries(&live);
        target.add_finished_deliveries(&finished);
        for item in source
            .doc
            .outbox
            .iter()
            .filter(|o| moving.contains(&o.submission))
        {
            let n = given[&item.submission];
            let item = OutboxItem {
                id: rekey(&item.id, n),
                submission: n,
                outcome: item.outcome.clone(),
            };
            if !target.doc.outbox.iter().any(|o| o.id == item.id) {
                target.doc.outbox.push(item);
            }
        }
        if target.home.as_ref().is_none_or(|h| !h.is_live()) {
            // A home opened by this carry, or opened again: no lead or
            // keeping of before stands in it.
            target.doc.lead = None;
            target.doc.kept = None;
            let mut home = HomeDoc::open(&to_name, chosen_at.clone());
            home.came_from = Some(CameFrom {
                home: from_name.clone(),
                host: Some(me.to_string()),
                carried: given.clone(),
            });
            target.home = Some(home);
        }
        target.log(
            now,
            Event::Carried {
                to: to_name.clone(),
                numbers: given.clone(),
            },
        );
        match to.write(target.version, target.changes())? {
            Written::Written(_) => {}
            Written::Refused => bail!(
                "{branch}'s records in {} were written while its queue was carried there; the next round carries it",
                describe(&to_name)
            ),
        }
    }
    numbers.extend(given);
    after_target()?;

    // 4. The source closed with its pointer, its carried documents gone.
    let mut home = source
        .home
        .clone()
        .unwrap_or_else(|| HomeDoc::open(&from_name, None));
    let mut closed = home.closed.clone().unwrap_or(Closed {
        to: to_name.clone(),
        carried: BTreeMap::new(),
    });
    if home.state != HomeState::Closed {
        closed.to = to_name.clone();
    }
    let host = (to_name == HERE).then(|| me.to_string());
    for (old, n) in &numbers {
        closed.carried.insert(
            *old,
            CarriedTo {
                number: *n,
                host: host.clone(),
            },
        );
    }
    home.state = HomeState::Closed;
    home.moving = None;
    home.closed = Some(closed);
    source.home = Some(home);
    for old in numbers.keys() {
        source.subs.remove(old);
    }
    let mut changes = source.changes();
    for old in numbers.keys() {
        changes.remove.insert(crate::records::submission_file(*old));
    }
    match from.write(source.version, changes)? {
        Written::Written(_) => {}
        Written::Refused => bail!(
            "{branch}'s records in {} were written while its queue was carried from there; the next round closes it",
            describe(&from_name)
        ),
    }
    Ok(Carried {
        to: Some(to_name),
        numbers,
    })
}

/// The number `target` holds `s` under, carried by an earlier carry that
/// stopped: among its live submissions, or among its finished ones from the
/// same work, which a round there may have landed since.
fn holds(target: &Line, s: &Submission, to: &dyn HomeStore) -> Result<Option<u64>> {
    if let Some(found) = target.subs.values().find(|t| same_work(t, s)) {
        return Ok(Some(found.id));
    }
    let maybe: Vec<&FinishedLine> = target
        .finished
        .values()
        .filter(|f| f.worktree == s.from.worktree)
        .collect();
    for f in maybe {
        let Some(bytes) = to.read_finished(&finished_name(f.id))? else {
            continue;
        };
        let done: Submission = serde_json::from_slice(&bytes)?;
        if same_work(&done, s) {
            return Ok(Some(done.id));
        }
    }
    Ok(None)
}

/// The deliveries a carry takes to `target`, live and finished apart
/// (`each-branchs-deliveries-are-one-feed`): for a whole home, every
/// record of `source`'s feed, live or finished; coming home, the
/// deliveries of the submissions it carries with their handover records,
/// and the readers' positions and known names. Each delivery keeps its
/// number, as weir's `upgrade` reads it, so the feed's last number, each
/// position and a reader's own saved position mean in `target` what they
/// meant in `source`. A delivery whose submission `source` holds live goes
/// among `target`'s live deliveries, with its handover records; one whose
/// submission finished goes among its finished deliveries; a position and
/// a known name go live. Each record under the key of a submission carried
/// under another number is carried under that number's key, and no record
/// `target` holds already is taken twice.
fn carried_deliveries(
    source: &Line,
    target: &Line,
    moving: &BTreeSet<u64>,
    owed: Owed,
    renumbered: &BTreeMap<u64, u64>,
) -> Result<(Vec<weir_delivery::Record>, Vec<weir_delivery::Record>)> {
    use weir_delivery::Record;
    let feed = weir_delivery::upgrade(source.deliveries())
        .map_err(|refused| anyhow!("reading {}'s deliveries: {refused}", source.branch))?;
    let (mut live, mut finished) = (Vec::new(), Vec::new());
    for record in &feed {
        let of = key_of(record).and_then(crate::line::submission_of);
        let takes = match (owed, record) {
            (Owed::All, _) => true,
            (Owed::Mine, Record::Confirmation(_) | Record::Known(_)) => true,
            (Owed::Mine, _) => of.is_some_and(|id| moving.contains(&id)),
        };
        if !takes {
            continue;
        }
        let to_live = match record {
            Record::Delivery(_) | Record::Handover(_) => {
                of.is_some_and(|id| source.subs.contains_key(&id))
            }
            _ => true,
        };
        let record = match of.and_then(|id| renumbered.get(&id)) {
            Some(n) => rekeyed(record, *n)?,
            None => record.clone(),
        };
        if target.deliveries().contains(&record)
            || live.contains(&record)
            || finished.contains(&record)
        {
            continue;
        }
        match to_live {
            true => live.push(record),
            false => finished.push(record),
        }
    }
    Ok((live, finished))
}

fn key_of(record: &weir_delivery::Record) -> Option<&str> {
    match record {
        weir_delivery::Record::Delivery(d) => Some(d.key().as_str()),
        weir_delivery::Record::Handover(h) => Some(h.key.as_str()),
        weir_delivery::Record::Confirmation(c) => Some(c.key.as_str()),
        weir_delivery::Record::Known(_) => None,
        weir_delivery::Record::Earlier(weir_delivery::Earlier::Delivery(d)) => {
            Some(d.key().as_str())
        }
        weir_delivery::Record::Earlier(weir_delivery::Earlier::Confirmation(c)) => {
            Some(c.key.as_str())
        }
    }
}

/// `key`, `<id>:<outcome>`, naming `n` in place of its submission.
fn rekey(key: &str, n: u64) -> String {
    match key.split_once(':') {
        Some((_, outcome)) => format!("{n}:{outcome}"),
        None => key.to_string(),
    }
}

/// `record` under the key naming `n`, as weir's own spelling writes and
/// reads it, every other field as written.
fn rekeyed(record: &weir_delivery::Record, n: u64) -> Result<weir_delivery::Record> {
    let mut v: serde_json::Value = serde_json::from_str(&weir_delivery::json::write(record))?;
    let key = v["key"]
        .as_str()
        .ok_or_else(|| anyhow!("a delivery's record with no key"))?
        .to_string();
    v["key"] = serde_json::Value::String(rekey(&key, n));
    weir_delivery::json::read(&serde_json::to_string(&v)?).map_err(|refused| anyhow!("{refused}"))
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use super::*;
    use crate::records::{
        finished_file, submission_file, to_document, to_line, DELIVERIES_FILE, FINISHED_INDEX,
    };

    const BRANCH: &str = "bolt/x";
    const AT: &str = "2026-11-08T10:00:00Z";

    /// One home of `bolt/x` in memory, its finished records under
    /// [`sluice_seams::FINISHED`] beside its live ones.
    struct Memory {
        name: String,
        files: RefCell<BTreeMap<String, Vec<u8>>>,
        version: Cell<u64>,
        next: Cell<u64>,
    }

    impl Memory {
        fn new(name: &str) -> Memory {
            Memory {
                name: name.into(),
                files: RefCell::new(BTreeMap::new()),
                version: Cell::new(0),
                next: Cell::new(1),
            }
        }

        fn put(&self, path: String, bytes: Vec<u8>) {
            self.files.borrow_mut().insert(path, bytes);
        }

        fn records(&self, path: &str) -> Vec<weir_delivery::Record> {
            let files = self.files.borrow();
            let text = files
                .get(path)
                .map_or("", |b| std::str::from_utf8(b).unwrap());
            weir_delivery::json::read_lines(text).unwrap()
        }

        fn feed(&self) -> Line {
            let finished = self.read_finished(FINISHED_DELIVERIES).unwrap();
            Line::load(BRANCH, self.read().unwrap())
                .unwrap()
                .with_finished(finished.as_deref())
                .unwrap()
        }
    }

    impl HomeStore for Memory {
        fn name(&self) -> String {
            self.name.clone()
        }

        fn read(&self) -> Result<Snapshot> {
            let prefix = format!("{}/", sluice_seams::FINISHED);
            Ok(Snapshot {
                version: self.version.get(),
                files: self
                    .files
                    .borrow()
                    .iter()
                    .filter(|(p, _)| !p.starts_with(&prefix))
                    .map(|(p, b)| (p.clone(), b.clone()))
                    .collect(),
            })
        }

        fn read_finished(&self, name: &str) -> Result<Option<Vec<u8>>> {
            let path = format!("{}/{name}", sluice_seams::FINISHED);
            Ok(self.files.borrow().get(&path).cloned())
        }

        fn write(&self, read_at: u64, changes: sluice_seams::Changes) -> Result<Written> {
            if read_at != self.version.get() {
                return Ok(Written::Refused);
            }
            let mut files = self.files.borrow_mut();
            files.extend(changes.put);
            for (path, bytes) in changes.append {
                files.entry(path).or_default().extend(bytes);
            }
            files.retain(|p, _| !changes.remove.contains(p));
            self.version.set(read_at + 1);
            Ok(Written::Written(read_at + 1))
        }

        fn raise_past(&self, number: u64) -> Result<()> {
            self.next.set(self.next.get().max(number + 1));
            Ok(())
        }

        fn next_number(&self) -> Result<u64> {
            let n = self.next.get();
            self.next.set(n + 1);
            Ok(n)
        }
    }

    fn submission(id: u64, worktree: &str, state: &str) -> Vec<u8> {
        format!(
            "{{\"schema\":\"sluice/submission@1\",\"id\":{id},\"branch\":\"{BRANCH}\",\
             \"head\":\"h{id}\",\"from\":{{\"agent\":\"a\",\"worktree\":\"{worktree}\"}},\
             \"submitted\":\"t\",\"after\":[],\"priority\":0,\"attempt\":1,\
             \"state\":\"{state}\"}}"
        )
        .into_bytes()
    }

    fn added(
        r: Result<weir_delivery::Recorded, weir_delivery::Refusal>,
    ) -> Vec<weir_delivery::Record> {
        match r.unwrap() {
            weir_delivery::Recorded::Add(add) => add,
            weir_delivery::Recorded::Held(_) => panic!("held"),
        }
    }

    /// A carry takes the branch's feed, its positions and its next number
    /// (`each-branchs-deliveries-are-one-feed`;
    /// a-reader-keeps-its-own-position@d51065348f25): a whole home's carry
    /// writes in the new home each delivery of the feed under its number,
    /// a finished one among the finished deliveries and a live one among
    /// the live ones, with each position sluice holds, so a blame still owed
    /// stays owed, a landing passed stays passed, and the next delivery
    /// recorded there takes the number after the feed's last.
    #[test]
    fn a_carry_takes_the_feed_its_positions_and_its_next_number() {
        let from = Memory::new(HERE);
        let to = Memory::new("origin");
        let span = 168 * 3600;
        let mut feed = added(weir_delivery::record(
            &[],
            "50:landed",
            "[sluice] #50 landed.",
            &["unit-a"],
            AT,
            span,
        ));
        feed.extend(added(weir_delivery::record(
            &feed,
            "53:failed",
            "[sluice] #53 failed.",
            &["unit-c"],
            AT,
            span,
        )));
        let handed = match weir_delivery::deliver(&feed, "50:landed", "unit-a", "notice", AT, false)
            .unwrap()
        {
            weir_delivery::Delivered::Add(add) => add,
            weir_delivery::Delivered::AlreadyConfirmed(_) => panic!("confirmed"),
        };
        feed.extend(handed.clone());
        let position = match weir_delivery::confirm(&feed, "50:landed", "unit-a", AT).unwrap() {
            weir_delivery::Confirmed::Add(add) => add,
            weir_delivery::Confirmed::AlreadyConfirmed(_) => panic!("confirmed"),
        };
        let finished: Vec<_> = vec![feed[0].clone(), handed[0].clone()];
        let mut live = vec![feed[1].clone()];
        live.extend(position);
        from.put(
            format!("{}/{FINISHED_DELIVERIES}", sluice_seams::FINISHED),
            weir_delivery::json::write_lines(&finished).into_bytes(),
        );
        from.put(
            DELIVERIES_FILE.into(),
            weir_delivery::json::write_lines(&live).into_bytes(),
        );
        from.put(finished_file(50), submission(50, "unit-a", "landed"));
        from.put(
            FINISHED_INDEX.into(),
            to_line(&FinishedLine {
                id: 50,
                state: crate::records::State::Landed,
                worktree: "unit-a".into(),
                subject: None,
            }),
        );
        from.put(submission_file(52), submission(52, "unit-b", "queued"));
        from.put(submission_file(53), submission(53, "unit-c", "failed"));
        from.put(
            crate::records::BRANCH_FILE.into(),
            to_document(&crate::records::BranchDoc::new(BRANCH)),
        );
        let before = from.feed();

        carry(
            BRANCH,
            &from,
            &to,
            "host-a",
            Owed::All,
            None,
            AT,
            &|| Ok(()),
        )
        .unwrap();

        let carried = to.feed();
        let numbers = |line: &Line| -> Vec<(String, u64)> {
            line.feed()
                .unwrap()
                .iter()
                .map(|d| (d.key().to_string(), d.number().get()))
                .collect()
        };
        assert_eq!(numbers(&carried), numbers(&before), "each under its number");
        let finished_keys: Vec<String> = to
            .records(&format!("{}/{FINISHED_DELIVERIES}", sluice_seams::FINISHED))
            .iter()
            .filter_map(|r| match r {
                weir_delivery::Record::Delivery(d) => Some(d.key().to_string()),
                _ => None,
            })
            .collect();
        assert_eq!(
            finished_keys,
            ["50:landed"],
            "a finished one among the finished"
        );
        let pending = weir_delivery::pending(carried.deliveries(), AT).unwrap();
        let owed: Vec<(String, String)> = pending
            .readers
            .iter()
            .flat_map(|r| {
                r.deliveries
                    .iter()
                    .map(|d| (r.reader.to_string(), d.delivery.key().to_string()))
            })
            .collect();
        assert_eq!(owed, [("unit-c".to_string(), "53:failed".to_string())]);
        assert_eq!(
            pending
                .positions
                .iter()
                .map(|p| (p.reader.to_string(), p.number.get()))
                .collect::<Vec<_>>(),
            [("unit-a".to_string(), 1)],
            "the position sluice holds"
        );
        let next = added(weir_delivery::record(
            carried.deliveries(),
            "54:landed",
            "[sluice] #54 landed.",
            &["unit-b"],
            AT,
            span,
        ));
        let weir_delivery::Record::Delivery(d) = &next[0] else {
            panic!("{next:?}")
        };
        assert_eq!(d.number().get(), 3, "the feed's next number");
        let after = weir_delivery::read_after(carried.deliveries(), 2, None).unwrap();
        assert!(
            after.deliveries.is_empty(),
            "a reader saved at 2 is owed none yet"
        );
        assert_eq!(after.last, 2);
    }
}
