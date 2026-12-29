//! What the sandbox refused a run, read from the kernel's own reports of
//! the run's mark, which the run's watch kept in `watch.out` as the run
//! went, since the persisted log keeps none of them.
//!
//! The watch is `log stream --style ndjson`, filtered to the Seatbelt reports
//! that carry the run's mark. A line that is no JSON object, the stream's
//! first among them, is passed over, and so is one whose message does not end
//! with the run's mark. From each other it takes `Sandbox: <process>(<pid>)
//! deny(<n>) <operation> <target>`, after any `<n> duplicate report(s) for `,
//! and keeps each refusal once, in order. Nothing a check printed, its exit or
//! how it failed is read (`a-refusal-is-read-from-the-executors-own-report`).

use crate::credentials::{Kept, HOST, RIGHTS};

/// The resolver's socket: a refusal of it is a name lookup refused.
const RESOLVER: &str = "/private/var/run/mDNSResponder";

/// What a refused signal was sent to. The report names the other program
/// and its number, which are no part of the run, so the words name neither.
const OUTSIDE: &str = "to a process outside the run";

/// How a report names a process outside the run that anything else was
/// refused of: `others [<program>(<pid>)]`.
const OTHERS: &str = "others [";

/// How many refusals the words name before counting the rest.
const NAMED: usize = 3;

/// One thing the sandbox refused a run: what it refused, of what, and the
/// program that tried.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    /// The program that tried, as the kernel names it.
    pub process: String,
    /// The operation refused, as the profile names it: `file-write-create`.
    pub operation: String,
    /// What it was refused of: a path, or an address.
    pub target: String,
}

/// The refusals of `mark` among `kept`, the lines a run's watch kept, each
/// once, in the order they were first reported.
pub fn read(kept: &str, mark: &str) -> Vec<Refusal> {
    let mut refusals: Vec<Refusal> = Vec::new();
    for line in kept.lines() {
        let Some(refusal) = refusal(line, mark) else {
            continue;
        };
        if !refusals.contains(&refusal) {
            refusals.push(refusal);
        }
    }
    refusals
}

/// The refusal one kept line reports, where it is a report of `mark`.
fn refusal(line: &str, mark: &str) -> Option<Refusal> {
    let value: serde_json::Value = serde_json::from_str(line).ok()?;
    let message = value.as_object()?.get("eventMessage")?.as_str()?;
    let report = message.trim_end().strip_suffix(mark)?;
    let report = report.strip_suffix('\n')?.trim_end();
    let report = after_duplicates(report);
    let report = report.strip_prefix("Sandbox: ")?;
    let (who, rest) = report.split_once(" deny(")?;
    let process = who.rsplit_once('(').map_or(who, |(p, _)| p);
    let (_, rest) = rest.split_once(") ")?;
    let (operation, target) = match rest.split_once(' ').unwrap_or((rest, "")) {
        ("signal", _) => ("signal", OUTSIDE),
        (operation, target) if target.starts_with(OTHERS) => {
            (operation, "of a process outside the run")
        }
        other => other,
    };
    Some(Refusal {
        process: process.to_string(),
        operation: operation.to_string(),
        target: target.to_string(),
    })
}

/// `report` after any `<n> duplicate report(s) for `.
fn after_duplicates(report: &str) -> &str {
    let Some((count, rest)) = report.split_once(' ') else {
        return report;
    };
    if count.is_empty() || !count.bytes().all(|b| b.is_ascii_digit()) {
        return report;
    }
    ["duplicate report for ", "duplicate reports for "]
        .iter()
        .find_map(|p| rest.strip_prefix(p))
        .unwrap_or(report)
}

/// How a check gets a credential of its own.
const OWN: &str = "a check that needs one gets its own, made for it and only to read, by \
                   [[credentials.give]] in the computer's settings";

/// How a check in the sandbox gets a server's socket that it was refused.
const SOCKET: &str = "a check reaches a server's socket that a [[caches]] of the computer's \
                      settings names as its `socket`, and the container engine's with \
                      `docker = true` in [executor] once the branch holds that line: a \
                      submission that adds it is tested without it";

/// How a check whose git asked sluice's branch protection, in a sandbox that
/// lets it reach no such socket, goes on.
const HOOK: &str = "a sandboxed run asks it only where `network` in [executor] is unset or true, \
                    so have the check write in a repository of its own";

/// Whether `refusal` is of a connection to a unix socket: its target is a
/// path, and any other connection's is an address.
fn is_socket(refusal: &Refusal) -> bool {
    refusal.operation == "network-outbound" && refusal.target.starts_with('/')
}

/// Whether `name`, a credential's, is a path that the computer's settings
/// deny, which they name as a path, and no kind of sluice's own list.
fn is_denied(name: &str) -> bool {
    name.starts_with(['~', '/'])
}

/// What the run was refused. A credential of the computer that `kept` names
/// comes first, by its name alone, with the program that reached for it and
/// never where it lies or what it holds, and with how a check gets one of its
/// own; then a socket that every run is kept from, by the path or the name
/// that says which, with who may open it; then the socket of sluice's git
/// hook, with what a check does without it; then another user's rights, which
/// no setting gives a check; then whatever else the sandbox refused, with how
/// a check gets a socket.
pub fn words(refusals: &[Refusal], kept: &Kept) -> String {
    let mut reached: Vec<String> = Vec::new();
    let mut hosts: Vec<String> = Vec::new();
    let mut denied: Vec<String> = Vec::new();
    let mut hooks: Vec<String> = Vec::new();
    let mut raised: Vec<&str> = Vec::new();
    let mut others = Vec::new();
    for refusal in refusals {
        match kept.name_of(refusal) {
            None if is_socket(refusal) && kept.is_hook(&refusal.target) => {
                let named = format!("{} (by {})", refusal.target, refusal.process);
                if !hooks.contains(&named) {
                    hooks.push(named);
                }
            }
            None => others.push(refusal),
            Some(RIGHTS) => {
                if !raised.contains(&refusal.process.as_str()) {
                    raised.push(&refusal.process);
                }
            }
            Some(name) => {
                let (to, named) = match is_socket(refusal) {
                    true if name == HOST => (&mut hosts, refusal.target.as_str()),
                    true if is_denied(name) => (&mut denied, name),
                    _ => (&mut reached, name),
                };
                let named = format!("{named} (by {})", refusal.process);
                if !to.contains(&named) {
                    to.push(named);
                }
            }
        }
    }
    let credentials = (!reached.is_empty()).then(|| {
        format!(
            "the run reached for a credential of this computer, which no check is given: {}; {OWN}",
            reached.join(", ")
        )
    });
    let hosts = (!hosts.is_empty()).then(|| {
        format!(
            "the run asked {HOST} at {}: no check reaches it and no setting gives it, so run \
             that command outside the run",
            hosts.join(", ")
        )
    });
    let denied = (!denied.is_empty()).then(|| {
        format!(
            "the run asked for a socket in {}, which the computer's settings keep from every \
             check: only the person who keeps them opens it, by taking it out of \
             [credentials] deny",
            denied.join(", ")
        )
    });
    let hooks = (!hooks.is_empty()).then(|| {
        format!(
            "the run's git asked sluice's branch protection at {}: {HOOK}",
            hooks.join(", ")
        )
    });
    let rights = (!raised.is_empty()).then(|| {
        format!(
            "the run asked for {RIGHTS} (by {}): a check runs without administrator rights",
            raised.join(", ")
        )
    });
    let socket = others
        .iter()
        .any(|r| is_socket(r) && r.target != RESOLVER)
        .then(|| SOCKET.to_string());
    let others = (!others.is_empty()).then(|| refused(&others));
    credentials
        .into_iter()
        .chain(hosts)
        .chain(denied)
        .chain(hooks)
        .chain(rights)
        .chain(others)
        .chain(socket)
        .collect::<Vec<_>>()
        .join("; ")
}

/// What the sandbox refused, in the profile's words: the first three
/// refusals and how many more, a refusal of the resolver's socket called
/// a name lookup, since that is what it refused.
fn refused(refusals: &[&Refusal]) -> String {
    let named: Vec<String> = refusals
        .iter()
        .take(NAMED)
        .map(|r| {
            let by = match (r.operation.as_str(), r.target.as_str()) {
                ("network-outbound", RESOLVER) => format!("a name lookup, by {}", r.process),
                _ => format!("by {}", r.process),
            };
            match r.target.is_empty() {
                true => format!("{} ({by})", r.operation),
                false => format!("{} {} ({by})", r.operation, r.target),
            }
        })
        .collect();
    let more = refusals.len().saturating_sub(NAMED);
    let list = match (named.split_last(), more) {
        (None, _) => String::new(),
        (Some((last, [])), 0) => last.clone(),
        (Some((last, rest)), 0) => format!("{} and {last}", rest.join(", ")),
        (Some(_), n) => format!("{} and {n} more", named.join(", ")),
    };
    format!("sluice's sandbox refused the run {list}")
}

#[cfg(test)]
mod tests {
    use super::*;

    const MARK: &str = "sluice-run:0123456789abcdef";

    /// A kept line of the stream, as `log stream --style ndjson` writes a
    /// sandbox's report on macOS.
    fn kept(message: &str) -> String {
        serde_json::json!({
            "messageType": "Error",
            "eventType": "logEvent",
            "processImagePath": "/kernel",
            "senderImagePath": "/System/Library/Extensions/Sandbox.kext/Contents/MacOS/Sandbox",
            "timestamp": "2026-11-11 19:03:58.138566-0500",
            "eventMessage": message,
            "processID": 0,
        })
        .to_string()
    }

    /// Of the stream's first line, a report of another mark, a duplicate
    /// report and five refusals of the run's mark, the run's refusals are
    /// the five, each once, named as the first three and 2 more, a refusal
    /// of the resolver's socket named as a name lookup.
    #[test]
    fn the_runs_marked_reports_are_its_refusals() {
        let ours = |r: &str| kept(&format!("Sandbox: {r}\n{MARK}"));
        let lines = [
            format!(
                "Filtering the log data using \"sender == \"Sandbox\" AND composedMessage \
                 CONTAINS \"{MARK}\"\""
            ),
            ours("bun(32182) deny(1) network-outbound /private/var/run/mDNSResponder"),
            kept("Sandbox: touch(1) deny(1) file-write-create /elsewhere\nsluice-run:fedcba9876543210"),
            ours("python3(32174) deny(1) file-write-create /Users/me/.cache/x"),
            kept(&format!(
                "3 duplicate reports for Sandbox: bun(32182) deny(1) network-outbound \
                 /private/var/run/mDNSResponder\n{MARK}"
            )),
            ours("python3(32174) deny(1) file-write-create /Users/me/.cache/x"),
            ours("git(40001) deny(1) file-write-unlink /Users/me/.gitconfig.lock"),
            kept(&format!(
                "1 duplicate report for Sandbox: Google Chrome Helper(5) deny(1) \
                 network-outbound remote:*:443\n{MARK}"
            )),
            ours("host(32182) deny(1) network-outbound remote:*:53"),
            "not json".to_string(),
            kept("Sandbox: touch(9) deny(1) file-write-create /no/mark"),
        ]
        .join("\n");
        let read = read(&lines, MARK);
        let seen: Vec<(&str, &str, &str)> = read
            .iter()
            .map(|r| (r.process.as_str(), r.operation.as_str(), r.target.as_str()))
            .collect();
        assert_eq!(
            seen,
            [
                ("bun", "network-outbound", "/private/var/run/mDNSResponder"),
                ("python3", "file-write-create", "/Users/me/.cache/x"),
                ("git", "file-write-unlink", "/Users/me/.gitconfig.lock"),
                ("Google Chrome Helper", "network-outbound", "remote:*:443"),
                ("host", "network-outbound", "remote:*:53"),
            ]
        );
        assert_eq!(
            words(&read, &Kept::default()),
            "sluice's sandbox refused the run network-outbound \
             /private/var/run/mDNSResponder (a name lookup, by bun), file-write-create \
             /Users/me/.cache/x (by python3), file-write-unlink /Users/me/.gitconfig.lock \
             (by git) and 2 more"
        );
        assert_eq!(
            words(&read[1..2], &Kept::default()),
            "sluice's sandbox refused the run file-write-create /Users/me/.cache/x (by python3)"
        );
        assert_eq!(
            words(&read[..2], &Kept::default()),
            "sluice's sandbox refused the run network-outbound \
             /private/var/run/mDNSResponder (a name lookup, by bun) and file-write-create \
             /Users/me/.cache/x (by python3)"
        );
        assert!(super::read(&lines, "sluice-run:ffffffffffffffff").is_empty());
    }

    /// A refused signal, and a refused hold of another kind, is said once by
    /// the program that tried, and never by the process outside the run that
    /// it was for.
    #[test]
    fn a_refused_signal_names_no_process_outside_the_run() {
        let lines = ["sleep(70313)] signum:15", "editor(70314)] signum:9"]
            .map(|to| {
                kept(&format!(
                    "Sandbox: sh(70442) deny(1) signal others [{to}\n{MARK}"
                ))
            })
            .join("\n");
        assert_eq!(
            words(&read(&lines, MARK), &Kept::default()),
            "sluice's sandbox refused the run signal to a process outside the run (by sh)"
        );
        let port = kept(&format!(
            "Sandbox: lldb(70442) deny(1) mach-priv-task-port others [editor(70314)]\n{MARK}"
        ));
        assert_eq!(
            words(&read(&port, MARK), &Kept::default()),
            "sluice's sandbox refused the run mach-priv-task-port of a process outside the run \
             (by lldb)"
        );
    }

    /// A run that reached for a credential is told so, by the credential's
    /// name and the program, once for both and first, and never by the path.
    #[test]
    fn a_credential_that_a_run_reached_for_is_named_and_never_shown() {
        let refusal = |process: &str, operation: &str, target: &str| Refusal {
            process: process.into(),
            operation: operation.into(),
            target: target.into(),
        };
        let kept = Kept::here(
            &crate::instance::Instance {
                credentials: crate::instance::Credentials {
                    deny: vec!["/keys/deploy".into()],
                    give: Vec::new(),
                },
                ..crate::instance::Instance::from_file(None, 4).unwrap()
            },
            std::path::Path::new("/repo/.git"),
        );
        let write = refusal("tool", "file-write-create", "/elsewhere/x");
        let reads = [
            write.clone(),
            refusal("cat", "file-read-metadata", "/keys/deploy/a-telling-name"),
            refusal("cat", "file-read-data", "/keys/deploy/a-telling-name"),
            refusal("security", "mach-lookup", "com.apple.SecurityServer"),
        ];
        assert_eq!(
            words(&reads, &kept),
            "the run reached for a credential of this computer, which no check is given: \
             /keys/deploy (by cat), the system's key store (by security); a check that needs \
             one gets its own, made for it and only to read, by [[credentials.give]] in the \
             computer's settings; sluice's sandbox refused the run file-write-create /elsewhere/x (by tool)"
        );
        // Another user's rights are asked for, and no setting gives them.
        let raises = [
            refusal("bash", "process-exec*", "/usr/bin/sudo"),
            refusal("bash", "process-exec*", "/usr/bin/su"),
            refusal("installer", "mach-lookup", "com.apple.authd (xpc)"),
        ];
        assert_eq!(
            words(&raises, &kept),
            "the run asked for another user's rights (by bash, installer): a check runs \
             without administrator rights"
        );
        assert_eq!(
            words(&[write], &kept),
            "sluice's sandbox refused the run file-write-create /elsewhere/x (by tool)"
        );
        // A socket is named, with the way to it where there is one.
        let asks = |process: &str, target: &str| refusal(process, "network-outbound", target);
        assert_eq!(
            words(
                &[
                    asks("keeper", "/keys/deploy/s"),
                    asks("keeper", "/keys/deploy/t")
                ],
                &kept
            ),
            "the run asked for a socket in /keys/deploy (by keeper), which the computer's \
             settings keep from every check: only the person who keeps them opens it, by \
             taking it out of [credentials] deny"
        );
        assert_eq!(
            words(
                &[
                    asks("psql", "/private/tmp/db/s"),
                    asks("bun", "remote:*:443")
                ],
                &kept
            ),
            "sluice's sandbox refused the run network-outbound /private/tmp/db/s (by psql) and \
             network-outbound remote:*:443 (by bun); a check reaches a server's socket that a \
             [[caches]] of the computer's settings names as its `socket`, and the container \
             engine's with `docker = true` in [executor] once the branch holds that line: a \
             submission that adds it is tested without it"
        );
        let (host, hook) =
            crate::host_process::Paths::sockets_from_env(|name| std::env::var_os(name)).unwrap();
        let host = host.display().to_string();
        let hook = hook.display().to_string();
        assert_eq!(
            words(&[asks("sluice", &hook), asks("sluice", &hook)], &kept),
            format!(
                "the run's git asked sluice's branch protection at {hook} (by sluice): a \
                 sandboxed run asks it only where `network` in [executor] is unset or true, so \
                 have the check write in a repository of its own"
            )
        );
        assert_eq!(
            words(&[asks("sluice", &host)], &kept),
            format!(
                "the run asked sluice's host process at {host} (by sluice): no check reaches it \
                 and no setting gives it, so run that command outside the run"
            )
        );
    }
}
