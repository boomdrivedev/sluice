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
    finished_name, AskedCheck, AskedChecks, CameFrom, CarriedTo, CheckOutcome, Closed, Ended,
    Event, FinishedLine, HomeDoc, HomeState, OutboxItem, RunState, Submission, HERE,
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
/// The outcomes still to tell go with it, under the number it has now; no
/// delivery, hand-over, confirmation or position goes, since none is in
/// the branch's records: each stays in the store of its drive, owed or
/// confirmed as it was (`sluices-outcomes-are-events-of-its-store`). `to`
/// is opened, with
/// `came_from`, where it holds no home or a closed one. Then `from`'s
/// `home.json` is closed naming `to` and each submission carried, and
/// their live documents leave it; its finished submissions, its index and
/// its log stay.
///
/// The target's write logs `carried` there, with each number as it was and
/// as it is, so the line is written once with what it names.
///
/// The checks asked for at a landed revision go too, with the runs and
/// claims they have, and no carry waits for one
/// (`sluice-runs-named-checks-at-a-landed-revision-when-asked@b46bad36b85c`).
/// A run held under no claim that the new home could read by ends with no
/// result and is opened again there, counted toward nothing. With
/// [`Owed::Mine`], an entry is that of the host that first asked for it.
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
    let first_asked = |a: &AskedChecks| a.checks.first().map(|c| c.by.clone());
    let (asked, left): (Vec<AskedChecks>, Vec<AskedChecks>) = std::mem::take(&mut source.doc.asked)
        .into_iter()
        .partition(|a| owed == Owed::All || first_asked(a).as_deref() == Some(me));
    source.doc.asked = left;
    if carrying.is_empty() && asked.is_empty() && !closing {
        return Ok(Carried::default());
    }
    let mut target = Line::load(branch, to.read()?)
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

    // An entry the target holds with each of the checks as they were asked
    // came by a carry that stopped.
    let came = |a: &AskedChecks| {
        let there = target.doc.asked.iter().find(|t| t.revision == a.revision);
        there.is_some_and(|t| {
            let holds = |c: &AskedCheck| {
                t.checks
                    .iter()
                    .any(|x| (&x.check, &x.at) == (&c.check, &c.at))
            };
            a.checks.iter().all(holds)
        })
    };
    let asked: Vec<AskedChecks> = asked.into_iter().filter(|a| !came(a)).collect();

    // 3. The target's write.
    if !fresh.is_empty() || !asked.is_empty() || target.home.as_ref().is_none_or(|h| !h.is_live()) {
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
        let moving: BTreeSet<u64> = fresh.iter().map(|s| s.id).collect();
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
        for a in asked {
            carry_asked(&mut target, a, source.doc.next_place, &to_name, me, now);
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

/// `asked` put into `target`, the queue in the home `to`, in place of what
/// a closed queue there held at its revision. It keeps its id where none
/// there has it, and `target` gives no place a number under `places`, by
/// which a run going names its own.
fn carry_asked(
    target: &mut Line,
    mut asked: AskedChecks,
    places: u64,
    to: &str,
    me: &str,
    now: &str,
) {
    let doc = &mut target.doc;
    doc.asked.retain(|a| a.revision != asked.revision);
    doc.next_place = doc.next_place.max(places);
    if doc.asked.iter().any(|a| a.id == asked.id) {
        asked.id = format!("a{}", doc.next_place);
        doc.next_place += 1;
    }
    // Published by its new id, in its new home.
    asked.published = false;
    let why = format!("the queue moved to {} while it ran", describe(to));
    for r in &mut asked.runs {
        let kept = r.claim.as_ref().is_some_and(|k| to != HERE || k.by == me);
        if kept || r.state == RunState::Open || r.state == RunState::Closed {
            continue;
        }
        if r.state.held() {
            let none = |check: &String| (check.clone(), CheckOutcome::None { why: why.clone() });
            r.ended = Some(Ended {
                at: now.to_string(),
                outcomes: r.checks.iter().map(none).collect(),
                timed_out: false,
                why: Some(why.clone()),
                untaken: false,
                never_cached: Vec::new(),
                settings: Vec::new(),
            });
        }
        // Its checkout is left to the host that made it, which releases
        // each that no claim of its own holds.
        r.state = RunState::Closed;
        r.closed = Some(now.to_string());
        r.place = None;
        r.run = None;
    }
    doc.asked.push(asked);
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

/// `key`, `<id>:<outcome>`, naming `n` in place of its submission.
fn rekey(key: &str, n: u64) -> String {
    match key.split_once(':') {
        Some((_, outcome)) => format!("{n}:{outcome}"),
        None => key.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use super::*;
    use crate::records::{finished_file, submission_file, to_document, to_line, FINISHED_INDEX};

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

    /// `sluices-outcomes-are-events-of-its-store`: a carry takes no
    /// delivery, hand-over, confirmation or position, since none is in the
    /// branch's records. Each delivery of the branch stays in its store as
    /// it was: a blame not confirmed stays owed under its number after the
    /// carry, and a confirmed landing stays confirmed.
    #[test]
    fn a_carry_leaves_each_delivery_in_its_store() {
        let from = Memory::new(HERE);
        let to = Memory::new("origin");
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
        let fakes = sluice_fakes::Fakes::new();
        let store = crate::deliveries::DriveStore::new(&fakes.deliveries, "local");
        let key = |id: &str| format!("o/r:{BRANCH}:{id}");
        for (id, work) in [("50:landed", "unit-a"), ("53:failed", "unit-c")] {
            let events = store.events().unwrap();
            let weir_delivery::Recorded::Add(d) = weir_delivery::record(
                &events,
                &key(id),
                "[sluice] an outcome.",
                &[&format!("o/r:{work}")],
                AT,
                168 * 3600,
            )
            .unwrap() else {
                panic!("held");
            };
            store.commit(&[d.into()]).unwrap();
        }
        let events = store.events().unwrap();
        let weir_delivery::Confirmed::Add(add) =
            weir_delivery::confirm(&events, &key("50:landed"), "o/r:unit-a", AT).unwrap()
        else {
            panic!("confirmed before");
        };
        store.commit(&add).unwrap();
        let before = store.events().unwrap();

        let carried = carry(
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

        assert_eq!(carried.numbers.get(&53), Some(&53), "#53 keeps its number");
        assert_eq!(store.events().unwrap(), before, "the store as it was");
        let pending = weir_delivery::pending(&before, AT).unwrap();
        let owed: Vec<(String, String, u64)> = pending
            .readers
            .iter()
            .flat_map(|r| {
                r.deliveries.iter().map(|d| {
                    (
                        r.reader.to_string(),
                        d.delivery.key().to_string(),
                        d.number.get(),
                    )
                })
            })
            .collect();
        assert_eq!(owed, [("o/r:unit-c".into(), key("53:failed"), 2)]);
        assert_eq!(
            pending
                .positions
                .iter()
                .map(|p| (p.reader.to_string(), p.number.get()))
                .collect::<Vec<_>>(),
            [("o/r:unit-a".to_string(), 1)],
            "the landing stays confirmed"
        );
        let files = to.files.borrow();
        assert!(
            files.keys().all(|path| !path.ends_with("deliveries.jsonl")),
            "{:?}",
            files.keys().collect::<Vec<_>>()
        );
    }
}
