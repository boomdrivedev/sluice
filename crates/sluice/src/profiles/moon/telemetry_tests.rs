//! The `moon` runner while telemetry is on: moon runs with
//! `--otel`. Over a fake of what the runner asks moon before it runs
//! anything, so it starts no process. Telemetry is the process's, so this
//! unit runs in a process of its own, as nextest runs each test.

use std::collections::BTreeMap;
use std::time::Duration;

use crate::profiles::checks::Context;
use crate::profiles::moon::{Asks, Moon};
use crate::telemetry::{Choices, Logs, Settings as Chosen, Telemetry};
use opentelemetry_sdk::logs::InMemoryLogExporter;
use opentelemetry_sdk::trace::InMemorySpanExporter;
use sluice_seams::{Limits, Place, Rev, RunRequest, Settings};

/// What moon answers the runner's one ask before a run: its tasks.
struct OneTask;

impl Asks for OneTask {
    fn moon(
        &self,
        args: &[&str],
        _env: &[(&str, &str)],
        _input: Option<&[u8]>,
    ) -> anyhow::Result<Vec<u8>> {
        assert_eq!(args, ["query", "tasks"]);
        Ok(
            br#"{"tasks":{"a":{"test":{"target":"a:test","tags":["check-fast"],"options":{}}}}}"#
                .to_vec(),
        )
    }

    fn changed(&self, base: &str, head: &str) -> anyhow::Result<Vec<String>> {
        panic!("a run with no revision to read since asked git for {base}..{head}");
    }
}

#[test]
fn moon_runs_with_otel_while_telemetry_is_on() {
    crate::in_kit(|kit, programs| {
        // A collector no one answers at: no connection is made to port 0.
        std::env::set_var("OTEL_EXPORTER_OTLP_ENDPOINT", "http://127.0.0.1:0");
        // This binary runs with the host's environment: a host, or a sluice
        // run, that turns OpenTelemetry's signals off would leave telemetry
        // off here.
        for setting in [
            "OTEL_SDK_DISABLED",
            "OTEL_TRACES_EXPORTER",
            "OTEL_METRICS_EXPORTER",
            "OTEL_LOGS_EXPORTER",
        ] {
            std::env::remove_var(setting);
        }
        // Chosen as a command given `--otel --otel-logs off` chooses on a host
        // with no `[telemetry]`, so the environment says where it goes.
        let settings = Chosen::choose(
            Choices {
                otel: Some(true),
                logs: Some(Logs::Off),
                ..Choices::default()
            },
            None,
            "host-a",
            std::env::vars(),
        );
        let telemetry = Telemetry::start_with(
            &settings,
            Some(InMemorySpanExporter::default()),
            None::<InMemoryLogExporter>,
        )
        .unwrap();

        let scratch = kit.state();
        let request = RunRequest {
            place: Place {
                name: "p1".into(),
                path: scratch.to_path_buf(),
                tmp: scratch.join("tmp"),
                env: Default::default(),
            },
            revision: Rev::new("0".repeat(40)),
            required: vec!["#check-fast".into()],
            since: None,
            always: Vec::new(),
            beyond: Vec::new(),
            limit: Some(Duration::from_secs(60)),
            limits: Limits::default(),
            tests: Settings::new(),
            command: None,
            replay: true,
            listing: None,
            system: None,
            signed: false,
        };
        let env = BTreeMap::new();
        // The plan asks moon through `OneTask`, so it runs no command through
        // the context's programs, the kit's scripted call, which answers none.
        let cx = Context {
            request: &request,
            env: &env,
            toolchain: None,
            jobs: 2,
            programs: &programs,
            caches: &[],
        };
        let argv = Moon.plan_by(&cx, &OneTask).unwrap().argv.expect("a run");
        assert_eq!(argv[..4], ["moon", "--otel", "exec", "a:test"], "{argv:?}");
        telemetry.finish();
    })
}
