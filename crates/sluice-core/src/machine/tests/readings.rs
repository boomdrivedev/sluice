//! Readings that the branch has moved from.

use super::*;

/// `branch` moved to `to`, as its records hold it.
fn moved(kept: &mut Kept, to: &str) {
    kept.line.doc.base = Some(Rev::new(to));
}

#[test]
fn a_stale_reading_is_asked_for_again() {
    let mut kept = Kept::new();
    let mut read = submit("a", 1);
    moved(&mut kept, "b1");
    assert_eq!(
        kept.make(Request::Submit(read.clone())),
        Err(Refusal::ReadAgain)
    );
    assert!(kept.line.subs.is_empty());

    // Read again where the branch is now, it is taken.
    read.read = reading::ReadAt {
        tip: Some(Rev::new("b1")),
        recorded: Some(Rev::new("b1")),
        reading: 2,
    };
    kept.make(Request::Submit(read)).unwrap();
    assert!(kept.line.subs.contains_key(&1));
}

/// A push by hand is read at once, and its records follow at the next turn:
/// a reading of the pushed revision is no older than they are.
#[test]
fn a_reading_ahead_of_the_records_is_not_stale() {
    let mut kept = Kept::new();
    let mut ahead = submit("a", 1);
    ahead.read.tip = Some(Rev::new("pushed"));
    kept.make(Request::Submit(ahead)).unwrap();

    let mut caught_up = submit("b", 2);
    caught_up.read.tip = Some(Rev::new("pushed"));
    moved(&mut kept, "pushed");
    kept.make(Request::Submit(caught_up)).unwrap();
}

#[test]
fn five_stale_readings_refuse_the_message() {
    let mut kept = Kept::new();
    for reading in 1..=5 {
        let mut read = submit("a", 1);
        read.read.tip = kept.line.doc.base.clone();
        read.read.recorded = kept.line.doc.base.clone();
        read.read.reading = reading;
        moved(&mut kept, &format!("b{reading}"));
        let refusal = kept.make(Request::Submit(read)).unwrap_err();
        match reading {
            5 => {
                assert_eq!(refusal, Refusal::KeptMoving("main".into()));
                assert_eq!(refusal.to_string(), "main moved during each of 5 readings");
            }
            _ => assert_eq!(refusal, Refusal::ReadAgain, "reading {reading}"),
        }
    }
    assert!(kept.line.subs.is_empty());
}
