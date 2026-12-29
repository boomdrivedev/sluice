//! The function alone, over records made in memory: no seam, no clock and no
//! process. Each file holds the cases of one family of messages.

mod readings;
mod sequences;
mod submissions;

use sluice_seams::{Rev, Session, Submitter};
use weir_decide::{Act, Decide, Message};

use super::*;
use crate::line::Line;
use crate::ops::SubmittedHead;

/// A branch at the revision `b0`, whose lead is this process, with what is decided on it written into it.
pub(super) struct Kept {
    pub line: Line,
    turns: u64,
}

impl Kept {
    pub fn new() -> Kept {
        let mut line = Line::load("main", sluice_seams::Snapshot::default()).unwrap();
        line.doc.base = Some(Rev::new("b0"));
        line.doc.named.lead = Some(log::Lead {
            client: "copy-one".into(),
            term: 1,
        });
        line.own = Own {
            on_remote: true,
            term: Some(1),
            moved: true,
            push: Pushing::Free,
            ..Own::default()
        };
        Kept { line, turns: 0 }
    }

    /// The branch as the next turn reads it.
    pub fn read(&self) -> Branch {
        Branch {
            line: self.line.clone(),
            turn: Turn {
                at: format!("2026-12-25T12:{:02}:00Z", self.turns),
                id: format!("e{}", self.turns),
                host: "one".into(),
                client: "copy-one".into(),
                repository: "o/r".into(),
                outputs: "outputs".into(),
            },
            passed_over: Vec::new(),
        }
    }

    /// What the function answers to `message` as the branch stands, with
    /// nothing written.
    pub fn ask(
        &self,
        message: &Message<Machine>,
    ) -> Result<(Vec<Decided>, Vec<Act<Job>>), Refusal> {
        let name = BranchKey::with_remote("o/r", "main");
        let decision = Machine.decide(&name, &self.read(), message)?;
        Ok((
            decision.events().cloned().collect(),
            decision.acts().cloned().collect(),
        ))
    }

    /// Decide `request` and write what it changes; those changes.
    pub fn make(&mut self, request: Request) -> Result<Vec<Change>, Refusal> {
        self.hear(&asked(request))
    }

    /// Decide `message` and write what it changes; those changes.
    pub fn hear(&mut self, message: &Message<Machine>) -> Result<Vec<Change>, Refusal> {
        let (events, _) = self.ask(message)?;
        self.turns += 1;
        let said: Vec<_> = events.iter().map(|e| e.event.clone()).collect();
        let files = events
            .first()
            .map(|e| e.brought.clone())
            .unwrap_or_default();
        log::read_own(&mut self.line, &said, "copy-one", &files, None);
        let changes: Vec<_> = events.into_iter().flat_map(|e| e.changes).collect();
        for change in &changes {
            kept_here(&mut self.line, change);
        }
        Ok(changes)
    }
}

/// `request` under an id that no other request has.
pub(super) fn asked(request: Request) -> Message<Machine> {
    static ASKED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = ASKED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    Message::Request {
        id: super::event_id(&[&n.to_be_bytes()]),
        request,
    }
}

/// A submit of the head of the place `work` as number `number`.
pub(super) fn submit(work: &str, number: u64) -> queue::Submit {
    let from = Submitter {
        agent: format!("agent-{work}"),
        worktree: work.into(),
        path: None,
        head: None,
        host: Some("one".into()),
        session: None,
    };
    let head = Rev::new(format!("{work}-{number}"));
    queue::Submit {
        read: reading::ReadAt {
            tip: Some(Rev::new("b0")),
            recorded: Some(Rev::new("b0")),
            reading: 1,
        },
        managed: true,
        heads: vec![queue::Head {
            name: work.into(),
            session: Session {
                head: head.clone(),
                from,
                dirty: Vec::new(),
                detached: false,
            },
            submitted: SubmittedHead {
                head,
                from_remote: false,
                copy: None,
            },
            subject: Some(format!("The work of {work}")),
            number,
            id: super::event_id(&[work.as_bytes(), &number.to_be_bytes()]),
            launch: None,
            lease: None,
            launch_event: None,
            span: None,
            takes: Vec::new(),
            over: false,
        }],
        unread: Vec::new(),
        after: Vec::new(),
        priority: 0,
        trace: None,
        drive: None,
        starts: false,
        by_id: None,
    }
}
