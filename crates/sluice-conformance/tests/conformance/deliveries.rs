//! A decided outcome recorded once as a delivery, an event of the store of
//! its submission's drive, owed to the submission's work
//! (`an-outcome-is-owed-to-the-entrys-work-until-its-reader-confirms`,
//! `sluices-outcomes-are-events-of-its-store`).

use chrono::DateTime;
use sluice_conformance::{Harness, Rig, BRANCH};
use sluice_core::deliveries::StoreKey;
use sluice_core::records::State;
use sluice_core::Collect;
use weir_delivery::{Event, Numbered};

/// A rig whose sluice names the repository `o/r`.
fn harness() -> Harness {
    Harness::bolt().of_repository("o/r")
}

/// The deliveries of `events` under `key`, as sluice prints it, on the
/// branch.
fn under_in(events: Vec<Numbered>, key: &str) -> Vec<weir_delivery::Delivery> {
    events
        .into_iter()
        .filter_map(|n| match n.event {
            Event::Delivery(d) if on_branch(d.key().as_str(), key) => Some(d),
            _ => None,
        })
        .collect()
}

/// The deliveries `local`'s store holds under `key`.
fn under(h: &Harness, key: &str) -> Vec<weir_delivery::Delivery> {
    under_in(h.deliveries(), key)
}

/// Whether `stored` is the branch's outcome `key` as sluice prints it.
fn on_branch(stored: &str, key: &str) -> bool {
    StoreKey::read(stored).is_some_and(|k| k.branch == BRANCH && k.printed() == key)
}

/// Every event of any store the host keeps that names submission `id`'s
/// outcome, of any of its kinds.
fn of(h: &Harness, id: u64) -> Vec<Event> {
    let s = h.sluice();
    let drives = s.seams().deliveries.kept().unwrap();
    drives
        .iter()
        .flat_map(|d| h.deliveries_of(d))
        .map(|n| n.event)
        .filter(|e| {
            let key = match e {
                Event::Delivery(d) => d.key().as_str(),
                Event::Handover(o) => o.key.as_str(),
                Event::Confirmation(c) => c.key.as_str(),
                Event::Known(_) => return false,
            };
            StoreKey::read(key).is_some_and(|k| k.branch == BRANCH && k.id == id)
        })
        .collect()
}

fn readers(d: &weir_delivery::Delivery) -> Vec<&str> {
    d.readers().iter().map(|r| r.as_str()).collect()
}

/// What `sluice inbox` in place `worktree` collects, by submission, each
/// handed over by `inbox`.
fn inbox(h: &Harness, worktree: &str) -> Vec<u64> {
    let s = h.sluice();
    let me = s.seams().driver.session(&h.place(worktree)).unwrap().from;
    let owed = s.owed(&me, Collect::All).unwrap();
    let ids = owed.outcomes.iter().map(|o| o.submission.id).collect();
    owed.hand("inbox", &me.worktree, false).unwrap();
    ids
}

/// A landing from a worktree is one `v4.Delivery` in `sluice_local`
/// under its key `<repository>:<branch>:<id>:landed`, its one reader
/// `<repository>:<worktree branch>`, with sluice's words and a week's span
/// where the host sets none.
///
/// satisfies: `an-outcome-is-owed-to-the-entrys-work-until-its-reader-confirms`,
/// `sluices-outcomes-are-events-of-its-store`
#[test]
fn a_landing_from_a_worktree_is_recorded_as_its_delivery() {
    let h = harness();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    h.settle();

    let landed_as = h.sub(one).landed_as.expect("landed");
    let held = under(&h, &format!("{one}:landed"));
    assert_eq!(held.len(), 1, "one delivery under its key");
    let d = &held[0];
    assert_eq!(d.key().as_str(), format!("o/r:{BRANCH}:{one}:landed"));
    assert_eq!(readers(d), ["o/r:unit/a"]);
    assert_eq!(
        d.message().as_str(),
        format!(
            "[sluice] #{one} landed on {BRANCH} as {}.",
            landed_as.short()
        )
    );
    let at = |t: &weir_delivery::Time| DateTime::parse_from_rfc3339(t.as_str()).unwrap();
    assert_eq!(
        at(d.expires_at()) - at(d.recorded_at()),
        chrono::Duration::hours(168),
        "a week where the host sets no span"
    );
}

/// A round stopped once its decision is written records the outcome's
/// delivery once, never again.
///
/// satisfies: `an-outcome-is-owed-to-the-entrys-work-until-its-reader-confirms`
#[test]
fn a_round_stopped_after_its_write_records_one_delivery() {
    let h = harness();
    h.fails_with("b:test", "b/lib", "broken");
    h.work("unit/b", "agent-b", &[("b/lib", Some("broken"))]);
    let one = h.submit("unit/b");
    h.step();
    // The step that decides it stops once its decision is written.
    h.w().crash_after_next_notify();
    for _ in 0..8 {
        if h.sluice().step(BRANCH).is_err() {
            break;
        }
    }
    h.settle();
    h.settle();

    assert_eq!(h.sub(one).state, State::Failed);
    assert_eq!(under(&h, &format!("{one}:failed")).len(), 1);
}

/// A submission that names a drive is delivered in that drive's store,
/// and `sluice_local` holds none of it.
///
/// satisfies: `sluices-outcomes-are-events-of-its-store`,
/// `a-submissions-drive-is-the-one-its-caller-names`
#[test]
fn a_submission_naming_a_drive_is_delivered_in_its_store() {
    let h = harness();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit_to_drive("unit/a", "d1");
    h.settle();

    let key = format!("{one}:landed");
    let held = under_in(h.deliveries_of("d1"), &key);
    assert_eq!(held.len(), 1, "in sluice_d1");
    assert_eq!(held[0].key().as_str(), format!("o/r:{BRANCH}:{one}:landed"));
    assert!(under(&h, &key).is_empty(), "none in sluice_local");
}

/// satisfies: `an-outcome-is-owed-to-the-entrys-work-until-its-reader-confirms`
#[test]
fn a_requests_outcome_is_owed_to_the_request() {
    let h = harness();
    h.fails_with("a:test", "a/lib", "broken");
    h.work("pull/41", "pull-requests", &[("a/lib", Some("broken"))]);
    let twenty = h.submit("pull/41");
    h.settle();

    let held = under(&h, &format!("{twenty}:failed"));
    assert_eq!(held.len(), 1);
    assert_eq!(readers(&held[0]), ["o/r:pull/41"]);
}

/// satisfies: `a-submission-by-name-is-the-branchs-own-work`
#[test]
fn a_blame_by_name_records_no_delivery() {
    let h = harness();
    h.fails_with("a:test", "a/lib", "broken");
    let at = h.w().work(&h.tip(), &[("a/lib", Some("broken"))]);
    h.branch_at("bolt/w", &at);
    let id = h.submit_by_name("bolt/w");
    h.settle();

    assert_eq!(h.sub(id).state, State::Failed);
    assert!(of(&h, id).is_empty(), "{:?}", of(&h, id));
}

/// satisfies: `an-outcome-is-owed-to-the-entrys-work-until-its-reader-confirms`,
/// `a-new-submission-from-a-place-withdraws-its-earlier-entry`
#[test]
fn a_withdrawal_records_no_delivery() {
    let h = harness();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let first = h.submit("unit/a");
    h.work_on("unit/a", &h.tip(), &[("a/lib", Some("a3"))]);
    let second = h.submit("unit/a");
    h.settle();

    assert_eq!(h.sub(first).state, State::Withdrawn);
    assert!(of(&h, first).is_empty(), "{:?}", of(&h, first));
    assert_eq!(under(&h, &format!("{second}:landed")).len(), 1);
}

/// A landing handed over by its notice and confirmed by nobody stays in
/// its store after a later round moves its submission to the finished
/// records, and `sluice inbox` still hands it over; the branch's records
/// hold no delivery.
///
/// satisfies: `sluices-outcomes-are-events-of-its-store`,
/// `a-finished-submission-leaves-the-live-records-unchanged-in-form`
#[test]
fn a_delivery_stays_in_its_store_after_its_submission_finishes() {
    let h = harness();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    h.settle();
    h.work("unit/b", "agent-b", &[("b/lib", Some("b2"))]);
    h.submit("unit/b");
    h.settle();

    let key = format!("{one}:landed");
    assert!(
        !h.files().contains_key(&format!("submissions/{one}.json")),
        "#{one} moved to the finished records"
    );
    assert_eq!(h.handed(&key), ["notice"]);
    assert_eq!(under(&h, &key).len(), 1);
    assert!(
        h.files().keys().all(|f| !f.ends_with("deliveries.jsonl")),
        "{:?}",
        h.files().keys().collect::<Vec<_>>()
    );
    assert_eq!(inbox(&h, "unit/a"), [one]);
}

/// A blame not resubmitted stays owed while later rounds land other work.
///
/// satisfies: `an-outcome-is-owed-to-the-entrys-work-until-its-reader-confirms`
#[test]
fn a_blame_stays_owed_while_later_rounds_run() {
    let h = harness();
    h.fails_with("a:test", "a/lib", "broken");
    h.work("unit/a", "agent-a", &[("a/lib", Some("broken"))]);
    let blamed = h.submit("unit/a");
    h.settle();
    assert_eq!(h.sub(blamed).state, State::Failed);
    for (worktree, project) in [("unit/b", "b/lib"), ("unit/c", "c/lib")] {
        h.work(worktree, worktree, &[(project, Some("2"))]);
        h.submit(worktree);
        h.settle();
    }
    assert_eq!(inbox(&h, "unit/a"), [blamed]);
}

/// An outcome whose place in its store's order can still change is given to
/// no reader that keeps its position itself: another computer's outcome that
/// arrives takes its number, and both are given once the order is settled.
///
/// satisfies: `a-reader-keeps-its-own-position@a8917cf2f18c`
#[test]
fn an_outcome_is_given_after_a_position_once_its_number_is_settled() {
    let h = Harness::bolt();
    h.w().keep_store("local");
    h.w().store_cloud_away("local", true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.work("unit/b", "agent-b", &[("b/lib", Some("b2"))]);
    let one = h.submit("unit/a");
    h.settle();
    assert_eq!(h.sub(one).state, State::Landed);
    let given = |after| {
        let read = h.sluice().outcomes_after("local", after).unwrap();
        let of: Vec<u64> = read.outcomes.iter().map(|o| o.submission.id).collect();
        (of, read.position)
    };
    assert_eq!(given(0), (vec![], 0), "nothing is settled yet");

    // The outcome of another computer goes before it.
    let mut theirs = h.w().store_events("local")[0].event.clone();
    let two = h.submit("unit/b");
    let key = theirs.args["key"].as_str().unwrap();
    let key = key.replace(&format!(":{one}:"), &format!(":{two}:"));
    theirs.args["key"] = key.into();
    h.w().store_event_arrives("local", "elsewhere", theirs);
    assert_eq!(given(0), (vec![two], 1));
    h.w().store_cloud_away("local", false);
    assert_eq!(given(1).0, [one]);
}

/// A store that cannot be written leaves the outcome's outbox item, and
/// the host's log names the store and the submission; once it can be
/// written, the branch's round of a minute later records the delivery, and
/// `sluice inbox` hands it over.
///
/// satisfies: `sluices-outcomes-are-events-of-its-store`
#[test]
fn a_store_that_cannot_be_written_then_can_records_the_delivery() {
    let h = harness();
    h.w()
        .fail_store_adds("local", Some("the folder cannot be written"));
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    h.settle();
    assert_eq!(h.sub(one).state, State::Landed);
    let key = format!("{one}:landed");
    assert!(under(&h, &key).is_empty());
    assert_eq!(
        h.undelivered()
            .iter()
            .map(|o| o.id.clone())
            .collect::<Vec<_>>(),
        std::slice::from_ref(&key)
    );
    let said = h.said().join("\n");
    assert!(
        said.contains("sluice_local") && said.contains(&format!("#{one}")),
        "{said}"
    );

    h.w().fail_store_adds("local", None);
    h.w().advance(chrono::Duration::minutes(1));
    h.step();
    assert_eq!(under(&h, &key).len(), 1);
    assert!(h.undelivered().is_empty());
    assert_eq!(inbox(&h, "unit/a"), [one]);
}

/// Two confirmations at once of two deliveries of one reader, the later
/// passing the earlier, are taken one at a time, and leave neither owed.
///
/// satisfies: `a-reader-keeps-its-own-position`
#[test]
fn two_confirmations_at_once_leave_neither_owed() {
    let h = harness();
    h.w().not_delivering("agent-a");
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    h.settle();
    h.work_on("unit/a", &h.tip(), &[("a/lib", Some("a3"))]);
    let two = h.submit("unit/a");
    h.settle();
    let keys = [format!("{two}:landed"), format!("{one}:landed")];
    std::thread::scope(|scope| {
        for key in &keys {
            let h = &h;
            scope.spawn(move || h.confirm_in("unit/a", key));
        }
    });
    assert!(inbox(&h, "unit/a").is_empty());
}

/// A worktree that submits again has acted on the blame it withdraws, so
/// once the submit's write stands its reader's confirmation is committed
/// to the store, and the host's log names `resubmission` as who confirmed;
/// the branch's log holds no `confirmed` line.
///
/// satisfies: `an-outcome-is-owed-to-the-entrys-work-until-its-reader-confirms`,
/// `a-new-submission-from-a-place-withdraws-its-earlier-entry`
#[test]
fn a_resubmission_confirms_the_outcome_it_withdraws() {
    use sluice_core::records::Event as Line;
    let h = harness();
    h.fails_with("a:test", "a/lib", "broken");
    let first = h.work("unit/a", "agent-a", &[("a/lib", Some("broken"))]);
    h.w().not_delivering("agent-a");
    let blamed = h.submit("unit/a");
    h.settle();
    assert_eq!(h.sub(blamed).state, State::Failed);
    let key = format!("{blamed}:failed");
    assert!(h.confirmed(&key).is_empty());

    h.work_on("unit/a", &first, &[("a/lib", Some("fixed"))]);
    let again = h.submit("unit/a");
    assert_eq!(h.sub(blamed).state, State::Withdrawn);
    let owed = weir_delivery::pending(&h.deliveries(), "2026-10-11T09:00:00Z").unwrap();
    assert!(
        owed.readers
            .iter()
            .flat_map(|r| &r.deliveries)
            .all(|d| !on_branch(d.delivery.key().as_str(), &key)),
        "owed no more"
    );
    assert_eq!(h.confirmed(&key), ["unit/a"]);
    assert_eq!(
        h.confirmed_said(blamed),
        [(key.clone(), "unit/a".into(), "resubmission".into())]
    );
    assert!(!h
        .events()
        .iter()
        .any(|e| matches!(e, Line::Confirmed { .. })));
    h.settle();
    assert_eq!(h.sub(again).state, State::Landed);
}

/// A delivery whose commit fails is tried once a minute, however many rounds
/// run meanwhile, and each try says so.
///
/// satisfies: `an-outcome-is-owed-to-the-entrys-work-until-its-reader-confirms`
#[test]
fn a_delivery_whose_commit_fails_is_tried_each_minute() {
    let h = harness();
    h.w().fail_store_adds("local", Some("the disk is full"));
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    h.settle();
    let tries = || {
        let said = h.said();
        let of = |line: &&String| line.contains("is not yet recorded in sluice_local");
        said.iter().filter(of).count()
    };
    let first = tries();
    assert!(first >= 1);
    for minute in 1..=3 {
        h.w().advance(chrono::Duration::seconds(61));
        for _ in 0..4 {
            h.step();
        }
        assert_eq!(tries(), first + minute, "once in minute {minute}");
    }
    h.w().fail_store_adds("local", None);
    h.w().advance(chrono::Duration::seconds(61));
    h.step();
    assert_eq!(under(&h, &format!("{one}:landed")).len(), 1);
}

/// An outcome that two copies of the store recorded has one key: its reader
/// gets it once, and one confirmation ends it.
///
/// satisfies: `an-outcome-is-owed-to-the-entrys-work-until-its-reader-confirms`
#[test]
fn an_outcome_sent_twice_has_one_key_and_ends_when_confirmed() {
    let h = harness();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    h.settle();
    let first = h.w().store_events("local")[0].event.clone();
    h.w().store_event_arrives("local", "elsewhere", first);
    let key = format!("{one}:landed");
    assert_eq!(under(&h, &key).len(), 2, "two copies of one delivery");
    assert_eq!(inbox(&h, "unit/a"), [one]);
    h.confirm_in("unit/a", &key);
    assert!(inbox(&h, "unit/a").is_empty());
}
