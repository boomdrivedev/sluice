//! What reads as a secret, replaced before text leaves the host: in a
//! telemetry body, in a failed check's output posted on a pull request,
//! and in a credential command's words, which its failure carries to a
//! report, the branch's log, the host's kept state and a status. It
//! lowers the chance a secret leaves and does not rule it out.
//!
//! What a check, a step before the checks, a run's push, a preview or a
//! release printed is cleaned on the host that ran it, by the secrets of
//! this process's environment and by those the host's settings give every
//! run, [`Scrub::here`], as each was given and in the forms a
//! tool prints it in: URL-encoded, in base64, escaped in JSON, or split by
//! a colour code. A value under [`LEAST`] bytes is taken out only where it
//! is assigned to its variable's name, and [`Scrub::left`] says so by that
//! name (`no-tool-repeats-a-secret-or-a-private-name@05fee066a88b`).

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write as _;
use std::ops::Range;
use std::path::Path;
use std::sync::LazyLock;

use anyhow::{Context as _, Result};
use base64::engine::general_purpose::{STANDARD_NO_PAD, URL_SAFE_NO_PAD};
use base64::Engine as _;
use regex::Regex;

use crate::instance::Instance;

/// The least bytes of a value that is replaced wherever it stands: a
/// shorter one can be a part of an ordinary word.
const LEAST: usize = 8;

/// What is said in place of an output that nothing can clean, since the
/// host's settings do not read.
pub const NOT_SHOWN: &str = "What it printed is not shown, since the host's settings do not read \
                             and name the secrets to take out of it.";

/// What is said in place of an output whose run was given variables by a
/// toolchain that nothing here can name any more.
pub const TOOLCHAIN_UNKNOWN: &str = "What it printed is not shown, since the variables that its \
                                     toolchain gave it are not known, and they name secrets to \
                                     take out of it.";

/// The last line of an output that is kept as it was printed, since the
/// variables that its run's toolchain gave it are not known. Each reader
/// cuts an output at its start, so each finds it.
pub const UNCLEANED: &str =
    "sluice: this output is not cleaned: its toolchain's variables are not known";

/// Variables by name, each with its value.
pub type Variables = Vec<(String, String)>;

/// The file in a run's folder that holds what its toolchain printed.
pub const TOOLCHAIN_SCRIPT: &str = "toolchain.sh";

/// The file in a run's folder that holds the variables with a secret that
/// its toolchain gave it, for this user alone to read, as the script is.
const TOOLCHAIN_GAVE: &str = "toolchain.json";

/// The variables that hold a secret in `entered`, the environment that a
/// toolchain left, and that `env`, the one it was entered with, does not
/// hold so.
pub fn changed(env: &BTreeMap<String, String>, entered: BTreeMap<String, String>) -> Variables {
    let gave = |(name, value): &(String, String)| {
        env.get(name) != Some(value) && !held(name, value).is_empty()
    };
    entered.into_iter().filter(gave).collect()
}

/// Keep `gave`, what the toolchain of the run in the folder `dir` gave it,
/// beside the run, so that a host process that starts later knows it too.
pub fn keep_toolchain(dir: &Path, gave: &Variables) -> Result<()> {
    use std::os::unix::fs::OpenOptionsExt as _;
    let at = dir.join(TOOLCHAIN_GAVE);
    let written = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&at)
        .and_then(|mut file| file.write_all(&serde_json::to_vec(gave)?));
    written.with_context(|| format!("writing {}", at.display()))
}

/// What the toolchain of the run in the folder `dir` gave it: nothing where
/// it entered none, and `None` where that is not known.
pub fn toolchain_gave(dir: &Path) -> Option<Variables> {
    match std::fs::read(dir.join(TOOLCHAIN_GAVE)) {
        Ok(gave) => serde_json::from_slice(&gave).ok(),
        Err(_) => (!dir.join(TOOLCHAIN_SCRIPT).exists()).then(Vec::new),
    }
}

/// What stands in a secret's place.
const REDACTED: &str = "[redacted]";

/// What begins a GitHub token: the flake module's `prefixes`, in
/// `nix/modules/options.nix`, which it refuses in `forge.credential`
/// (`sluices-flake-module-writes-the-hosts-own-settings-alone`), in its
/// order; a test holds the two lists to each other.
pub const GITHUB_TOKEN_PREFIXES: [&str; 6] =
    ["ghs_", "ghp_", "gho_", "ghu_", "ghr_", "github_pat_"];

/// A GitHub token: one of [`GITHUB_TOKEN_PREFIXES`] followed by sixteen or
/// more of a token's characters, as flume counts a prefixed token, with
/// no word boundary before it, since a false match here costs only a
/// word.
fn github_token() -> String {
    let prefixes: Vec<String> = GITHUB_TOKEN_PREFIXES
        .iter()
        .map(|p| regex::escape(p))
        .collect();
    format!("(?:{})[A-Za-z0-9_-]{{16,}}", prefixes.join("|"))
}

/// What reads as a secret whatever variable it came from, beside a GitHub
/// token.
const SHAPES: &str = concat!(
    r"A[KS]IA[0-9A-Z]{16}",
    r"|xox[abprs]-[A-Za-z0-9-]{10,}",
    r"|sk-ant-[A-Za-z0-9_-]{10,}",
    r"|eyJ[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]+",
    r"|(?i:bearer)\s+[A-Za-z0-9._~+/=-]{8,}",
    r"|-----BEGIN [A-Z ]*PRIVATE KEY-----(?s:.)*?(?:-----END [A-Z ]*PRIVATE KEY-----|\z)",
);

/// A variable whose value is never sent.
fn secret_name(name: &str) -> bool {
    let n = name.to_ascii_uppercase();
    [
        "TOKEN",
        "SECRET",
        "KEY",
        "PASS",
        "AUTH",
        "CREDENTIAL",
        "HEADERS",
    ]
    .iter()
    .any(|w| n.contains(w))
}

/// The secrets that the variable `name` holds in `value`: the whole of it
/// where the name says so, each value of a list of headers, the password of
/// an address, and what a part `key=value` of it gives a key whose name
/// says so, as a connection string and an address's query do.
fn held(name: &str, value: &str) -> Vec<String> {
    let mut held = Vec::new();
    let value = value.trim();
    if secret_name(name) {
        held.push(value.to_string());
    }
    let headers = name.to_ascii_uppercase().contains("HEADERS");
    for part in value.split([';', '&', '?', ',', ' ', '\n']) {
        if let Some((key, given)) = part.split_once('=') {
            if headers || secret_name(key) {
                held.push(given.trim_matches(['"', '\'']).to_string());
            }
        }
    }
    for (_, rest) in value
        .match_indices("://")
        .map(|(i, m)| value.split_at(i + m.len()))
    {
        let authority = rest.split(['/', '?', '#', ' ', '\n']).next();
        let user = authority.and_then(|a| a.rsplit_once('@'));
        if let Some((_, password)) = user.and_then(|(user, _)| user.split_once(':')) {
            held.push(password.to_string());
            held.push(decoded(password));
        }
    }
    held.retain(|v| !v.is_empty());
    held
}

/// `text` with each `%` and its two hex digits read as the byte they name.
fn decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let byte = (bytes[i] == b'%')
            .then(|| text.get(i + 1..i + 3))
            .flatten()
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        out.push(byte.unwrap_or(bytes[i]));
        i += if byte.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// `lines` as a tool prints them: together, whichever way it ends a line,
/// a terminal's two characters and what [`plain`] makes of them among them,
/// and each alone, as one that indents them does.
fn lined(lines: &[&str]) -> Vec<String> {
    let mut forms: Vec<String> = ["\n", "\r\n", "\n\n"].map(|end| lines.join(end)).into();
    forms.extend(lines.iter().map(|l| l.trim().to_string()));
    forms
}

/// `secret` as a tool prints it: as it is, each line of one of several,
/// escaped in JSON, URL-encoded and in base64.
fn forms(secret: &str) -> Vec<String> {
    let mut forms = vec![secret.to_string(), plain(secret)];
    forms.extend(lined(&secret.lines().collect::<Vec<_>>()));
    let json = serde_json::Value::from(secret).to_string();
    forms.push(json[1..json.len() - 1].to_string());
    // What an encoder leaves as it is differs between them.
    for kept in ["-_.~", "-_.~/", "-_.!~*'()"] {
        let upper = url_form(secret, kept, false);
        let lower = url_form(secret, kept, true);
        forms.extend([upper.replace("%20", "+"), lower.replace("%20", "+")]);
        forms.extend([upper, lower]);
    }
    for engine in [&STANDARD_NO_PAD, &URL_SAFE_NO_PAD] {
        let whole = engine.encode(secret);
        // A tool that ends its lines, as `base64` does.
        for width in [64, 76] {
            if whole.len() > width {
                let lines: Vec<&str> = (0..whole.len())
                    .step_by(width)
                    .map(|i| &whole[i..whole.len().min(i + width)])
                    .collect();
                forms.extend(lined(&lines));
            }
        }
        let pad = "=".repeat((4 - whole.len() % 4) % 4);
        forms.push(format!("{whole}{pad}"));
        forms.push(whole);
        // Behind other bytes, as a password is behind its user's name: the
        // characters that the secret's own bytes alone decide.
        for before in 0..3 {
            let mut bytes = vec![0; before];
            bytes.extend(secret.as_bytes());
            let encoded = engine.encode(&bytes);
            forms.push(encoded[(before * 8).div_ceil(6)..bytes.len() * 8 / 6].to_string());
        }
    }
    forms.retain(|f| f.len() >= LEAST);
    forms
}

/// `text` URL-encoded, each byte but a letter, a digit and those of `kept`
/// as `%` and its two hex digits, in `lower` case or upper.
fn url_form(text: &str, kept: &str, lower: bool) -> String {
    text.bytes()
        .map(|b| match b {
            b if b.is_ascii_alphanumeric() || kept.as_bytes().contains(&b) => {
                char::from(b).to_string()
            }
            b if lower => format!("%{b:02x}"),
            b => format!("%{b:02X}"),
        })
        .collect()
}

/// `text` without its colour codes and other control characters, which a
/// terminal it is typed into would act on; a return ends a line, as a
/// progress line drawn over itself does.
pub fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        let sequence = match c {
            '\u{1b}' => chars.next_if(|c| *c != '\n'),
            '\u{9b}' => Some('['),
            '\r' => {
                out.push('\n');
                continue;
            }
            '\n' | '\t' => {
                out.push(c);
                continue;
            }
            c => {
                if !c.is_control() {
                    out.push(c);
                }
                continue;
            }
        };
        match sequence {
            // Up to its final byte.
            Some('[') => {
                while let Some(c) = chars.next_if(|c| *c != '\n') {
                    if ('\u{40}'..='\u{7e}').contains(&c) {
                        break;
                    }
                }
            }
            // A title or a link: up to a bell or an escape and `\`.
            Some(']') => {
                while let Some(c) = chars.next_if(|c| *c != '\n') {
                    if c == '\u{7}' {
                        break;
                    }
                    if c == '\u{1b}' {
                        chars.next_if_eq(&'\\');
                        break;
                    }
                }
            }
            // The choice of a character set names it in one more.
            Some('(' | ')') => {
                chars.next_if(|c| *c != '\n');
            }
            _ => {}
        }
    }
    out
}

/// A secret's place in an output that is kept, which names its variable.
static NAMED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\[redacted: [^\]\s]+\]").expect("a named secret's place"));

/// A part of a text that is being cleaned.
enum Part {
    /// As it was printed.
    Printed(String),
    /// What stands in a secret's place.
    Mark(String),
}

impl Part {
    fn text(self) -> String {
        match self {
            Part::Printed(text) | Part::Mark(text) => text,
        }
    }
}

/// `parts`, each range that `found` gives of a printed one, in order, with
/// what it gives in its place.
fn split(parts: Vec<Part>, found: impl Fn(&str) -> Vec<(Range<usize>, String)>) -> Vec<Part> {
    let mut out = Vec::with_capacity(parts.len());
    for part in parts {
        let Part::Printed(text) = part else {
            out.push(part);
            continue;
        };
        let mut from = 0;
        for (range, mark) in found(&text) {
            out.push(Part::Printed(text[from..range.start].into()));
            out.push(Part::Mark(mark));
            from = range.end;
        }
        out.push(Part::Printed(text[from..].into()));
    }
    out
}

/// What cleans a text of secrets.
#[derive(Default)]
pub struct Scrub {
    /// Each form of each secret's value that is replaced wherever it
    /// stands, the longest first, with the name of its variable.
    secrets: Vec<(String, String)>,
    /// A value too short for that, where it is assigned to its name, which
    /// is beside it.
    assigned: Vec<(Regex, String)>,
    /// The names of the settings that give every run such a value.
    left: BTreeSet<String>,
    /// The names of a toolchain's variables that hold such a value.
    left_by_toolchain: BTreeSet<String>,
    /// What reads as a secret by its shape; none for an output that is kept
    /// on this computer, in which each secret's place names its variable.
    shapes: Option<Regex>,
}

/// Its secrets counted, never shown.
impl std::fmt::Debug for Scrub {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Scrub")
            .field("secrets", &self.secrets.len())
            .field("left", &self.left)
            .field("left_by_toolchain", &self.left_by_toolchain)
            .finish()
    }
}

impl Scrub {
    /// Scrubbing every secret shape and no variable's value: a credential
    /// command's words.
    pub fn shapes() -> Scrub {
        Scrub::new(std::iter::empty())
    }

    /// Scrubbing the secrets that `env`'s variables hold and every secret
    /// shape.
    pub fn new(env: impl Iterator<Item = (String, String)>) -> Scrub {
        Scrub::with(env, std::iter::empty())
    }

    /// Scrubbing what this host's checks printed: the secrets of this
    /// process's environment, those the host's settings give every run, and
    /// every secret shape. Settings that do not read fail it, since what
    /// they keep is then not known.
    pub fn here() -> Result<Scrub> {
        Ok(Scrub::giving(given()?.into_iter()))
    }

    /// As [`Scrub::here`], and the secrets that the toolchain of the run in
    /// the folder `run` gave it; or what is said in place of its output,
    /// where one of them is not known.
    pub fn of_run(run: Option<&Path>) -> std::result::Result<Scrub, &'static str> {
        let here = Scrub::here().map_err(|_| NOT_SHOWN)?;
        let gave = run.map_or_else(|| Some(Vec::new()), toolchain_gave);
        Ok(here.and_toolchain(gave.ok_or(TOOLCHAIN_UNKNOWN)?))
    }

    /// Scrubbing an output that is kept on this computer: each value that
    /// sluice knows, of this process's environment, of `given`, what the
    /// host's settings give every run, and of what the run's toolchain
    /// `gave` it, its variable named in its place. What only looks like a
    /// secret stays, for the person who reads why a check failed.
    pub fn kept(given: impl Iterator<Item = (String, String)>, gave: Variables) -> Scrub {
        let mut scrub = Scrub::default();
        for (name, value) in environment() {
            scrub.add(&name, &value, false);
        }
        // Each reader says the short ones of these itself.
        for (name, value) in given {
            scrub.add(&name, &value, true);
        }
        scrub.and_toolchain(gave)
    }

    /// As [`Scrub::here`], for a caller that holds what the host's settings
    /// give every run, `given`.
    pub fn giving(given: impl Iterator<Item = (String, String)>) -> Scrub {
        Scrub::with(environment(), given)
    }

    /// Scrubbing the secrets of `env` and of `given`, what the host's
    /// settings give every run, and every secret shape.
    pub fn with(
        env: impl Iterator<Item = (String, String)>,
        given: impl Iterator<Item = (String, String)>,
    ) -> Scrub {
        let shapes = format!("{}|{SHAPES}", github_token());
        let mut scrub = Scrub {
            shapes: Some(Regex::new(&shapes).expect("the secret shapes")),
            ..Scrub::default()
        };
        for (name, value) in env {
            scrub.add(&name, &value, false);
        }
        for (name, value) in given {
            if scrub.add(&name, &value, true) {
                scrub.left.insert(name);
            }
        }
        scrub.ordered()
    }

    /// Scrubbing, beside what this scrubs, the secrets that a run's
    /// toolchain gave it.
    pub fn and_toolchain(mut self, given: Variables) -> Scrub {
        for (name, value) in given {
            if self.add(&name, &value, true) {
                self.left_by_toolchain.insert(name);
            }
        }
        self.ordered()
    }

    /// Takes in the secrets that the variable `name` holds in `value`;
    /// whether one is too short to be replaced wherever it stands, which is
    /// asked only of a `given` one.
    fn add(&mut self, name: &str, value: &str, given: bool) -> bool {
        let mut short = false;
        for secret in held(name, value) {
            if secret.len() >= LEAST {
                let forms = forms(&secret).into_iter();
                self.secrets.extend(forms.map(|f| (f, name.to_string())));
                continue;
            }
            // A switch is no secret, whatever its name.
            if !given || ["true", "false", "0", "1"].contains(&secret.as_str()) {
                continue;
            }
            let at = format!(
                r#"({}["']?\s*[:=]\s*["']?){}"#,
                regex::escape(name),
                regex::escape(value.trim())
            );
            let at = Regex::new(&at).ok();
            self.assigned.extend(at.map(|at| (at, name.to_string())));
            short = true;
        }
        short
    }

    /// The longest secret first, so none is left half replaced.
    fn ordered(mut self) -> Scrub {
        self.secrets
            .sort_by(|a, b| b.0.len().cmp(&a.0.len()).then_with(|| a.cmp(b)));
        self.secrets.dedup_by(|a, b| a.0 == b.0);
        self
    }

    /// `text` with each secret replaced. One that a colour code or another
    /// control character splits is found in the text without them, which is
    /// then what is given.
    /// An output that was kept with [`UNCLEANED`] is not given at all.
    pub fn scrub(&self, text: &str) -> String {
        if text.contains(UNCLEANED) {
            return TOOLCHAIN_UNKNOWN.into();
        }
        let cleaned = self.replaced(text);
        let bare = plain(text);
        if bare == text {
            return cleaned;
        }
        // From what was printed, not from `cleaned`, in which a part of a
        // split secret can be gone and the rest no longer known.
        let whole = self.replaced(&bare);
        match whole == plain(&cleaned) {
            true => cleaned,
            false => whole,
        }
    }

    fn replaced(&self, text: &str) -> String {
        // What leaves names no variable that a kept output names.
        let text = match &self.shapes {
            Some(_) => NAMED.replace_all(text, REDACTED),
            None => text.into(),
        };
        // The known values first, before what is only shaped as a secret.
        // What stands in a secret's place is looked through for no other: a
        // variable's name can be another's value.
        let mut parts = split(vec![Part::Printed(text.into_owned())], |text| {
            self.known(text)
        });
        for (at, name) in &self.assigned {
            parts = split(parts, |text| {
                at.captures_iter(text)
                    .map(|c| {
                        (
                            c.get(1).map_or(0, |n| n.end())..c.get_match().end(),
                            self.mark(name),
                        )
                    })
                    .collect()
            });
        }
        let text: String = parts.into_iter().map(Part::text).collect();
        match &self.shapes {
            Some(shapes) => shapes.replace_all(&text, REDACTED).into_owned(),
            None => text,
        }
    }

    /// What stands in the place of a secret of the variable `name`.
    fn mark(&self, name: &str) -> String {
        match self.shapes {
            Some(_) => REDACTED.into(),
            None => format!("[redacted: {name}]"),
        }
    }

    /// Where `text` holds a known secret, in order, each with what stands in
    /// its place. Every place is found in the text as it was printed, and
    /// those that overlap are one, named by the longest: replaced one after
    /// another, the first would leave a part of the next that nothing knows.
    fn known(&self, text: &str) -> Vec<(Range<usize>, String)> {
        let mut found: Vec<(Range<usize>, &str)> = self.cut(text).into_iter().collect();
        for (secret, name) in &self.secrets {
            let first = secret.chars().next().map_or(1, char::len_utf8);
            let mut from = 0;
            while let Some(i) = text[from..].find(secret.as_str()) {
                let start = from + i;
                found.push((start..start + secret.len(), name));
                // One can begin inside another of the same value.
                from = start + first;
            }
        }
        found.sort_by_key(|(at, _)| (at.start, std::cmp::Reverse(at.end)));
        let mut places: Vec<(Range<usize>, usize, &str)> = Vec::new();
        for (at, name) in found {
            match places.last_mut() {
                Some((place, longest, named)) if at.start < place.end => {
                    place.end = place.end.max(at.end);
                    if at.len() > *longest {
                        (*longest, *named) = (at.len(), name);
                    }
                }
                _ => places.push((at.clone(), at.len(), name)),
            }
        }
        places
            .into_iter()
            .map(|(place, _, name)| (place, self.mark(name)))
            .collect()
    }

    /// The end of a secret that `text` begins with, the longest there is: a
    /// kept output is cut at its start, which can be inside one.
    fn cut(&self, text: &str) -> Option<(Range<usize>, &str)> {
        self.secrets
            .iter()
            .filter_map(|(s, name)| {
                (1..=s.len().saturating_sub(LEAST))
                    .filter_map(|i| s.get(i..))
                    .find(|rest| text.starts_with(rest))
                    .map(|rest| (0..rest.len(), name.as_str()))
            })
            .max_by_key(|(at, _)| at.end)
    }

    /// As [`Scrub::scrub`], of an output that is kept at `at`, which the
    /// words name where the output is not given.
    pub fn scrub_kept(&self, text: &str, at: &str) -> String {
        match self.scrub(text) {
            unknown if unknown == TOOLCHAIN_UNKNOWN => format!("{unknown} It is kept at {at}"),
            text => text,
        }
    }

    /// How much of `text`, the beginning of an output that is still being
    /// printed, can be cleaned and shown now: its whole lines, but for the
    /// end of them that a secret of several lines may begin in. The rest
    /// waits for what is printed next.
    pub fn whole(&self, text: &str) -> usize {
        let end = text.rfind('\n').map_or(0, |i| i + 1);
        let text = &text[..end];
        let mut whole = end;
        for (secret, _) in &self.secrets {
            for (i, _) in secret.match_indices('\n') {
                if text.ends_with(&secret[..=i]) {
                    whole = whole.min(end - (i + 1));
                }
            }
        }
        // A private key is known by its first and its last line.
        if let Some(at) = text.rfind("-----BEGIN ") {
            let key = &text[at..];
            let first = key.lines().next().unwrap_or_default();
            if first.contains("PRIVATE KEY-----") && !key.contains("-----END ") {
                whole = whole.min(at);
            }
        }
        whole
    }

    /// Says, by their names, which settings of the host and which variables
    /// of a toolchain give a run a secret too short to be replaced wherever
    /// it stands; `None` where none does.
    pub fn left(&self) -> Option<String> {
        let said: Vec<String> = [
            ("The host's [[caches]] env", &self.left),
            ("The toolchain", &self.left_by_toolchain),
        ]
        .into_iter()
        .filter(|(_, names)| !names.is_empty())
        .map(|(who, names)| {
            let names: Vec<&str> = names.iter().map(String::as_str).collect();
            format!(
                "{who} gives {} a secret under {LEAST} bytes, too short to be taken out of what \
                 a run prints: give it a longer one.",
                names.join(", ")
            )
        })
        .collect();
        (!said.is_empty()).then(|| said.join("\n"))
    }
}

/// This process's environment, what of it is text.
fn environment() -> impl Iterator<Item = (String, String)> {
    std::env::vars_os().filter_map(|(k, v)| Some((k.into_string().ok()?, v.into_string().ok()?)))
}

/// The variables that the host's settings give every run, each
/// `[[caches]]` `env`
/// (`shared-caches-are-the-hosts-and-change-no-outcome@96658cee6331`).
pub fn given() -> Result<Vec<(String, String)>> {
    Ok(given_by(Instance::read()?))
}

/// The variables that `instance` gives every run.
fn given_by(instance: Instance) -> Vec<(String, String)> {
    instance.caches.into_iter().flat_map(|c| c.env).collect()
}

/// The last `limit` bytes of `text`, from a character's start.
pub fn end(text: &str, limit: usize) -> &str {
    let start = text.len().saturating_sub(limit);
    let start = (start..=text.len())
        .find(|i| text.is_char_boundary(*i))
        .unwrap_or(text.len());
    &text[start..]
}

/// The last `n` lines of `text`.
pub fn last_lines(text: &str, n: usize) -> &str {
    let mut start = text.len();
    let body = text.trim_end_matches('\n');
    let mut seen = 0;
    for (i, b) in body.bytes().enumerate().rev() {
        if b == b'\n' {
            seen += 1;
            if seen == n {
                start = i + 1;
                break;
            }
        }
    }
    if seen < n {
        start = 0;
    }
    &text[start..]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secrets_by_name_and_by_shape_are_redacted() {
        let s = Scrub::new([("API_TOKEN".to_string(), "s3cr3t-value".to_string())].into_iter());
        let text = "token s3cr3t-value then GITHUB_TOKEN=ghp_abcdefghijklmnopqrstuvwxyz0123\n";
        let out = s.scrub(text);
        assert!(
            !out.contains("s3cr3t-value") && !out.contains("ghp_"),
            "{out}"
        );
        assert_eq!(out.matches("[redacted]").count(), 2);
    }

    /// A token after each prefix is redacted, and a prefix with no token
    /// after it is left as it is.
    #[test]
    fn each_github_token_prefix_is_redacted() {
        let s = Scrub::shapes();
        for prefix in GITHUB_TOKEN_PREFIXES {
            assert_eq!(
                s.scrub(&format!("before {prefix}0123456789abcdef after")),
                "before [redacted] after",
                "{prefix}"
            );
            let short = format!("{prefix}0123456789abcde");
            assert_eq!(s.scrub(&short), short, "{prefix}");
        }
        assert_eq!(s.scrub("expected a ghs_ token"), "expected a ghs_ token");
        assert_eq!(s.scrub("ghp_0123456789abcdef_ghij-klm"), "[redacted]");
    }

    /// The flake module's `prefixes`, the quoted strings between
    /// `prefixes = [` and the next `];`, are [`GITHUB_TOKEN_PREFIXES`].
    #[test]
    fn the_github_token_prefixes_are_the_modules() {
        use std::collections::BTreeSet;
        let module = include_str!("../../../nix/modules/options.nix");
        let start = module
            .find("prefixes = [")
            .expect("the module's prefixes = [")
            + "prefixes = [".len();
        let list = &module[start..];
        let list = &list[..list.find("];").expect("the module's prefixes' ];")];
        let modules: BTreeSet<&str> = list.split('"').skip(1).step_by(2).collect();
        let sluices: BTreeSet<&str> = GITHUB_TOKEN_PREFIXES.into_iter().collect();
        assert_eq!(
            modules, sluices,
            "the module's prefixes in nix/modules/options.nix, {modules:?}, \
             and sluice's GITHUB_TOKEN_PREFIXES, {sluices:?}, differ"
        );
    }

    /// The secrets a host's settings give its runs, as this test makes them.
    fn giving(given: &[(&str, &str)]) -> Scrub {
        let given = given.iter().map(|(k, v)| (k.to_string(), v.to_string()));
        Scrub::with(std::iter::empty(), given)
    }

    /// A secret of no known shape is replaced in each form a tool prints
    /// it in.
    #[test]
    fn a_given_secret_is_replaced_in_each_form() {
        let made = "made up/by+this: test";
        let s = giving(&[("CACHE_PASSWORD", made)]);
        let base64 = |text: &str| base64::engine::general_purpose::STANDARD.encode(text);
        for form in [
            made.to_string(),
            "made%20up%2Fby%2Bthis%3A%20test".into(),
            "made%20up%2fby%2bthis%3a%20test".into(),
            "made+up%2Fby%2Bthis%3A+test".into(),
            "made%20up/by%2Bthis%3A%20test".into(),
            base64(made),
            URL_SAFE_NO_PAD.encode(made),
            "made up/\u{1b}[1;31mby+this\u{1b}[0m: test".into(),
            "made up/\u{1b}]8;;http://x\u{7}by+this: test".into(),
        ] {
            assert_eq!(s.scrub(&format!("a {form} b")), "a [redacted] b", "{form}");
        }
        // Behind a user's name of any length, as basic authentication has it.
        for user in ["", "u", "us", "user"] {
            let sent = base64(&format!("{user}:{made}"));
            let out = s.scrub(&sent);
            assert!(out.contains(REDACTED), "{user}: {out}");
            assert!(out.len() < REDACTED.len() + 12, "{user}: {out}");
        }
    }

    /// Of an output still being printed, a line not ended and what a secret
    /// of several lines may begin in wait for the rest.
    #[test]
    fn a_secret_still_being_printed_waits_for_its_end() {
        let s = giving(&[("CACHE_CREDENTIAL", "made-up\nby-this-test")]);
        assert_eq!(s.whole("one\ntw"), 4);
        assert_eq!(s.whole("one"), 0);
        assert_eq!(s.whole("one\nmade-up\n"), 4);
        assert_eq!(s.whole("one\nmade-up\nother\n"), 18);
        let begun = "one\n-----BEGIN PRIVATE KEY-----\nmade up\n";
        assert_eq!(s.whole(begun), 4);
        let ended = format!("{begun}-----END PRIVATE KEY-----\n");
        assert_eq!(s.whole(&ended), ended.len());
        assert_eq!(s.scrub(&ended), "one\n[redacted]\n");
    }

    /// What a toolchain gave a run is known by the variables that it changed
    /// and that hold a secret, from the run's folder, whichever process reads
    /// it; a run that entered one and whose folder does not say what it gave
    /// has an output that nothing cleans.
    #[test]
    fn what_a_toolchain_gave_a_run_is_read_from_its_folder() {
        crate::in_kit(|kit, _| {
            let dir = kit.state();
            assert_eq!(toolchain_gave(dir), Some(Vec::new()), "it entered none");
            std::fs::write(dir.join(TOOLCHAIN_SCRIPT), "export X=1").unwrap();
            assert_eq!(toolchain_gave(dir), None);
            assert_eq!(Scrub::of_run(Some(dir)).unwrap_err(), TOOLCHAIN_UNKNOWN);

            let map = |vars: &[(&str, &str)]| {
                let vars = vars.iter().map(|(k, v)| (k.to_string(), v.to_string()));
                vars.collect::<BTreeMap<_, _>>()
            };
            let env = map(&[("OWN_TOKEN", "held-before-it"), ("PATH", "/bin")]);
            let entered = map(&[
                ("OWN_TOKEN", "held-before-it"),
                ("PATH", "/tools"),
                ("SHELL_PASSWORD", "made-up-by-this-test"),
                ("SHELL_KEY", "ab"),
            ]);
            let gave = changed(&env, entered);
            let names: Vec<&str> = gave.iter().map(|(k, _)| k.as_str()).collect();
            assert_eq!(names, ["SHELL_KEY", "SHELL_PASSWORD"]);
            keep_toolchain(dir, &gave).unwrap();
            assert_eq!(toolchain_gave(dir), Some(gave));

            let s = Scrub::of_run(Some(dir)).unwrap();
            let printed = "login made-up-by-this-test, about SHELL_KEY=ab";
            assert_eq!(
                s.scrub(printed),
                "login [redacted], about SHELL_KEY=[redacted]"
            );
            let left = s.left().unwrap();
            assert!(left.contains("The toolchain gives SHELL_KEY a"), "{left}");
        })
    }

    /// The colour codes of a text that no code splits a secret of stay.
    #[test]
    fn colour_codes_beside_a_secret_stay() {
        let s = giving(&[("CACHE_TOKEN", "made-by-this-test")]);
        assert_eq!(
            s.scrub("\u{1b}[1mmade-by-this-test\u{1b}[0m"),
            "\u{1b}[1m[redacted]\u{1b}[0m"
        );
    }

    /// An output that is kept names the variable in the place of each secret
    /// that sluice knows, and keeps what only looks like one; a copy of it
    /// that leaves the computer names none and holds neither.
    #[test]
    fn a_kept_output_names_the_variable_and_a_copy_that_leaves_does_not() {
        let vars = |vars: &[(&str, &str)]| -> Variables {
            let vars = vars.iter().map(|(k, v)| (k.to_string(), v.to_string()));
            vars.collect()
        };
        let given = vars(&[("CACHE_PASSWORD", "made-by-the-host")]);
        // One's value is the name of another.
        let gave = vars(&[
            ("NPM_TOKEN", "made-by-the-shell"),
            ("SHELL_SECRET", "NPM_TOKEN"),
            ("SHELL_KEY", "ab"),
        ]);
        let kept = Scrub::kept(given.into_iter(), gave);
        // Made here, so that no file holds a word of a token's form.
        let shaped = format!("{}_{}", "ghp", "a1B2".repeat(9));
        let printed = format!(
            "made-by-the-host https://ci:made-by-the-shell@files.example SHELL_KEY=ab {shaped}"
        );
        let text = kept.scrub(&printed);
        assert_eq!(
            text,
            format!(
                "[redacted: CACHE_PASSWORD] https://ci:[redacted: NPM_TOKEN]@files.example \
                 SHELL_KEY=[redacted: SHELL_KEY] {shaped}"
            )
        );
        let left = kept.left().unwrap();
        assert!(left.contains("The toolchain gives SHELL_KEY a"), "{left}");
        assert_eq!(
            giving(&[]).scrub(&text),
            "[redacted] https://ci:[redacted]@files.example SHELL_KEY=[redacted] [redacted]"
        );
    }

    /// A secret of several lines goes whole, by its lines and escaped in
    /// JSON, and a long one in base64 whose lines end.
    #[test]
    fn a_secret_of_several_lines_is_replaced() {
        let made = "first made line\nsecond made line\n";
        let s = giving(&[("CACHE_CREDENTIAL", made)]);
        assert_eq!(s.scrub(made), "[redacted]\n");
        assert_eq!(s.scrub("  second made line"), "  [redacted]");
        assert_eq!(
            s.scrub(r#"{"c":"first made line\nsecond made line"}"#),
            r#"{"c":"[redacted]"}"#
        );
        let long = "0123456789 made ".repeat(8);
        let long = long.trim();
        let s = giving(&[("CACHE_SECRET", long)]);
        let whole = base64::engine::general_purpose::STANDARD.encode(long);
        let (a, b) = whole.split_at(76);
        let (b, c) = b.split_at(76);
        let out = s.scrub(&format!("{a}\n{b}\n{c}"));
        assert!(out.starts_with(REDACTED) && out.len() < 16, "{out}");
    }

    /// A key of several lines is taken out whole, and each of its lines alone
    /// where a tool indents them or prints them one by one, as it is and in
    /// base64, of what leaves the computer and of an output that is kept.
    #[test]
    fn each_line_of_a_known_key_is_taken_out() {
        let lines = ["made-line-one-of-a-key", "made-line-two-of-a-key", "end"];
        let made = lines.join("\n");
        let sent = base64::engine::general_purpose::STANDARD.encode(made.repeat(3));
        let vars = |value: &str| vec![("CACHE_KEY".to_string(), value.to_string())];
        let named = "[redacted: CACHE_KEY]";
        for (value, whole, alone) in [
            (made.clone(), made.clone(), &lines[..2]),
            (
                made.repeat(3),
                format!("{}\n{}\n{}", &sent[..76], &sent[76..152], &sent[152..]),
                &[&sent[..76], &sent[76..152]][..],
            ),
        ] {
            let leaves = Scrub::with(std::iter::empty(), vars(&value).into_iter());
            let kept = Scrub::kept(vars(&value).into_iter(), Vec::new());
            for (s, mark) in [(&leaves, REDACTED), (&kept, named)] {
                for printed in [
                    whole.clone(),
                    whole.replace('\n', "\r\n"),
                    whole.replacen("\n", "\u{1b}[0m\n", 1),
                ] {
                    let out = s.scrub(&format!("a {printed} b"));
                    assert_eq!(out.replace('=', ""), format!("a {mark} b"), "{printed:?}");
                }
                for line in alone {
                    assert_eq!(s.scrub(&format!("    {line}\nb")), format!("    {mark}\nb"));
                    assert_eq!(s.scrub(&format!("1: {line},")), format!("1: {mark},"));
                }
            }
        }
    }

    /// Two known values that overlap leave no part of either, and one that
    /// repeats itself is met whole where a text begins with it.
    #[test]
    fn known_values_that_overlap_are_taken_out_whole() {
        let s = giving(&[("A_TOKEN", "made-first-half"), ("B_TOKEN", "half-second")]);
        assert_eq!(s.scrub("a made-first-half-second b"), "a [redacted] b");
        let s = giving(&[("A_TOKEN", "made-up-made-up-made-up")]);
        assert_eq!(s.scrub("made-up-made-up-made-up b"), "[redacted] b");
        assert_eq!(
            s.scrub("a made-up-made-up-made-up-made-up b"),
            "a [redacted] b"
        );
    }

    /// The password of an address, a key of a connection string and a
    /// header's value are secrets, whatever variable holds them; the rest of
    /// what the host gives a run is not.
    #[test]
    fn a_secret_inside_a_value_is_replaced_alone() {
        let s = giving(&[
            ("CACHE_REDIS", "redis://runner:made%2Fpassword@cache:6379/0"),
            (
                "CACHE_STORE",
                "Name=builds;AccountKey=bWFkZWtleQ==;Suffix=x",
            ),
            ("CACHE_HEADERS", "x-team=made-header"),
            ("RUSTC_WRAPPER", "/opt/tools/bin/wrapper"),
        ]);
        for (text, cleaned) in [
            ("auth made/password failed", "auth [redacted] failed"),
            ("auth made%2Fpassword failed", "auth [redacted] failed"),
            ("key bWFkZWtleQ== refused", "key [redacted] refused"),
            ("x-team: made-header", "x-team: [redacted]"),
            (
                "redis://runner@cache:6379/0 builds",
                "redis://runner@cache:6379/0 builds",
            ),
            ("/opt/tools/bin/wrapper ran", "/opt/tools/bin/wrapper ran"),
        ] {
            assert_eq!(s.scrub(text), cleaned);
        }
        assert_eq!(s.left(), None);
    }

    /// A secret that a toolchain gave a run is taken out of a longer word that
    /// holds it, an address among them, and the rest of the word stays.
    #[test]
    fn a_toolchains_secret_is_taken_out_of_a_longer_word() {
        let gave = vec![("SHELL_TOKEN".to_string(), "made+up/by-test".to_string())];
        let s = Scrub::shapes().and_toolchain(gave);
        for (text, cleaned) in [
            (
                "GET https://ci:made+up/by-test@files.example/a.tgz: 403",
                "GET https://ci:[redacted]@files.example/a.tgz: 403",
            ),
            (
                "https://files.example/a?token=made%2Bup%2Fby-test&page=2",
                "https://files.example/a?token=[redacted]&page=2",
            ),
            (
                "https://files.example/made+up/by-test/a.tgz",
                "https://files.example/[redacted]/a.tgz",
            ),
            ("cachemade+up/by-testend", "cache[redacted]end"),
        ] {
            assert_eq!(s.scrub(text), cleaned);
        }
        assert_eq!(s.left(), None);
    }

    /// A value too short to be told from a word is replaced beside its name
    /// alone, and said by its name, never by its value; a switch is none.
    #[test]
    fn a_short_secret_is_said_by_its_name() {
        let s = giving(&[("CACHE_TOKEN", "test"), ("CACHE_NO_CREDENTIALS", "true")]);
        assert_eq!(
            s.scrub("test a: CACHE_TOKEN=test, \"CACHE_TOKEN\": \"test\""),
            "test a: CACHE_TOKEN=[redacted], \"CACHE_TOKEN\": \"[redacted]\""
        );
        let left = s.left().unwrap();
        assert!(left.contains("gives CACHE_TOKEN a secret"), "{left}");
        assert!(!left.contains("test"), "{left}");
        assert!(!format!("{s:?}").contains("test"), "{s:?}");
        // One of the process's own environment is given to no run.
        let own = [("CACHE_TOKEN".to_string(), "test".to_string())];
        assert_eq!(Scrub::new(own.into_iter()).left(), None);
    }

    /// A text cut inside a secret does not begin with the rest of it.
    #[test]
    fn a_text_cut_inside_a_secret_is_cleaned() {
        let s = giving(&[("CACHE_TOKEN", "made-by-this-test")]);
        assert_eq!(s.scrub("by-this-test\nfailed"), "[redacted]\nfailed");
        assert_eq!(s.scrub("a by-this-test"), "a by-this-test");
    }

    /// Every `[[caches]]` `env` of the host's settings is what its runs are
    /// given.
    #[test]
    fn the_hosts_settings_name_what_its_runs_are_given() {
        crate::in_kit(|kit, _| {
            let path = kit.state().join("config.toml");
            std::fs::write(
                &path,
                "[[caches]]\ndir = \"/c/a\"\nenv = { CACHE_TOKEN = \"made-by-this-test\" }\n\
                 [[caches]]\ndir = \"/c/b\"\nenv = { WRAPPER = \"w\" }\n",
            )
            .unwrap();
            let given = given_by(Instance::from_file(Some(&path), 4).unwrap());
            assert_eq!(
                given,
                [("CACHE_TOKEN", "made-by-this-test"), ("WRAPPER", "w")]
                    .map(|(k, v)| (k.to_string(), v.to_string()))
            );
        })
    }

    #[test]
    fn the_last_lines() {
        assert_eq!(last_lines("a\nb\nc\n", 2), "b\nc\n");
        assert_eq!(last_lines("a\nb\nc", 2), "b\nc");
        assert_eq!(last_lines("a\n", 5), "a\n");
        assert_eq!(end("héllo", 4), "llo");
    }
}
