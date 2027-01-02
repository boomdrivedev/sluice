//! What sluice sends through the exporters it sets up: a failure's output as an
//! OTLP log record under the span of the round that read the verdict, scrubbed,
//! as much of it as the host asks and none at `off`; a failed preview's, and
//! sluice's warnings; a round's spans, how they nest and what they carry; a
//! collector whose absence fails nothing; and each signal made only while
//! OpenTelemetry's own settings leave it on. What goes to a collector over HTTP
//! is the contract test `tests/end_to_end/telemetry.rs`. It is a
//! program of its own, and each test runs alone in a process: the exporters'
//! subscriber is the process's, and a test sets its process's environment.

/// The parts of the tests' support that these tests take.
mod support {
    pub mod fake_host;
    pub mod isolation;
    pub mod kit;

    pub use fake_host::*;
    pub use isolation::*;
    pub use kit::*;
}

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::process::Command;

use clap::Parser;
use opentelemetry::logs::{AnyValue, Severity};
use opentelemetry::trace::{SpanId, TraceId};
use opentelemetry::Value;
use opentelemetry_sdk::logs::{InMemoryLogExporter, SdkLogRecord};
use opentelemetry_sdk::trace::{InMemorySpanExporter, SpanData};
use sluice::telemetry::{Caller, Choices, Logs, Settings as Chosen, Telemetry};
use sluice::{run, Cli, Followed, Opened, Pause, PullRequests, FAILED, LANDED};
use sluice_core::{Clock, Seams, SubmitHead, SubmitRefusal, OUTPUT};
use sluice_fakes::Fakes;

const BRANCH: &str = "bolt/telemetry";

const POLICY: &str = "[branches.\"bolt/*\"]\nrequire = [\"#gate\"]\nparallel = 4\ntrust = [\"open\", \"sandbox\", \"container\"]\n\n\
[preview]\ncommand = [\"./preview\"]\n";

struct Rounds(Cell<usize>);

impl Pause for Rounds {
    fn pause(&self) -> bool {
        self.0.set(self.0.get() + 1);
        assert!(self.0.get() < 50, "waited too long");
        true
    }
}

/// This test's process made as the test needs it: cargo-nextest runs each
/// test in a process of its own, so the test changes its own environment.
/// It takes the environment that every command a test starts takes
/// ([`support::isolated`]) in the test's kit, with none of the host's
/// `OTEL_*` or `SLUICE_OTEL*` and a collector no one answers at.
fn alone(kit: &weir_resident::kit::Kit) {
    let mut c = Command::new("sluice");
    support::isolated(&mut c, kit);
    for (k, v) in c.get_envs() {
        match v {
            Some(v) => std::env::set_var(k, v),
            None => std::env::remove_var(k),
        }
    }
    for (k, _) in std::env::vars() {
        if k.starts_with("OTEL_") || k.starts_with("SLUICE_OTEL") {
            std::env::remove_var(k);
        }
    }
    std::env::set_var("OTEL_EXPORTER_OTLP_ENDPOINT", nobody());
}

/// A collector's address that no one answers at: no connection is made
/// to port 0.
fn nobody() -> String {
    "http://127.0.0.1:0".to_string()
}

/// The settings a command given `--otel` and `choices` chooses on a host
/// with no `[telemetry]`, named `host-a`, in this process's environment.
fn asked(choices: Choices) -> Chosen {
    let choices = Choices {
        otel: Some(true),
        ..choices
    };
    Chosen::choose(choices, None, "host-a", std::env::vars())
}

/// The settings `asked` chooses at `logs`.
fn at(logs: Logs) -> Chosen {
    asked(Choices {
        logs: Some(logs),
        ..Choices::default()
    })
}

/// Telemetry sending spans and, unless `logs` is off, logs to memory.
fn start(logs: Logs) -> (Telemetry, InMemorySpanExporter, InMemoryLogExporter) {
    let spans = InMemorySpanExporter::default();
    let records = InMemoryLogExporter::default();
    let telemetry =
        Telemetry::start_with(&at(logs), Some(spans.clone()), Some(records.clone())).unwrap();
    (telemetry, spans, records)
}

/// A branch whose `tests:t-a` fails once `tests/t_a.py` is broken.
fn setup() -> Fakes {
    let f = Fakes::new();
    f.world.init(
        BRANCH,
        &[
            (".config/sluice.toml", POLICY),
            ("lib/a.py", "a"),
            ("tests/t_a.py", "t"),
        ],
    );
    f.world.task("tests:t-a", "tests/");
    f.world.fails_with("tests:t-a", "tests/t_a.py", "broken");
    f
}

/// `sluice <args>` over the fakes, its pull requests from `pulls`.
fn sluice(f: &Fakes, pulls: &dyn PullRequests, args: &[&str]) -> i32 {
    under(f, pulls, args, None)
}

/// `sluice <args>` over the fakes, started under `caller`'s trace context.
fn under(f: &Fakes, pulls: &dyn PullRequests, args: &[&str], caller: Option<Caller>) -> i32 {
    let cli = Cli::try_parse_from(std::iter::once("sluice").chain(args.iter().copied())).unwrap();
    let cli = Cli { caller, ..cli };
    run(
        cli,
        f.seams(),
        &support::FakeHost::new(f.world.clone(), 0),
        &(),
        pulls,
        &f.clock,
        &Rounds(Cell::new(0)),
        &mut Vec::new(),
    )
    .unwrap()
}

/// `changes` on the branch's tip, submitted from `worktree`: its exit.
fn submit(f: &Fakes, worktree: &str, changes: &[(&str, Option<&str>)]) -> i32 {
    submit_under(f, worktree, changes, None)
}

/// `changes` on the branch's tip, submitted from `worktree` under
/// `caller`'s trace context: its exit.
fn submit_under(
    f: &Fakes,
    worktree: &str,
    changes: &[(&str, Option<&str>)],
    caller: Option<Caller>,
) -> i32 {
    let head = f.world.work(&f.world.tip(BRANCH), changes);
    f.world.session(worktree, "agent-a", &head);
    under(f, &(), &["submit", BRANCH, "--worktree", worktree], caller)
}

/// The trace and span a caller's context names.
const TRACE: &str = "4bf92f3577b34da6a3ce929d0e0e4736";
const PARENT: &str = "00f067aa0ba902b7";

/// A caller's context, `TRACEPARENT` `00-<TRACE>-<PARENT>-01`.
fn caller() -> Caller {
    Caller::read([("TRACEPARENT", format!("00-{TRACE}-{PARENT}-01"))]).unwrap()
}

/// Pull requests whose forge cannot be read: a round says so as a
/// warning, with what reads as a token in it.
struct Unreadable;

impl PullRequests for Unreadable {
    fn branches(&self, _: Seams<'_>) -> anyhow::Result<Vec<String>> {
        Ok(Vec::new())
    }

    fn intake(&self, _: Seams<'_>, _: &dyn Clock, _: &str) -> anyhow::Result<sluice::Intake> {
        anyhow::bail!("the forge refused ghp_0123456789abcdefghijABCDEFGHIJ012345")
    }

    fn open(
        &self,
        _: Seams<'_>,
        _: &dyn Clock,
        _: &SubmitHead,
        branch: &str,
        _: Option<&str>,
        _: i64,
        _: Option<&str>,
    ) -> anyhow::Result<Result<Opened, SubmitRefusal>> {
        anyhow::bail!("{branch} takes no pull requests")
    }

    fn find(&self, _: Seams<'_>, _: &dyn Clock, _: &str, _: &str) -> anyhow::Result<Option<u64>> {
        Ok(None)
    }

    fn holds(&self, _: Seams<'_>, _: &dyn Clock, branch: &str, _: u64) -> anyhow::Result<bool> {
        anyhow::bail!("{branch} takes no pull requests")
    }

    fn follow(
        &self,
        _: Seams<'_>,
        _: &dyn Clock,
        branch: &str,
        _: u64,
    ) -> anyhow::Result<Followed> {
        anyhow::bail!("{branch} takes no pull requests")
    }
}

fn records(logs: &InMemoryLogExporter) -> Vec<SdkLogRecord> {
    logs.get_emitted_logs()
        .unwrap()
        .into_iter()
        .map(|r| r.record)
        .collect()
}

fn is_output(r: &SdkLogRecord) -> bool {
    r.target().map(|t| t.as_ref()) == Some(OUTPUT)
}

fn body(r: &SdkLogRecord) -> String {
    match r.body() {
        Some(AnyValue::String(s)) => s.as_str().to_string(),
        other => panic!("no body: {other:?}"),
    }
}

fn attr(r: &SdkLogRecord, key: &str) -> Option<String> {
    r.attributes_iter()
        .find(|(k, _)| k.as_str() == key)
        .map(|(_, v)| match v {
            AnyValue::String(s) => s.as_str().to_string(),
            other => format!("{other:?}"),
        })
}

/// The span named `name`.
fn span(spans: &InMemorySpanExporter, name: &str) -> SpanData {
    spans
        .get_finished_spans()
        .unwrap()
        .into_iter()
        .find(|s| s.name == name)
        .unwrap_or_else(|| panic!("no {name} span"))
}

/// The value `span` last recorded for `key`.
fn value(span: &SpanData, key: &str) -> Option<Value> {
    span.attributes
        .iter()
        .rev()
        .find(|kv| kv.key.as_str() == key)
        .map(|kv| kv.value.clone())
}

#[test]
fn a_failure_s_output_is_sent_under_its_verdict_scrubbed() {
    support::in_kit(|kit| {
        alone(&kit);
        // What the fake check prints begins so: as a secret's value, it is
        // never sent.
        std::env::set_var("SLUICE_TEST_TOKEN", "tests:t-a failed");
        let (telemetry, spans, logs) = start(Logs::Tail);
        let f = setup();
        assert_eq!(
            submit(&f, "unit/a", &[("tests/t_a.py", Some("broken"))]),
            FAILED
        );
        telemetry.flush();

        let records = records(&logs);
        // Only a failure's output and warnings: never a metric's event.
        for r in &records {
            assert!(
                is_output(r) || r.severity_number().is_some_and(|s| s >= Severity::Warn),
                "{r:?}"
            );
        }
        let outputs: Vec<_> = records.iter().filter(|r| is_output(r)).collect();
        assert_eq!(outputs.len(), 1, "{records:?}");
        let out = outputs[0];
        assert!(body(out).starts_with("[redacted] in "), "{out:?}");
        assert_eq!(attr(out, "sluice.task").as_deref(), Some("tests:t-a"));
        assert_eq!(attr(out, "sluice.branch").as_deref(), Some(BRANCH));
        for key in [
            "sluice.candidate",
            "sluice.submissions",
            "sluice.bytes",
            "sluice.replayed",
        ] {
            assert!(attr(out, key).is_some(), "no {key}: {out:?}");
        }
        // Sending changes nothing of the copy that is kept.
        let kept = attr(out, "sluice.kept").expect("where the output is kept");
        let text = f.world.kept_log(&kept).expect("the kept output");
        assert!(text.starts_with("tests:t-a failed in "), "{text}");

        let verdict = span(&spans, "sluice.verdict");
        let ids = out.trace_context().expect("the record's trace context");
        assert_eq!(ids.trace_id, verdict.span_context.trace_id());
        assert_eq!(ids.span_id, verdict.span_context.span_id());
        // Sent as the service sluice, naming the revision and the build that
        // ran; the test's own executable has no package, so it names no
        // version (`a-tool-reads-its-version-from-the-package-that-installed-it`).
        let resource = &logs.get_emitted_logs().unwrap()[0].resource;
        for (key, want) in [
            ("service.name", Some("sluice")),
            ("service.version", None),
            ("sluice.revision", Some(sluice::REVISION)),
            ("sluice.build", Some(sluice::BUILD)),
        ] {
            let got = resource.get(&opentelemetry::Key::from_static_str(key));
            assert_eq!(got.map(|v| v.to_string()).as_deref(), want, "{key}");
        }
        telemetry.finish();
    });
}

/// At `summary` a failure's record names its task and where its output is
/// kept, never the output; a warning is sent whole, scrubbed.
#[test]
fn a_summary_says_where_the_output_is_kept_and_a_warning_is_sent_whole() {
    support::in_kit(|kit| {
        alone(&kit);
        let (telemetry, _, logs) = start(Logs::Summary);
        let f = setup();
        assert_eq!(
            submit(&f, "unit/a", &[("tests/t_a.py", Some("broken"))]),
            FAILED
        );
        assert_eq!(sluice(&f, &Unreadable, &["step", BRANCH]), LANDED);
        telemetry.flush();

        let records = records(&logs);
        let outputs: Vec<_> = records.iter().filter(|r| is_output(r)).collect();
        assert_eq!(outputs.len(), 1, "{records:?}");
        let kept = attr(outputs[0], "sluice.kept").expect("where the output is kept");
        assert_eq!(
            body(outputs[0]),
            format!("tests:t-a failed; its output is kept at {kept}")
        );
        let warnings: Vec<_> = records
            .iter()
            .filter(|r| r.severity_number() == Some(Severity::Warn))
            .collect();
        assert_eq!(warnings.len(), 1, "{records:?}");
        // A step says each cause its round's intake met, as what it asked
        // and the words it was refused with.
        assert_eq!(
            body(warnings[0]),
            format!(
                "sluice: warning: taking in {BRANCH}'s pull requests: {BRANCH}'s pull requests: \
                 the forge refused [redacted]"
            )
        );
        telemetry.finish();
    });
}

/// A preview whose command failed sends its output once, when it is
/// released.
#[test]
fn a_failed_preview_s_output_is_sent_when_it_is_released() {
    support::in_kit(|kit| {
        alone(&kit);
        let (telemetry, _, logs) = start(Logs::Summary);
        let f = setup();
        f.world.preview_fails(true);
        let rev = f.world.tip(BRANCH);
        let code = sluice(&f, &(), &["preview", BRANCH, rev.as_str(), "--wait"]);
        assert_eq!(code, FAILED);
        let name = format!("preview/{}", &rev.as_str()[..12]);
        assert_eq!(f.world.preview_releases(), vec![(name.clone(), true)]);
        telemetry.flush();

        let records = records(&logs);
        let outputs: Vec<_> = records.iter().filter(|r| is_output(r)).collect();
        assert_eq!(outputs.len(), 1, "{records:?}");
        assert_eq!(attr(outputs[0], "sluice.preview"), Some(name.clone()));
        assert_eq!(attr(outputs[0], "sluice.branch").as_deref(), Some(BRANCH));
        assert_eq!(body(outputs[0]), format!("preview {name} failed"));
        telemetry.finish();
    });
}

/// At `off` no record is sent at all: neither a failure's output nor a
/// warning.
#[test]
fn at_off_no_log_record_is_sent() {
    support::in_kit(|kit| {
        alone(&kit);
        let (telemetry, spans, logs) = start(Logs::Off);
        let f = setup();
        assert_eq!(
            submit(&f, "unit/a", &[("tests/t_a.py", Some("broken"))]),
            FAILED
        );
        assert_eq!(sluice(&f, &Unreadable, &["step", BRANCH]), LANDED);
        telemetry.flush();
        assert!(records(&logs).is_empty());
        span(&spans, "sluice.verdict");
        telemetry.finish();
    });
}

/// A round's spans carry what they are of: the branch, the submissions
/// and the candidate, the executor and whether it confines, and a
/// verdict's outcome and how many tasks ran and replayed.
#[test]
fn a_round_s_spans_carry_what_they_are_of() {
    support::in_kit(|kit| {
        alone(&kit);
        let (telemetry, spans, _) = start(Logs::Off);
        let f = setup();
        assert_eq!(
            submit(&f, "unit/a", &[("tests/t_a.py", Some("broken"))]),
            FAILED
        );
        telemetry.flush();

        let round = span(&spans, "sluice.round");
        assert_eq!(value(&round, "sluice.branch"), Some(BRANCH.into()));
        let start = span(&spans, "sluice.start");
        let verdict = span(&spans, "sluice.verdict");
        for key in ["sluice.branch", "sluice.submissions", "sluice.candidate"] {
            assert!(value(&start, key).is_some(), "no {key} on sluice.start");
            assert!(value(&verdict, key).is_some(), "no {key} on sluice.verdict");
        }
        assert!(value(&start, "sluice.executor").is_some());
        assert_eq!(value(&verdict, "sluice.executor"), Some("open".into()));
        assert_eq!(value(&verdict, "sluice.confined"), Some(false.into()));
        assert_eq!(value(&verdict, "sluice.outcome"), Some("failed".into()));
        let count = |key| value(&verdict, key).map(|v| v.to_string());
        assert_eq!(count("sluice.ran").as_deref(), Some("1"));
        assert_eq!(count("sluice.replayed").as_deref(), Some("0"));
        let blame = span(&spans, "sluice.blame");
        assert!(value(&blame, "sluice.candidate").is_some());
        telemetry.finish();
    });
}

/// Each round is one trace of its own, rooted at `sluice.round`: its
/// recover, decide and perform beneath it, and what it forms, starts,
/// reads, blames and lands beneath those.
#[test]
fn a_round_is_one_trace_rooted_at_sluice_round() {
    support::in_kit(|kit| {
        alone(&kit);
        let (telemetry, spans, _) = start(Logs::Off);
        let f = setup();
        assert_eq!(
            submit(&f, "unit/a", &[("tests/t_a.py", Some("broken"))]),
            FAILED
        );
        assert_eq!(
            submit(&f, "unit/b", &[("lib/a.py", Some("changed"))]),
            LANDED
        );
        telemetry.flush();

        let all = spans.get_finished_spans().unwrap();
        let by_id: HashMap<SpanId, &SpanData> =
            all.iter().map(|s| (s.span_context.span_id(), s)).collect();
        // The span `s` is beneath, in its own trace.
        let parent = |s: &SpanData| {
            let p = by_id
                .get(&s.parent_span_id)
                .unwrap_or_else(|| panic!("{} has no parent: {s:?}", s.name));
            assert_eq!(
                p.span_context.trace_id(),
                s.span_context.trace_id(),
                "{} is not in {}'s trace",
                s.name,
                p.name
            );
            p.name.to_string()
        };
        let named =
            |name: &str| -> Vec<&SpanData> { all.iter().filter(|s| s.name == name).collect() };

        let rounds = named("sluice.round");
        for round in &rounds {
            assert_eq!(round.parent_span_id, SpanId::INVALID, "{round:?}");
        }
        let traces: HashSet<TraceId> = rounds.iter().map(|r| r.span_context.trace_id()).collect();
        assert_eq!(traces.len(), rounds.len(), "two rounds share a trace");

        let phases = ["sluice.recover", "sluice.decide", "sluice.perform"];
        for phase in phases {
            let found = named(phase);
            assert!(!found.is_empty(), "no {phase} span");
            for s in found {
                assert_eq!(parent(s), "sluice.round");
            }
        }
        for step in [
            "sluice.form",
            "sluice.start",
            "sluice.verdict",
            "sluice.blame",
            "sluice.land",
        ] {
            let found = named(step);
            assert!(!found.is_empty(), "no {step} span");
            for s in found {
                let p = parent(s);
                assert!(phases.contains(&p.as_str()), "{step} is beneath {p}");
            }
        }
        telemetry.finish();
    });
}

/// A submit started under a caller's context sends one `sluice submit` span
/// in the caller's trace, beneath the caller's span and holding its exit;
/// one started under none sends none
/// (`a-command-nests-its-span-under-its-callers-trace-context`). Each round
/// it waits on is a trace of its own, nested under no command.
#[test]
fn a_command_nests_under_its_caller_s_trace() {
    support::in_kit(|kit| {
        alone(&kit);
        let (telemetry, spans, _) = start(Logs::Off);
        let f = setup();
        assert_eq!(
            submit_under(
                &f,
                "unit/a",
                &[("tests/t_a.py", Some("broken"))],
                Some(caller())
            ),
            FAILED
        );
        assert_eq!(
            submit(&f, "unit/b", &[("lib/a.py", Some("changed"))]),
            LANDED
        );
        telemetry.flush();

        let all = spans.get_finished_spans().unwrap();
        let named: Vec<&SpanData> = all.iter().filter(|s| s.name == "sluice submit").collect();
        assert_eq!(named.len(), 1, "{all:?}");
        let command = named[0];
        assert_eq!(command.span_context.trace_id().to_string(), TRACE);
        assert_eq!(command.parent_span_id.to_string(), PARENT);
        assert_eq!(
            value(command, "sluice.exit"),
            Some(Value::I64(FAILED.into()))
        );
        assert!(!all.iter().any(|s| s.name == "sluice.command"), "{all:?}");

        let rounds: Vec<&SpanData> = all.iter().filter(|s| s.name == "sluice.round").collect();
        assert!(rounds.len() >= 2, "{rounds:?}");
        let mut traces = HashSet::new();
        for round in &rounds {
            assert_eq!(round.parent_span_id, SpanId::INVALID, "{round:?}");
            let trace = round.span_context.trace_id();
            assert_ne!(trace.to_string(), TRACE, "{round:?}");
            assert!(traces.insert(trace), "two rounds share a trace");
        }
        telemetry.finish();
    });
}

/// Each `sluice.start` and `sluice.verdict` span of a combination links to
/// the context each of its submissions kept, naming the submission; a
/// submission that kept none gets no link
/// (`a-round-links-to-each-submissions-trace-context`).
#[test]
fn a_round_links_to_the_trace_its_work_was_submitted_under() {
    support::in_kit(|kit| {
        alone(&kit);
        let (telemetry, spans, _) = start(Logs::Off);
        let f = setup();
        let tip = f.world.tip(BRANCH);
        let one = f.world.work(&tip, &[("tests/t_a.py", Some("one"))]);
        f.world.session("unit/a", "agent-a", &one);
        let args = ["submit", BRANCH, "--worktree", "unit/a", "--no-wait"];
        assert_eq!(under(&f, &(), &args, Some(caller())), LANDED);
        let two = f.world.work(&tip, &[("tests/t_b.py", Some("two"))]);
        f.world.session("unit/b", "agent-b", &two);
        let args = ["submit", BRANCH, "--worktree", "unit/b"];
        assert_eq!(under(&f, &(), &args, None), LANDED);
        telemetry.flush();

        let all = spans.get_finished_spans().unwrap();
        let mut seen = 0;
        for s in all
            .iter()
            .filter(|s| s.name == "sluice.start" || s.name == "sluice.verdict")
        {
            let holds = |id: u64| {
                value(s, "sluice.submissions")
                    .is_some_and(|v| v.to_string().contains(&id.to_string()))
            };
            assert!(holds(1), "{s:?}");
            let links: Vec<(String, String, Vec<String>)> = s
                .links
                .iter()
                .map(|l| {
                    (
                        l.span_context.trace_id().to_string(),
                        l.span_context.span_id().to_string(),
                        l.attributes
                            .iter()
                            .map(|kv| format!("{}={}", kv.key, kv.value))
                            .collect(),
                    )
                })
                .collect();
            assert_eq!(
                links,
                [(
                    TRACE.to_string(),
                    PARENT.to_string(),
                    vec!["sluice.submission=1".to_string()]
                )],
                "{} of {:?}",
                s.name,
                value(s, "sluice.submissions")
            );
            seen += 1;
        }
        // A combination holding both was started and read.
        let both = all.iter().any(|s| {
            s.name == "sluice.verdict"
                && value(s, "sluice.submissions").is_some_and(|v| v.to_string() == "[1, 2]")
        });
        assert!(both, "{all:?}");
        assert!(seen >= 2, "{all:?}");
        telemetry.finish();
    });
}

/// Each submission that lands sends one `sluice.submission` span, from its
/// submission to its end, as the span its record's `span` names
/// (`each-step-is-a-span-of-the-tool-that-keeps-it`): one made under a
/// caller's context in that trace, beneath the caller's span, and one made
/// under none the root of a trace of its own; each `landed`, its seconds
/// waiting and under test summing to its length.
#[test]
fn a_submission_s_life_is_a_span_in_the_trace_it_was_submitted_under() {
    support::in_kit(|kit| {
        alone(&kit);
        let (telemetry, spans, _) = start(Logs::Off);
        let f = setup();
        let tip = f.world.tip(BRANCH);
        let one = f.world.work(&tip, &[("tests/t_a.py", Some("one"))]);
        f.world.session("unit/a", "agent-a", &one);
        let args = ["submit", BRANCH, "--worktree", "unit/a"];
        assert_eq!(under(&f, &(), &args, Some(caller())), LANDED);
        let two = f
            .world
            .work(&f.world.tip(BRANCH), &[("tests/t_b.py", Some("two"))]);
        f.world.session("unit/b", "agent-b", &two);
        let args = ["submit", BRANCH, "--worktree", "unit/b"];
        assert_eq!(under(&f, &(), &args, None), LANDED);
        telemetry.flush();

        let all = spans.get_finished_spans().unwrap();
        let lives: Vec<&SpanData> = all
            .iter()
            .filter(|s| s.name == "sluice.submission")
            .collect();
        assert_eq!(lives.len(), 2, "{all:?}");
        let life = |n: i64| {
            *lives
                .iter()
                .find(|s| value(s, "sluice.submission") == Some(Value::I64(n)))
                .unwrap_or_else(|| panic!("no life of #{n} in {lives:?}"))
        };
        let (first, second) = (life(1), life(2));
        assert_eq!(first.span_context.trace_id().to_string(), TRACE);
        assert_eq!(first.parent_span_id.to_string(), PARENT);
        assert_eq!(second.parent_span_id, SpanId::INVALID, "{second:?}");
        assert_ne!(second.span_context.trace_id().to_string(), TRACE);
        let sluice = sluice_core::Sluice::new(f.seams(), &f.clock);
        for (n, span) in [(1, first), (2, second)] {
            let record = sluice.state_on(BRANCH, n).unwrap().expect("its record");
            let named = record
                .span
                .as_deref()
                .unwrap_or_else(|| panic!("#{n} names no span"));
            let named = sluice::telemetry::traceparent(named).expect("its span reads");
            assert_eq!(span.span_context.trace_id(), named.trace_id(), "#{n}");
            assert_eq!(span.span_context.span_id(), named.span_id(), "#{n}");
            assert_eq!(span.start_time, time(&record.submitted), "#{n}");
            assert_eq!(value(span, "sluice.outcome"), Some("landed".into()));
            let seconds = |key: &str| match value(span, key) {
                Some(Value::F64(v)) => v,
                other => panic!("{key} of #{n}: {other:?}"),
            };
            let length = span
                .end_time
                .duration_since(span.start_time)
                .unwrap()
                .as_secs_f64();
            assert!(length > 0.0, "#{n}");
            let sum = seconds("sluice.waited_seconds") + seconds("sluice.tested_seconds");
            assert!((sum - length).abs() < 1e-9, "#{n}: {sum} of {length}");
        }
        telemetry.finish();
    });
}

/// A submission made under a caller's context that is tested, passes and
/// lands sends one span for each of its steps, intake, combine, gate and
/// land, in that order, each beneath its `sluice.submission` span in the
/// caller's trace and starting where the one before it ended, the first at
/// its submission and the last at its landing, each naming what came next
/// (`each-step-is-a-span-of-the-tool-that-keeps-it`).
#[test]
fn a_submission_s_steps_are_spans_beneath_its_life() {
    support::in_kit(|kit| {
        alone(&kit);
        let (telemetry, spans, _) = start(Logs::Off);
        let f = setup();
        let tip = f.world.tip(BRANCH);
        let one = f.world.work(&tip, &[("tests/t_a.py", Some("one"))]);
        f.world.session("unit/a", "agent-a", &one);
        let args = ["submit", BRANCH, "--worktree", "unit/a"];
        assert_eq!(under(&f, &(), &args, Some(caller())), LANDED);
        telemetry.flush();

        let all = spans.get_finished_spans().unwrap();
        let life = span(&spans, "sluice.submission");
        let steps: Vec<&SpanData> = ["intake", "combine", "gate", "land"]
            .iter()
            .map(|step| {
                let name = format!("sluice.submission.{step}");
                let named: Vec<&SpanData> = all.iter().filter(|s| s.name == name).collect();
                assert_eq!(named.len(), 1, "{name} in {all:?}");
                named[0]
            })
            .collect();
        let record = sluice_core::Sluice::new(f.seams(), &f.clock)
            .state_on(BRANCH, 1)
            .unwrap()
            .expect("its record");
        assert_eq!(steps[0].start_time, time(&record.submitted));
        assert_eq!(steps[3].end_time, life.end_time, "the last at its landing");
        for pair in steps.windows(2) {
            assert_eq!(
                pair[1].start_time, pair[0].end_time,
                "{} starts where {} ended",
                pair[1].name, pair[0].name
            );
        }
        let nexts: Vec<Option<Value>> = steps.iter().map(|s| value(s, "sluice.next")).collect();
        assert_eq!(
            nexts,
            ["combine", "gate", "land", "landed"].map(|n| Some(n.into()))
        );
        for step in &steps {
            assert_eq!(
                step.span_context.trace_id().to_string(),
                TRACE,
                "{}",
                step.name
            );
            assert_eq!(step.span_context.trace_id(), life.span_context.trace_id());
            assert_eq!(
                step.parent_span_id,
                life.span_context.span_id(),
                "{} beneath its life",
                step.name
            );
            assert_eq!(value(step, "sluice.submission"), Some(Value::I64(1)));
            assert!(step.events.is_empty(), "{step:?}");
        }
        telemetry.finish();
    });
}

/// A branch with three checks, `tests:t-a`, `tests:t-b` and `tests:t-c`,
/// each reading its own folder, and a worktree `unit/a` whose head
/// changes each, `tests:t-b`'s so it fails; the runner answers
/// `tests:t-c` from an earlier run and times each.
fn three_checks() -> Fakes {
    let f = Fakes::new();
    f.world.init(
        BRANCH,
        &[
            (".config/sluice.toml", POLICY),
            ("tests/a/t.py", "a"),
            ("tests/b/t.py", "b"),
            ("tests/c/t.py", "c"),
        ],
    );
    for (task, path) in [
        ("tests:t-a", "tests/a/"),
        ("tests:t-b", "tests/b/"),
        ("tests:t-c", "tests/c/"),
    ] {
        f.world.task(task, path);
    }
    f.world.fails_with("tests:t-b", "tests/b/t.py", "broken");
    f.world.replays("tests:t-c");
    f.world
        .times("tests:t-a", "2026-11-18T12:00:01Z", "2026-11-18T12:00:04Z");
    f.world
        .times("tests:t-b", "2026-11-18T12:00:02Z", "2026-11-18T12:00:06Z");
    f.world
        .times("tests:t-c", "2026-11-18T12:00:00Z", "2026-11-18T12:00:01Z");
    let head = f.world.work(
        &f.world.tip(BRANCH),
        &[
            ("tests/a/t.py", Some("a2")),
            ("tests/b/t.py", Some("broken")),
            ("tests/c/t.py", Some("c2")),
        ],
    );
    f.world.session("unit/a", "agent-a", &head);
    f
}

/// An RFC 3339 time as the system's.
fn time(time: &str) -> std::time::SystemTime {
    chrono::DateTime::parse_from_rfc3339(time).unwrap().into()
}

/// The value of `key` among `attributes`.
fn named(attributes: &[opentelemetry::KeyValue], key: &str) -> Option<String> {
    attributes
        .iter()
        .find(|kv| kv.key.as_str() == key)
        .map(|kv| kv.value.to_string())
}

/// An exec started under a caller's context holds, under its `sluice exec`
/// span, a `sluice.check` span for each check its run ran, over the times
/// its runner gave and with the report's outcome, and none for a check
/// answered from an earlier run; its span holds the branch and how many ran
/// and were replayed.
#[test]
fn an_exec_s_span_holds_each_check_it_ran() {
    support::in_kit(|kit| {
        alone(&kit);
        let (telemetry, spans, _) = start(Logs::Off);
        let f = three_checks();
        let args = ["exec", BRANCH, "--worktree", "unit/a"];
        assert_eq!(under(&f, &(), &args, Some(caller())), FAILED);
        telemetry.flush();

        let exec = span(&spans, "sluice exec");
        assert_eq!(exec.span_context.trace_id().to_string(), TRACE);
        assert_eq!(exec.parent_span_id.to_string(), PARENT);
        assert_eq!(value(&exec, "sluice.branch"), Some(BRANCH.into()));
        let count = |key| value(&exec, key).map(|v| v.to_string());
        assert_eq!(count("sluice.ran").as_deref(), Some("2"));
        assert_eq!(count("sluice.replayed").as_deref(), Some("1"));

        let mut checks: Vec<_> = spans
            .get_finished_spans()
            .unwrap()
            .into_iter()
            .filter(|s| s.name == "sluice.check")
            .map(|s| {
                assert_eq!(s.parent_span_id, exec.span_context.span_id(), "{s:?}");
                assert_eq!(
                    s.span_context.trace_id(),
                    exec.span_context.trace_id(),
                    "{s:?}"
                );
                (
                    named(&s.attributes, "sluice.task").unwrap_or_default(),
                    named(&s.attributes, "sluice.outcome").unwrap_or_default(),
                    s.start_time,
                    s.end_time,
                )
            })
            .collect();
        checks.sort_by(|a, b| a.0.cmp(&b.0));
        assert_eq!(
            checks,
            [
                (
                    "tests:t-a".to_string(),
                    "pass".to_string(),
                    time("2026-11-18T12:00:01Z"),
                    time("2026-11-18T12:00:04Z")
                ),
                (
                    "tests:t-b".to_string(),
                    "fail".to_string(),
                    time("2026-11-18T12:00:02Z"),
                    time("2026-11-18T12:00:06Z")
                ),
            ]
        );
        telemetry.finish();
    });
}

/// A command `sluice exec` runs after `--` is its run's one check, its span
/// named by the command's words with what reads as a secret `[redacted]`,
/// as a log's body is.
#[test]
fn an_exec_s_command_is_one_check_named_scrubbed() {
    support::in_kit(|kit| {
        alone(&kit);
        let (telemetry, spans, _) = start(Logs::Off);
        let f = three_checks();
        let token = "ghp_0123456789abcdefghijABCDEFGHIJ012345";
        let command = ["env", &format!("API_TOKEN={token}"), "true"].map(String::from);
        f.world.times(
            &sluice::exec::shell_line(&command),
            "2026-11-18T12:00:01Z",
            "2026-11-18T12:00:02Z",
        );
        let args = [
            &["exec", BRANCH, "--worktree", "unit/a", "--"][..],
            &command.each_ref().map(String::as_str),
        ]
        .concat();
        assert_eq!(under(&f, &(), &args, Some(caller())), LANDED);
        telemetry.flush();

        let checks: Vec<SpanData> = spans
            .get_finished_spans()
            .unwrap()
            .into_iter()
            .filter(|s| s.name == "sluice.check")
            .collect();
        assert_eq!(checks.len(), 1, "{checks:?}");
        let task = named(&checks[0].attributes, "sluice.task").unwrap_or_default();
        assert!(task.contains("[redacted]"), "{task}");
        assert!(!task.contains(token), "{task}");
        telemetry.finish();
    });
}

/// `OTEL_SDK_DISABLED=true` leaves telemetry off as if it were never asked
/// for: no signal has a provider, so nothing is made or sent, a run gets
/// nothing of it, and a failure fails as it does with telemetry off.
#[test]
fn with_the_sdk_disabled_nothing_is_sent() {
    support::in_kit(|kit| {
        alone(&kit);
        std::env::set_var("OTEL_SDK_DISABLED", "true");
        let telemetry = Telemetry::start(&at(Logs::Tail)).unwrap();
        assert!(!sluice::telemetry::on());
        assert!(sluice::telemetry::run_env(&[("sluice.place", "p")]).is_empty());
        let f = setup();
        assert_eq!(
            submit(&f, "unit/a", &[("tests/t_a.py", Some("broken"))]),
            FAILED
        );
        telemetry.finish();
    });
}

/// With traces off no span is made, so a failure's record goes with no
/// trace or span id.
#[test]
fn with_traces_off_a_failure_s_record_names_no_span() {
    support::in_kit(|kit| {
        alone(&kit);
        std::env::set_var("OTEL_TRACES_EXPORTER", "none");
        let (telemetry, spans, logs) = start(Logs::Summary);
        let f = setup();
        assert_eq!(
            submit(&f, "unit/a", &[("tests/t_a.py", Some("broken"))]),
            FAILED
        );
        telemetry.flush();

        let made = spans.get_finished_spans().unwrap();
        assert!(made.is_empty(), "{made:?}");
        let records = records(&logs);
        let outputs: Vec<_> = records.iter().filter(|r| is_output(r)).collect();
        assert_eq!(outputs.len(), 1, "{records:?}");
        assert_eq!(
            attr(outputs[0], "sluice.task").as_deref(),
            Some("tests:t-a")
        );
        assert!(outputs[0].trace_context().is_none(), "{:?}", outputs[0]);
        telemetry.finish();
    });
}

/// A collector that cannot be reached loses what was held and fails
/// nothing: the submission lands as it would with telemetry off.
#[test]
fn a_collector_out_of_reach_fails_nothing() {
    support::in_kit(|kit| {
        alone(&kit);
        let telemetry = Telemetry::start(&at(Logs::Tail)).unwrap();
        let f = setup();
        assert_eq!(
            submit(&f, "unit/a", &[("lib/a.py", Some("changed"))]),
            LANDED
        );
        telemetry.finish();
    });
}
