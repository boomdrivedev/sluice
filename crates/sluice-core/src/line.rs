//! A branch's records, parsed from a snapshot and written back as changes
//! (61, 62; rule core.14).

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{anyhow, bail, Context, Result};
use sluice_seams::{Changes, Rev, Snapshot};

use crate::records::{
    finished_deliveries_file, finished_file, parse_lines, submission_file, to_document, to_line,
    BranchDoc, Candidate, Ended, Event, FinishedLine, HomeDoc, LogLine, OutboxItem, RefusedWrite,
    State, Submission, BRANCH_FILE, DELIVERIES_FILE, FINISHED_INDEX, HOME_FILE, LOG_FILE,
};
use crate::refused_writes::{command_of, ends, stands, STANDING};

#[derive(Clone, Debug)]
pub struct Line {
    pub branch: String,
    pub version: u64,
    pub doc: BranchDoc,
    /// Record 0122 (design D1): the home document, `None` where the
    /// records hold none; written back with the rest where it changed.
    pub home: Option<HomeDoc>,
    /// The submissions in the live records: every one not yet moved to
    /// the finished records.
    pub subs: BTreeMap<u64, Submission>,
    /// The submissions moved to the finished records, as the live index
    /// keeps them (130).
    pub finished: BTreeMap<u64, FinishedLine>,
    /// 154: each live submission's state as read, so a write knows which
    /// it ends (design D1 of `each-submission-shows-its-wait-and-its-test`).
    read_states: BTreeMap<u64, State>,
    /// 51: the branch's deliveries, weir's records: the finished ones, then
    /// the live ones as read, then those this write adds, in the order
    /// added (record 0102; design D3;
    /// a-delivery-moves-to-the-finished-records-with-its-submission).
    deliveries: Vec<weir_delivery::Record>,
    /// How many of `deliveries` are the finished ones read.
    finished_count: usize,
    /// How many of `deliveries` were read, finished and live: the rest this
    /// write adds.
    deliveries_read: usize,
    /// Whether the finished deliveries were read: a delivery is recorded
    /// only once they were, so its number is the next in the whole feed.
    finished_read: bool,
    /// The finished deliveries a carry brings, written among the finished
    /// ones (each-branchs-deliveries-are-one-feed).
    carried_finished: Vec<weir_delivery::Record>,
    original: BTreeMap<String, Vec<u8>>,
    appended: Vec<u8>,
}

impl Line {
    pub fn load(branch: &str, snapshot: Snapshot) -> Result<Line> {
        let doc = match snapshot.files.get(BRANCH_FILE) {
            Some(bytes) => serde_json::from_slice(bytes)
                .with_context(|| format!("reading {branch}'s {BRANCH_FILE}"))?,
            None => BranchDoc::new(branch),
        };
        let home = match snapshot.files.get(HOME_FILE) {
            Some(bytes) => Some(
                serde_json::from_slice(bytes)
                    .with_context(|| format!("reading {branch}'s {HOME_FILE}"))?,
            ),
            None => None,
        };
        let mut subs = BTreeMap::new();
        for (path, bytes) in &snapshot.files {
            if path.starts_with("submissions/") {
                let s: Submission = serde_json::from_slice(bytes)
                    .with_context(|| format!("reading {branch}'s {path}"))?;
                subs.insert(s.id, s);
            }
        }
        let finished = match snapshot.files.get(FINISHED_INDEX) {
            Some(bytes) => parse_lines::<FinishedLine>(bytes)
                .with_context(|| format!("reading {branch}'s {FINISHED_INDEX}"))?
                .into_iter()
                .map(|f| (f.id, f))
                .collect(),
            None => BTreeMap::new(),
        };
        let deliveries = match snapshot.files.get(DELIVERIES_FILE) {
            Some(bytes) => read_deliveries(bytes)
                .with_context(|| format!("reading {branch}'s {DELIVERIES_FILE}"))?,
            None => Vec::new(),
        };
        let read_states = subs.values().map(|s| (s.id, s.state)).collect();
        Ok(Line {
            branch: branch.into(),
            version: snapshot.version,
            doc,
            home,
            subs,
            finished,
            read_states,
            finished_count: 0,
            deliveries_read: deliveries.len(),
            deliveries,
            finished_read: false,
            carried_finished: Vec::new(),
            original: snapshot.files,
            appended: Vec::new(),
        })
    }

    /// 51: `bytes`, the branch's finished deliveries as
    /// `.finished/deliveries.jsonl` holds them, or none where it holds
    /// none, read before its live ones, as weir's calls read the whole feed
    /// (a-delivery-moves-to-the-finished-records-with-its-submission).
    pub fn with_finished(mut self, bytes: Option<&[u8]>) -> Result<Line> {
        let finished = match bytes {
            Some(bytes) => read_deliveries(bytes).with_context(|| {
                format!("reading {}'s {}", self.branch, finished_deliveries_file())
            })?,
            None => Vec::new(),
        };
        let live_read = self.deliveries_read - self.finished_count;
        let live = self.deliveries.split_off(self.finished_count);
        self.finished_count = finished.len();
        self.deliveries_read = finished.len() + live_read;
        self.deliveries = finished;
        self.deliveries.extend(live);
        self.finished_read = true;
        Ok(self)
    }

    /// 51: the branch's deliveries, the finished ones read first, then the
    /// live ones, in the order added, this write's after those read
    /// (record 0102): the records every weir call reads.
    pub fn deliveries(&self) -> &[weir_delivery::Record] {
        &self.deliveries
    }

    /// 51: hold `records` after the others, in the order given, every one;
    /// nothing is let go of (weir 112, 113; design D3).
    pub fn add_deliveries(&mut self, records: &[weir_delivery::Record]) {
        self.deliveries.extend_from_slice(records);
    }

    /// 51: hold `records` among the branch's finished deliveries, after
    /// the others, in number order, as a carry writes the finished part of
    /// the feed it takes (each-branchs-deliveries-are-one-feed).
    pub fn add_finished_deliveries(&mut self, records: &[weir_delivery::Record]) {
        self.carried_finished.extend_from_slice(records);
    }

    /// 51: every delivery of the branch's feed, the first under each key,
    /// numbered and in number order, as weir's `read_after` reads them from
    /// the start of the feed, records of weir's earlier majors among them
    /// (a-reader-with-storage-reads-the-log-after-its-position-through-read-after).
    pub fn feed(&self) -> Result<Vec<weir_delivery::Delivery>> {
        weir_delivery::read_after(&self.deliveries, 0, None)
            .map(|read| read.deliveries)
            .map_err(|refused| anyhow!("reading {}'s deliveries: {refused}", self.branch))
    }

    /// 51: the delivery the branch's feed holds under `key`, as [`Line::feed`]
    /// reads it.
    pub fn delivery(&self, key: &str) -> Result<Option<weir_delivery::Delivery>> {
        Ok(self.feed()?.into_iter().find(|d| d.key().as_str() == key))
    }

    /// 154: each submission this write ends, in an end state it was read in
    /// none of, or not read at all, as one a submit writes ended (design D1
    /// of `each-submission-shows-its-wait-and-its-test`).
    pub fn ended(&self) -> Vec<&Submission> {
        self.subs
            .values()
            .filter(|s| s.state.ends())
            .filter(|s| !self.read_states.get(&s.id).is_some_and(|r| r.ends()))
            .collect()
    }

    /// 154: the submissions a combination on the branch's revision under
    /// test holds, those in an end state left out, as `derive_states`
    /// reads it (design D2).
    fn under_test(&self) -> BTreeSet<u64> {
        let base = self.doc.base.as_ref();
        self.doc
            .candidates
            .iter()
            .filter(|c| Some(&c.on) == base && c.state.under_test())
            .flat_map(|c| c.submissions.iter().copied())
            .filter(|id| self.subs.get(id).is_some_and(|s| !s.state.ends()))
            .collect()
    }

    /// 154: whether any submission's record disagrees with whether it is
    /// under test, under test with no `under_test_since` or not with one;
    /// it reads no clock (design D2).
    pub fn under_test_moved(&self) -> bool {
        let under = self.under_test();
        self.subs
            .values()
            .any(|s| under.contains(&s.id) != s.under_test_since.is_some())
    }

    /// 154: keep each submission's time under test at `now`: one that went
    /// under test is under test since `now`, and one that stopped adds the
    /// time since then to `under_test_ms` (design D2).
    pub fn keep_under_test(&mut self, now: &str) {
        let under = self.under_test();
        for s in self.subs.values_mut() {
            match (under.contains(&s.id), s.under_test_since.take()) {
                (true, None) => s.under_test_since = Some(now.into()),
                (true, Some(since)) => s.under_test_since = Some(since),
                (false, Some(since)) => s.under_test_ms += millis_between(&since, now),
                (false, None) => {}
            }
        }
    }

    /// 114, 154: count one run with no outcome on each submission
    /// combination `candidate` holds, where `ended` decided nothing (design
    /// D3).
    pub fn count_no_outcome(&mut self, candidate: &str, ended: &Ended) {
        if !ended.decided_nothing() {
            return;
        }
        let Some(held) = self.candidate(candidate).map(|c| c.submissions.clone()) else {
            return;
        };
        for id in held {
            if let Some(s) = self.subs.get_mut(&id) {
                s.runs_with_no_outcome += 1;
            }
        }
    }

    /// Whether the branch has had submission `id`, live or finished.
    pub fn has(&self, id: u64) -> bool {
        self.subs.contains_key(&id) || self.finished.contains_key(&id)
    }

    /// 6 to 8: the branch's chain on its revision `base`: what is under
    /// test or judged on it as its combinations hold it, then the rest by
    /// priority and order of submission, each after its `after`; what is
    /// landing kept only where `landing` asks ([`crate::order::chain`]).
    pub fn order(&self, base: Option<&Rev>, landing: bool) -> crate::order::Order {
        let pinned: Vec<Vec<u64>> = self
            .doc
            .candidates
            .iter()
            .filter(|c| Some(&c.on) == base && c.state.pins())
            .map(|c| c.submissions.clone())
            .collect();
        crate::order::chain(self.subs.values(), &self.landed(), &pinned, landing)
    }

    /// Every submission the branch has landed, live or finished: what a
    /// chain's `after` may wait on (7).
    pub fn landed(&self) -> std::collections::BTreeSet<u64> {
        self.subs
            .values()
            .filter(|s| s.state == State::Landed)
            .map(|s| s.id)
            .chain(
                self.finished
                    .values()
                    .filter(|f| f.state == State::Landed)
                    .map(|f| f.id),
            )
            .collect()
    }

    /// How many submissions the branch has had from `worktree`, live or
    /// finished.
    pub fn from_worktree(&self, worktree: &str) -> usize {
        self.subs
            .values()
            .filter(|s| s.from.worktree == worktree)
            .count()
            + self
                .finished
                .values()
                .filter(|f| f.worktree == worktree)
                .count()
    }

    /// Whether submission `s` is done with: landed or withdrawn, with no
    /// outcome still to tell, no landing under way and no combination
    /// that names it. Its records then move to the finished ones.
    fn done_with(&self, s: &Submission) -> bool {
        s.state.is_final()
            && !self.doc.outbox.iter().any(|o| o.submission == s.id)
            && !self
                .doc
                .landing
                .as_ref()
                .is_some_and(|l| l.ids.contains(&s.id))
            && !self
                .doc
                .candidates
                .iter()
                .any(|c| c.submissions.contains(&s.id))
    }

    /// The log as written so far, for a reader (26).
    pub fn read_log(snapshot: &Snapshot) -> Result<Vec<LogLine>> {
        match snapshot.files.get(LOG_FILE) {
            Some(bytes) => parse_lines(bytes),
            None => Ok(Vec::new()),
        }
    }

    /// The revision of the last landing the log records, as read: lines
    /// appended since are not among them.
    pub fn last_landed(&self) -> Result<Option<Rev>> {
        let Some(bytes) = self.original.get(LOG_FILE) else {
            return Ok(None);
        };
        let text = std::str::from_utf8(bytes)?;
        for l in text.lines().rev().filter(|l| !l.trim().is_empty()) {
            let line: LogLine = serde_json::from_str(l)
                .with_context(|| format!("reading {}'s {LOG_FILE}", self.branch))?;
            if let Event::Landed { to, .. } = line.event {
                return Ok(Some(to));
            }
        }
        Ok(None)
    }

    pub fn log(&mut self, at: &str, event: Event) {
        self.appended.extend(to_line(&LogLine {
            schema: crate::records::LOG_SCHEMA.into(),
            at: at.into(),
            event,
        }));
    }

    /// 50, 51: queue `item`, an outcome a round decided at `now`, to be
    /// pushed into its submitter's session, and record its delivery, owed
    /// to the submission's work for `span`: key the item's id, reader the
    /// work as the submission recorded it, a worktree's branch or a
    /// request's `pull/<n>`, and message its notice (weir 100, 101, 108;
    /// record 0102; design D2). Every outcome a round decides is queued
    /// here. A key the branch holds records nothing more, so a round that
    /// runs again records it once. A submission by name has no session and
    /// no worktree to carry it, so nothing is queued and nothing recorded
    /// for it: no driver is asked, no `pending` line is logged, and once
    /// landed it leaves the live records as any finished submission does
    /// (124, 130; rule core.50).
    pub fn push_outcome(
        &mut self,
        item: OutboxItem,
        now: &str,
        span: std::time::Duration,
    ) -> Result<()> {
        let Some(s) = self.subs.get(&item.submission) else {
            self.doc.outbox.push(item);
            return Ok(());
        };
        if s.from.by_name() {
            return Ok(());
        }
        if !self.finished_read {
            bail!(
                "recording #{}'s outcome {} on {} before its finished deliveries were read",
                item.submission,
                item.id,
                self.branch
            );
        }
        let notice = crate::notice(item.submission, &self.branch, &item.outcome.to_decided());
        let recorded = weir_delivery::record(
            &self.deliveries,
            &item.id,
            &notice,
            &[s.from.worktree.as_str()],
            now,
            span.as_secs(),
        )
        .map_err(|refused| {
            anyhow!(
                "recording #{}'s outcome {} on {}: {refused}",
                item.submission,
                item.id,
                self.branch
            )
        })?;
        if let weir_delivery::Recorded::Add(records) = recorded {
            self.add_deliveries(&records);
        }
        self.doc.outbox.push(item);
        Ok(())
    }

    /// 51: record that submission `id`'s outcome under `key` was handed to
    /// `reader` `by` a way at `now`, reaching `to`, with weir's `deliver`, and
    /// its reader's confirmation with it where `confirms`, and log a
    /// `handed` line, and a `confirmed` one where it confirms. An outcome
    /// its reader has confirmed is handed over no more and records nothing;
    /// one the branch holds no delivery of, decided before deliveries were
    /// recorded, is logged `handed` alone (weir 103, 109; design D5, D12).
    /// Whether it recorded the hand-over.
    pub fn hand(
        &mut self,
        id: u64,
        key: &str,
        reader: &str,
        by: &str,
        to: &str,
        confirms: bool,
        now: &str,
    ) -> Result<bool> {
        let recorded = self.delivery(key)?.is_some();
        if recorded {
            let delivered =
                weir_delivery::deliver(&self.deliveries, key, reader, by, now, confirms).map_err(
                    |refused| {
                        anyhow!(
                            "handing #{id}'s outcome {key} to {reader} on {}: {refused}",
                            self.branch
                        )
                    },
                )?;
            let weir_delivery::Delivered::Add(records) = delivered else {
                return Ok(false);
            };
            self.add_deliveries(&records);
        }
        self.log(
            now,
            Event::Handed {
                id,
                key: key.into(),
                by: by.into(),
                to: to.into(),
            },
        );
        if confirms && recorded {
            self.log(
                now,
                Event::Confirmed {
                    id,
                    key: key.into(),
                    reader: reader.into(),
                    by: by.into(),
                },
            );
        }
        Ok(true)
    }

    /// 51, 67: confirm for `reader`, at `now`, submission `id`'s outcome
    /// under `key`, which the worktree that submits again has acted on,
    /// with weir's `confirm`, which moves the reader's position forward to
    /// that delivery, logged `confirmed` `by` `resubmission`; an outcome
    /// with no delivery, or at or before the reader's position, records
    /// nothing (weir 102; record 0102; design D16;
    /// a-reader-keeps-its-own-position).
    pub fn confirm_resubmitted(&mut self, id: u64, key: &str, reader: &str, now: &str) {
        let Ok(weir_delivery::Confirmed::Add(add)) =
            weir_delivery::confirm(&self.deliveries, key, reader, now)
        else {
            return;
        };
        self.add_deliveries(&add);
        self.log(
            now,
            Event::Confirmed {
                id,
                key: key.into(),
                reader: reader.into(),
                by: "resubmission".into(),
            },
        );
    }

    pub fn sub(&self, id: u64) -> Result<&Submission> {
        self.subs
            .get(&id)
            .ok_or_else(|| anyhow!("no submission {id} to {}", self.branch))
    }

    /// 152, record 0124 (design D10): the forge's refusal of the branch's
    /// held landing, where that landing carries submission `id`.
    pub fn refusal_of(&self, id: u64) -> Option<&crate::records::LandingRefused> {
        self.doc
            .landing
            .as_ref()
            .filter(|l| l.ids.contains(&id))?
            .refused
            .as_ref()
    }

    /// 152, 24, record 0124 (design D10; rule core.48): a landing the forge
    /// refused is its submitters' to take out: once any of its submissions
    /// has left the queue, withdrawn by its submitter, its planner, the
    /// operator or a submission from its place, the landing is dropped and
    /// the rest go back to the queue, to be formed again. The submissions
    /// that left, where it was dropped; `None` where no held landing has
    /// lost one, and nothing changes.
    pub fn drop_left_landing(&mut self) -> Option<Vec<u64>> {
        let landing = self.doc.landing.clone().filter(|l| l.refused.is_some())?;
        let left: Vec<u64> = landing
            .ids
            .iter()
            .copied()
            .filter(|id| self.subs.get(id).is_none_or(|s| s.state.is_out()))
            .collect();
        if left.is_empty() {
            return None;
        }
        self.doc.landing = None;
        for id in &landing.ids {
            if let Some(s) = self.subs.get_mut(id).filter(|s| s.state == State::Refused) {
                s.state = State::Queued;
                s.tested = None;
                s.result = None;
                s.covered_by = None;
            }
        }
        Some(left)
    }

    pub fn sub_mut(&mut self, id: u64) -> &mut Submission {
        let branch = &self.branch;
        self.subs
            .get_mut(&id)
            .unwrap_or_else(|| panic!("no submission {id} to {branch}"))
    }

    pub fn candidate(&self, id: &str) -> Option<&Candidate> {
        self.doc.candidates.iter().find(|c| c.id == id)
    }

    pub fn candidate_mut(&mut self, id: &str) -> Option<&mut Candidate> {
        self.doc.candidates.iter_mut().find(|c| c.id == id)
    }

    /// 148: take out every cause of refused writes, of any host, that no
    /// longer stands at `now`, and log the end of each at its last refused
    /// write and a day, in the order they ended; one whose last cannot be
    /// read ends at `now` (design D4).
    pub fn end_refused_writes(&mut self, now: &str) {
        let (standing, mut ended): (Vec<_>, Vec<_>) = std::mem::take(&mut self.doc.refused_writes)
            .into_iter()
            .partition(|c| stands(c, now));
        self.doc.refused_writes = standing;
        ended.sort_by_key(ends);
        for cause in ended {
            let at = ends(&cause).map_or_else(
                || now.to_string(),
                |t| t.to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
            );
            self.end_refused_write(&at, cause);
        }
    }

    /// 124, 148: a write to `reference` on `host` the protection refused at
    /// `now`, by `by` as git ran it, from `from` to `to`, `None` for a
    /// deletion. Causes past their day are ended first. A standing cause
    /// counts it with no line; any other is logged as `protected` and
    /// stands, putting out the host's cause refused longest ago when it is
    /// past the twenty (design D3; rule core.47).
    pub fn refuse_write(
        &mut self,
        now: &str,
        host: &str,
        reference: &str,
        by: &str,
        from: &Rev,
        to: Option<&Rev>,
    ) {
        self.end_refused_writes(now);
        let command = command_of(by);
        if let Some(cause) = self
            .doc
            .refused_writes
            .iter_mut()
            .find(|c| c.key() == (host, reference, command.as_str()))
        {
            cause.times += 1;
            cause.last = now.into();
            cause.from = from.clone();
            cause.to = to.cloned();
            return;
        }
        self.log(
            now,
            Event::Protected {
                reference: reference.into(),
                from: from.clone(),
                to: to.cloned(),
                by: by.into(),
                host: Some(host.into()),
            },
        );
        self.doc.refused_writes.push(RefusedWrite {
            host: host.into(),
            reference: reference.into(),
            command,
            times: 1,
            first: now.into(),
            last: now.into(),
            from: from.clone(),
            to: to.cloned(),
        });
        let held = self.doc.refused_writes.iter().filter(|c| c.host == host);
        if held.count() > STANDING {
            let oldest = self
                .doc
                .refused_writes
                .iter()
                .enumerate()
                .filter(|(_, c)| c.host == host)
                .min_by_key(|(_, c)| c.last_at())
                .map(|(i, _)| i);
            if let Some(i) = oldest {
                let cause = self.doc.refused_writes.remove(i);
                self.end_refused_write(now, cause);
            }
        }
    }

    fn end_refused_write(&mut self, at: &str, cause: RefusedWrite) {
        self.log(
            at,
            Event::ProtectedEnded {
                host: cause.host,
                reference: cause.reference,
                command: cause.command,
                times: cause.times,
                first: cause.first,
                last: cause.last,
            },
        );
    }

    /// Every file whose bytes changed, and the log lines appended. A write
    /// that changes anything also moves each submission done with to the
    /// finished records, in the same write (130, 63), so records written
    /// before them move on their branch's next write.
    pub fn changes(&self) -> Changes {
        let mut changes = Changes::default();
        let mut index = Vec::new();
        {
            let mut put = |path: String, bytes: Vec<u8>| {
                if self.original.get(&path) != Some(&bytes) {
                    changes.put.insert(path, bytes);
                }
            };
            put(BRANCH_FILE.into(), to_document(&self.doc));
            if let Some(home) = &self.home {
                put(HOME_FILE.into(), to_document(home));
            }
            for s in self.subs.values() {
                if !self.done_with(s) {
                    put(submission_file(s.id), to_document(s));
                }
            }
        }
        // A write that changes nothing moves nothing: it is no write. A
        // submission done with in this very write is a change.
        let added = &self.deliveries[self.deliveries_read..];
        let changed = !changes.put.is_empty()
            || !self.appended.is_empty()
            || !added.is_empty()
            || !self.carried_finished.is_empty()
            || self.subs.values().any(|s| {
                self.done_with(s)
                    && self.original.get(&submission_file(s.id)) != Some(&to_document(s))
            });
        for s in self.subs.values().filter(|s| changed && self.done_with(s)) {
            changes.put.insert(finished_file(s.id), to_document(s));
            changes.remove.insert(submission_file(s.id));
            index.extend(to_line(&FinishedLine {
                id: s.id,
                state: s.state,
                worktree: s.from.worktree.clone(),
                subject: s.subject.clone(),
            }));
        }
        if !self.appended.is_empty() {
            changes
                .append
                .insert(LOG_FILE.into(), self.appended.clone());
        }
        if !index.is_empty() {
            changes.append.insert(FINISHED_INDEX.into(), index);
        }
        let moving: BTreeSet<u64> = self
            .subs
            .values()
            .filter(|s| changed && self.done_with(s))
            .map(|s| s.id)
            .collect();
        let deliveries = match changed {
            true => self.delivery_writes(&moving),
            false => None,
        };
        match deliveries {
            Some(w) => {
                match w.live {
                    LiveWrite::Same => {}
                    LiveWrite::Append(records) => {
                        changes.append.insert(
                            DELIVERIES_FILE.into(),
                            weir_delivery::json::write_lines(&records).into_bytes(),
                        );
                    }
                    LiveWrite::Put(records) => {
                        changes.put.insert(
                            DELIVERIES_FILE.into(),
                            weir_delivery::json::write_lines(&records).into_bytes(),
                        );
                    }
                }
                match w.finished {
                    LiveWrite::Same => {}
                    LiveWrite::Append(records) => {
                        changes.append.insert(
                            finished_deliveries_file(),
                            weir_delivery::json::write_lines(&records).into_bytes(),
                        );
                    }
                    LiveWrite::Put(records) => {
                        changes.put.insert(
                            finished_deliveries_file(),
                            weir_delivery::json::write_lines(&records).into_bytes(),
                        );
                    }
                }
            }
            None if !added.is_empty() => {
                changes.append.insert(
                    DELIVERIES_FILE.into(),
                    weir_delivery::json::write_lines(added).into_bytes(),
                );
            }
            None => {}
        }
        changes
    }

    /// 51: where this write puts the branch's deliveries
    /// (a-delivery-moves-to-the-finished-records-with-its-submission). Each
    /// delivery whose submission this write moves to the finished records,
    /// or that the finished records hold already, leaves the live records
    /// with its handover records, whatever its reader's position, and is
    /// kept among the finished deliveries in number order; a handover
    /// record this write adds of a delivery the finished records hold is
    /// appended there too. The positions and the readers' known names stay
    /// live. A write that moves a delivery writes the live records whole:
    /// in weir's current majors, as weir's `upgrade` gives them over the
    /// whole feed, where a record of an earlier major is among them, and
    /// with each confirmation a later one of its reader passed dropped by
    /// weir's `prune`
    /// (a-prune-keeps-each-readers-position-and-the-logs-last-number). Any
    /// other write appends what it added. `None` where weir refuses the records, a number
    /// given twice: they are then appended as added, and every read of the
    /// branch names weir's refusal.
    fn delivery_writes(&self, moving: &BTreeSet<u64>) -> Option<DeliveryWrites> {
        use weir_delivery::{Earlier, Record};
        let finished_sub = |key: &str| {
            submission_of(key).is_some_and(|id| {
                moving.contains(&id)
                    || (!self.subs.contains_key(&id) && self.finished.contains_key(&id))
            })
        };
        let live = &self.deliveries[self.finished_count..];
        let moves = live.iter().any(|r| match r {
            Record::Delivery(d) => finished_sub(d.key().as_str()),
            Record::Earlier(Earlier::Delivery(d)) => finished_sub(d.key().as_str()),
            _ => false,
        });
        let earlier = live.iter().any(|r| matches!(r, Record::Earlier(_)));
        // Only a write that moves a delivery rewrites the live records: a
        // store drops no record by itself but those `prune` leaves out, and
        // gives back each other one as it was given.
        let all = match (moves, earlier) {
            (true, true) => weir_delivery::upgrade(&self.deliveries).ok()?,
            _ => self.deliveries.clone(),
        };
        // The finished deliveries hold the current majors alone, so `upgrade`
        // gives each of them back as written, in its place.
        let (finished, live) = all.split_at(self.finished_count.min(all.len()));
        let finished_keys: BTreeSet<&str> = finished
            .iter()
            .filter_map(|r| match r {
                Record::Delivery(d) => Some(d.key().as_str()),
                _ => None,
            })
            .collect();
        let mut leaving: Vec<&weir_delivery::Delivery> = live
            .iter()
            .filter_map(|r| match r {
                Record::Delivery(d) if finished_sub(d.key().as_str()) => Some(d),
                _ => None,
            })
            .collect();
        leaving.sort_by_key(|d| d.number());
        let leaving_keys: BTreeSet<&str> = leaving.iter().map(|d| d.key().as_str()).collect();
        let mut to_finished: Vec<Record> = Vec::new();
        for d in &leaving {
            to_finished.push(Record::Delivery((*d).clone()));
            to_finished.extend(
                live.iter()
                    .filter(|r| matches!(r, Record::Handover(h) if h.key == *d.key()))
                    .cloned(),
            );
        }
        to_finished.extend(
            live.iter()
                .filter(
                    |r| matches!(r, Record::Handover(h) if finished_keys.contains(h.key.as_str())),
                )
                .cloned(),
        );
        to_finished.extend(self.carried_finished.iter().cloned());
        let staying: Vec<Record> = live
            .iter()
            .filter(|r| match r {
                Record::Delivery(d) => !leaving_keys.contains(d.key().as_str()),
                Record::Handover(h) => {
                    !leaving_keys.contains(h.key.as_str())
                        && !finished_keys.contains(h.key.as_str())
                }
                _ => true,
            })
            .cloned()
            .collect();
        let staying = match moves {
            true => weir_delivery::prune(&staying, &[]).ok()?,
            false => staying,
        };
        let read = &self.deliveries[self.finished_count..self.deliveries_read];
        let live = if staying.as_slice() == read {
            LiveWrite::Same
        } else if staying.starts_with(read) {
            LiveWrite::Append(staying[read.len()..].to_vec())
        } else {
            LiveWrite::Put(staying)
        };
        // The finished deliveries stay in number order: appended where each
        // comes after every one there, and written whole in number order
        // where one comes before, as a blame that finishes after a later
        // landing does.
        let last = finished
            .iter()
            .filter_map(|r| match r {
                Record::Delivery(d) => Some(d.number()),
                _ => None,
            })
            .max();
        let numbers: Vec<weir_delivery::Number> = to_finished
            .iter()
            .filter_map(|r| match r {
                Record::Delivery(d) => Some(d.number()),
                _ => None,
            })
            .collect();
        let in_order = numbers.is_sorted()
            && numbers
                .first()
                .is_none_or(|first| last.is_none_or(|n| *first > n));
        let finished = if to_finished.is_empty() {
            LiveWrite::Same
        } else if in_order || !self.finished_read {
            LiveWrite::Append(to_finished)
        } else {
            let mut all = finished.to_vec();
            all.extend(to_finished);
            LiveWrite::Put(in_number_order(all))
        };
        Some(DeliveryWrites { live, finished })
    }
}

/// 51: `records`, deliveries and their handover records, each delivery in
/// number order followed by its handover records in the order added; a
/// record of no delivery among them keeps its place after them.
fn in_number_order(records: Vec<weir_delivery::Record>) -> Vec<weir_delivery::Record> {
    use weir_delivery::Record;
    let mut deliveries: Vec<&weir_delivery::Delivery> = records
        .iter()
        .filter_map(|r| match r {
            Record::Delivery(d) => Some(d),
            _ => None,
        })
        .collect();
    deliveries.sort_by_key(|d| d.number());
    let keys: BTreeSet<&str> = deliveries.iter().map(|d| d.key().as_str()).collect();
    let mut out: Vec<Record> = Vec::with_capacity(records.len());
    for d in &deliveries {
        out.push(Record::Delivery((*d).clone()));
        out.extend(
            records
                .iter()
                .filter(|r| matches!(r, Record::Handover(h) if h.key == *d.key()))
                .cloned(),
        );
    }
    out.extend(
        records
            .iter()
            .filter(|r| match r {
                Record::Delivery(_) => false,
                Record::Handover(h) => !keys.contains(h.key.as_str()),
                _ => true,
            })
            .cloned(),
    );
    out
}

/// 51: what a write does to a file of the branch's deliveries, live or
/// finished.
enum LiveWrite {
    /// Nothing: they stay as read.
    Same,
    /// These records appended after those read.
    Append(Vec<weir_delivery::Record>),
    /// The file written whole with these records.
    Put(Vec<weir_delivery::Record>),
}

/// 51: what a write does to the branch's deliveries, live and finished
/// (a-delivery-moves-to-the-finished-records-with-its-submission).
struct DeliveryWrites {
    live: LiveWrite,
    /// What it does to the finished deliveries, kept in number order.
    finished: LiveWrite,
}

/// The milliseconds from `since` to `now`, each RFC 3339, never below
/// zero; nothing where either does not read (154; design D2).
fn millis_between(since: &str, now: &str) -> u64 {
    let read = |t: &str| chrono::DateTime::parse_from_rfc3339(t).ok();
    match (read(since), read(now)) {
        (Some(a), Some(b)) => u64::try_from((b - a).num_milliseconds()).unwrap_or(0),
        _ => 0,
    }
}

/// 51: the submission an outcome's key `<id>:<outcome>` names (design D2).
pub fn submission_of(key: &str) -> Option<u64> {
    key.split_once(':')?.0.parse().ok()
}

/// 51: a branch's deliveries as `deliveries.jsonl` holds them, one record
/// to a line in C.8's JSON, read by weir's own reader; a line that does
/// not read is refused in weir's words, saying which (design D3).
fn read_deliveries(bytes: &[u8]) -> Result<Vec<weir_delivery::Record>> {
    let text = std::str::from_utf8(bytes)?;
    weir_delivery::json::read_lines(text).map_err(|refused| anyhow!("{refused}"))
}

/// 51, 112: the line is a deliverer's store, its deliveries read in the
/// order added and added to every one or none, letting go of nothing; it
/// is written with the rest of the branch's records, under its lock
/// (weir 113; design D3).
impl weir_delivery::Store for Line {
    type Error = std::convert::Infallible;

    fn read(&self) -> Result<Vec<weir_delivery::Record>, Self::Error> {
        Ok(self.deliveries.clone())
    }

    fn add(&mut self, records: &[weir_delivery::Record]) -> Result<(), Self::Error> {
        self.add_deliveries(records);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn landed(id: u64, worktree: &str, subject: Option<&str>) -> Vec<u8> {
        format!(
            "{{\"schema\":\"sluice/submission@1\",\"id\":{id},\"branch\":\"main\",\
             \"head\":\"h{id}\",\"from\":{{\"agent\":\"a\",\"worktree\":\"{worktree}\"}},\
             \"submitted\":\"t\",\"after\":[],\"priority\":0,\"attempt\":1,\
             \"state\":\"landed\"{}}}",
            subject.map_or(String::new(), |s| format!(",\"subject\":{s:?}"))
        )
        .into_bytes()
    }

    /// 26, 130: a submission moved to the finished records keeps its
    /// subject in the live index, and one with none writes no field.
    #[test]
    fn a_finished_submission_keeps_its_subject_in_the_index() {
        let files = [
            (
                submission_file(12),
                landed(12, "unit/review", Some("Batch review cards")),
            ),
            (submission_file(13), landed(13, "unit/forecast", None)),
        ];
        let line = Line::load(
            "main",
            Snapshot {
                version: 1,
                files: files.into_iter().collect(),
            },
        )
        .unwrap();
        let changes = line.changes();
        assert!(changes.remove.contains(&submission_file(12)));
        assert_eq!(
            String::from_utf8(changes.append[FINISHED_INDEX].clone()).unwrap(),
            "{\"id\":12,\"state\":\"landed\",\"worktree\":\"unit/review\",\
             \"subject\":\"Batch review cards\"}\n\
             {\"id\":13,\"state\":\"landed\",\"worktree\":\"unit/forecast\"}\n"
        );
    }

    /// A submission to `main` in `state`, as its record reads.
    fn record(id: u64, state: &str) -> Submission {
        serde_json::from_str(&format!(
            "{{\"schema\":\"sluice/submission@1\",\"id\":{id},\"branch\":\"main\",\
             \"head\":\"h{id}\",\"from\":{{\"agent\":\"a\",\"worktree\":\"unit/{id}\"}},\
             \"submitted\":\"2026-11-18T11:00:00Z\",\"after\":[],\"priority\":0,\
             \"attempt\":1,\"state\":\"{state}\"}}"
        ))
        .unwrap()
    }

    /// `main`'s line on revision `b`, read with `subs` and `candidates`,
    /// each combination `(id, submissions)` under test on `b`.
    fn reading(subs: &[(u64, &str)], candidates: &[(&str, &[u64])]) -> Line {
        let mut doc = BranchDoc::new("main");
        doc.base = Some(Rev::new("b"));
        doc.candidates = candidates
            .iter()
            .map(|(id, held)| Candidate {
                id: (*id).into(),
                on: Rev::new("b"),
                submissions: held.to_vec(),
                revision: Rev::new(format!("r{id}")),
                state: crate::records::CandidateState::Testing,
                runs: Vec::new(),
                opened: None,
                failed: Vec::new(),
                every_check: false,
                ran: 0,
                replayed: 0,
                not_run_runs: 0,
                passed_at: None,
                carries: Vec::new(),
            })
            .collect();
        let files = std::iter::once((BRANCH_FILE.to_string(), to_document(&doc)))
            .chain(
                subs.iter()
                    .map(|(id, state)| (submission_file(*id), to_document(&record(*id, state)))),
            )
            .collect();
        Line::load("main", Snapshot { version: 1, files }).unwrap()
    }

    /// 154, design D1: a write names as ended each submission it moves into
    /// an end state from none, and one it writes ended, and no other.
    #[test]
    fn a_write_names_the_submissions_it_ends() {
        let mut line = reading(
            &[(1, "queued"), (2, "testing"), (3, "failed"), (4, "refused")],
            &[],
        );
        assert!(line.ended().is_empty(), "a read ends nothing");
        line.sub_mut(1).state = State::Landed;
        line.sub_mut(2).state = State::Withdrawn;
        line.sub_mut(3).state = State::Withdrawn;
        line.sub_mut(4).state = State::Queued;
        line.subs.insert(5, record(5, "landed"));
        let ended: Vec<(u64, State)> = line.ended().iter().map(|s| (s.id, s.state)).collect();
        assert_eq!(
            ended,
            [
                (1, State::Landed),
                (2, State::Withdrawn),
                (5, State::Landed)
            ]
        );
    }

    /// 154, design D2: a submission's own combination and a deeper one
    /// under test from 12:00, judged at 12:04 and 12:10, count ten minutes.
    #[test]
    fn a_submission_s_time_under_test_counts_overlapping_combinations_once() {
        let mut line = reading(
            &[(1, "testing"), (2, "testing")],
            &[("1", &[1]), ("2", &[1, 2])],
        );
        assert!(line.under_test_moved());
        line.keep_under_test("2026-11-18T12:00:00Z");
        assert!(!line.under_test_moved());
        assert_eq!(
            line.sub(1).unwrap().under_test_since.as_deref(),
            Some("2026-11-18T12:00:00Z")
        );
        line.candidate_mut("1").unwrap().state = crate::records::CandidateState::Passed;
        line.sub_mut(1).state = State::Passed;
        assert!(!line.under_test_moved(), "the deeper one still holds it");
        line.candidate_mut("2").unwrap().state = crate::records::CandidateState::Passed;
        assert!(line.under_test_moved());
        line.keep_under_test("2026-11-18T12:10:00Z");
        let one = line.sub(1).unwrap();
        assert_eq!(one.under_test_ms, 600_000);
        assert_eq!(one.under_test_since, None);
        assert!(!line.under_test_moved());
    }

    /// 154, design D2: a submission withdrawn three minutes after it went
    /// under test holds three minutes, its time stopped at its end.
    #[test]
    fn a_submission_s_time_under_test_stops_at_its_end() {
        let mut line = reading(&[(1, "testing")], &[("1", &[1])]);
        line.keep_under_test("2026-11-18T12:00:00Z");
        line.sub_mut(1).state = State::Withdrawn;
        assert!(line.under_test_moved());
        line.keep_under_test("2026-11-18T12:03:00Z");
        let one = line.sub(1).unwrap();
        assert_eq!(one.under_test_ms, 180_000);
        assert_eq!(one.under_test_since, None);
        let text = String::from_utf8(to_document(one)).unwrap();
        assert!(text.contains("\"under_test_ms\": 180000"), "{text}");
        assert!(!text.contains("under_test_since"), "{text}");
    }

    /// 114, 154, design D3: the runs that decided nothing, no host took,
    /// every check none, none and unproven, and given none, each count one
    /// on every submission their combination holds; a pass, a fail and a
    /// time limit count none.
    #[test]
    fn a_run_that_decided_nothing_is_counted_on_its_submissions() {
        use crate::records::CheckOutcome::{Failed, None as NoOutcome, Passed, Unproven};
        let none = || NoOutcome { why: "w".into() };
        let end = |outcomes: Vec<crate::records::CheckOutcome>, timed_out, untaken| Ended {
            at: "2026-11-18T12:00:00Z".into(),
            outcomes: outcomes
                .into_iter()
                .enumerate()
                .map(|(i, o)| (format!("c{i}"), o))
                .collect(),
            timed_out,
            why: None,
            untaken,
        };
        let mut line = reading(&[(1, "testing"), (2, "testing")], &[("1", &[1, 2])]);
        let ends = [
            end(vec![none()], false, true),
            end(vec![none(), none()], false, false),
            end(vec![none(), Unproven], false, false),
            end(vec![], false, false),
            end(vec![Passed, none()], false, false),
            end(vec![Failed, none()], false, false),
            end(vec![none()], true, false),
        ];
        for ended in &ends {
            line.count_no_outcome("1", ended);
        }
        assert_eq!(line.sub(1).unwrap().runs_with_no_outcome, 4);
        assert_eq!(line.sub(2).unwrap().runs_with_no_outcome, 4);
        line.count_no_outcome("gone", &ends[0]);
        assert_eq!(line.sub(1).unwrap().runs_with_no_outcome, 4);
    }

    const DELIVERY: &str = "{\"format\": \"weir-delivery/1\", \"key\": \"12:landed\", \
                            \"readers\": [\"unit-a\"], \
                            \"message\": \"[sluice] #12 landed on main as abc1234.\", \
                            \"recorded_at\": \"2026-11-08T10:02:00Z\", \
                            \"expires_at\": \"2026-11-15T10:02:00Z\"}\n";
    const HANDOVER: &str = "{\"format\": \"weir-handover/1\", \"key\": \"12:landed\", \
                            \"reader\": \"unit-a\", \"by\": \"notice\", \
                            \"at\": \"2026-11-08T10:02:01Z\"}\n";

    fn with_deliveries(text: &str) -> Result<Line> {
        Line::load(
            "main",
            Snapshot {
                version: 1,
                files: [
                    (
                        BRANCH_FILE.to_string(),
                        to_document(&BranchDoc::new("main")),
                    ),
                    (DELIVERIES_FILE.to_string(), text.as_bytes().to_vec()),
                ]
                .into_iter()
                .collect(),
            },
        )
    }

    /// 51: the branch's deliveries are read in the order written, and a
    /// write appends what it added in C.8's spelling, so the file reads
    /// back as written (record 0102; design D3).
    #[test]
    fn deliveries_read_back_as_written() {
        let mut line = with_deliveries(DELIVERY).unwrap();
        assert_eq!(line.deliveries().len(), 1);
        assert!(line.changes().is_empty(), "a read writes nothing");
        let added = weir_delivery::json::read(HANDOVER.trim_end()).unwrap();
        weir_delivery::Store::add(&mut line, std::slice::from_ref(&added)).unwrap();
        let changes = line.changes();
        assert_eq!(
            String::from_utf8(changes.append[DELIVERIES_FILE].clone()).unwrap(),
            HANDOVER
        );
        assert!(!changes.put.contains_key(DELIVERIES_FILE));
        let both = with_deliveries(&format!("{DELIVERY}{HANDOVER}")).unwrap();
        assert_eq!(
            weir_delivery::Store::read(&both).unwrap(),
            weir_delivery::json::read_lines(&format!("{DELIVERY}{HANDOVER}")).unwrap()
        );
        assert_eq!(
            weir_delivery::json::write_lines(both.deliveries()),
            format!("{DELIVERY}{HANDOVER}")
        );
    }

    /// 51: a line that does not read stops the branch's reads, naming the
    /// file and the field in weir's words (design D3).
    #[test]
    fn deliveries_that_do_not_read_name_the_file() {
        let wrong = DELIVERY.replace("weir-delivery/1", "weir-delivery/99");
        let why = format!("{:#}", with_deliveries(&wrong).unwrap_err());
        assert!(why.contains("main's deliveries.jsonl"), "{why}");
        assert!(why.contains("`format`"), "{why}");
        assert!(why.contains("weir-delivery/99"), "{why}");
    }

    /// A branch's line on the fakes' records seam as a store: each add one
    /// write of the line under the branch's lock, each read the line read
    /// afresh, so what the pack reads back is what the records hold.
    struct OnTheRecords(sluice_fakes::Fakes);

    impl weir_delivery::Store for OnTheRecords {
        type Error = anyhow::Error;

        fn read(&self) -> Result<Vec<weir_delivery::Record>> {
            use sluice_seams::State;
            Ok(Line::load("main", self.0.state.read("main")?)?
                .deliveries()
                .to_vec())
        }

        fn add(&mut self, records: &[weir_delivery::Record]) -> Result<()> {
            use sluice_seams::{State, Written};
            let _held = self
                .0
                .state
                .lock("main")?
                .ok_or_else(|| anyhow!("main's lock is held"))?;
            let mut line = Line::load("main", self.0.state.read("main")?)?;
            line.add_deliveries(records);
            match self.0.state.write("main", line.version, line.changes())? {
                Written::Written(_) => Ok(()),
                Written::Refused => Err(anyhow!("main's records moved under the add")),
            }
        }
    }

    /// 51, 112, 113: the branch's store of deliveries holds every delivery
    /// case of weir's pack, each through a fresh branch's line on the
    /// fakes' records seam (S25; record 0102; design D4).
    #[test]
    fn a_branchs_deliveries_pass_weirs_pack() {
        let verdicts = weir_pack::conform_deliveries(&weir_pack::Pack::embedded(), || {
            OnTheRecords(sluice_fakes::Fakes::new())
        });
        assert!(!verdicts.is_empty(), "the pack holds delivery cases");
        let failed: Vec<_> = verdicts
            .iter()
            .filter_map(|(id, verdict)| verdict.as_ref().err().map(|why| format!("{id}: {why:?}")))
            .collect();
        assert!(failed.is_empty(), "{}", failed.join("\n"));
    }
}
