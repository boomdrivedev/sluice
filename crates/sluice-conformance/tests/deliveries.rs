//! A decided outcome recorded once as a weir delivery in the branch's
//! records, owed to the submission's work
//! (`an-outcome-is-owed-to-the-entrys-work-until-its-reader-confirms`).

use chrono::DateTime;
use sluice_conformance::{Harness, Rig, BRANCH};
use sluice_core::line::Line;
use sluice_core::records::FINISHED_DELIVERIES;
use weir_delivery::Record;

/// The branch's deliveries, the finished ones first and then the live
/// ones, in the order added.
fn deliveries(h: &Harness) -> Vec<Record> {
    h.deliveries()
}

/// The branch's live deliveries alone, in the order added.
fn live(h: &Harness) -> Vec<Record> {
    let s = h.sluice();
    let snapshot = s.seams().state.read(BRANCH).expect("records read");
    Line::load(BRANCH, snapshot)
        .expect("the records parse")
        .deliveries()
        .to_vec()
}

/// The branch's finished deliveries alone, in the order the file holds
/// them.
fn finished(h: &Harness) -> Vec<Record> {
    let s = h.sluice();
    let bytes = s
        .seams()
        .state
        .read_finished(BRANCH, FINISHED_DELIVERIES)
        .expect("finished records read")
        .unwrap_or_default();
    weir_delivery::json::read_lines(std::str::from_utf8(&bytes).expect("UTF-8"))
        .expect("the finished deliveries read")
}

/// How many deliveries of `records` are under `key`.
fn count(records: &[Record], key: &str) -> usize {
    records
        .iter()
        .filter(|r| matches!(r, Record::Delivery(d) if d.key().as_str() == key))
        .count()
}

/// Whether `records` hold `reader`'s confirmation under `key`.
fn confirms(records: &[Record], key: &str, reader: &str) -> bool {
    records.iter().any(|r| {
        matches!(r, Record::Confirmation(c) if c.key.as_str() == key && c.reader.as_str() == reader)
    })
}

/// The deliveries recorded under `key`.
fn under(h: &Harness, key: &str) -> Vec<weir_delivery::Delivery> {
    deliveries(h)
        .into_iter()
        .filter_map(|r| match r {
            Record::Delivery(d) if d.key().as_str() == key => Some(d),
            _ => None,
        })
        .collect()
}

/// Every record of the branch's deliveries that names submission `id`'s
/// outcome, of any of its kinds.
fn of(h: &Harness, id: u64) -> Vec<Record> {
    naming(deliveries(h), id)
}

/// Every record of `records` that names submission `id`'s outcome, of any
/// of its kinds.
fn naming(records: Vec<Record>, id: u64) -> Vec<Record> {
    let prefix = format!("{id}:");
    records
        .into_iter()
        .filter(|r| {
            let key = match r {
                Record::Delivery(d) => d.key().as_str(),
                Record::Handover(o) => o.key.as_str(),
                Record::Confirmation(c) => c.key.as_str(),
                Record::Known(_) => return false,
                Record::Earlier(weir_delivery::Earlier::Delivery(d)) => d.key().as_str(),
                Record::Earlier(weir_delivery::Earlier::Confirmation(c)) => c.key.as_str(),
            };
            key.starts_with(&prefix)
        })
        .collect()
}

fn readers(d: &weir_delivery::Delivery) -> Vec<&str> {
    d.readers().iter().map(|r| r.as_str()).collect()
}

/// A landing from a worktree is one delivery under its key, its reader the
/// worktree, with sluice's words and a week's span where the host
/// sets none.
///
/// satisfies: `an-outcome-is-owed-to-the-entrys-work-until-its-reader-confirms`
#[test]
fn a_landing_from_a_worktree_is_recorded_as_its_delivery() {
    let h = Harness::bolt();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    h.settle();

    let landed_as = h.sub(one).landed_as.expect("landed");
    let held = under(&h, &format!("{one}:landed"));
    assert_eq!(held.len(), 1, "one delivery under its key");
    let d = &held[0];
    assert_eq!(readers(d), ["unit/a"]);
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
    let h = Harness::bolt();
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

    assert_eq!(h.sub(one).state, sluice_core::records::State::Failed);
    assert_eq!(under(&h, &format!("{one}:failed")).len(), 1);
}

/// satisfies: `an-outcome-is-owed-to-the-entrys-work-until-its-reader-confirms`
#[test]
fn a_requests_outcome_is_owed_to_the_request() {
    let h = Harness::bolt();
    h.fails_with("a:test", "a/lib", "broken");
    h.work("pull/41", "pull-requests", &[("a/lib", Some("broken"))]);
    let twenty = h.submit("pull/41");
    h.settle();

    let held = under(&h, &format!("{twenty}:failed"));
    assert_eq!(held.len(), 1);
    assert_eq!(readers(&held[0]), ["pull/41"]);
}

/// satisfies: `a-submission-by-name-is-the-branchs-own-work`
#[test]
fn a_blame_by_name_records_no_delivery() {
    let h = Harness::bolt();
    h.fails_with("a:test", "a/lib", "broken");
    let at = h.w().work(&h.tip(), &[("a/lib", Some("broken"))]);
    h.branch_at("bolt/w", &at);
    let id = h.submit_by_name("bolt/w");
    h.settle();

    assert_eq!(h.sub(id).state, sluice_core::records::State::Failed);
    assert!(of(&h, id).is_empty(), "{:?}", of(&h, id));
}

/// satisfies: `an-outcome-is-owed-to-the-entrys-work-until-its-reader-confirms`,
/// `a-new-submission-from-a-place-withdraws-its-earlier-entry`
#[test]
fn a_withdrawal_records_no_delivery() {
    let h = Harness::bolt();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let first = h.submit("unit/a");
    h.work_on("unit/a", &h.tip(), &[("a/lib", Some("a3"))]);
    let second = h.submit("unit/a");
    h.settle();

    assert_eq!(h.sub(first).state, sluice_core::records::State::Withdrawn);
    assert!(of(&h, first).is_empty(), "{:?}", of(&h, first));
    assert_eq!(under(&h, &format!("{second}:landed")).len(), 1);
}

/// Add to the branch's deliveries what `call` gives over the whole feed,
/// under the branch's lock, as a carrier or a reader would.
fn by_hand(h: &Harness, call: impl FnOnce(&[Record]) -> Vec<Record>) {
    use sluice_seams::Written;
    let s = h.sluice();
    let state = s.seams().state;
    let _lock = state.lock(BRANCH).unwrap().expect("the lock");
    let finished = state.read_finished(BRANCH, FINISHED_DELIVERIES).unwrap();
    let mut line = Line::load(BRANCH, state.read(BRANCH).unwrap())
        .and_then(|l| l.with_finished(finished.as_deref()))
        .unwrap();
    let records = call(line.deliveries());
    line.add_deliveries(&records);
    let written = state.write(BRANCH, line.version, line.changes()).unwrap();
    assert!(matches!(written, Written::Written(_)));
}

fn confirmed(records: &[Record], key: &str, reader: &str) -> Vec<Record> {
    match weir_delivery::confirm(records, key, reader, "2026-11-08T10:40:12Z").unwrap() {
        weir_delivery::Confirmed::Add(add) => add,
        weir_delivery::Confirmed::AlreadyConfirmed(_) => Vec::new(),
    }
}

fn handed(records: &[Record], key: &str, reader: &str) -> Vec<Record> {
    match weir_delivery::deliver(
        records,
        key,
        reader,
        "notice",
        "2026-11-08T10:02:01Z",
        false,
    )
    .unwrap()
    {
        weir_delivery::Delivered::Add(add) => add,
        weir_delivery::Delivered::AlreadyConfirmed(_) => Vec::new(),
    }
}

fn known(h: &Harness, reader: &str) -> bool {
    deliveries(h)
        .iter()
        .any(|r| matches!(r, Record::Known(k) if k.reader.as_str() == reader))
}

/// A landing decided and pushed, whose step stops before the outbox lets
/// it go, so its submission stays among the live records until a later
/// round moves it.
fn landed_and_held(h: &Harness) -> u64 {
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    h.step();
    h.w().crash_after_next_notify();
    for _ in 0..8 {
        if h.sluice().step(BRANCH).is_err() {
            break;
        }
    }
    assert_eq!(h.doc().outbox.len(), 1, "its outcome still queued");
    one
}

/// A delivery leaves the branch's live deliveries in the write that moves
/// its submission to the finished records, whole, with its hand-overs,
/// whatever its reader's position, and stays among the finished records;
/// the position sluice holds for its reader and a known name stay live.
///
/// satisfies: `a-delivery-moves-to-the-finished-records-with-its-submission`,
/// `a-finished-submission-leaves-the-live-records-unchanged-in-form`
#[test]
fn a_delivery_moves_to_the_finished_records_whole() {
    // A landing confirmed while its submission is live.
    let h = Harness::bolt();
    let one = landed_and_held(&h);
    let key = format!("{one}:landed");
    by_hand(&h, |r| confirmed(r, &key, "unit/a"));
    assert_eq!(
        count(&live(&h), &key),
        1,
        "kept live while its submission is"
    );
    h.settle();
    assert!(h.doc().outbox.is_empty());
    assert_eq!(count(&live(&h), &key), 0, "{:?}", live(&h));
    assert_eq!(count(&finished(&h), &key), 1, "{:?}", finished(&h));
    assert!(
        confirms(&live(&h), &key, "unit/a"),
        "the position stays live"
    );
    assert!(known(&h, "unit/a"), "the reader's name stays known");

    // A landing nobody confirms.
    let h = Harness::bolt();
    let one = landed_and_held(&h);
    let key = format!("{one}:landed");
    by_hand(&h, |r| handed(r, &key, "unit/a"));
    h.settle();
    assert!(h.doc().outbox.is_empty());
    assert!(naming(live(&h), one).is_empty(), "{:?}", live(&h));
    let moved = naming(finished(&h), one);
    assert!(
        moved.iter().any(|r| matches!(r, Record::Delivery(_))),
        "{moved:?}"
    );
    assert!(
        moved
            .iter()
            .any(|r| matches!(r, Record::Handover(o) if o.by.as_str() == "notice")),
        "its hand-over moved with it: {moved:?}"
    );

    // A landing confirmed once its submission has moved: the confirmation
    // moves its reader's position, and the delivery stays finished
    // through a later round.
    let h = Harness::bolt();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    h.settle();
    let key = format!("{one}:landed");
    assert_eq!(count(&finished(&h), &key), 1, "moved, confirmed by nobody");
    by_hand(&h, |r| confirmed(r, &key, "unit/a"));
    h.work("unit/b", "agent-b", &[("b/lib", Some("b2"))]);
    h.submit("unit/b");
    h.settle();
    assert_eq!(count(&finished(&h), &key), 1, "{:?}", finished(&h));
    assert_eq!(count(&live(&h), &key), 0, "{:?}", live(&h));
    assert!(confirms(&live(&h), &key, "unit/a"));
    assert!(known(&h, "unit/a"));
}

/// A worktree that submits again has acted on the blame it withdraws, so
/// the same write confirms it for its reader, logged by `resubmission`.
///
/// satisfies: `an-outcome-is-owed-to-the-entrys-work-until-its-reader-confirms`,
/// `a-new-submission-from-a-place-withdraws-its-earlier-entry`
#[test]
fn a_resubmission_confirms_the_outcome_it_withdraws() {
    use sluice_core::records::{Event, State};
    let h = Harness::bolt();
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
    // Withdrawn, it moves to the finished records whole in the same write,
    // and its reader's position moves to its delivery there.
    let owed = weir_delivery::pending(&deliveries(&h), "2026-10-11T09:00:00Z").unwrap();
    assert!(
        owed.readers
            .iter()
            .flat_map(|r| &r.deliveries)
            .all(|d| d.delivery.key().as_str() != key),
        "owed no more"
    );
    assert_eq!(count(&live(&h), &key), 0, "{:?}", live(&h));
    assert_eq!(count(&finished(&h), &key), 1, "{:?}", finished(&h));
    assert!(confirms(&live(&h), &key, "unit/a"), "{:?}", live(&h));
    assert!(h.events().iter().any(|e| matches!(
        e,
        Event::Confirmed { id, key: k, reader, by }
            if *id == blamed && *k == key && reader == "unit/a" && by == "resubmission"
    )));
    h.settle();
    assert_eq!(h.sub(again).state, State::Landed);
}
