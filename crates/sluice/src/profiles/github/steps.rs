//! Which step of a workflow runs a check: a table of commands and actions
//! that run checks, and a reading of each step against it. The table is a
//! net and no proof: a check behind a script of the repository's, a
//! composite action or a workflow of another repository passes unseen. The
//! site's guide to pools prints the table
//! (`a-workflow-runs-the-repositorys-tasks-with-the-tools-the-tree-pins`).

use yaml_rust2::Yaml;

/// The rule a step that runs a check breaks, by its claim's name.
pub const RULE: &str = "a-workflow-runs-the-repositorys-tasks-with-the-tools-the-tree-pins";

/// What starts a check: commands run one after another, each by its first
/// words. One command, but where a policy names several as its one command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Start(pub Vec<Vec<String>>);

impl Start {
    /// The one command of `words`.
    pub fn of(words: &[&str]) -> Start {
        Start(vec![words.iter().map(|w| w.to_string()).collect()])
    }

    /// What the shell command `text` starts by.
    pub fn of_command(text: &str) -> Start {
        Start(commands(text))
    }
}

impl std::fmt::Display for Start {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let each: Vec<String> = self.0.iter().map(|words| words.join(" ")).collect();
        f.write_str(&each.join("; "))
    }
}

/// Tools of which each word, or words, after their name runs a check. A
/// tool with none runs one by its name alone.
struct Row {
    tools: &'static [&'static str],
    then: &'static [&'static str],
}

const COMMANDS: &[Row] = &[
    Row {
        tools: &["sluice"],
        then: &["exec", "job run"],
    },
    Row {
        tools: &["cargo"],
        then: &["test", "nextest", "clippy", "fmt", "check", "deny"],
    },
    Row {
        tools: &["npm", "pnpm", "yarn", "bun"],
        then: &[
            "test",
            "run test",
            "run lint",
            "run check",
            "run typecheck",
            "run format",
        ],
    },
    Row {
        tools: &["go"],
        then: &["test", "vet"],
    },
    Row {
        tools: &["playwright"],
        then: &["test"],
    },
    Row {
        tools: &["pre-commit"],
        then: &["run"],
    },
    Row {
        tools: &["openspec"],
        then: &["validate"],
    },
    Row {
        tools: &["nix"],
        then: &["flake check"],
    },
    Row {
        tools: &["convco"],
        then: &["check"],
    },
    Row {
        tools: &[
            "vitest",
            "jest",
            "pytest",
            "tox",
            "eslint",
            "prettier",
            "biome",
            "ruff",
            "mypy",
            "golangci-lint",
            "shellcheck",
            "actionlint",
            "treefmt",
            "commitlint",
        ],
        then: &[],
    },
];

/// Actions that run a check, each by its repository.
const ACTIONS: &[&str] = &[
    "pre-commit/action",
    "golangci/golangci-lint-action",
    "wagoid/commitlint-github-action",
    "EmbarkStudios/cargo-deny-action",
    "super-linter/super-linter",
];

/// A step that runs a check, and what of it does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    /// The step's place in the workflow, `jobs.<job>.steps[<n>]`.
    pub at: String,
    /// Each command and action of it that runs one, in order, once.
    pub runs: Vec<String>,
}

/// Each step of the workflow `doc` that runs a check, by the table, by
/// `runner`, what starts the checks of the policy's own runner, or by an
/// action.
pub fn of(doc: &Yaml, runner: &[Start]) -> Vec<Found> {
    let mut found = Vec::new();
    for (job, body) in super::readable::jobs(doc) {
        for (n, step) in body["steps"].as_vec().into_iter().flatten().enumerate() {
            let mut runs = step["run"]
                .as_str()
                .map(|script| checks(script, runner))
                .unwrap_or_default();
            runs.extend(step["uses"].as_str().and_then(action));
            if !runs.is_empty() {
                found.push(Found {
                    at: format!("jobs.{job}.steps[{n}]"),
                    runs,
                });
            }
        }
    }
    found
}

/// The action `uses` names, where it runs a check, whatever its case, its
/// ref and its path within its repository.
fn action(uses: &str) -> Option<String> {
    let name = uses.split('@').next()?.trim();
    let of = |known: &str| {
        name.get(..known.len())
            .is_some_and(|n| n.eq_ignore_ascii_case(known))
            && matches!(name.as_bytes().get(known.len()), None | Some(b'/'))
    };
    ACTIONS.iter().any(|known| of(known)).then(|| name.into())
}

/// Each command of `script` that runs a check, in order, once.
fn checks(script: &str, runner: &[Start]) -> Vec<String> {
    let script = commands(script);
    let mut runs: Vec<String> = Vec::new();
    for at in 0..script.len() {
        let by_runner = runner.iter().filter(|start| {
            !start.0.is_empty()
                && script.len() - at >= start.0.len()
                && script[at..]
                    .iter()
                    .zip(&start.0)
                    .all(|(command, words)| runs_by(command, words))
        });
        let mut named: Vec<String> = by_runner.map(Start::to_string).collect();
        named.extend(by_the_table(&script[at]));
        for name in named {
            if !runs.contains(&name) {
                runs.push(name);
            }
        }
    }
    runs
}

/// Each row's command that `command` runs.
fn by_the_table(command: &[String]) -> Vec<String> {
    let mut named = Vec::new();
    for row in COMMANDS {
        for tool in row.tools {
            let whole = match row.then {
                [] => vec![tool.to_string()],
                then => then.iter().map(|t| format!("{tool} {t}")).collect(),
            };
            named.extend(whole.into_iter().filter(|w| {
                let words: Vec<String> = w.split(' ').map(String::from).collect();
                runs_by(command, &words)
            }));
        }
    }
    named
}

/// Whether `command` starts, at a place where a command starts, with
/// `words`, options between them passed over.
fn runs_by(command: &[String], words: &[String]) -> bool {
    starts(command).into_iter().any(|at| {
        let mut rest = command[at..].iter();
        words.iter().enumerate().all(|(n, word)| {
            rest.by_ref()
                .find(|w| *w == word || n == 0 || !is_option(w))
                == Some(word)
        })
    })
}

/// A word that is an option, or a toolchain as `cargo +nightly` names one.
fn is_option(word: &str) -> bool {
    word.starts_with(['-', '+'])
}

/// Where in `words` a command starts: at the first word, past assignments
/// and the shell's own words; past a command that runs the one after it;
/// and after `--`.
fn starts(words: &[String]) -> Vec<usize> {
    const SHELLS_OWN: [&str; 9] = [
        "if", "then", "else", "elif", "while", "until", "do", "!", "{",
    ];
    const RUNS_THE_NEXT: [&[&str]; 8] = [
        &["npx"],
        &["bunx"],
        &["pnpm", "exec"],
        &["sudo"],
        &["time"],
        &["env"],
        &["exec"],
        &["command"],
    ];
    let word = |at: usize| words.get(at).map(String::as_str);
    let mut starts = Vec::new();
    let after = |w: &(usize, &String)| w.1 == "--";
    let from = words.iter().enumerate().filter(after).map(|(i, _)| i + 1);
    for mut at in std::iter::once(0).chain(from) {
        loop {
            while word(at).is_some_and(|w| SHELLS_OWN.contains(&w) || is_assignment(w)) {
                at += 1;
            }
            if word(at).is_none() {
                break;
            }
            starts.push(at);
            let next = RUNS_THE_NEXT
                .iter()
                .find(|c| c.iter().enumerate().all(|(n, w)| word(at + n) == Some(w)));
            let Some(next) = next else {
                break;
            };
            at += next.len();
            while word(at).is_some_and(|w| w.starts_with('-') && w != "--") {
                at += 1;
            }
        }
    }
    starts
}

/// Whether `word` sets a variable, `NAME=value`.
fn is_assignment(word: &str) -> bool {
    word.split_once('=').is_some_and(|(name, _)| {
        name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    })
}

/// The commands of the shell's `script`, each by its words, one line at a
/// time: a line that ends in `\` joined to the next, each comment dropped,
/// and the text that `sh -c` or `bash -c` is given read after its own
/// command.
fn commands(script: &str) -> Vec<Vec<String>> {
    let mut commands = Vec::new();
    let mut lines = script.lines();
    while let Some(line) = lines.next() {
        let mut line = line.to_string();
        let parts = loop {
            let split = split(&line);
            if !split.continues {
                break split.parts;
            }
            line.pop();
            match lines.next() {
                Some(next) => line.push_str(next),
                None => break self::split(&line).parts,
            }
        };
        for part in parts {
            let words = shlex::split(&part)
                .unwrap_or_else(|| part.split_whitespace().map(String::from).collect());
            if words.is_empty() {
                continue;
            }
            let given = given_to_a_shell(&words);
            commands.push(words);
            for text in given {
                commands.extend(self::commands(&text));
            }
        }
    }
    commands
}

/// The text each `sh -c` and `bash -c` of `words` is given.
fn given_to_a_shell(words: &[String]) -> Vec<String> {
    starts(words)
        .into_iter()
        .filter(|at| ["sh", "bash"].contains(&words[*at].as_str()))
        .filter_map(|at| {
            let mut options = words[at + 1..].iter();
            loop {
                let option = options.next()?;
                let letters = option.strip_prefix('-')?;
                if letters.starts_with('-') {
                    continue;
                }
                if letters.contains('c') {
                    return options.next().cloned();
                }
                // `-o` takes the option's name as its next word.
                if letters.ends_with('o') {
                    options.next();
                }
            }
        })
        .collect()
}

/// One line, split into its commands.
struct Split {
    parts: Vec<String>,
    /// Whether it goes on in the next line, by a `\` at its end.
    continues: bool,
}

/// `line` split at `;`, `&&`, `||`, `|` and parentheses outside quotes, up
/// to its comment.
fn split(line: &str) -> Split {
    let mut parts = vec![String::new()];
    let mut quote = None;
    let mut continues = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        let part = parts.last_mut().expect("one part at least");
        match (quote, c) {
            (Some('\''), '\'') | (Some('"'), '"') => quote = None,
            (Some('\''), _) => {}
            (_, '\\') => {
                part.push(c);
                match chars.next() {
                    Some(escaped) => part.push(escaped),
                    None => continues = true,
                }
                continue;
            }
            (Some(_), _) => {}
            (None, '\'' | '"') => quote = Some(c),
            (None, '#') if part.is_empty() || part.ends_with(char::is_whitespace) => break,
            (None, ';' | '|' | '(' | ')') => {
                parts.push(String::new());
                continue;
            }
            (None, '&') if chars.peek() == Some(&'&') => {
                chars.next();
                parts.push(String::new());
                continue;
            }
            (None, _) => {}
        }
        part.push(c);
    }
    Split { parts, continues }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moon() -> Vec<Start> {
        crate::profiles::moon::Moon.starts()
    }

    /// What of the step that runs `script` runs a check.
    fn runs(script: &str) -> Vec<String> {
        checks(script, &moon())
    }

    /// Every row of the table, and each command of the runner's, is known
    /// where a command starts, whatever stands before it; an action by its
    /// repository, whatever its case; and words that run nothing are not.
    #[test]
    fn a_step_that_runs_a_check_is_known_by_its_command() {
        let mut rows = 0;
        for row in COMMANDS {
            for tool in row.tools {
                let whole = match row.then {
                    [] => vec![tool.to_string()],
                    then => then.iter().map(|t| format!("{tool} {t}")).collect(),
                };
                for command in whole {
                    assert_eq!(runs(&command), [command.as_str()]);
                    assert_eq!(runs(&format!("{command} --all x")), [command.as_str()]);
                    rows += 1;
                }
            }
        }
        assert_eq!(rows, 2 + 6 + 24 + 2 + 5 + 14);
        for start in moon() {
            let command = start.to_string();
            assert_eq!(runs(&format!("{command} app:test")), [command.as_str()]);
        }
        for known in ACTIONS {
            let uses = format!("{}@v1", known.to_uppercase());
            assert_eq!(action(&uses), Some(known.to_uppercase()));
        }
        assert!(action("super-linter/super-linter/slim@v7").is_some());
        for other in ["pre-commit/actions@v1", "actions/checkout@v5", "./lint"] {
            assert_eq!(action(other), None, "{other}");
        }

        for (script, command) in [
            ("devenv shell -- moon ci", "moon ci"),
            ("npx --yes eslint .", "eslint"),
            ("pnpm exec vitest run", "vitest"),
            ("sudo -E env -i A=b time cargo test", "cargo test"),
            ("CI=1 RUST_LOG=debug cargo --locked test", "cargo test"),
            ("cargo +nightly fmt --check", "cargo fmt"),
            ("sh -c 'cd app && npm run lint'", "npm run lint"),
            ("bash -euo pipefail -c \"go vet ./...\"", "go vet"),
            ("set -eu\ncargo test --workspace", "cargo test"),
            ("cargo \\\n  test", "cargo test"),
            ("# a note \\\ncargo test", "cargo test"),
            ("if ! moon run app:test; then exit 1; fi", "moon run"),
            ("out=$(moon check app)", "moon check"),
            ("(cd app; tox)", "tox"),
            ("true && ruff check | tee out", "ruff"),
            ("jest --name \"it's", "jest"),
            ("nix --print-build-logs flake check", "nix flake check"),
        ] {
            assert_eq!(runs(script), [command], "{script}");
        }
        assert_eq!(runs("tox\nmypy .\ntox"), ["tox", "mypy"]);

        for script in [
            "echo \"moon run app:test\"",
            "echo 'a; moon run app:test'",
            "# cargo test",
            "true # cargo test",
            "npm install eslint",
            "nix build .#app",
            "cargo build --release",
            "cargo run test",
            "moon --version",
            "moon query tasks",
            "sh -eu script.sh -c 'cargo test'",
            "",
        ] {
            assert_eq!(runs(script), Vec::<String>::new(), "{script}");
        }

        // A policy's one command, of one part and of two.
        let one = [Start::of_command("sh run-tests.sh")];
        assert_eq!(checks("sh run-tests.sh", &one), ["sh run-tests.sh"]);
        assert_eq!(checks("sh other.sh", &one), Vec::<String>::new());
        let two = [Start::of_command("cd app && make test")];
        assert_eq!(checks("cd app\nmake test", &two), ["cd app; make test"]);
        assert_eq!(checks("cd app\nmake", &two), Vec::<String>::new());
        assert_eq!(checks("ls", &[Start::of_command("")]), Vec::<String>::new());
    }

    /// The site's guide to pools lists each command and action of the table,
    /// and the runner's own, and none besides.
    #[test]
    fn the_guide_lists_each_command_that_runs_a_check() {
        const GUIDE: &str = include_str!("../../../../../site/src/content/docs/guides/pools.md");
        let row = |tools: &[&str], then: &[&str], alone: &str| {
            let coded = |words: &[&str]| {
                let words: Vec<String> = words.iter().map(|w| format!("`{w}`")).collect();
                words.join(", ")
            };
            let then = match then {
                [] => alone.to_string(),
                then => coded(then),
            };
            format!("| {} | {then} |", coded(tools))
        };
        let moon: Vec<String> = moon().iter().map(|s| s.0[0][1..].join(" ")).collect();
        let moon: Vec<&str> = moon.iter().map(String::as_str).collect();
        let mut rows = vec![row(&["moon"], &moon, "")];
        rows.extend(COMMANDS.iter().map(|r| row(r.tools, r.then, "any words")));
        rows.push(row(ACTIONS, &[], "the action itself"));

        let section = GUIDE
            .split_once("### No workflow runs a check of its own")
            .and_then(|(_, rest)| rest.split_once("\n### "))
            .map(|(section, _)| section)
            .expect("the guide's section");
        let listed: Vec<&str> = section.lines().filter(|l| l.starts_with("| `")).collect();
        assert_eq!(listed, rows);
    }
}
