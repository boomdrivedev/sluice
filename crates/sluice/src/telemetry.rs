//! OpenTelemetry for sluice: off unless the host's own settings,
//! `[telemetry]`, or a command's own `--otel` or `SLUICE_OTEL` turn it on,
//! then the core's `tracing` spans and metric events exported over
//! OTLP/HTTP to the table's collector, else wherever the standard
//! `OTEL_EXPORTER_OTLP_*` variables say
//! (`sluices-telemetry-is-the-hosts-own-setting`). A command's own choice
//! is for that command alone, over the table ([`Settings::choose`]).
//! Telemetry decides nothing, and nothing reads it back. An exporter that
//! cannot be built is said once on stderr, with its signal and why
//! ([`Exporters::build`]), and one that fails to send is silent.
//!
//! OpenTelemetry's own settings turn it, or one signal, off again, as its
//! SDK environment variables specification reads them: `OTEL_SDK_DISABLED`
//! at `true` every signal, and `OTEL_TRACES_EXPORTER`,
//! `OTEL_METRICS_EXPORTER` or `OTEL_LOGS_EXPORTER` at `none` that one
//! alone; they never turn on a signal the table turns off. A signal
//! turned off is never built.
//!
//! A run's checks get what sluice sends: its collector and the traces and
//! logs it sends, its resource attributes and, in
//! `OTEL_RESOURCE_ATTRIBUTES`, the trace and span of the round that
//! started them, so what they export is found beside the round; and the
//! W3C `TRACEPARENT`, for a tool that reads it to nest its spans under the
//! start. They never get metrics: `OTEL_METRICS_EXPORTER=none`, with a
//! table or without, so the run's ids on their resource ride on no metric
//! (`a-runs-checks-get-traces-and-logs-and-never-metrics`).
//!
//! Logs: a failed check's output, which the core emits once where it keeps
//! it, and sluice's own warnings and errors, sent as OTLP log records under
//! the span they were emitted in. The host's `[telemetry] logs`, or a
//! command's `SLUICE_OTEL_LOGS`, says how much of the output goes: none, a
//! summary naming where it is kept, or its end scrubbed of what reads as a
//! secret. The kept copy on disk is the record; a record lost on the way is
//! never sent again.

use std::collections::{BTreeMap, HashMap};
use std::ffi::OsStr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use std::time::Duration;

use anyhow::Result;
use opentelemetry::logs::{AnyValue, LogRecord as _};
use opentelemetry::propagation::{Extractor, TextMapPropagator};
use opentelemetry::trace::{SpanContext, SpanId, TraceContextExt, TraceId, TracerProvider as _};
use opentelemetry::InstrumentationScope;
use opentelemetry_appender_tracing::layer::OpenTelemetryTracingBridge;
use opentelemetry_otlp::{
    ExporterBuildError, LogExporter, MetricExporter, Protocol, SpanExporter, WithExportConfig,
};
use opentelemetry_sdk::error::OTelSdkResult;
use opentelemetry_sdk::logs::{self, LogProcessor, SdkLogRecord, SdkLoggerProvider};
use opentelemetry_sdk::metrics::exporter::PushMetricExporter;
use opentelemetry_sdk::metrics::{Instrument, SdkMeterProvider, Stream};
use opentelemetry_sdk::propagation::TraceContextPropagator;
use opentelemetry_sdk::trace::{IdGenerator, RandomIdGenerator, SdkTracer, SdkTracerProvider};
use opentelemetry_sdk::Resource;
use sluice_core::records::WayBack;
use sluice_core::{BYTES, OUTPUT, SECONDS};
use sluice_seams::LOG_LIMIT;
use tracing_opentelemetry::{MetricsLayer, OpenTelemetrySpanExt};
use tracing_subscriber::filter::filter_fn;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::Layer;

use crate::instance::HostTelemetry;

static ON: AtomicBool = AtomicBool::new(false);

/// The settings telemetry started under, which a run's environment is
/// built from.
static SENT: OnceLock<Settings> = OnceLock::new();

/// The tracer telemetry started, while traces go, which an exec's check
/// spans are built with, over the times their runner gave.
static TRACER: OnceLock<SdkTracer> = OnceLock::new();

/// How much of a failed check's output is sent: the flag and the host's
/// `[telemetry] logs` read one set of words.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum Logs {
    /// No logs at all.
    Off,
    /// Which task failed and where its output is kept; never the output.
    Summary,
    /// The summary's fields and the output's end, scrubbed.
    Tail,
}

/// Which signals OpenTelemetry's own settings leave on, as its SDK
/// environment variables specification reads them:
/// `OTEL_SDK_DISABLED` at `true` turns every signal off, and
/// `OTEL_TRACES_EXPORTER`, `OTEL_METRICS_EXPORTER` or `OTEL_LOGS_EXPORTER`
/// at `none` turns that one alone off, each value read trimmed and without
/// its ASCII case. Any other value, or none, leaves a signal on: the
/// environment only turns a signal off, never on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Signals {
    traces: bool,
    metrics: bool,
    logs: bool,
}

impl Signals {
    /// The signals `env`, as name and value pairs, leaves on.
    fn read(env: impl Iterator<Item = (String, String)>) -> Signals {
        let mut on = Signals {
            traces: true,
            metrics: true,
            logs: true,
        };
        let mut disabled = false;
        for (name, value) in env {
            let is = |word: &str| value.trim().eq_ignore_ascii_case(word);
            match name.as_str() {
                "OTEL_SDK_DISABLED" => disabled = is("true"),
                "OTEL_TRACES_EXPORTER" => on.traces = !is("none"),
                "OTEL_METRICS_EXPORTER" => on.metrics = !is("none"),
                "OTEL_LOGS_EXPORTER" => on.logs = !is("none"),
                _ => {}
            }
        }
        if disabled {
            return Signals {
                traces: false,
                metrics: false,
                logs: false,
            };
        }
        on
    }
}

/// The service sluice reports as where neither the command nor the host's
/// table names one.
pub const SERVICE: &str = "sluice";

/// The most of a failed check's output sent at `tail`, in bytes, where
/// neither the command nor the host's table says.
pub const TAIL: usize = 8192;

/// What a command was given of telemetry: its own flag, else its
/// `SLUICE_OTEL*` variable, each `None` where it was given neither, so
/// the host's `[telemetry]` holds.
///
/// A session's command sends them with its request, and `sluice host`
/// chooses that command's telemetry by them
/// (`sluices-telemetry-is-the-hosts-own-setting`).
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Choices {
    /// `--otel`, `SLUICE_OTEL`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub otel: Option<bool>,
    /// `--otel-service-name`, `SLUICE_OTEL_SERVICE_NAME`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub service: Option<String>,
    /// `--otel-logs`, `SLUICE_OTEL_LOGS`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logs: Option<Logs>,
    /// `--otel-logs-limit`, `SLUICE_OTEL_LOGS_LIMIT`, in bytes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logs_limit: Option<usize>,
}

impl Choices {
    /// Whether the command chose nothing, so the host's `[telemetry]`
    /// holds.
    pub fn is_empty(&self) -> bool {
        *self == Choices::default()
    }
}

/// The telemetry a command sends, chosen once as it starts
/// (`sluices-telemetry-is-the-hosts-own-setting`): each setting the
/// command's own choice, else the host's `[telemetry]`, else sluice's
/// default; the signals both the table and OpenTelemetry's variables leave
/// on; and the environment as it was when chosen, which everything sluice
/// reads of it is read from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    /// Whether telemetry is asked for.
    pub send: bool,
    /// The service sluice reports as.
    pub service: String,
    /// How much of a failed check's output is sent.
    pub logs: Logs,
    /// At `tail`, the most of a failed check's output sent, in bytes.
    pub limit: usize,
    /// The table's collector, an `http://` address, where it names one.
    collector: Option<String>,
    /// The table's `attributes`; `None` where the host has no table.
    table: Option<BTreeMap<String, String>>,
    /// The host's own name.
    host: String,
    /// The signals the table and OpenTelemetry's variables leave on.
    signals: Signals,
    /// The environment as it was when chosen.
    env: Vec<(String, String)>,
    /// sluice's version, as its package names it; `None` where it names
    /// none (`a-tool-reads-its-version-from-the-package-that-installed-it`).
    version: Option<crate::version::Version>,
}

/// The resource sluice sends as: the attributes it names itself, and
/// whether OpenTelemetry's `OTEL_RESOURCE_ATTRIBUTES` and
/// `OTEL_SERVICE_NAME` are read beside them, as they are only where the
/// host has no `[telemetry]`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Named {
    pub pairs: Vec<(String, String)>,
    pub reads_environment: bool,
}

impl Settings {
    /// The settings `choices` and the host's `table` give on the host
    /// named `host`, with `env`, as name and value pairs, the environment
    /// they keep and read: each setting the command's choice, else the
    /// table's, else sluice's default, a command's tail held to 65536
    /// bytes. A signal is on only while the table and OpenTelemetry's
    /// variables both leave it on, and logs only at a level other than
    /// `off`.
    pub fn choose(
        choices: Choices,
        table: Option<&HostTelemetry>,
        host: &str,
        env: impl IntoIterator<Item = (String, String)>,
    ) -> Settings {
        let env: Vec<(String, String)> = env.into_iter().collect();
        let send = choices
            .otel
            .or_else(|| table.and_then(|t| t.send))
            .unwrap_or(false);
        let service = choices
            .service
            .or_else(|| table.and_then(|t| t.service.clone()))
            .unwrap_or_else(|| SERVICE.to_string());
        let logs = choices
            .logs
            .or_else(|| table.and_then(|t| t.logs))
            .unwrap_or(Logs::Summary);
        let limit = choices
            .logs_limit
            .map(|n| n.min(LOG_LIMIT))
            .or_else(|| table.and_then(|t| t.logs_tail_bytes))
            .unwrap_or(TAIL);
        let left = Signals::read(env.iter().cloned());
        let signals = Signals {
            traces: left.traces && table.and_then(|t| t.traces).unwrap_or(true),
            metrics: left.metrics && table.and_then(|t| t.metrics).unwrap_or(true),
            logs: left.logs && logs != Logs::Off,
        };
        Settings {
            send,
            service,
            logs,
            limit,
            collector: table.and_then(|t| t.collector.clone()),
            table: table.map(|t| t.attributes.clone()),
            host: host.to_string(),
            signals,
            env,
            version: crate::version::own().copied(),
        }
    }

    /// The resource sluice sends as. With a table: `service.name`,
    /// `service.version` where sluice's package names a version,
    /// `sluice.revision` and `sluice.build`, so each trace names what ran,
    /// `host.name` unless the table's `attributes` names one, and those, the
    /// environment's read not at all. With none: the same, `host.name`
    /// unless `OTEL_RESOURCE_ATTRIBUTES` names one, the environment's read
    /// beside them as OpenTelemetry reads them.
    pub fn resource(&self) -> Named {
        let mut pairs = vec![("service.name".to_string(), self.service.clone())];
        pairs.extend(
            self.version
                .map(|v| ("service.version".to_string(), v.to_string())),
        );
        pairs.extend([
            ("sluice.revision".to_string(), crate::REVISION.to_string()),
            ("sluice.build".to_string(), crate::BUILD.to_string()),
        ]);
        pairs.extend(self.named());
        Named {
            pairs,
            reads_environment: self.table.is_none(),
        }
    }

    /// The attributes sluice names its host and the table's with:
    /// `host.name`, the host's own name, unless the table's `attributes`,
    /// or with no table `OTEL_RESOURCE_ATTRIBUTES`, names one; then the
    /// table's `attributes`.
    fn named(&self) -> Vec<(String, String)> {
        let names_host = match &self.table {
            Some(attributes) => attributes.contains_key("host.name"),
            None => self.var("OTEL_RESOURCE_ATTRIBUTES").is_some_and(|v| {
                v.split(',')
                    .any(|pair| pair.split('=').next().map(str::trim) == Some("host.name"))
            }),
        };
        let mut pairs = Vec::new();
        if !names_host {
            pairs.push(("host.name".to_string(), self.host.clone()));
        }
        if let Some(attributes) = &self.table {
            pairs.extend(attributes.iter().map(|(k, v)| (k.clone(), v.clone())));
        }
        pairs
    }

    /// `builder`, an exporter's of `signal`, sending to the table's
    /// collector, at its `/v1/<signal>`, protobuf, where it names one; as
    /// it is, reading the environment, where it names none.
    fn to<B: WithExportConfig>(&self, builder: B, signal: &str) -> B {
        match &self.collector {
            Some(collector) => builder
                .with_endpoint(format!("{collector}/v1/{signal}"))
                .with_protocol(Protocol::HttpBinary),
            None => builder,
        }
    }

    /// Of the variables `names`, those of the caller's OTLP exporter
    /// that a table's collector takes the place of: each
    /// `OTEL_EXPORTER_OTLP_*` where the table names a collector, which the
    /// exporters would otherwise read for their headers, timeout and
    /// compression; none where it names none, so the exporters send where
    /// the environment says.
    fn callers_otlp(
        &self,
        names: impl IntoIterator<Item = std::ffi::OsString>,
    ) -> Vec<std::ffi::OsString> {
        match self.collector {
            Some(_) => names
                .into_iter()
                .filter(|n| n.to_string_lossy().starts_with("OTEL_EXPORTER_OTLP_"))
                .collect(),
            None => Vec::new(),
        }
    }

    /// The table's collector, where it names one: sluice's alone.
    pub fn collector(&self) -> Option<&str> {
        self.collector.as_deref()
    }

    /// The value the environment, as chosen, gives `name`.
    fn var(&self, name: &str) -> Option<&str> {
        self.env
            .iter()
            .rev()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }
}

/// The trace context a command was started under, as its caller gave it in
/// `TRACEPARENT` and, where given, `TRACESTATE`: the caller's span,
/// remote, and its `TRACEPARENT` as W3C writes it, which a submission
/// keeps. It names only where sluice's spans nest: whether sluice sends is
/// never read from it
/// (`a-command-nests-its-span-under-its-callers-trace-context`).
#[derive(Clone, Debug, PartialEq)]
pub struct Caller {
    /// The caller's span, read as a remote span context.
    pub context: SpanContext,
    /// Its `TRACEPARENT` as W3C writes it.
    pub traceparent: String,
}

impl Caller {
    /// The context `env`, as name and value pairs, gives in `TRACEPARENT`
    /// and `TRACESTATE`, read by OpenTelemetry's W3C trace context
    /// propagator over the names its environment carrier gives them;
    /// `None` where `TRACEPARENT` is missing or does not read as W3C's
    /// trace context, said nowhere.
    pub fn read<K, V>(env: impl IntoIterator<Item = (K, V)>) -> Option<Caller>
    where
        K: AsRef<OsStr>,
        V: AsRef<OsStr>,
    {
        let mut carried = HashMap::new();
        for (name, value) in env {
            let name = name.as_ref().to_str();
            if let (Some(name @ ("TRACEPARENT" | "TRACESTATE")), Some(value)) =
                (name, value.as_ref().to_str())
            {
                carried.insert(name.to_string(), value.to_string());
            }
        }
        let context = extract(&Variables(carried))?;
        let mut written = HashMap::new();
        TraceContextPropagator::new().inject_context(
            &opentelemetry::Context::new().with_remote_span_context(context.clone()),
            &mut written,
        );
        Some(Caller {
            traceparent: written.remove("traceparent")?,
            context,
        })
    }
}

/// Run a command named by `words`, as `sluice --help` lists them, in its
/// `caller`'s trace: started under a caller's context, a span,
/// `sluice.command` named by its words, whose parent is set to the caller's
/// span before anything beneath it starts, entered for the command's whole
/// run, and holding `sluice.exit`, the command's exit, as it returns,
/// `INTERNAL` where it fails. It is sent only while telemetry sends traces;
/// started under none, the command makes no span of its own
/// (`a-command-nests-its-span-under-its-callers-trace-context`). An `exec`
/// records `sluice.branch`, `sluice.ran` and `sluice.replayed` on it.
pub fn command(
    caller: Option<&Caller>,
    words: &str,
    run: impl FnOnce() -> Result<i32>,
) -> Result<i32> {
    let Some(caller) = caller else {
        return run();
    };
    let span = tracing::info_span!(
        parent: None,
        "sluice.command",
        otel.name = words,
        sluice.exit = tracing::field::Empty,
        sluice.branch = tracing::field::Empty,
        sluice.ran = tracing::field::Empty,
        sluice.replayed = tracing::field::Empty,
    );
    let _ = span
        .set_parent(opentelemetry::Context::new().with_remote_span_context(caller.context.clone()));
    let ran = span.in_scope(run);
    let exit = match &ran {
        Ok(code) => *code,
        Err(_) => crate::INTERNAL,
    };
    span.record("sluice.exit", exit);
    ran
}

/// A check an exec's run ran, with its outcome and the times its runner
/// gave it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Check {
    /// The check, as the run's report names it.
    pub task: String,
    /// `pass` or `fail`, the report's.
    pub outcome: &'static str,
    pub started: std::time::SystemTime,
    pub ended: std::time::SystemTime,
}

/// Beneath `parent`, an exec's span, a `sluice.check` span for each of
/// `checks`, from its start to its end, with `sluice.task` and
/// `sluice.outcome`. A check's name is scrubbed as a log's body is, over
/// the environment the settings were chosen from, so a command after `--`
/// that carries a secret names its span with `[redacted]` in its place, and
/// a task's name goes as it is. They carry times sluice did not see, so
/// they are built with the tracer telemetry started, under `parent`'s
/// context; nothing is sent while traces do not go, or where `parent` is no
/// span of a trace.
pub fn checks(parent: &tracing::Span, checks: &[Check]) {
    use opentelemetry::trace::{Span as _, Tracer as _};
    let (Some(tracer), Some(settings)) = (tracer(), sent()) else {
        return;
    };
    let tracer = &tracer;
    let cx = parent.context();
    if !cx.span().span_context().is_valid() {
        return;
    }
    let secrets = crate::scrub::Scrub::new(settings.env.iter().cloned());
    for check in checks {
        let mut span = tracer
            .span_builder("sluice.check")
            .with_start_time(check.started)
            .with_attributes(vec![
                opentelemetry::KeyValue::new("sluice.task", secrets.scrub(&check.task)),
                opentelemetry::KeyValue::new("sluice.outcome", check.outcome),
            ])
            .start_with_context(tracer, &cx);
        span.end_with_timestamp(check.ended);
    }
}

/// A submission's life, sent while traces go with the tracer telemetry
/// started, linked to the span current where its end was written.
fn send_life(life: &sluice_core::life::Life) {
    if let Some(tracer) = TRACER.get() {
        life_span(tracer, life, &tracing::Span::current());
    }
}

thread_local! {
    /// The trace and span ids the span being built on this thread takes,
    /// where a record names them ([`named`]).
    static NAMED: std::cell::Cell<Option<(TraceId, SpanId)>> = const { std::cell::Cell::new(None) };
}

/// The ids each span sluice's tracer builds takes: those a record names,
/// for the one span built under [`named`], else the SDK's random ones. The
/// SDK makes its own ids whatever a span's builder names, so a submission's
/// life takes the ids its record named this way (the design of
/// `sluice-traces-each-submission`, decision 4).
#[derive(Debug, Default)]
pub struct NamedIds(RandomIdGenerator);

impl IdGenerator for NamedIds {
    fn new_trace_id(&self) -> TraceId {
        NAMED
            .with(std::cell::Cell::get)
            .map_or_else(|| self.0.new_trace_id(), |(trace, _)| trace)
    }

    fn new_span_id(&self) -> SpanId {
        NAMED
            .with(std::cell::Cell::get)
            .map_or_else(|| self.0.new_span_id(), |(_, span)| span)
    }
}

/// `build` run with `ids`, where given, the ids of the span it builds with
/// a tracer whose provider takes [`NamedIds`]; none are named once it
/// returns, or unwinds.
fn named<R>(ids: Option<(TraceId, SpanId)>, build: impl FnOnce() -> R) -> R {
    struct Unname;
    impl Drop for Unname {
        fn drop(&mut self) {
            NAMED.with(|n| n.set(None));
        }
    }
    NAMED.with(|n| n.set(ids));
    let _unname = Unname;
    build()
}

/// `life` as one span, `sluice.submission`, built with `tracer` from its
/// submission to the write that landed or withdrew it
/// (`each-step-is-a-span-of-the-tool-that-keeps-it@0c76ac19c11d`), with the
/// trace and span ids its record's `span` names, so each of its steps' spans
/// is beneath it; where the record names none, with a span id of its own.
/// Its parent is the trace it kept, as [`traceparent`] reads it; where it
/// kept none, or that does not read, it roots a trace of its own, never
/// nesting under the span current where it ended. It links to `ending`, the
/// span that ended it, where that span is sent. It names the way back that
/// sent its work back, and only a blame makes it an error: a conflict and a
/// run with no outcome are named and never its failure.
pub fn life_span<T: opentelemetry::trace::Tracer>(
    tracer: &T,
    life: &sluice_core::life::Life,
    ending: &tracing::Span,
) {
    use opentelemetry::trace::{Link, Span as _, Status};
    use opentelemetry::KeyValue;
    let time = |t: &str| {
        chrono::DateTime::parse_from_rfc3339(t)
            .ok()
            .map(std::time::SystemTime::from)
    };
    let parent = match life.trace.as_deref().and_then(traceparent) {
        Some(kept) => opentelemetry::Context::new().with_remote_span_context(kept),
        None => opentelemetry::Context::new(),
    };
    let ended = ending.context();
    let links = Some(ended.span().span_context().clone())
        .filter(|c| c.is_valid())
        .map(|c| vec![Link::with_context(c)])
        .unwrap_or_default();
    let mut attributes = vec![
        KeyValue::new("sluice.repository", life.repository.clone()),
        KeyValue::new("sluice.branch", life.branch.clone()),
        KeyValue::new("sluice.submission", life.submission as i64),
        KeyValue::new("sluice.head", life.head.clone()),
        KeyValue::new("sluice.work", life.work.clone()),
        KeyValue::new("sluice.agent", life.agent.clone()),
        KeyValue::new("sluice.outcome", life.outcome),
        KeyValue::new("sluice.waited_seconds", life.waited_seconds),
        KeyValue::new("sluice.tested_seconds", life.tested_seconds),
        KeyValue::new("sluice.no_outcome", i64::from(life.no_outcome)),
    ];
    if let Some(way) = life.sent_back {
        attributes.push(KeyValue::new("sluice.sent_back", way));
    }
    let mut builder = tracer
        .span_builder("sluice.submission")
        .with_links(links)
        .with_attributes(attributes);
    if let Some(start) = time(&life.submitted) {
        builder = builder.with_start_time(start);
    }
    let own = life
        .span
        .as_deref()
        .and_then(traceparent)
        .map(|own| (own.trace_id(), own.span_id()));
    let mut span = named(own, || builder.start_with_context(tracer, &parent));
    if life.sent_back == Some(WayBack::Blamed.word()) {
        span.set_status(Status::error("blamed"));
    }
    match time(&life.ended) {
        Some(end) => span.end_with_timestamp(end),
        None => span.end(),
    }
}

/// A submission's step, sent while traces go with the tracer telemetry
/// started, linked to the span current where its end was written.
fn send_step(step: &sluice_core::life::Step) {
    if let Some(tracer) = TRACER.get() {
        step_span(tracer, step, &tracing::Span::current());
    }
}

/// `step` as one span, `sluice.submission.<step>`, built with `tracer` from
/// the time its submission moved into it to the write that moved it out,
/// its parent the span its submission's record names, so it is beneath the
/// submission's life (the design of `sluice-traces-each-submission`,
/// decisions 4, 5 and 6; `each-step-is-a-span-of-the-tool-that-keeps-it`).
/// It holds `sluice.repository`, `sluice.branch`, `sluice.submission` and
/// `sluice.next`, what came next, and links to `ending`, the span that
/// ended it, where that span is sent. Each way back that left its
/// submission in it is one event at its first time, with `sluice.times`,
/// how many times it came; a way back that sent its work back, `blamed` or
/// `conflicting`, is an event at its end, and only `blamed` makes it an
/// error. A step whose submission's record names no span is not sent.
pub fn step_span<T: opentelemetry::trace::Tracer>(
    tracer: &T,
    step: &sluice_core::life::Step,
    ending: &tracing::Span,
) {
    use opentelemetry::trace::{Link, Span as _, Status};
    use opentelemetry::KeyValue;
    let Some(life) = step.span.as_deref().and_then(traceparent) else {
        return;
    };
    let time = |t: &str| {
        chrono::DateTime::parse_from_rfc3339(t)
            .ok()
            .map(std::time::SystemTime::from)
    };
    let parent = opentelemetry::Context::new().with_remote_span_context(life);
    let ended = ending.context();
    let links = Some(ended.span().span_context().clone())
        .filter(|c| c.is_valid())
        .map(|c| vec![Link::with_context(c)])
        .unwrap_or_default();
    let mut builder = tracer
        .span_builder(format!("sluice.submission.{}", step.step))
        .with_links(links)
        .with_attributes(vec![
            KeyValue::new("sluice.repository", step.repository.clone()),
            KeyValue::new("sluice.branch", step.branch.clone()),
            KeyValue::new("sluice.submission", step.submission as i64),
            KeyValue::new("sluice.next", step.next),
        ]);
    if let Some(start) = time(&step.since) {
        builder = builder.with_start_time(start);
    }
    let mut span = builder.start_with_context(tracer, &parent);
    for way in &step.ways_back {
        let attributes = vec![KeyValue::new("sluice.times", i64::from(way.times))];
        match time(&way.first) {
            Some(at) => span.add_event_with_timestamp(way.name.word(), at, attributes),
            None => span.add_event(way.name.word(), attributes),
        }
    }
    let end = time(&step.ended);
    let sent_back = [WayBack::Blamed, WayBack::Conflicting]
        .into_iter()
        .find(|w| w.word() == step.next);
    if let Some(way) = sent_back {
        match end {
            Some(at) => span.add_event_with_timestamp(way.word(), at, Vec::new()),
            None => span.add_event(way.word(), Vec::new()),
        }
    }
    if sent_back == Some(WayBack::Blamed) {
        span.set_status(Status::error("blamed"));
    }
    match end {
        Some(end) => span.end_with_timestamp(end),
        None => span.end(),
    }
}

/// `span` linked to the span `trace`, a `TRACEPARENT` a submission kept,
/// names (`a-round-links-to-each-submissions-trace-context`), the link
/// holding `sluice.submission`, its number; a text that does not read adds
/// nothing.
fn link(span: &tracing::Span, trace: &str, submission: u64) {
    if let Some(context) = traceparent(trace) {
        span.add_link_with_attributes(
            context,
            vec![opentelemetry::KeyValue::new(
                "sluice.submission",
                submission as i64,
            )],
        );
    }
}

/// A submission's own span, as the write that makes it names it, whatever
/// telemetry sends (the design of `sluice-traces-each-submission`, decision
/// 2): a `TRACEPARENT` in the trace `kept` names, with its flags, where it
/// reads as [`traceparent`] reads it, else in a new trace, sampled; and a
/// new span id. Each new id is from the system's random source, as a
/// preview's id is, and never all zero.
pub fn submission_span(kept: Option<&str>) -> String {
    use rand_core::RngCore as _;
    let kept = kept.and_then(traceparent);
    let trace = kept
        .as_ref()
        .map(SpanContext::trace_id)
        .unwrap_or_else(|| loop {
            let mut bytes = [0u8; 16];
            rand_core::OsRng.fill_bytes(&mut bytes);
            let id = TraceId::from_bytes(bytes);
            if id != TraceId::INVALID {
                break id;
            }
        });
    let span = loop {
        let mut bytes = [0u8; 8];
        rand_core::OsRng.fill_bytes(&mut bytes);
        let id = SpanId::from_bytes(bytes);
        if id != SpanId::INVALID {
            break id;
        }
    };
    let flags = kept.map_or(1, |k| k.trace_flags().to_u8());
    format!("00-{trace}-{span}-{flags:02x}")
}

/// The span a `TRACEPARENT` kept as text names, read as [`Caller::read`]
/// reads one, with no trace state; `None` where it does not read.
pub fn traceparent(text: &str) -> Option<SpanContext> {
    extract(&Variables(HashMap::from([(
        "TRACEPARENT".to_string(),
        text.to_string(),
    )])))
}

/// The remote span context W3C's propagator reads from `carrier`.
fn extract(carrier: &Variables) -> Option<SpanContext> {
    let cx = TraceContextPropagator::new().extract(carrier);
    let span = cx.span();
    let context = span.span_context();
    context.is_valid().then(|| context.clone())
}

/// Environment variables as OpenTelemetry's environment carrier names
/// them: a propagator's field in upper case.
struct Variables(HashMap<String, String>);

impl Extractor for Variables {
    fn get(&self, key: &str) -> Option<&str> {
        self.0.get(&key.to_ascii_uppercase()).map(String::as_str)
    }

    fn keys(&self) -> Vec<&str> {
        self.0.keys().map(String::as_str).collect()
    }
}

/// The meter provider sluice's metrics are sent through, to `exporter`
/// with `resource`: each instrument [`SECONDS`] names declared with the
/// unit `s`, OpenTelemetry's own name for seconds, and each [`BYTES`] names
/// with `By`, its name for bytes, by a view, since the core's and the host
/// process's metric events are `tracing`'s and name no unit.
pub fn meter_provider<E: PushMetricExporter>(exporter: E, resource: Resource) -> SdkMeterProvider {
    SdkMeterProvider::builder()
        .with_periodic_exporter(exporter)
        .with_resource(resource)
        .with_view(|i: &Instrument| {
            let unit = if SECONDS.contains(&i.name()) {
                "s"
            } else if BYTES.contains(&i.name()) {
                "By"
            } else {
                return None;
            };
            Stream::builder().with_unit(unit).build().ok()
        })
        .build()
}

/// The exporters, flushed by [`Telemetry::finish`] before sluice exits:
/// a provider for each signal left on, and none for a signal turned off.
pub struct Telemetry {
    traces: Option<SdkTracerProvider>,
    metrics: Option<SdkMeterProvider>,
    logs: Option<SdkLoggerProvider>,
}

/// Install ring as this process's rustls provider, where none is, as every
/// client of sluice's takes it, before an exporter builds its HTTP client:
/// that client reads the process's default, which no crate's features
/// choose once a dependency turns on reqwest's `rustls-no-provider`, as
/// weir-attach does for its own client, which it gives ring itself.
fn tls() {
    let _ = rustls::crypto::ring::default_provider().install_default();
}

/// The exporter of each signal, for a command and for `sluice host` alike:
/// none for a signal that is off, or whose exporter could not be built.
struct Exporters {
    traces: Option<SpanExporter>,
    metrics: Option<MetricExporter>,
    logs: Option<LogExporter>,
}

impl Exporters {
    /// The exporters of the signals `on`, each sending where `settings`
    /// say. The one place that builds any, so no signal's fault can go
    /// unsaid: those that could not be built are said in one line on
    /// stderr, each signal with why, and whoever asked goes on without
    /// them.
    fn build(settings: &Settings, on: Signals) -> Exporters {
        tls();
        let mut unbuilt: Vec<String> = Vec::new();
        let mut failed = |signal: &str, e: ExporterBuildError| {
            unbuilt.push(format!("{signal} ({e})"));
        };
        let traces = on.traces.then(|| {
            settings
                .to(SpanExporter::builder().with_http(), "traces")
                .build()
        });
        let traces = traces.and_then(|b| b.map_err(|e| failed("traces", e)).ok());
        let metrics = on.metrics.then(|| {
            settings
                .to(MetricExporter::builder().with_http(), "metrics")
                .build()
        });
        let metrics = metrics.and_then(|b| b.map_err(|e| failed("metrics", e)).ok());
        let logs = on.logs.then(|| {
            settings
                .to(LogExporter::builder().with_http(), "logs")
                .build()
        });
        let logs = logs.and_then(|b| b.map_err(|e| failed("logs", e)).ok());
        if !unbuilt.is_empty() {
            // An address can hold a credential, and a value a line's end.
            let secrets = crate::scrub::Scrub::new(settings.env.iter().cloned());
            let why = secrets.scrub(&unbuilt.join(", "));
            let why: Vec<&str> = why.lines().map(str::trim).collect();
            say(&format!(
                "sluice: warning: telemetry cannot send {}",
                why.join(" ")
            ));
        }
        Exporters {
            traces,
            metrics,
            logs,
        }
    }
}

impl Telemetry {
    /// Export from here on as `settings` say: each signal only while they
    /// leave it on, as the service they name, with the resource they give
    /// and as much of a failure's output as they ask.
    /// Where the host's table names a collector, every exporter sends
    /// there, protobuf, and to nowhere else: the caller's
    /// `OTEL_EXPORTER_OTLP_*` are first taken out of this process's
    /// environment, which the exporters would otherwise read for their
    /// headers, timeout and compression. `main` starts telemetry before
    /// any thread of sluice's runs; what sluice itself reads of the
    /// environment is read from the settings' snapshot.
    pub fn start(settings: &Settings) -> Result<Telemetry> {
        tls();
        for name in settings.callers_otlp(std::env::vars_os().map(|(name, _)| name)) {
            std::env::remove_var(name);
        }
        let Exporters {
            traces,
            metrics,
            logs,
        } = Exporters::build(settings, settings.signals);
        Telemetry::begin(settings, traces, metrics, logs)
    }

    /// Telemetry that sends its spans to `spans` and its logs to
    /// `exporter`, each dropped where its signal is off, and its metrics as
    /// `settings` say: [`Telemetry::start`] with those two exporters in
    /// place of its own.
    pub fn start_with<S, E>(
        settings: &Settings,
        spans: Option<S>,
        exporter: Option<E>,
    ) -> Result<Telemetry>
    where
        S: opentelemetry_sdk::trace::SpanExporter + 'static,
        E: logs::LogExporter + 'static,
    {
        let metrics = Signals {
            traces: false,
            logs: false,
            ..settings.signals
        };
        let built = Exporters::build(settings, metrics);
        Telemetry::begin(settings, spans, built.metrics, exporter)
    }

    /// The providers of the signals `settings` leave on, and a subscriber
    /// that layers only theirs: a signal turned off is never built, so
    /// nothing of it is made or sent, and one whose exporter could not be
    /// built is off from here on. With traces off no span has a trace, so
    /// a run gets no `TRACEPARENT` and a failure's record names no span. With none left on, telemetry is off as if never asked
    /// for: no subscriber and [`on`] false.
    fn begin<S, E>(
        settings: &Settings,
        spans: Option<S>,
        metrics: Option<MetricExporter>,
        exporter: Option<E>,
    ) -> Result<Telemetry>
    where
        S: opentelemetry_sdk::trace::SpanExporter + 'static,
        E: logs::LogExporter + 'static,
    {
        let on = settings.signals;
        let spans = spans.filter(|_| on.traces);
        let metrics = metrics.filter(|_| on.metrics);
        let exporter = exporter.filter(|_| on.logs);
        if spans.is_none() && metrics.is_none() && exporter.is_none() {
            return Ok(Telemetry {
                traces: None,
                metrics: None,
                logs: None,
            });
        }
        let named = settings.resource();
        let resource = match named.reads_environment {
            true => Resource::builder(),
            false => Resource::builder_empty(),
        }
        .with_attributes(
            named
                .pairs
                .into_iter()
                .map(|(k, v)| opentelemetry::KeyValue::new(k, v)),
        )
        .build();
        let traces = spans.map(|spans| {
            SdkTracerProvider::builder()
                .with_id_generator(NamedIds::default())
                .with_batch_exporter(spans)
                .with_resource(resource.clone())
                .build()
        });
        let metrics = metrics.map(|metrics| meter_provider(metrics, resource.clone()));
        let logs = exporter.map(|e| {
            SdkLoggerProvider::builder()
                .with_log_processor(Scrub::new(
                    settings.logs,
                    settings.limit,
                    settings.env.clone(),
                    crate::scrub::given,
                ))
                .with_batch_exporter(e)
                .with_resource(resource)
                .build()
        });
        // Only a failure's output and what sluice warns of become logs:
        // never a metric's event.
        let bridge = logs.as_ref().map(|l| {
            OpenTelemetryTracingBridge::new(l).with_filter(filter_fn(|m| {
                m.is_event() && (m.target() == OUTPUT || *m.level() <= tracing::Level::WARN)
            }))
        });
        let subscriber = tracing_subscriber::registry()
            .with(
                traces
                    .as_ref()
                    .map(|t| tracing_opentelemetry::layer().with_tracer(t.tracer("sluice"))),
            )
            .with(metrics.clone().map(MetricsLayer::new))
            .with(bridge);
        tracing::subscriber::set_global_default(subscriber)?;
        // While traces go, the spans that test a combination link to the
        // context each of its submissions kept
        // (`a-round-links-to-each-submissions-trace-context`), and an
        // exec's check spans are built with the tracer kept.
        if let Some(t) = &traces {
            sluice_core::links::set(link);
            // And each submission's life is sent as a span of its own
            // (`each-entrys-life-is-one-span`).
            sluice_core::life::set(send_life);
            // And each of its steps as a span beneath its life, as the
            // write that ends it stands.
            sluice_core::life::set_step(send_step);
            let _ = TRACER.set(t.tracer("sluice"));
        }
        let _ = SENT.set(Settings {
            signals: Signals {
                traces: traces.is_some(),
                metrics: metrics.is_some(),
                logs: logs.is_some(),
            },
            ..settings.clone()
        });
        ON.store(true, Ordering::SeqCst);
        Ok(Telemetry {
            traces,
            metrics,
            logs,
        })
    }

    /// Send what is held so far, every signal's, and go on: what a
    /// `sluice run` holds is sent where it was sending before it starts
    /// afresh.
    pub fn flush(&self) {
        if let Some(t) = &self.traces {
            let _ = t.force_flush();
        }
        if let Some(m) = &self.metrics {
            let _ = m.force_flush();
        }
        if let Some(l) = &self.logs {
            let _ = l.force_flush();
        }
    }

    /// Whether it sends metrics: a signal left on, with a provider.
    pub fn sends_metrics(&self) -> bool {
        self.metrics.is_some()
    }

    /// Send what is left. A collector that cannot be reached loses it.
    pub fn finish(self) {
        if let Some(t) = self.traces {
            let _ = t.shutdown();
        }
        if let Some(m) = self.metrics {
            let _ = m.shutdown();
        }
        if let Some(l) = self.logs {
            let _ = l.shutdown();
        }
    }
}

/// A line sluice says on stderr, sent as a warning while telemetry sends
/// logs.
pub fn warn(line: &str) {
    say(line);
    tracing::warn!("{line}");
}

/// A line sluice says on stderr, sent as an error while telemetry sends
/// logs.
pub fn error(line: &str) {
    say(line);
    tracing::error!("{line}");
}

thread_local! {
    /// The lines this thread says on stderr, kept while `sluice host`
    /// answers a read on it.
    static CAPTURED: std::cell::RefCell<Option<Vec<String>>> = const { std::cell::RefCell::new(None) };
    /// Where this thread sends each line it says on stderr, as it says
    /// it, while `sluice host` runs a session's command on it.
    static STREAMED: std::cell::RefCell<Option<Box<dyn FnMut(&str)>>> = const { std::cell::RefCell::new(None) };
}

/// Say `line` on stderr, send it where this thread sends its lines, or
/// keep it where this thread keeps them.
pub fn say(line: &str) {
    let sent = STREAMED.with(|c| match c.borrow_mut().as_mut() {
        Some(send) => {
            send(line);
            true
        }
        None => false,
    });
    if sent {
        return;
    }
    let kept = CAPTURED.with(|c| match c.borrow_mut().as_mut() {
        Some(lines) => {
            lines.push(line.to_string());
            true
        }
        None => false,
    });
    if !kept {
        eprintln!("{line}");
    }
}

/// Run `f`, and send each line that it says on stderr on this thread to
/// `send` as it says it: `sluice host` sends them to the client of a
/// session's command.
pub fn streaming<T>(send: Box<dyn FnMut(&str)>, f: impl FnOnce() -> T) -> T {
    let before = STREAMED.with(|c| c.borrow_mut().replace(send));
    let ran = f();
    STREAMED.with(|c| *c.borrow_mut() = before);
    ran
}

/// Run `f`, and keep each line that it says on stderr on this thread:
/// `sluice host` sends them to the client that asked.
pub fn capturing<T>(f: impl FnOnce() -> T) -> (T, Vec<String>) {
    let before = CAPTURED.with(|c| c.borrow_mut().replace(Vec::new()));
    let ran = f();
    let lines = CAPTURED.with(|c| std::mem::replace(&mut *c.borrow_mut(), before));
    (ran, lines.unwrap_or_default())
}

/// What a log record's body is made before it is sent: a failure's output
/// as the level says, and every body scrubbed of what reads as a secret and
/// of the secrets the host's settings give every run, read as each record is
/// sent, since they change under a process.
struct Scrub {
    level: Logs,
    limit: usize,
    /// The environment the settings were chosen from.
    env: Vec<(String, String)>,
    given: Given,
}

/// The variables that the host gives every run.
type Given = fn() -> Result<Vec<(String, String)>>;

/// Its variables counted, never shown.
impl std::fmt::Debug for Scrub {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Scrub")
            .field("level", &self.level)
            .field("limit", &self.limit)
            .field("env", &self.env.len())
            .finish()
    }
}

impl Scrub {
    fn new(level: Logs, limit: usize, env: Vec<(String, String)>, given: Given) -> Scrub {
        Scrub {
            level,
            limit: limit.min(LOG_LIMIT),
            env,
            given,
        }
    }

    /// `text` scrubbed; `None` where the host's settings do not read, so
    /// what they give a run is not known.
    fn whole(&self, text: &str) -> Option<String> {
        let given = (self.given)().ok()?;
        let secrets = crate::scrub::Scrub::with(self.env.iter().cloned(), given.into_iter());
        Some(secrets.scrub(text))
    }

    /// `text`, sluice's own words, scrubbed by what is known.
    fn scrub(&self, text: &str) -> String {
        self.whole(text)
            .unwrap_or_else(|| crate::scrub::Scrub::new(self.env.iter().cloned()).scrub(text))
    }

    /// The body a record of `target` with `body` is sent with.
    fn body(&self, target: &str, body: &str, attr: impl Fn(&str) -> Option<String>) -> String {
        if target != OUTPUT {
            return self.scrub(body);
        }
        let tail = match self.level {
            Logs::Tail => self.whole(body),
            _ => None,
        };
        match tail {
            Some(text) => end(&text, self.limit).to_string(),
            None => {
                let what = attr("sluice.task")
                    .or_else(|| attr("sluice.preview").map(|p| format!("preview {p}")))
                    .unwrap_or_else(|| "a check".into());
                match attr("sluice.kept").filter(|k| !k.is_empty()) {
                    Some(at) => format!("{what} failed; its output is kept at {at}"),
                    None => format!("{what} failed"),
                }
            }
        }
    }
}

impl LogProcessor for Scrub {
    fn emit(&self, record: &mut SdkLogRecord, _: &InstrumentationScope) {
        let Some(AnyValue::String(body)) = record.body() else {
            return;
        };
        let target = record.target().map(|t| t.to_string()).unwrap_or_default();
        let attr = |key: &str| {
            record
                .attributes_iter()
                .find(|(k, _)| k.as_str() == key)
                .map(|(_, v)| match v {
                    AnyValue::String(s) => s.as_str().to_string(),
                    other => format!("{other:?}"),
                })
        };
        let body = self.body(&target, body.as_str(), attr);
        record.set_body(AnyValue::String(body.into()));
    }

    fn force_flush(&self) -> OTelSdkResult {
        Ok(())
    }

    fn shutdown_with_timeout(&self, _: Duration) -> OTelSdkResult {
        Ok(())
    }
}

use crate::scrub::end;

/// Whether this process exports: on this thread, as a command's own
/// telemetry has it where `sluice host` runs the command under it.
pub fn on() -> bool {
    match SCOPED.with(|s| s.borrow().as_ref().map(|s| s.settings.is_some())) {
        Some(on) => on,
        None => ON.load(Ordering::SeqCst),
    }
}

/// A command's own telemetry, on the thread that `sluice host` runs the
/// command on (`sluices-telemetry-is-the-hosts-own-setting`): its settings,
/// `None` where it sends nothing, and its tracer while traces go.
struct Scoped {
    settings: Option<Settings>,
    tracer: Option<SdkTracer>,
}

thread_local! {
    static SCOPED: std::cell::RefCell<Option<Scoped>> = const { std::cell::RefCell::new(None) };
}

/// The settings telemetry sends under on this thread.
fn sent() -> Option<Settings> {
    match SCOPED.with(|s| s.borrow().as_ref().map(|s| s.settings.clone())) {
        Some(settings) => settings,
        None => SENT.get().filter(|_| on()).cloned(),
    }
}

/// The tracer that traces are built with on this thread.
fn tracer() -> Option<SdkTracer> {
    match SCOPED.with(|s| s.borrow().as_ref().map(|s| s.tracer.clone())) {
        Some(tracer) => tracer,
        None => TRACER.get().cloned(),
    }
}

/// Run `f`, a command that `sluice host` runs, under the telemetry that
/// `settings` give it alone, on this thread, since a command's own flag
/// chooses for that command alone
/// (`sluices-telemetry-is-the-hosts-own-setting`): its spans and logs sent
/// where the settings say and nothing else of the host process's, or
/// nothing at all where they send nothing. What it holds is sent as `f`
/// returns. The host's metrics stay the host process's own.
pub fn scoped<T>(settings: &Settings, f: impl FnOnce() -> T) -> T {
    let run = |scoped: Scoped, f: Box<dyn FnOnce() -> T + '_>| {
        let before = SCOPED.with(|s| s.borrow_mut().replace(scoped));
        let ran = f();
        SCOPED.with(|s| *s.borrow_mut() = before);
        ran
    };
    let off = Scoped {
        settings: None,
        tracer: None,
    };
    let built = settings.send.then(|| {
        let own = Signals {
            metrics: false,
            ..settings.signals
        };
        Exporters::build(settings, own)
    });
    let built = built.filter(|b| b.traces.is_some() || b.logs.is_some());
    let Some(Exporters {
        traces: spans,
        logs: exporter,
        ..
    }) = built
    else {
        let none = tracing::subscriber::NoSubscriber::default();
        return tracing::subscriber::with_default(none, || run(off, Box::new(f)));
    };
    let named = settings.resource();
    let resource = match named.reads_environment {
        true => Resource::builder(),
        false => Resource::builder_empty(),
    }
    .with_attributes(
        named
            .pairs
            .into_iter()
            .map(|(k, v)| opentelemetry::KeyValue::new(k, v)),
    )
    .build();
    let traces = spans.map(|spans| {
        SdkTracerProvider::builder()
            .with_batch_exporter(spans)
            .with_resource(resource.clone())
            .build()
    });
    let logs = exporter.map(|e| {
        SdkLoggerProvider::builder()
            .with_log_processor(Scrub::new(
                settings.logs,
                settings.limit,
                settings.env.clone(),
                crate::scrub::given,
            ))
            .with_batch_exporter(e)
            .with_resource(resource)
            .build()
    });
    let bridge = logs.as_ref().map(|l| {
        OpenTelemetryTracingBridge::new(l).with_filter(filter_fn(|m| {
            m.is_event() && (m.target() == OUTPUT || *m.level() <= tracing::Level::WARN)
        }))
    });
    let tracer = traces.as_ref().map(|t| t.tracer("sluice"));
    let subscriber = tracing_subscriber::registry()
        .with(
            tracer
                .clone()
                .map(|t| tracing_opentelemetry::layer().with_tracer(t)),
        )
        .with(bridge);
    let scoped = Scoped {
        settings: Some(Settings {
            signals: Signals {
                traces: traces.is_some(),
                logs: logs.is_some(),
                ..settings.signals
            },
            ..settings.clone()
        }),
        tracer,
    };
    let ran = tracing::subscriber::with_default(subscriber, || run(scoped, Box::new(f)));
    if let Some(t) = traces {
        let _ = t.shutdown();
    }
    if let Some(l) = logs {
        let _ = l.shutdown();
    }
    ran
}

/// What a run's environment takes of telemetry: nothing when it is off;
/// otherwise what sluice sends, built from the settings it started under,
/// never from this process's environment as it is now.
pub fn run_env(attributes: &[(&str, &str)]) -> BTreeMap<String, String> {
    let Some(settings) = sent() else {
        return BTreeMap::new();
    };
    let cx = tracing::Span::current().context();
    let span = cx.span();
    variables(&settings, span.span_context(), attributes)
}

/// A run's telemetry under `settings`, started under the span `ids`, with
/// the run's own `attributes`. With a table: the collector sluice sends to,
/// the table's or else the caller's `OTEL_EXPORTER_OTLP_*`;
/// `OTEL_<SIGNAL>_EXPORTER=none` for each signal sluice does not send; and
/// `OTEL_RESOURCE_ATTRIBUTES` holding sluice's `host.name` and the table's
/// `attributes`, never `service.name`, so a tool reports as itself; no
/// other `OTEL_*`. With none: the caller's `OTEL_*` as they were when
/// chosen, `host.name` added where sluice named the host itself. Either way
/// `OTEL_METRICS_EXPORTER=none`, over the caller's, so a run's tools send
/// their spans and logs and no metrics, and no metric carries the run's ids
/// (`a-runs-checks-get-traces-and-logs-and-never-metrics`); while traces
/// go, the trace and span ids and `TRACEPARENT`; and then the run's own
/// attributes, each value encoded.
fn variables(
    settings: &Settings,
    ids: &opentelemetry::trace::SpanContext,
    attributes: &[(&str, &str)],
) -> BTreeMap<String, String> {
    let caller = |prefix: &'static str| {
        settings
            .env
            .iter()
            .filter(move |(k, _)| k.starts_with(prefix))
            .cloned()
    };
    let named = settings
        .named()
        .into_iter()
        .map(|(k, v)| format!("{k}={}", encode(&v)));
    let (mut env, mut pairs): (BTreeMap<String, String>, Vec<String>) = match &settings.table {
        None => {
            let mut env: BTreeMap<String, String> = caller("OTEL_").collect();
            let pairs = env
                .remove("OTEL_RESOURCE_ATTRIBUTES")
                .into_iter()
                .filter(|s| !s.is_empty())
                .chain(named)
                .collect();
            (env, pairs)
        }
        Some(_) => {
            let mut env: BTreeMap<String, String> = match &settings.collector {
                Some(collector) => BTreeMap::from([
                    ("OTEL_EXPORTER_OTLP_ENDPOINT".into(), collector.clone()),
                    ("OTEL_EXPORTER_OTLP_PROTOCOL".into(), "http/protobuf".into()),
                ]),
                None => caller("OTEL_EXPORTER_OTLP_").collect(),
            };
            let on = settings.signals;
            for (sent, variable) in [
                (on.traces, "OTEL_TRACES_EXPORTER"),
                (on.logs, "OTEL_LOGS_EXPORTER"),
            ] {
                if !sent {
                    env.insert(variable.into(), "none".into());
                }
            }
            (env, named.collect())
        }
    };
    env.insert("OTEL_METRICS_EXPORTER".into(), "none".into());
    if ids.is_valid() {
        let (trace, span) = (ids.trace_id().to_string(), ids.span_id().to_string());
        pairs.push(format!("sluice.trace_id={trace}"));
        pairs.push(format!("sluice.span_id={span}"));
        env.insert(
            "TRACEPARENT".into(),
            format!("00-{trace}-{span}-{:02x}", ids.trace_flags().to_u8()),
        );
    }
    for (k, v) in attributes {
        pairs.push(format!("{k}={}", encode(v)));
    }
    env.insert("OTEL_RESOURCE_ATTRIBUTES".into(), pairs.join(","));
    env
}

/// A resource attribute's value, percent-encoded where the variable's
/// own syntax would read it (W3C baggage octets).
fn encode(v: &str) -> String {
    let mut s = String::new();
    for b in v.bytes() {
        match b {
            b',' | b'=' | b';' | b'%' | b'"' | b'\\' | 0..=0x20 | 0x7f.. => {
                s.push_str(&format!("%{b:02X}"))
            }
            _ => s.push(b as char),
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every time the core gives in seconds is sent declared in `s`, and a
    /// count with no unit.
    #[test]
    fn a_time_is_sent_in_seconds() {
        use opentelemetry_sdk::metrics::InMemoryMetricExporter;
        let exporter = InMemoryMetricExporter::default();
        let provider = meter_provider(exporter.clone(), Resource::builder_empty().build());
        let subscriber = tracing_subscriber::registry().with(MetricsLayer::new(provider.clone()));
        tracing::subscriber::with_default(subscriber, || {
            let (repository, branch) = ("acme/app", "main");
            tracing::info!(
                histogram.sluice.submission.landed_after = 3.5f64,
                sluice.repository = repository,
                sluice.branch = branch,
            );
            tracing::info!(
                histogram.sluice.candidate.tested_for = 2.0f64,
                sluice.repository = repository,
                sluice.branch = branch,
                sluice.outcome = "passed",
            );
            tracing::info!(
                monotonic_counter.sluice.tasks.time_saved = 4.0f64,
                sluice.repository = repository,
                sluice.branch = branch,
            );
            tracing::info!(
                monotonic_counter.sluice.landed = 1u64,
                sluice.repository = repository,
                sluice.branch = branch,
            );
        });
        provider.force_flush().unwrap();
        let mut units: Vec<(String, String)> = exporter
            .get_finished_metrics()
            .unwrap()
            .iter()
            .flat_map(|r| r.scope_metrics())
            .flat_map(|s| s.metrics())
            .map(|m| (m.name().to_string(), m.unit().to_string()))
            .collect();
        units.sort();
        units.dedup();
        assert_eq!(
            units,
            [
                ("sluice.candidate.tested_for".to_string(), "s".to_string()),
                ("sluice.landed".to_string(), String::new()),
                (
                    "sluice.submission.landed_after".to_string(),
                    "s".to_string()
                ),
                ("sluice.tasks.time_saved".to_string(), "s".to_string()),
            ]
        );
    }

    /// telemetry's "Each is declared as it measures": a submission's times
    /// and a run's wait for room are declared in seconds, the memory the
    /// host's runs hold and its allocation's in bytes, and its end, the
    /// host's running checks and their cores and the allocation's with no
    /// unit, each of the nine sent as the core and the host process emit it.
    #[test]
    fn times_are_sent_in_seconds_and_memory_in_bytes() {
        use opentelemetry_sdk::metrics::InMemoryMetricExporter;
        let exporter = InMemoryMetricExporter::default();
        let provider = meter_provider(exporter.clone(), Resource::builder_empty().build());
        let subscriber = tracing_subscriber::registry().with(MetricsLayer::new(provider.clone()));
        tracing::subscriber::with_default(subscriber, || {
            let (repository, branch, outcome) = ("acme/app", "main", "landed");
            tracing::info!(
                monotonic_counter.sluice.submissions.ended = 1u64,
                sluice.repository = repository,
                sluice.branch = branch,
                sluice.outcome = outcome,
            );
            tracing::info!(
                histogram.sluice.submission.waited = 360.0f64,
                sluice.repository = repository,
                sluice.branch = branch,
                sluice.outcome = outcome,
            );
            tracing::info!(
                histogram.sluice.submission.tested = 240.0f64,
                sluice.repository = repository,
                sluice.branch = branch,
                sluice.outcome = outcome,
            );
            tracing::info!(
                gauge.sluice.host.running = 2u64,
                sluice.repository = repository,
                sluice.branch = branch,
            );
            tracing::info!(
                gauge.sluice.host.cores.held = 8u64,
                sluice.repository = repository,
                sluice.branch = branch,
            );
            tracing::info!(
                gauge.sluice.host.memory.held = 4u64 << 30,
                sluice.repository = repository,
                sluice.branch = branch,
            );
            // The allocation is the host's, sent with no attribute.
            tracing::info!(gauge.sluice.host.cores.allocation = 12u64);
            tracing::info!(gauge.sluice.host.memory.allocation = 48u64 << 30);
            tracing::info!(
                histogram.sluice.run.waited_for_room = 20.0f64,
                sluice.repository = repository,
                sluice.branch = branch,
            );
        });
        provider.force_flush().unwrap();
        let mut units: Vec<(String, String)> = exporter
            .get_finished_metrics()
            .unwrap()
            .iter()
            .flat_map(|r| r.scope_metrics())
            .flat_map(|s| s.metrics())
            .map(|m| (m.name().to_string(), m.unit().to_string()))
            .collect();
        units.sort();
        units.dedup();
        let unit = |name: &str, unit: &str| (name.to_string(), unit.to_string());
        assert_eq!(
            units,
            [
                unit("sluice.host.cores.allocation", ""),
                unit("sluice.host.cores.held", ""),
                unit("sluice.host.memory.allocation", "By"),
                unit("sluice.host.memory.held", "By"),
                unit("sluice.host.running", ""),
                unit("sluice.run.waited_for_room", "s"),
                unit("sluice.submission.tested", "s"),
                unit("sluice.submission.waited", "s"),
                unit("sluice.submissions.ended", ""),
            ]
        );
    }

    /// A life of submission `n` that ended `outcome`, with `no_outcome`
    /// runs that decided nothing, submitted under `trace`.
    fn life(
        n: u64,
        outcome: &'static str,
        no_outcome: u32,
        trace: Option<&str>,
    ) -> sluice_core::life::Life {
        sluice_core::life::Life {
            repository: "acme/app".into(),
            branch: "main".into(),
            submission: n,
            head: format!("h{n}"),
            work: format!("unit/{n}"),
            agent: "agent".into(),
            trace: trace.map(str::to_string),
            span: None,
            submitted: "2026-11-18T12:00:00Z".into(),
            ended: "2026-11-18T12:10:00Z".into(),
            outcome,
            sent_back: None,
            waited_seconds: 360.0,
            tested_seconds: 240.0,
            no_outcome,
        }
    }

    /// A provider whose spans go to memory, its ids those a record names.
    fn in_memory() -> (
        SdkTracerProvider,
        opentelemetry_sdk::trace::InMemorySpanExporter,
    ) {
        let exporter = opentelemetry_sdk::trace::InMemorySpanExporter::default();
        let provider = SdkTracerProvider::builder()
            .with_id_generator(NamedIds::default())
            .with_simple_exporter(exporter.clone())
            .build();
        (provider, exporter)
    }

    /// The life of a submission blamed and then withdrawn is an error that
    /// names its blame, and is the span its record names; one withdrawn from
    /// the queue after two runs with no outcome is not, and names both, its
    /// parent the trace it kept and its times its own
    /// (`each-step-is-a-span-of-the-tool-that-keeps-it`).
    #[test]
    fn a_life_names_how_it_ended_and_its_runs_with_no_outcome() {
        use opentelemetry::trace::Status;
        let (provider, exporter) = in_memory();
        let tracer = provider.tracer("sluice");
        let kept = "00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01";
        let own = "00-5b8aa5a2d2c872e8321cf37308d69df2-051581bf3cb55c13-01";
        let blamed = sluice_core::life::Life {
            span: Some(own.into()),
            sent_back: Some("blamed"),
            ..life(7, "withdrawn", 0, None)
        };
        life_span(&tracer, &blamed, &tracing::Span::none());
        life_span(
            &tracer,
            &life(8, "withdrawn", 2, Some(kept)),
            &tracing::Span::none(),
        );
        let spans = exporter.get_finished_spans().unwrap();
        assert_eq!(spans.len(), 2);
        let attr = |i: usize, key: &str| {
            spans[i]
                .attributes
                .iter()
                .find(|kv| kv.key.as_str() == key)
                .map(|kv| kv.value.clone())
        };
        assert!(spans.iter().all(|s| s.name == "sluice.submission"));
        assert!(matches!(spans[0].status, Status::Error { .. }));
        assert_eq!(attr(0, "sluice.outcome"), Some("withdrawn".into()));
        assert_eq!(attr(0, "sluice.sent_back"), Some("blamed".into()));
        assert_eq!(
            spans[0].span_context.trace_id().to_string(),
            "5b8aa5a2d2c872e8321cf37308d69df2"
        );
        assert_eq!(
            spans[0].span_context.span_id().to_string(),
            "051581bf3cb55c13"
        );
        assert_eq!(
            spans[0].parent_span_id,
            opentelemetry::trace::SpanId::INVALID
        );
        assert!(!matches!(spans[1].status, Status::Error { .. }));
        assert_eq!(attr(1, "sluice.outcome"), Some("withdrawn".into()));
        assert_eq!(attr(1, "sluice.sent_back"), None);
        assert_eq!(attr(1, "sluice.no_outcome"), Some(2i64.into()));
        assert_eq!(attr(1, "sluice.submission"), Some(8i64.into()));
        assert_eq!(attr(1, "sluice.head"), Some("h8".into()));
        assert_eq!(attr(1, "sluice.work"), Some("unit/8".into()));
        assert_eq!(attr(1, "sluice.agent"), Some("agent".into()));
        assert_eq!(attr(1, "sluice.waited_seconds"), Some(360.0.into()));
        assert_eq!(attr(1, "sluice.tested_seconds"), Some(240.0.into()));
        assert_eq!(
            spans[1].span_context.trace_id().to_string(),
            "0af7651916cd43dd8448eb211c80319c"
        );
        assert_eq!(spans[1].parent_span_id.to_string(), "b7ad6b7169203331");
        assert_eq!(
            spans[1]
                .end_time
                .duration_since(spans[1].start_time)
                .unwrap(),
            std::time::Duration::from_secs(600)
        );
        // A conflict is named and never an error.
        let conflicting = sluice_core::life::Life {
            sent_back: Some("conflicting"),
            ..life(9, "withdrawn", 0, None)
        };
        life_span(&tracer, &conflicting, &tracing::Span::none());
        let spans = exporter.get_finished_spans().unwrap();
        assert!(!matches!(spans[2].status, Status::Error { .. }));
        assert!(spans[2]
            .attributes
            .iter()
            .any(|kv| kv.key.as_str() == "sluice.sent_back" && kv.value == "conflicting".into()));
    }

    /// A step of submission `n`, `step`, from 12:00 to 12:10, beneath the
    /// span `span` names, followed by `next`, holding `ways_back`.
    fn step(
        n: u64,
        step: &'static str,
        span: Option<&str>,
        ways_back: Vec<sluice_core::records::KeptWayBack>,
        next: &'static str,
    ) -> sluice_core::life::Step {
        sluice_core::life::Step {
            repository: "acme/app".into(),
            branch: "main".into(),
            submission: n,
            span: span.map(str::to_string),
            step,
            since: "2026-11-18T12:00:00Z".into(),
            ended: "2026-11-18T12:10:00Z".into(),
            ways_back,
            next,
        }
    }

    /// The gate of a submission blamed after one run with no outcome holds
    /// that run and the blame at its end, and is an error; the land of a
    /// landing the forge refused three times from 12:06 holds the refusal
    /// once, at 12:06, and is not; each is beneath the span its record
    /// names, and a step whose record names none is not sent.
    #[test]
    fn a_step_s_span_holds_its_ways_back() {
        use opentelemetry::trace::Status;
        use sluice_core::records::{KeptWayBack, WayBack};
        let (provider, exporter) = in_memory();
        let tracer = provider.tracer("sluice");
        let own = "00-5b8aa5a2d2c872e8321cf37308d69df2-051581bf3cb55c13-01";
        let kept = |name, first: &str, times| KeptWayBack {
            name,
            first: first.into(),
            times,
        };
        let gate = step(
            7,
            "gate",
            Some(own),
            vec![kept(WayBack::NoOutcome, "2026-11-18T12:03:00Z", 1)],
            "blamed",
        );
        let land = step(
            8,
            "land",
            Some(own),
            vec![kept(WayBack::RefusedPush, "2026-11-18T12:06:00Z", 3)],
            "landed",
        );
        let unnamed = step(9, "intake", None, Vec::new(), "combine");
        for s in [&gate, &land, &unnamed] {
            step_span(&tracer, s, &tracing::Span::none());
        }
        let spans = exporter.get_finished_spans().unwrap();
        assert_eq!(spans.len(), 2, "a step whose record names no span");
        let names: Vec<&str> = spans.iter().map(|s| s.name.as_ref()).collect();
        assert_eq!(names, ["sluice.submission.gate", "sluice.submission.land"]);
        for span in &spans {
            assert_eq!(
                span.span_context.trace_id().to_string(),
                "5b8aa5a2d2c872e8321cf37308d69df2"
            );
            assert_eq!(span.parent_span_id.to_string(), "051581bf3cb55c13");
            assert_eq!(span.start_time, time("2026-11-18T12:00:00Z"));
            assert_eq!(span.end_time, time("2026-11-18T12:10:00Z"));
        }
        let events = |i: usize| -> Vec<(String, std::time::SystemTime, Vec<String>)> {
            spans[i]
                .events
                .iter()
                .map(|e| {
                    (
                        e.name.to_string(),
                        e.timestamp,
                        e.attributes
                            .iter()
                            .map(|kv| format!("{}={}", kv.key, kv.value))
                            .collect(),
                    )
                })
                .collect()
        };
        let attr = |i: usize, key: &str| {
            spans[i]
                .attributes
                .iter()
                .find(|kv| kv.key.as_str() == key)
                .map(|kv| kv.value.clone())
        };
        assert_eq!(
            events(0),
            [
                (
                    "a check with no outcome".to_string(),
                    time("2026-11-18T12:03:00Z"),
                    vec!["sluice.times=1".to_string()]
                ),
                (
                    "blamed".to_string(),
                    time("2026-11-18T12:10:00Z"),
                    Vec::new()
                ),
            ]
        );
        assert!(matches!(spans[0].status, Status::Error { .. }));
        assert_eq!(attr(0, "sluice.next"), Some("blamed".into()));
        assert_eq!(attr(0, "sluice.submission"), Some(7i64.into()));
        assert_eq!(attr(0, "sluice.repository"), Some("acme/app".into()));
        assert_eq!(attr(0, "sluice.branch"), Some("main".into()));
        assert_eq!(
            events(1),
            [(
                "a refused push".to_string(),
                time("2026-11-18T12:06:00Z"),
                vec!["sluice.times=3".to_string()]
            )]
        );
        assert!(!matches!(spans[1].status, Status::Error { .. }));
        assert_eq!(attr(1, "sluice.next"), Some("landed".into()));
    }

    /// The time `t`, RFC 3339, as a span holds one.
    fn time(t: &str) -> std::time::SystemTime {
        chrono::DateTime::parse_from_rfc3339(t).unwrap().into()
    }

    /// The life of a submission whose record names no span, as one written
    /// before it, is in the trace it kept, beneath the span it kept, with a
    /// span id of its own.
    #[test]
    fn a_life_whose_record_names_no_span_takes_one_of_its_own() {
        let (provider, exporter) = in_memory();
        let tracer = provider.tracer("sluice");
        let kept = "00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01";
        life_span(
            &tracer,
            &life(8, "landed", 0, Some(kept)),
            &tracing::Span::none(),
        );
        let spans = exporter.get_finished_spans().unwrap();
        assert_eq!(spans.len(), 1);
        let span = &spans[0];
        assert_eq!(
            span.span_context.trace_id().to_string(),
            "0af7651916cd43dd8448eb211c80319c"
        );
        assert_eq!(span.parent_span_id.to_string(), "b7ad6b7169203331");
        assert!(span.span_context.span_id() != opentelemetry::trace::SpanId::INVALID);
        assert_ne!(span.span_context.span_id().to_string(), "b7ad6b7169203331");
    }

    #[test]
    fn values_are_encoded_where_the_syntax_would_read_them() {
        assert_eq!(encode("sluice/try/bolt/x/3"), "sluice/try/bolt/x/3");
        assert_eq!(encode("a,b=c d"), "a%2Cb%3Dc%20d");
    }

    fn scrub(level: Logs, limit: usize, env: &[(&str, &str)]) -> Scrub {
        let env = env.iter().map(|(k, v)| (k.to_string(), v.to_string()));
        Scrub::new(level, limit, env.collect(), || Ok(Vec::new()))
    }

    #[test]
    fn what_reads_as_a_secret_is_redacted() {
        let s = scrub(Logs::Tail, 4096, &[]);
        for secret in [
            "ghp_0123456789abcdefghijABCDEFGHIJ012345",
            "github_pat_11ABCDEFG0123456789_abcdefghijkl",
            "AKIAABCDEFGHIJKLMNOP",
            "xoxb-1234567890-abcdef",
            "sk-ant-api03-abcdefghijkl",
            "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.c2lnbmF0dXJl",
            "Bearer abcdefgh.ijkl",
            "-----BEGIN RSA PRIVATE KEY-----\nMIIE\n-----END RSA PRIVATE KEY-----",
        ] {
            let out = s.body(OUTPUT, &format!("before {secret} after"), |_| None);
            assert_eq!(out, "before [redacted] after", "{secret}");
        }
        assert_eq!(s.body(OUTPUT, "ok: 3 passed", |_| None), "ok: 3 passed");
    }

    #[test]
    fn a_secret_variable_s_value_is_redacted_wherever_it_appears() {
        let s = scrub(
            Logs::Tail,
            4096,
            &[
                ("NPM_TOKEN", "s3cr3t-value-1"),
                ("OTEL_EXPORTER_OTLP_HEADERS", "x-api=abcdefgh"),
                ("HOME", "/home/someone"),
                ("API_KEY", "short"),
            ],
        );
        let out = s.body(
            OUTPUT,
            "a s3cr3t-value-1 b x-api=abcdefgh c /home/someone short",
            |_| None,
        );
        assert_eq!(out, "a [redacted] b [redacted] c /home/someone short");
    }

    /// What the host's settings give a run is scrubbed too, and an output is
    /// not sent where they do not read.
    #[test]
    fn a_secret_the_host_gives_a_run_is_redacted() {
        let given = || {
            Ok(vec![(
                "CACHE_PASSWORD".to_string(),
                "made by this test".to_string(),
            )])
        };
        let s = Scrub::new(Logs::Tail, 4096, Vec::new(), given);
        let printed = "login made by this test";
        assert_eq!(s.body(OUTPUT, printed, |_| None), "login [redacted]");
        assert_eq!(s.body("sluice::lib", printed, |_| None), "login [redacted]");
        let unread = Scrub::new(Logs::Tail, 4096, Vec::new(), || anyhow::bail!("unread"));
        assert_eq!(unread.body(OUTPUT, printed, |_| None), "a check failed");
    }

    #[test]
    fn a_summary_sends_where_the_output_is_kept_never_the_output() {
        let s = scrub(Logs::Summary, 4096, &[]);
        let attr = |k: &str| match k {
            "sluice.task" => Some("a:test".to_string()),
            "sluice.kept" => Some("/x/.logs/a.log".to_string()),
            _ => None,
        };
        assert_eq!(
            s.body(OUTPUT, "the output", attr),
            "a:test failed; its output is kept at /x/.logs/a.log"
        );
        // What sluice warns of is never summarised, only scrubbed.
        assert_eq!(
            s.body(
                "sluice::lib",
                "a warning ghp_0123456789abcdefghijABCDEF",
                |_| None
            ),
            "a warning [redacted]"
        );
    }

    #[test]
    fn a_tail_keeps_the_end_from_a_character_s_start() {
        // é is two bytes: the last two of "abcdéf" begin inside it.
        let s = scrub(Logs::Tail, 2, &[]);
        assert_eq!(s.body(OUTPUT, "abcdéf", |_| None), "f");
        assert_eq!(s.body(OUTPUT, "abcdefgh", |_| None), "gh");
        assert_eq!(scrub(Logs::Tail, 1 << 30, &[]).limit, LOG_LIMIT);
    }

    fn signals(env: &[(&str, &str)]) -> Signals {
        let env = env.iter().map(|(k, v)| (k.to_string(), v.to_string()));
        Signals::read(env.collect::<Vec<_>>().into_iter())
    }

    #[test]
    fn the_standard_settings_are_read_as_opentelemetry_reads_them() {
        let all = Signals {
            traces: true,
            metrics: true,
            logs: true,
        };
        let none = Signals {
            traces: false,
            metrics: false,
            logs: false,
        };
        assert_eq!(signals(&[]), all);
        for value in ["none", "NONE", " None "] {
            let only = Signals {
                traces: false,
                ..all
            };
            assert_eq!(
                signals(&[("OTEL_TRACES_EXPORTER", value)]),
                only,
                "{value:?}"
            );
        }
        for value in ["otlp", "console"] {
            assert_eq!(
                signals(&[("OTEL_TRACES_EXPORTER", value)]),
                all,
                "{value:?}"
            );
        }
        for value in ["true", " TRUE "] {
            assert_eq!(signals(&[("OTEL_SDK_DISABLED", value)]), none, "{value:?}");
        }
        for value in ["1", "false", ""] {
            assert_eq!(signals(&[("OTEL_SDK_DISABLED", value)]), all, "{value:?}");
        }
        assert_eq!(
            signals(&[("OTEL_METRICS_EXPORTER", "none")]),
            Signals {
                metrics: false,
                ..all
            }
        );
        assert_eq!(
            signals(&[("OTEL_LOGS_EXPORTER", "none")]),
            Signals { logs: false, ..all }
        );
    }

    fn pairs(env: &[(&str, &str)]) -> Vec<(String, String)> {
        env.iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    /// Where the table names a collector, the caller's OTLP variables are
    /// taken out before the exporters read them, so its endpoint, headers
    /// and protocol reach nothing; where it names none, `--otel` sends
    /// where the environment says, and none is taken out
    /// (`sluices-telemetry-is-the-hosts-own-setting`).
    #[test]
    fn a_tables_collector_takes_the_place_of_the_callers_otlp_settings() {
        let caller = [
            "OTEL_EXPORTER_OTLP_ENDPOINT",
            "OTEL_EXPORTER_OTLP_HEADERS",
            "OTEL_EXPORTER_OTLP_PROTOCOL",
            "OTEL_EXPORTER_OTLP_TRACES_ENDPOINT",
            "OTEL_SERVICE_NAME",
            "PATH",
        ];
        let names = || caller.iter().map(std::ffi::OsString::from);
        let env: Vec<(&str, &str)> = caller.iter().map(|n| (*n, "x")).collect();
        let sends = HostTelemetry {
            send: Some(true),
            collector: Some("http://localhost:4318".into()),
            ..HostTelemetry::default()
        };
        let taken = choose(Choices::default(), Some(&sends), &env).callers_otlp(names());
        assert_eq!(taken, names().take(4).collect::<Vec<_>>());

        let otel = Choices {
            otel: Some(true),
            ..Choices::default()
        };
        let named = HostTelemetry {
            service: Some("sluice-a".into()),
            ..HostTelemetry::default()
        };
        for table in [None, Some(&named)] {
            let chosen = choose(otel.clone(), table, &env);
            assert!(chosen.send, "{table:?}");
            assert_eq!(chosen.collector(), None, "{table:?}");
            assert!(chosen.callers_otlp(names()).is_empty(), "{table:?}");
        }
    }

    /// telemetry's "An address that no exporter takes": a command under
    /// telemetry of its own, and a process that starts its own, each say in
    /// one line every signal that could not be built with why, and go on as
    /// with no telemetry. A signal that is off is not named.
    #[test]
    fn a_signal_that_cannot_be_sent_is_said_in_one_line() {
        let sends = |traces, logs| {
            let table = HostTelemetry {
                send: Some(true),
                collector: Some("http://no such host:4318".into()),
                traces: Some(traces),
                logs: Some(logs),
                ..HostTelemetry::default()
            };
            choose(Choices::default(), Some(&table), &[])
        };
        let names = |line: &str| {
            let named = ["traces (", "metrics (", "logs ("];
            named.map(|signal| line.matches(signal).count())
        };
        for (traces, logs, named) in [
            (true, Logs::Tail, [1, 0, 1]),
            (true, Logs::Off, [1, 0, 0]),
            (false, Logs::Tail, [0, 0, 1]),
        ] {
            let ((ran, sent), said) =
                capturing(|| scoped(&sends(traces, logs), || (7, run_env(&[("a", "b")]))));
            assert_eq!(ran, 7, "the command does its work");
            assert!(sent.is_empty(), "its checks are given none: {sent:?}");
            let [line] = &said[..] else {
                panic!("one line: {said:?}");
            };
            assert_eq!(names(line), named, "{line}");
            assert!(
                line.contains("no such host") && !line.contains('\n'),
                "{line}"
            );
        }
        // What a process that starts its own builds, `sluice host` too.
        let settings = sends(true, Logs::Tail);
        let (built, said) = capturing(|| Exporters::build(&settings, settings.signals));
        let (traces, metrics, logs) = (built.traces, built.metrics, built.logs);
        assert!(traces.is_none() && metrics.is_none() && logs.is_none());
        let telemetry = Telemetry::begin(&settings, traces, metrics, logs);
        assert!(!telemetry.expect("sluice host goes on").sends_metrics());
        let [line] = &said[..] else {
            panic!("one line: {said:?}");
        };
        assert_eq!(names(line), [1, 1, 1], "{line}");
        // Telemetry that is off builds nothing, and nothing is said.
        let quiet = choose(
            Choices {
                otel: Some(false),
                ..Choices::default()
            },
            None,
            &[],
        );
        assert_eq!(capturing(|| scoped(&quiet, || 7)), (7, Vec::new()));
    }

    fn choose(choices: Choices, table: Option<&HostTelemetry>, env: &[(&str, &str)]) -> Settings {
        Settings::choose(choices, table, "host-a", pairs(env))
    }

    /// Each setting the command's choice, else the table's, else sluice's
    /// default; `SLUICE_OTEL=0` turns a table's `send = true` off for the
    /// command, and `--otel` turns telemetry on where the table does not
    /// (`sluices-telemetry-is-the-hosts-own-setting`).
    #[test]
    fn the_settings_are_chosen_by_the_command_then_the_table() {
        let none = Choices::default();
        let otel = |on| Choices {
            otel: Some(on),
            ..Choices::default()
        };
        let sends = HostTelemetry {
            send: Some(true),
            collector: Some("http://localhost:4318".into()),
            ..HostTelemetry::default()
        };
        let quiet = HostTelemetry {
            send: Some(false),
            ..HostTelemetry::default()
        };
        assert!(!choose(none.clone(), None, &[]).send);
        assert!(!choose(none.clone(), Some(&HostTelemetry::default()), &[]).send);
        assert!(choose(none.clone(), Some(&sends), &[]).send);
        assert!(!choose(otel(false), Some(&sends), &[]).send);
        assert!(choose(otel(true), None, &[]).send);
        assert!(choose(otel(true), Some(&quiet), &[]).send);

        let defaults = choose(none.clone(), None, &[]);
        assert_eq!(
            (defaults.service.as_str(), defaults.logs, defaults.limit),
            ("sluice", Logs::Summary, 8192)
        );
        let table = HostTelemetry {
            service: Some("sluice-a".into()),
            logs: Some(Logs::Tail),
            logs_tail_bytes: Some(4096),
            ..HostTelemetry::default()
        };
        let tables = choose(none.clone(), Some(&table), &[]);
        assert_eq!(
            (tables.service.as_str(), tables.logs, tables.limit),
            ("sluice-a", Logs::Tail, 4096)
        );
        let commands = Choices {
            otel: None,
            service: Some("ci-sluice".into()),
            logs: Some(Logs::Off),
            logs_limit: Some(100),
        };
        for table in [None, Some(&table)] {
            let chosen = choose(commands.clone(), table, &[]);
            assert_eq!(
                (chosen.service.as_str(), chosen.logs, chosen.limit),
                ("ci-sluice", Logs::Off, 100)
            );
        }
        let over = Choices {
            logs_limit: Some(1 << 30),
            ..Choices::default()
        };
        assert_eq!(choose(over, Some(&table), &[]).limit, LOG_LIMIT);
    }

    /// A signal goes only while the table and OpenTelemetry's variables
    /// both leave it on; the environment never turns on what the table
    /// turns off (`sluices-telemetry-is-the-hosts-own-setting`).
    #[test]
    fn the_table_turns_a_signal_off_and_the_environment_never_turns_it_on() {
        let table = |traces, metrics, logs| HostTelemetry {
            send: Some(true),
            collector: Some("http://localhost:4318".into()),
            traces,
            metrics,
            logs,
            ..HostTelemetry::default()
        };
        let signals = |t: HostTelemetry, env: &[(&str, &str)]| {
            choose(Choices::default(), Some(&t), env).signals
        };
        let off = signals(
            table(Some(false), None, None),
            &[("OTEL_TRACES_EXPORTER", "otlp")],
        );
        assert!(!off.traces && off.metrics && off.logs, "{off:?}");
        let off = signals(
            table(Some(true), None, None),
            &[("OTEL_TRACES_EXPORTER", "none")],
        );
        assert!(!off.traces && off.metrics && off.logs, "{off:?}");
        let on = signals(table(None, None, None), &[]);
        assert!(on.traces && on.metrics && on.logs, "{on:?}");
        let off = signals(table(None, Some(false), None), &[]);
        assert!(off.traces && !off.metrics, "{off:?}");
        for env in [
            &[][..],
            &[("OTEL_LOGS_EXPORTER", "otlp")][..],
            &[("OTEL_LOGS_EXPORTER", "none")][..],
        ] {
            let off = signals(table(None, None, Some(Logs::Off)), env);
            assert!(off.traces && off.metrics && !off.logs, "{env:?}: {off:?}");
        }
        // A command's level of `off` turns logs off too, and `none` turns
        // them off at any level.
        let commands = Choices {
            logs: Some(Logs::Off),
            ..Choices::default()
        };
        assert!(!choose(commands, None, &[]).signals.logs);
        let off = choose(Choices::default(), None, &[("OTEL_LOGS_EXPORTER", "none")]);
        assert!(!off.signals.logs);
        let all = choose(Choices::default(), None, &[("OTEL_SDK_DISABLED", "true")]);
        assert_eq!(
            all.signals,
            Signals {
                traces: false,
                metrics: false,
                logs: false
            }
        );
    }

    /// With a table the resource is sluice's own, `host.name` the host's
    /// unless the table's `attributes` names one, and no variable is read;
    /// with none, `OTEL_RESOURCE_ATTRIBUTES` is read beside it, and sluice
    /// names the host unless that does. It names sluice's version where its
    /// package names one, and its revision and build always.
    #[test]
    fn the_resource_is_the_tables_and_names_the_host() {
        let version = crate::version::Version::parse("9.8.7");
        let named = |table: Option<&HostTelemetry>, env: &[(&str, &str)]| {
            let mut chosen = choose(Choices::default(), table, env);
            chosen.version = version;
            chosen.resource()
        };
        let own = |rest: &[(&str, &str)]| {
            let mut all = pairs(&[
                ("service.name", "sluice-a"),
                ("service.version", "9.8.7"),
                ("sluice.revision", crate::REVISION),
                ("sluice.build", crate::BUILD),
            ]);
            all.extend(pairs(rest));
            all
        };
        let table = |attributes: &[(&str, &str)]| HostTelemetry {
            service: Some("sluice-a".into()),
            attributes: pairs(attributes).into_iter().collect(),
            ..HostTelemetry::default()
        };
        let session = [("OTEL_RESOURCE_ATTRIBUTES", "deployment.environment=session")];

        let prod = table(&[("deployment.environment", "prod")]);
        assert_eq!(
            named(Some(&prod), &session),
            Named {
                pairs: own(&[("host.name", "host-a"), ("deployment.environment", "prod")]),
                reads_environment: false,
            }
        );
        let boxed = table(&[("host.name", "box")]);
        assert_eq!(
            named(Some(&boxed), &[]),
            Named {
                pairs: own(&[("host.name", "box")]),
                reads_environment: false,
            }
        );
        let service = |all: Vec<(String, String)>| {
            all.into_iter()
                .map(|(k, v)| match k.as_str() {
                    "service.name" => (k, "sluice".to_string()),
                    _ => (k, v),
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(
            named(None, &session),
            Named {
                pairs: service(own(&[("host.name", "host-a")])),
                reads_environment: true,
            }
        );
        assert_eq!(
            named(
                None,
                &[(
                    "OTEL_RESOURCE_ATTRIBUTES",
                    "deployment.environment=session, host.name=box"
                )]
            ),
            Named {
                pairs: service(own(&[])),
                reads_environment: true,
            }
        );
        // Where sluice's package names no version, the resource names none,
        // and still names the revision and the build.
        let mut chosen = choose(Choices::default(), Some(&prod), &[]);
        chosen.version = None;
        let none = chosen.resource();
        assert!(
            none.pairs.iter().all(|(k, _)| k != "service.version"),
            "{none:?}"
        );
        assert!(
            none.pairs
                .contains(&("sluice.revision".to_string(), crate::REVISION.to_string())),
            "{none:?}"
        );
    }

    /// `TRACEPARENT`, beside a `TRACESTATE`, reads as a remote context with
    /// its trace state and its `TRACEPARENT` as given; one W3C's trace
    /// context does not read is none.
    #[test]
    fn a_trace_context_is_read_as_w3c_reads_it() {
        let trace = "4bf92f3577b34da6a3ce929d0e0e4736";
        let span = "00f067aa0ba902b7";
        let given = format!("00-{trace}-{span}-01");
        let read = Caller::read([
            ("PATH", "/bin"),
            ("TRACEPARENT", given.as_str()),
            ("TRACESTATE", "agent=a1,flume=f2"),
        ])
        .expect("a context");
        assert_eq!(read.traceparent, given);
        assert_eq!(read.context.trace_id().to_string(), trace);
        assert_eq!(read.context.span_id().to_string(), span);
        assert!(read.context.is_remote() && read.context.is_sampled());
        assert_eq!(read.context.trace_state().header(), "agent=a1,flume=f2");
        // A kept `TRACEPARENT` reads as the same span, with no trace state.
        let kept = traceparent(&given).expect("the kept context");
        assert_eq!(
            (kept.trace_id(), kept.span_id(), kept.trace_flags()),
            (
                read.context.trace_id(),
                read.context.span_id(),
                read.context.trace_flags()
            )
        );
        assert_eq!(kept.trace_state().header(), "");

        for wrong in [
            format!("00-{}-{span}-01", "0".repeat(32)),
            format!("00-{}-{span}-01", trace.to_uppercase()),
            format!("ff-{trace}-{span}-01"),
            format!("00-{trace}-{span}"),
            String::new(),
        ] {
            assert_eq!(
                Caller::read([("TRACEPARENT", wrong.as_str())]),
                None,
                "{wrong}"
            );
            assert_eq!(traceparent(&wrong), None, "{wrong}");
        }
        assert_eq!(Caller::read([("TRACESTATE", "agent=a1")]), None);
    }

    /// A caller's context turns nothing on
    /// (`a-command-nests-its-span-under-its-callers-trace-context`). With
    /// no choice of the command's and no `[telemetry]`, the settings chosen
    /// beside a `TRACEPARENT` send nothing, as they would without it.
    #[test]
    fn a_caller_s_context_turns_nothing_on() {
        let context = [
            (
                "TRACEPARENT",
                "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01",
            ),
            ("TRACESTATE", "agent=a1"),
        ];
        let chosen = choose(Choices::default(), None, &context);
        assert!(!chosen.send, "{chosen:?}");
        assert_eq!(
            chosen.signals,
            choose(Choices::default(), None, &[]).signals
        );
        let quiet = HostTelemetry {
            send: Some(false),
            ..HostTelemetry::default()
        };
        assert!(!choose(Choices::default(), Some(&quiet), &context).send);
    }

    /// A run's tools send no metrics
    /// (`a-runs-checks-get-traces-and-logs-and-never-metrics`), with a
    /// table sending metrics or not, with none, and whatever the caller's
    /// environment says, while the run's ids stay on its resource for its
    /// spans and logs.
    #[test]
    fn a_run_s_tools_send_no_metrics() {
        use opentelemetry::trace::{SpanContext, SpanId, TraceFlags, TraceId, TraceState};
        let ids = SpanContext::new(
            TraceId::from_bytes([1; 16]),
            SpanId::from_bytes([2; 8]),
            TraceFlags::SAMPLED,
            false,
            TraceState::default(),
        );
        let table = |metrics| HostTelemetry {
            send: Some(true),
            collector: Some("http://localhost:4318".into()),
            metrics,
            ..HostTelemetry::default()
        };
        let on = Choices {
            otel: Some(true),
            ..Choices::default()
        };
        let endpoint = ("OTEL_EXPORTER_OTLP_ENDPOINT", "http://collector:4318");
        let ways = [
            choose(Choices::default(), Some(&table(None)), &[]),
            choose(Choices::default(), Some(&table(Some(false))), &[]),
            choose(on.clone(), None, &[endpoint]),
            choose(on, None, &[endpoint, ("OTEL_METRICS_EXPORTER", "otlp")]),
        ];
        for (n, settings) in ways.iter().enumerate() {
            let env = variables(
                settings,
                &ids,
                &[("sluice.place", "p"), ("sluice.revision", "r")],
            );
            assert_eq!(
                env.get("OTEL_METRICS_EXPORTER").map(String::as_str),
                Some("none"),
                "way {n}: {env:?}"
            );
            let attributes = &env["OTEL_RESOURCE_ATTRIBUTES"];
            for pair in [
                format!("sluice.trace_id={}", ids.trace_id()),
                format!("sluice.span_id={}", ids.span_id()),
                "sluice.place=p".to_string(),
                "sluice.revision=r".to_string(),
            ] {
                assert!(
                    attributes.split(',').any(|a| a == pair),
                    "way {n}: no {pair} in {attributes}"
                );
            }
        }
        assert!(ways[0].signals.metrics && !ways[1].signals.metrics);
    }

    /// A run's checks join the round
    /// (`a-runs-checks-get-traces-and-logs-and-never-metrics`): with no
    /// table they get the caller's `OTEL_*`, metrics off, `host.name` added
    /// where sluice named the host, the round's trace and span ids and the
    /// run's own attributes each encoded, and the span that started the run
    /// as `TRACEPARENT`; with a table, its collector, `http/protobuf`, its
    /// attributes before the round's, and none of the caller's OTLP
    /// settings; with traces off, no `TRACEPARENT` and no ids.
    #[test]
    fn a_run_s_checks_join_the_round() {
        use opentelemetry::trace::{SpanContext, SpanId, TraceFlags, TraceId, TraceState};
        let ids = SpanContext::new(
            TraceId::from_bytes([1; 16]),
            SpanId::from_bytes([2; 8]),
            TraceFlags::SAMPLED,
            false,
            TraceState::default(),
        );
        let (trace, span) = (ids.trace_id().to_string(), ids.span_id().to_string());
        let run = [("sluice.place", "p 1"), ("sluice.revision", "c0ffee")];
        let on = Choices {
            otel: Some(true),
            ..Choices::default()
        };
        let caller = [
            ("OTEL_EXPORTER_OTLP_ENDPOINT", "http://caller:4318"),
            ("OTEL_EXPORTER_OTLP_HEADERS", "x-session=s3cr3t-session"),
            ("OTEL_RESOURCE_ATTRIBUTES", "deployment.environment=test"),
        ];

        let env = variables(&choose(on.clone(), None, &caller), &ids, &run);
        assert_eq!(env["OTEL_EXPORTER_OTLP_ENDPOINT"], "http://caller:4318");
        assert_eq!(env["OTEL_METRICS_EXPORTER"], "none");
        assert_eq!(env["TRACEPARENT"], format!("00-{trace}-{span}-01"));
        assert_eq!(
            env["OTEL_RESOURCE_ATTRIBUTES"],
            format!(
                "deployment.environment=test,host.name=host-a,sluice.trace_id={trace},\
                 sluice.span_id={span},sluice.place=p%201,sluice.revision=c0ffee"
            )
        );

        let table = HostTelemetry {
            send: Some(true),
            collector: Some("http://collector:4318".into()),
            metrics: Some(false),
            attributes: [("deployment.environment".into(), "prod".into())].into(),
            ..HostTelemetry::default()
        };
        let env = variables(
            &choose(Choices::default(), Some(&table), &caller),
            &ids,
            &run,
        );
        assert_eq!(env["OTEL_EXPORTER_OTLP_ENDPOINT"], "http://collector:4318");
        assert_eq!(env["OTEL_EXPORTER_OTLP_PROTOCOL"], "http/protobuf");
        assert_eq!(
            env["OTEL_RESOURCE_ATTRIBUTES"],
            format!(
                "host.name=host-a,deployment.environment=prod,sluice.trace_id={trace},\
                 sluice.span_id={span},sluice.place=p%201,sluice.revision=c0ffee"
            )
        );
        assert!(!env.contains_key("OTEL_EXPORTER_OTLP_HEADERS"), "{env:?}");
        assert!(env.values().all(|v| !v.contains("session")), "{env:?}");

        // With traces off, no span starts the run: its context is empty.
        let mut off = caller.to_vec();
        off.push(("OTEL_TRACES_EXPORTER", "none"));
        let env = variables(&choose(on, None, &off), &SpanContext::empty_context(), &run);
        assert_eq!(env["OTEL_TRACES_EXPORTER"], "none");
        assert!(!env.contains_key("TRACEPARENT"), "{env:?}");
        assert_eq!(
            env["OTEL_RESOURCE_ATTRIBUTES"],
            "deployment.environment=test,host.name=host-a,sluice.place=p%201,sluice.revision=c0ffee"
        );
    }

    #[test]
    fn a_run_gets_nothing_while_telemetry_is_off() {
        assert!(run_env(&[("sluice.place", "p")]).is_empty());
    }
}
