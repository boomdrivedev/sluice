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

use std::collections::BTreeSet;

use anyhow::Result;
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

/// `secret` as a tool prints it: as it is, each line of one of several,
/// escaped in JSON, URL-encoded and in base64.
fn forms(secret: &str) -> Vec<String> {
    let mut forms = vec![secret.to_string()];
    forms.extend(secret.lines().map(|l| l.trim().to_string()));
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
                forms.push(lines.join("\n"));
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

pub struct Scrub {
    /// Each form of each secret's value that is replaced wherever it
    /// stands, the longest first.
    secrets: Vec<String>,
    /// A value too short for that, where it is assigned to its name.
    assigned: Vec<Regex>,
    /// The names of the settings that give every run such a value.
    left: BTreeSet<String>,
    shapes: Regex,
}

/// Its secrets counted, never shown.
impl std::fmt::Debug for Scrub {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Scrub")
            .field("secrets", &self.secrets.len())
            .field("left", &self.left)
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

    /// As [`Scrub::here`], for a caller that holds what the host's settings
    /// give every run, `given`.
    pub fn giving(given: impl Iterator<Item = (String, String)>) -> Scrub {
        let env = std::env::vars_os()
            .filter_map(|(k, v)| Some((k.into_string().ok()?, v.into_string().ok()?)));
        Scrub::with(env, given)
    }

    /// Scrubbing the secrets of `env` and of `given`, what the host's
    /// settings give every run, and every secret shape.
    pub fn with(
        env: impl Iterator<Item = (String, String)>,
        given: impl Iterator<Item = (String, String)>,
    ) -> Scrub {
        let mut secrets = BTreeSet::new();
        let mut assigned = Vec::new();
        let mut left = BTreeSet::new();
        let every = env.map(|v| (v, false)).chain(given.map(|v| (v, true)));
        for ((name, value), is_given) in every {
            for secret in held(&name, &value) {
                if secret.len() >= LEAST {
                    secrets.extend(forms(&secret));
                    continue;
                }
                // A switch is no secret, whatever its name.
                if !is_given || ["true", "false", "0", "1"].contains(&secret.as_str()) {
                    continue;
                }
                let at = format!(
                    r#"({}["']?\s*[:=]\s*["']?){}"#,
                    regex::escape(&name),
                    regex::escape(value.trim())
                );
                assigned.extend(Regex::new(&at));
                left.insert(name.clone());
            }
        }
        // The longest first, so none is left half replaced.
        let mut secrets: Vec<String> = secrets.into_iter().collect();
        secrets.sort_by_key(|v| std::cmp::Reverse(v.len()));
        Scrub {
            secrets,
            assigned,
            left,
            shapes: Regex::new(&format!("{}|{SHAPES}", github_token())).expect("the secret shapes"),
        }
    }

    /// `text` with each secret replaced. One that a colour code or another
    /// control character splits is found in the text without them, which is
    /// then what is given.
    pub fn scrub(&self, text: &str) -> String {
        let cleaned = self.replaced(text);
        let plain = plain(&cleaned);
        if plain == cleaned {
            return cleaned;
        }
        let whole = self.replaced(&plain);
        match whole == plain {
            true => cleaned,
            false => whole,
        }
    }

    fn replaced(&self, text: &str) -> String {
        let mut text = self.headless(text);
        for s in &self.secrets {
            if text.contains(s.as_str()) {
                text = text.replace(s.as_str(), REDACTED);
            }
        }
        for at in &self.assigned {
            text = at
                .replace_all(&text, format!("${{1}}{REDACTED}"))
                .into_owned();
        }
        self.shapes.replace_all(&text, REDACTED).into_owned()
    }

    /// `text` without the end of a secret that it begins with: a kept
    /// output is cut at its start, which can be inside one.
    fn headless(&self, text: &str) -> String {
        let cut = self.secrets.iter().find_map(|s| {
            (1..=s.len().saturating_sub(LEAST))
                .filter_map(|i| s.get(i..))
                .find_map(|rest| text.strip_prefix(rest))
        });
        match cut {
            Some(rest) => format!("{REDACTED}{rest}"),
            None => text.to_string(),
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
        for secret in &self.secrets {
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

    /// Says, by their names, which settings of the host give every run a
    /// secret too short to be replaced wherever it stands; `None` where
    /// none does.
    pub fn left(&self) -> Option<String> {
        if self.left.is_empty() {
            return None;
        }
        let names: Vec<&str> = self.left.iter().map(String::as_str).collect();
        Some(format!(
            "The host's [[caches]] env gives {} a secret under {LEAST} bytes, too short to be \
             taken out of what a run prints: give it a longer one.",
            names.join(", ")
        ))
    }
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

    /// The colour codes of a text that no code splits a secret of stay.
    #[test]
    fn colour_codes_beside_a_secret_stay() {
        let s = giving(&[("CACHE_TOKEN", "made-by-this-test")]);
        assert_eq!(
            s.scrub("\u{1b}[1mmade-by-this-test\u{1b}[0m"),
            "\u{1b}[1m[redacted]\u{1b}[0m"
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
