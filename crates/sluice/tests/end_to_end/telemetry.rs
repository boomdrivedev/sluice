//! What sluice's exporters send to a collector, OTLP over HTTP: the seam's
//! contract with the real OpenTelemetry exporters, against a collector
//! served in the test's process. Which signals go, where, and what each
//! carries are units in `src/telemetry.rs` and in
//! `tests/telemetry_logs.rs`, over exporters in memory. Telemetry, once
//! on, is on for the whole process: the test needs nextest's one process
//! for each test.

use std::cell::Cell;
use std::process::Command;

use clap::Parser;
use sluice::instance::HostTelemetry;
use sluice::telemetry::{Choices, Settings, Telemetry};
use sluice::{run, Cli, Pause, FAILED};
use sluice_fakes::Fakes;

use crate::support;

const BRANCH: &str = "bolt/telemetry";

struct Rounds(Cell<usize>);

impl Pause for Rounds {
    fn pause(&self) -> bool {
        self.0.set(self.0.get() + 1);
        assert!(self.0.get() < 50, "waited too long");
        true
    }
}

/// The table's collector takes each signal sluice sends, protobuf over HTTP
/// at `/v1/<signal>`, as the service the table names and at sluice's
/// release; none of the caller's OTLP settings reach it, and the caller's
/// collector is sent nothing
/// (`sluices-telemetry-is-the-hosts-own-setting`).
#[test]
fn telemetry_goes_to_the_tables_collector_as_otlp_over_http() {
    support::in_kit(|kit| {
        let mut c = Command::new("sluice");
        support::isolated(&mut c, &kit);
        // But the user's scratch folder, in which this test makes no place:
        // it goes with the kit, and a sluice that another test of this
        // process starts later could not make it.
        let user = sluice::profiles::places::USER_SCRATCH_VAR;
        for (k, v) in c.get_envs().filter(|(k, _)| *k != user) {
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
        let ok = |_: &support::http::Request| (200, Vec::new(), String::new());
        let table = support::fake_http::Fake::start(ok);
        let session = support::fake_http::Fake::start(ok);
        std::env::set_var("OTEL_EXPORTER_OTLP_ENDPOINT", session.url());
        std::env::set_var("OTEL_EXPORTER_OTLP_HEADERS", "x-session=s3cr3t-session");
        std::env::set_var("OTEL_EXPORTER_OTLP_PROTOCOL", "grpc");
        let settings = Settings::choose(
            Choices::default(),
            Some(&HostTelemetry {
                send: Some(true),
                collector: Some(table.url().to_string()),
                service: Some("sluice-under-test".into()),
                ..HostTelemetry::default()
            }),
            "host-a",
            std::env::vars(),
        );
        let telemetry = Telemetry::start(&settings).unwrap();

        let f = Fakes::new();
        f.world.init(
            BRANCH,
            &[
                (
                    ".config/sluice.toml",
                    "[branches.\"bolt/*\"]\nrequired = [\"#gate\"]\n",
                ),
                ("tests/t_a.py", "t"),
            ],
        );
        f.world.task("tests:t-a", "tests/");
        f.world.fails_with("tests:t-a", "tests/t_a.py", "broken");
        let head = f
            .world
            .work(&f.world.tip(BRANCH), &[("tests/t_a.py", Some("broken"))]);
        f.world.session("unit/a", "agent-a", &head);
        let cli =
            Cli::try_parse_from(["sluice", "submit", BRANCH, "--worktree", "unit/a"]).unwrap();
        let exit = run(
            cli,
            f.seams(),
            &support::FakeHost::new(f.world.clone(), 0),
            &(),
            &(),
            &f.clock,
            &Rounds(Cell::new(0)),
            &mut Vec::new(),
        )
        .unwrap();
        assert_eq!(exit, FAILED);
        telemetry.finish();

        let seen = table.requests();
        for path in ["/v1/traces", "/v1/metrics", "/v1/logs"] {
            let r = seen
                .iter()
                .find(|r| r.path == path)
                .unwrap_or_else(|| panic!("nothing to {path}: {seen:?}"));
            assert_eq!(r.method, "POST");
            assert_eq!(r.header("content-type"), Some("application/x-protobuf"));
        }
        let traces = seen.iter().find(|r| r.path == "/v1/traces").unwrap();
        for text in [
            "sluice-under-test",
            "sluice.revision",
            sluice::REVISION,
            "sluice.build",
            sluice::BUILD,
            "sluice.verdict",
        ] {
            assert!(traces.body.contains(text), "no {text} in the traces sent");
        }
        for r in &seen {
            assert_eq!(r.header("x-session"), None, "{r:?}");
        }
        let elsewhere = session.requests();
        assert!(elsewhere.is_empty(), "{elsewhere:?}");
    });
}
