//! What the settings check reads of a tree's workflows: whether the
//! workflow a pool names can take a run and hand its result back, and
//! whether the two that sluice writes are what `sluice init actions` writes
//! ([`workflows::pool_of`]), and whether the job of each that runs the
//! checks asks for a permission that it may not have
//! ([`run_job_refusals`]). It opens no other workflow. Every name comes
//! from the code that dispatches a run and reads it back, so a change to one
//! changes both. It needs the tree's files alone: no key, no network, and no
//! app.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};

use anyhow::Result;
use sluice_core::policy::POLICY_PATH;
use sluice_core::settings::run_job_refusals;
use sluice_seams::{PoolRead, SettingsRefusal, TreeRead, WorkflowsOf};
use yaml_rust2::{Yaml, YamlLoader};

use super::actions;
use super::workflows::{self, Beside, DIR, SLUICE, SLUICE_PR};
use crate::own_steps::{Leaves, Reading};

/// The rule a workflow of sluice's breaks where it is not what
/// `sluice init actions` writes, by its claim's name.
pub const FORM: &str = "sluice-runs-in-a-workflow-by-its-own-action";

/// What mends a workflow of sluice's that is not as it writes it.
const WRITES_IT: &str = "sluice init actions --force writes it again and keeps your own steps";

/// What sluice refuses of the workflows of the tree `of.tree`: one a GitHub
/// pool names that is missing, is not YAML, or lacks what a round needs of
/// it to start a run there and find its result; and `sluice.yml` or
/// `sluice-pr.yml` where it is not what `sluice init actions` writes from
/// the tree's policy; and each of them whose run job, which runs the
/// combination's code, asks to write packages or for an identity token
/// (`a-launched-run-runs-in-one-job-and-is-signed-in-another@021fb0b865e3`).
/// What a revision of the branch's own holds so already,
/// its current one or the one a submitted head was cut from, is refused in no
/// tree that leaves it, and neither is a file of sluice's that the followed
/// branch holds so.
pub fn refusals(of: &WorkflowsOf) -> Result<Vec<SettingsRefusal>> {
    let tree = Held::of(&of.tree)?;
    let own: Vec<Held> = of.branchs_own().map(Held::of).collect::<Result<_>>()?;
    let followed = of.followed.as_ref().map(Held::of).transpose()?;
    let landed: Vec<&Held> = own.iter().chain(&followed).collect();

    let paths = [SLUICE, SLUICE_PR].map(|name| format!("{DIR}/{name}"));
    let mut off_form = Vec::new();
    if paths.iter().any(|path| tree.holds_to_form(path)) {
        let written = tree.written()?;
        for (n, path) in paths.iter().enumerate() {
            if tree.holds_to_form(path) {
                let why = form_of(&tree, &landed, (n, path), &written)?;
                off_form.extend(why.map(|why| SettingsRefusal {
                    rule: Some(FORM.into()),
                    ..why.in_file(path)
                }));
            }
        }
    }

    let mut refused = Vec::new();
    for pool in tree.github() {
        let table = format!("[pools.{}]", pool.name);
        let path = match path_of(pool) {
            Ok(path) => path,
            Err(e) => {
                let same = |p: &PoolRead| p.name == pool.name && p.kind == pool.kind;
                if !own.iter().any(|own| own.github().any(same)) {
                    refused.push(SettingsRefusal {
                        file: POLICY_PATH.into(),
                        entry: Some("workflow".into()),
                        why: format!("{table}: {e:#}"),
                        ..SettingsRefusal::default()
                    });
                }
                continue;
            }
        };
        let stands = own.iter().any(|own| {
            let names = |p: &PoolRead| path_of(p).is_ok_and(|p| p == path);
            own.github().any(names) && tree.beside(own, &path) == Beside::Same
        });
        if stands {
            continue;
        }
        let whys = match tree.files.get(&path).map(|bytes| parsed(bytes)) {
            None => vec![Why::of(format!(
                "{table} names this workflow, which the tree does not hold"
            ))],
            // Told once, by its form.
            Some(Err(_)) if off_form.iter().any(|r| r.file == path) => Vec::new(),
            Some(Err(why)) => vec![why],
            Some(Ok(doc)) => of_a_pool(&doc, &table),
        };
        refused.extend(whys.into_iter().map(|w| w.in_file(&path)));
    }
    refused.extend(off_form);

    let named = tree.github().filter_map(|p| path_of(p).ok());
    let own_two = paths
        .iter()
        .filter(|path| tree.holds_to_form(path))
        .cloned();
    for path in named.chain(own_two).collect::<BTreeSet<_>>() {
        if landed.iter().any(|l| tree.beside(l, &path) == Beside::Same) {
            continue;
        }
        let Some(Ok(doc)) = tree.files.get(&path).map(|bytes| parsed(bytes)) else {
            continue;
        };
        for (job, permissions) in run_jobs(&doc) {
            refused.extend(run_job_refusals(&path, job, &permissions));
        }
    }
    Ok(refused)
}

/// Each job of `doc` that runs the checks, one with a step of sluice's
/// action, with the permissions it asks for, each with its access: its own,
/// and otherwise the workflow's.
fn run_jobs(doc: &Yaml) -> Vec<(&str, Vec<(&str, &str)>)> {
    fn asked(permissions: &Yaml) -> Vec<(&str, &str)> {
        match permissions {
            // Everything, the two that a run job may not ask for among it.
            Yaml::String(all) if all == "write-all" => {
                vec![("packages", "write"), ("id-token", "write")]
            }
            Yaml::Hash(each) => each
                .iter()
                .filter_map(|(name, access)| Some((name.as_str()?, access.as_str()?)))
                .collect(),
            _ => Vec::new(),
        }
    }
    jobs(doc)
        .filter(|(_, job)| runs_the_action_in(job))
        .map(|(key, job)| match &job["permissions"] {
            Yaml::BadValue => (key, asked(&doc["permissions"])),
            its_own => (key, asked(its_own)),
        })
        .collect()
}

/// The path of the workflow that `pool`, one on GitHub, names.
fn path_of(pool: &PoolRead) -> Result<String> {
    Ok(format!("{DIR}/{}", actions::workflow(&pool.kind)?))
}

/// What a tree holds of the workflows sluice reads: its own two and those
/// its pools on GitHub name, by their paths.
struct Held<'a> {
    read: &'a TreeRead<'a>,
    files: BTreeMap<String, Vec<u8>>,
}

impl<'a> Held<'a> {
    fn of(read: &'a TreeRead<'a>) -> Result<Held<'a>> {
        let mut held = Held {
            read,
            files: BTreeMap::new(),
        };
        let own = [SLUICE, SLUICE_PR].map(|name| format!("{DIR}/{name}"));
        let named: Vec<String> = held.github().filter_map(|p| path_of(p).ok()).collect();
        for path in own.into_iter().chain(named) {
            if let Entry::Vacant(unread) = held.files.entry(path) {
                if let Some(bytes) = read.tree.file(unread.key())? {
                    unread.insert(bytes);
                }
            }
        }
        Ok(held)
    }

    /// The pools on GitHub of the tree's policy.
    fn github(&self) -> impl Iterator<Item = &'a PoolRead> {
        self.read.pools.iter().filter(|p| p.kind.0 == "github")
    }

    /// Whether `path`, one of sluice's own two, is held to what sluice
    /// writes: both where a pool runs in `sluice.yml`; else each that names
    /// sluice's action, since a file of its name alone may be another
    /// tool's.
    fn holds_to_form(&self, path: &str) -> bool {
        let sluice = format!("{DIR}/{SLUICE}");
        self.github().any(|p| path_of(p).is_ok_and(|p| p == sluice))
            || self
                .files
                .get(path)
                .is_some_and(|bytes| String::from_utf8_lossy(bytes).contains(workflows::ACTION))
    }

    /// The two workflows as this sluice writes them from the tree's policy,
    /// or its words where it refuses to.
    fn written(&self) -> Result<Written> {
        let policy = self.read.tree.file(POLICY_PATH)?.unwrap_or_default();
        Ok(
            match workflows::pool_of(&String::from_utf8_lossy(&policy)) {
                Ok(pool) => pool.files().map(|(_, text)| Ok(text)),
                Err(e) => [(); 2].map(|()| Err(format!("{e:#}"))),
            },
        )
    }

    /// How the workflow this tree holds at `path` stands to the one that
    /// `landed` holds there; one that neither holds is the same.
    fn beside(&self, landed: &Held<'_>, path: &str) -> Beside {
        match (self.files.get(path), landed.files.get(path)) {
            (had, landed) if had == landed => Beside::Same,
            (Some(had), Some(landed)) => {
                match (std::str::from_utf8(had), std::str::from_utf8(landed)) {
                    (Ok(had), Ok(landed)) => workflows::beside(had, landed),
                    _ => Beside::Other,
                }
            }
            _ => Beside::Other,
        }
    }
}

/// `sluice.yml` and `sluice-pr.yml` as sluice writes each, or the words it
/// refuses the policy with.
type Written = [std::result::Result<String, String>; 2];

/// Why `tree`'s file at `path`, the `n`th of sluice's own two, is not as
/// sluice writes it, `written`; `None` where it is, and where some landed
/// tree that holds it to the form has the same file, for which sluice writes
/// the same.
fn form_of(
    tree: &Held<'_>,
    landed: &[&Held<'_>],
    (n, path): (usize, &str),
    written: &Written,
) -> Result<Option<Why>> {
    let mut leaves = None;
    for landed in landed.iter().filter(|l| l.holds_to_form(path)) {
        if landed.written()?[n] != written[n] {
            continue;
        }
        match tree.beside(landed, path) {
            Beside::Same => return Ok(None),
            Beside::Leaves(l) => leaves = Some(l),
            Beside::Other => {}
        }
    }
    let Some(bytes) = tree.files.get(path) else {
        return Ok(Some(Why::of(match &written[n] {
            Ok(_) => "the tree does not hold it; sluice init actions writes it".into(),
            Err(words) => refuses(words),
        })));
    };
    // Steps that leave their job in a file an older sluice wrote are told by
    // their line, as in one that this sluice writes, and before the YAML they
    // may break by it.
    if let (Some(l), Ok(_)) = (&leaves, &written[n]) {
        return Ok(Some(left(l)));
    }
    if let Err(why) = parsed(bytes) {
        return Ok(Some(Why {
            why: format!("{}; {WRITES_IT}", why.why),
            ..why
        }));
    }
    Ok(match &written[n] {
        Ok(wants) => off_form(&String::from_utf8_lossy(bytes), wants),
        Err(words) => Some(Why::of(refuses(words))),
    })
}

/// Why a file of sluice's is refused where sluice refuses to write it, in
/// its `words`.
fn refuses(words: &str) -> String {
    format!("{words}; once that is mended, sluice init actions --force writes it again")
}

/// Why a file of sluice's is refused for a step of the repository's own that
/// leaves its job.
fn left(l: &Leaves) -> Why {
    Why {
        line: Some(l.line),
        entry: None,
        why: format!(
            "{:?} leaves the {} job's steps, where your own steps go; move it between that job's \
             `# sluice:` lines; sluice init actions --force then writes the rest again",
            l.text.trim(),
            l.key
        ),
    }
}

/// Why `had`, a workflow of sluice's, is not `wants`, what sluice writes it
/// as, the repository's own steps aside; `None` where it is.
fn off_form(had: &str, wants: &str) -> Option<Why> {
    let shown = |line: &Option<String>| match line {
        Some(line) => format!("{:?}", line.trim()),
        None => "nothing".into(),
    };
    match workflows::read(had, wants) {
        Ok(Reading::AsWritten { .. }) => None,
        Ok(Reading::Differs(d)) => Some(Why {
            line: Some(d.line),
            entry: None,
            why: format!(
                "it holds {}, where sluice writes {}; {WRITES_IT}",
                shown(&d.had),
                shown(&d.wants)
            ),
        }),
        Ok(Reading::Leaves(l)) => Some(left(&l)),
        // The policy names what no workflow can hold.
        Err(e) => Some(Why::of(refuses(&format!("{e:#}")))),
    }
}

/// Why one workflow is refused, where in it, and the key it is of.
struct Why {
    line: Option<usize>,
    entry: Option<String>,
    why: String,
}

impl Why {
    fn of(why: String) -> Why {
        Why {
            line: None,
            entry: None,
            why,
        }
    }

    fn at(entry: &str, why: String) -> Why {
        Why {
            line: None,
            entry: Some(entry.into()),
            why,
        }
    }

    fn in_file(self, path: &str) -> SettingsRefusal {
        SettingsRefusal {
            file: path.into(),
            line: self.line,
            entry: self.entry,
            why: self.why,
            ..SettingsRefusal::default()
        }
    }
}

/// The workflow `bytes` holds, or the line its YAML breaks at.
fn parsed(bytes: &[u8]) -> std::result::Result<Yaml, Why> {
    let text = std::str::from_utf8(bytes).map_err(|e| Why::of(format!("it is no text: {e}")))?;
    match YamlLoader::load_from_str(text) {
        // One of no document holds nothing to run.
        Ok(docs) => Ok(docs.into_iter().next().unwrap_or(Yaml::Null)),
        Err(e) => Err(Why {
            line: Some(e.marker().line()),
            entry: None,
            why: format!("it is not YAML: {e}"),
        }),
    }
}

/// What the workflow `doc` lacks of what a round needs of the workflow a
/// pool, its table `table`, starts its runs in.
fn of_a_pool(doc: &Yaml, table: &str) -> Vec<Why> {
    let mut whys = Vec::new();
    match dispatched(doc) {
        None => whys.push(Why::at(
            "workflow_dispatch",
            format!("{table} starts its runs by workflow_dispatch, which it is not run on"),
        )),
        Some(declared) => {
            let sent = actions::run_input_names();
            for input in sent.iter().filter(|i| !declared.contains_key(*i)) {
                whys.push(Why::at(
                    input,
                    format!("{table} sends the input {input}, which it does not declare"),
                ));
            }
            for (input, _) in declared
                .iter()
                .filter(|(i, required)| **required && !sent.contains(*i))
            {
                whys.push(Why::at(
                    input,
                    format!("it requires the input {input}, which {table} does not send"),
                ));
            }
        }
    }
    if !titled(doc) {
        whys.push(Why::at(
            "run-name",
            format!(
                "{table} finds a run by its title, `{}`, which its run-name does not give",
                actions::run_title("${{ inputs.claim }}")
            ),
        ));
    }
    if !runs_the_action(doc) {
        whys.push(Why::at(
            workflows::ACTION,
            format!("no step of it runs sluice's action, {}", workflows::ACTION),
        ));
    }
    let sign = workflows::sign_job();
    if !jobs(doc).any(|(key, job)| job["name"].as_str().unwrap_or(key) == sign) {
        whys.push(Why::at(
            sign,
            format!("{table} reads a run as recorded by its job {sign}, which it does not hold"),
        ));
    }
    whys
}

/// The inputs `doc`'s `workflow_dispatch` declares, each with whether it is
/// required; `None` where the workflow is not run on one.
fn dispatched(doc: &Yaml) -> Option<std::collections::BTreeMap<String, bool>> {
    const EVENT: &str = "workflow_dispatch";
    let on = &doc["on"];
    let named = on.as_str() == Some(EVENT)
        || on
            .as_vec()
            .is_some_and(|v| v.iter().any(|e| e.as_str() == Some(EVENT)))
        || on
            .as_hash()
            .is_some_and(|h| h.contains_key(&Yaml::String(EVENT.into())));
    named.then(|| {
        on[EVENT]["inputs"]
            .as_hash()
            .into_iter()
            .flatten()
            .filter_map(|(name, input)| {
                let required = input["required"].as_bool().unwrap_or(false);
                Some((name.as_str()?.to_string(), required))
            })
            .collect()
    })
}

/// Whether `doc`'s runs bear the title a round finds one by: the claim
/// after sluice's word, and nothing after it.
fn titled(doc: &Yaml) -> bool {
    doc["run-name"]
        .as_str()
        .and_then(|name| name.trim().strip_prefix(actions::run_title("").as_str()))
        .and_then(|rest| rest.trim().strip_prefix("${{")?.strip_suffix("}}"))
        .is_some_and(|expression| expression.contains("inputs.claim") && !expression.contains("}}"))
}

/// Each job of `doc`, by its key.
fn jobs(doc: &Yaml) -> impl Iterator<Item = (&str, &Yaml)> {
    doc["jobs"]
        .as_hash()
        .into_iter()
        .flatten()
        .filter_map(|(key, job)| Some((key.as_str()?, job)))
}

/// Whether a step of a job of `doc` runs sluice's action, at any ref.
fn runs_the_action(doc: &Yaml) -> bool {
    jobs(doc).any(|(_, job)| runs_the_action_in(job))
}

/// Whether a step of `job` runs sluice's action, the one that runs the
/// checks and not the one that signs, at any ref.
fn runs_the_action_in(job: &Yaml) -> bool {
    job["steps"]
        .as_vec()
        .into_iter()
        .flatten()
        .filter_map(|step| step["uses"].as_str()?.split_once('@'))
        .any(|(action, _)| action == workflows::ACTION)
}

#[cfg(test)]
mod tests {
    use sluice_core::settings::Landed;
    use sluice_fakes::Files;
    use sluice_seams::{Setting, Settings};

    use super::*;

    /// A policy that names the pool `forge` on GitHub, its workflow at
    /// `AT`, its action where `action` gives one, and one runner.
    fn policy(action: &str) -> String {
        format!(
            "[tests]\nrunner = \"moon\"\n[pools.forge]\ngithub = {{ workflow = \"{AT}\"{action} }}\n\
             signer = \"forge\"\nrunners = {{ linux-x64 = \"ubuntu-24.04\" }}\n"
        )
    }

    /// The pools of a policy that names one on GitHub, its workflow
    /// `workflow`.
    fn pool(workflow: &str) -> PoolRead {
        let table = Settings::from([("workflow".into(), Setting::Text(workflow.into()))]);
        PoolRead {
            name: "forge".into(),
            kind: ("github".into(), Setting::Tables(vec![table])),
            runners: BTreeMap::from([("linux-x64".into(), "ubuntu-24.04".into())]),
        }
    }

    /// What a tree of `files`, its policy among them, is refused for, its
    /// policy's `pools` read.
    fn refused(pools: &[PoolRead], files: &[(&str, &str)]) -> Vec<SettingsRefusal> {
        beside((pools, files), [None; 3])
    }

    /// A tree, by the pools of its policy and its files.
    type Holds<'a> = (&'a [PoolRead], &'a [(&'a str, &'a str)]);

    /// What `tree` is refused for beside what has `landed`: the branch's own
    /// revision, the one the head was cut from, and the followed branch's.
    fn beside(tree: Holds<'_>, landed: [Option<Holds<'_>>; 3]) -> Vec<SettingsRefusal> {
        let files = |of: Option<Holds<'_>>| -> Files {
            let files = of.map(|(_, files)| files).unwrap_or_default();
            files.iter().copied().collect()
        };
        let (held, theirs) = (files(Some(tree)), landed.map(files));
        let landed = |n: usize| landed[n].map(|of| read(of, &theirs[n]));
        let of = WorkflowsOf {
            tree: read(tree, &held),
            own: landed(0),
            cut_from: landed(1),
            followed: landed(2),
        };
        refusals(&of).unwrap()
    }

    fn read<'a>((pools, _): Holds<'_>, tree: &'a Files) -> TreeRead<'a> {
        TreeRead {
            pools: pools.to_vec(),
            tree,
        }
    }

    /// `sluice-pr.yml` as sluice writes it for `pool`.
    fn pr() -> String {
        workflows::sluice_pr(&pool(AT).runners)
    }

    const AT: &str = ".github/workflows/sluice.yml";
    const PR: &str = ".github/workflows/sluice-pr.yml";

    /// The workflow `sluice init actions` writes is read whole, and each one
    /// thing a round needs of it that is gone is refused, naming the file,
    /// the pool, what is gone and why, beside the line that differs from what
    /// sluice writes.
    #[test]
    fn a_pools_workflow_is_refused_for_each_thing_a_round_needs() {
        let written = workflows::sluice();
        let pools = [pool(AT)];
        let (policy, pr) = (policy(""), pr());
        // A submission that leaves `text`, on a branch that holds the file
        // as sluice writes it.
        let had = [(POLICY_PATH, policy.as_str()), (PR, &pr), (AT, &written)];
        let refused = |pools: &[PoolRead], files: &[(&str, &str)]| {
            beside((pools, files), [Some((pools, &had)), None, None])
        };
        let of = |text: &str| {
            let files = [(POLICY_PATH, policy.as_str()), (PR, &pr), (AT, text)];
            refused(&pools, &files)
        };
        assert_eq!(of(&written), []);

        // What a round misses, and the one refusal of the form beside it.
        let missed = |text: &str| {
            let (form, missed): (Vec<_>, Vec<_>) = of(text)
                .into_iter()
                .partition(|r| r.rule.as_deref() == Some(FORM));
            assert_eq!(form.len(), 1, "{form:?}");
            assert_eq!(form[0].rule.as_deref(), Some(FORM));
            assert!(missed.iter().all(|r| r.file == AT && r.gate.is_none()));
            missed
        };
        let missing = refused(&pools, &[(POLICY_PATH, &policy), (PR, &pr)]);
        assert_eq!(missing.len(), 2, "{missing:?}");
        assert!(missing.iter().all(|r| r.file == AT), "{missing:?}");
        assert!(missing[0].why.contains("[pools.forge]"), "{missing:?}");

        let broken = of(&written.replace("jobs:\n", "jobs: [\n"));
        assert_eq!(broken.len(), 1, "{broken:?}");
        assert!(broken[0].line.is_some() && broken[0].entry.is_none());
        assert!(broken[0].why.contains("not YAML"), "{broken:?}");

        // `written` changed once, in the one place `from` stands.
        let changed = |from: &str, to: &str| {
            assert_eq!(written.matches(from).count(), 1, "{from}");
            written.replace(from, to)
        };
        let refused_for = |text: &str, entry: &str| {
            let r = missed(text);
            assert_eq!(r.len(), 1, "{r:?}");
            assert_eq!(r[0].entry.as_deref(), Some(entry), "{r:?}");
            assert!(r[0].why.contains(entry), "{r:?}");
            r[0].why.clone()
        };
        for input in ["claim", "runner", "run"] {
            let gone = changed(
                &format!("      {input}:\n"),
                &format!("      not-{input}:\n"),
            );
            // Renamed, a required one is one sluice does not send as well.
            let all = missed(&gone);
            let gone = all.iter().find(|r| r.entry.as_deref() == Some(input));
            let gone = gone.unwrap_or_else(|| panic!("{input}: {all:?}"));
            assert!(gone.why.contains("[pools.forge]"), "{}", gone.why);
        }
        assert_eq!(actions::run_input_names().len(), 3);
        let more = changed(
            "    inputs:\n",
            "    inputs:\n      reason:\n        required: true\n",
        );
        let why = refused_for(&more, "reason");
        assert!(why.contains("[pools.forge]"), "{why}");
        let optional = changed("    inputs:\n", "    inputs:\n      reason:\n");
        assert_eq!(missed(&optional), []);

        let title = "run-name: sluice ${{ inputs.claim }}";
        refused_for(
            &changed(title, "run-name: run ${{ inputs.claim }}"),
            "run-name",
        );
        refused_for(
            &changed(title, "run-name: sluice ${{ inputs.runner }}"),
            "run-name",
        );
        let step = "- uses: boomdrivedev/sluice-action@v3";
        refused_for(&changed(step, "- run: 'true'"), workflows::ACTION);
        refused_for(&changed("  sign:\n", "  signs:\n"), "sign");
        let named = changed("  sign:\n", "  signs:\n    name: sign\n");
        assert_eq!(missed(&named), []);
        refused_for(
            &changed("  workflow_dispatch:\n", "  workflow_call:\n"),
            "workflow_dispatch",
        );

        // A full hash passes only where the pool names it as `action`.
        const HASH: &str = "1d8f0b597d684172bf3a7cf15592889d1210b481";
        let at_hash = workflows::sluice_at(Some(HASH));
        assert_eq!(missed(&at_hash), []);
        let named = super::tests::policy(&format!(", action = \"{HASH}\""));
        let pr = workflows::sluice_pr_at(&pools[0].runners, Some(HASH));
        let files = [(POLICY_PATH, named.as_str()), (AT, &at_hash), (PR, &pr)];
        assert_eq!(refused(&pools, &files), []);
    }

    /// Where a pool on GitHub names `sluice.yml`, both files are held to what
    /// `sluice init actions` writes from the policy, the repository's own
    /// steps aside, and each is refused at the line that differs, with the
    /// rule; with no such pool,
    /// each that names sluice's action is held to the same.
    #[test]
    fn the_two_workflows_are_what_init_actions_writes() {
        let written = workflows::sluice();
        let (policy, pr) = (policy(""), pr());
        let pools = [pool(AT)];
        let of = |policy: &str, sluice: &str, pr: &str| {
            refused(&pools, &[(POLICY_PATH, policy), (AT, sluice), (PR, pr)])
        };
        let line_of = |text: &str, held: &str| {
            1 + text
                .lines()
                .position(|l| l.contains(held))
                .unwrap_or_else(|| panic!("no {held}"))
        };
        let one = |r: Vec<SettingsRefusal>, file: &str, line: Option<usize>, words: &[&str]| {
            assert_eq!(r.len(), 1, "{r:?}");
            assert_eq!((r[0].file.as_str(), r[0].line), (file, line), "{r:?}");
            assert_eq!(r[0].rule.as_deref(), Some(FORM));
            for word in words {
                assert!(r[0].why.contains(word), "{word}: {}", r[0].why);
            }
        };
        const FORCE: &str = "sluice init actions --force";

        // A line changed by hand.
        let runs_on = written.replace("runs-on: ubuntu-latest", "runs-on: ours");
        let line = line_of(&runs_on, "runs-on: ours");
        let words = ["runs-on: ours", "runs-on: ubuntu-latest", FORCE];
        one(of(&policy, &runs_on, &pr), AT, Some(line), &words);

        // A step outside the room: at the sign job's end, and above the
        // room's first line.
        let own = "      - run: echo mine\n";
        let signed = format!("{written}{own}");
        let line = line_of(&signed, "echo mine");
        one(
            of(&policy, &signed, &pr),
            AT,
            Some(line),
            &["nothing", FORCE],
        );
        let open = format!("      {}\n", workflows::ROOM_OPEN);
        let above = written.replacen(&open, &format!("{own}{open}"), 1);
        let line = line_of(&above, "echo mine");
        one(of(&policy, &above, &pr), AT, Some(line), &["echo mine"]);

        // A line that leaves the room.
        let left = format!("{open}{own}    environment: production\n");
        let left = written.replacen(&open, &left, 1);
        let line = line_of(&left, "environment: production");
        let words = [
            "environment: production",
            "leaves the checks job's steps",
            FORCE,
        ];
        one(of(&policy, &left, &pr), AT, Some(line), &words);

        // Runners that no longer match.
        let more = policy.replace(
            "linux-x64 =",
            "linux-arm64 = \"ubuntu-24.04-arm\", linux-x64 =",
        );
        let line = line_of(&pr, "include:");
        let words = ["linux-arm64", FORCE];
        one(of(&more, &written, &pr), PR, Some(line), &words);

        // The action at another commit.
        const HASH: &str = "1d8f0b597d684172bf3a7cf15592889d1210b481";
        let at_hash = workflows::sluice_at(Some(HASH));
        let line = line_of(&at_hash, HASH);
        let words = [HASH, "boomdrivedev/sluice-action@v3"];
        one(of(&policy, &at_hash, &pr), AT, Some(line), &words);
        // A commit the command refuses, in the command's words, of each file.
        let short = super::tests::policy(", action = \"1d8f0b5\"");
        let r = of(&short, &written, &pr);
        assert_eq!(r.len(), 2, "{r:?}");
        assert!(r.iter().all(|r| r.why.contains("full hash")), "{r:?}");
        assert!(r.iter().all(|r| r.why.contains(FORCE)), "{r:?}");

        // One that is not YAML is refused once, at the line it breaks at,
        // the pool that names it told nothing more; and so is one that no
        // pool names, where it names sluice's action.
        let broken = written.replace("jobs:\n", "jobs: [\n");
        let r = of(&policy, &broken, &pr);
        let line = r[0].line;
        assert!(line.is_some_and(|l| l > 1), "{r:?}");
        one(r, AT, line, &["not YAML", FORCE]);
        let broken = pr.replace("jobs:\n", "jobs: [\n");
        let files = [(POLICY_PATH, policy.as_str()), (PR, &broken)];
        let r = refused(&[], &files);
        let line = r[0].line;
        assert!(line.is_some_and(|l| l > 1), "{r:?}");
        one(r, PR, line, &["not YAML", FORCE]);

        // The repository's own steps.
        let steps = format!("{open}      - uses: ours/push@v1\n        with: {{ to: here }}\n");
        let with = written.replacen(&open, &steps, 1);
        let pr_with = pr.replacen(&open, &steps, 1);
        assert_eq!(of(&policy, &with, &pr_with), []);

        // The pull requests' workflow missing.
        let r = refused(&pools, &[(POLICY_PATH, &policy), (AT, &written)]);
        one(r, PR, None, &["sluice init actions"]);

        // A pool removed and its workflow left, held to what the command
        // would write for the pool it appends.
        let none = "[systems]\nlinux-x64 = { os = \"linux\", arch = \"x86_64\" }\n";
        let of = |files: &[(&str, &str)]| {
            let files = [&[(POLICY_PATH, none)], files].concat();
            refused(&[], &files)
        };
        assert_eq!(of(&[(AT, &written), (PR, &pr)]), []);
        assert_eq!(of(&[(PR, &pr)]), []);
        let changed = pr.replace("fail-fast: false", "fail-fast: true");
        let line = line_of(&changed, "fail-fast");
        one(of(&[(PR, &changed)]), PR, Some(line), &["fail-fast: true"]);
        // Another tool's file of the name.
        let other = "on: push\njobs:\n  a:\n    steps:\n      - run: echo a\n";
        assert_eq!(of(&[(AT, other)]), []);
    }

    /// satisfies: `a-launched-run-runs-in-one-job-and-is-signed-in-another@021fb0b865e3`:
    /// a workflow whose run job asks to write packages or for an identity
    /// token is refused, naming the job and the permission, whether the job
    /// asks for it, the workflow does for every job, or it asks for
    /// everything. The sign job may ask for both, and a pull request's run
    /// job for neither. A tree that leaves a landed workflow is not refused
    /// for it.
    #[test]
    fn a_run_job_that_asks_to_write_is_refused_in_its_workflow() {
        const OWN: &str = ".github/workflows/pool.yml";
        let policy = policy("");
        let told = |r: Vec<SettingsRefusal>| -> Vec<(String, String)> {
            r.into_iter()
                .filter(|r| r.rule.as_deref() != Some(FORM))
                .map(|r| {
                    assert!(r.why.contains("checks"), "{}", r.why);
                    (r.file, r.entry.unwrap_or_default())
                })
                .collect()
        };
        let read = "    permissions:\n      contents: read\n";
        let written = workflows::sluice();
        let of = |text: &str| {
            let files = [(POLICY_PATH, policy.as_str()), (OWN, text)];
            told(refused(&[pool(OWN)], &files))
        };
        let refused_for = |entries: &[&str]| -> Vec<(String, String)> {
            let each = entries.iter();
            each.map(|e| (OWN.to_string(), e.to_string())).collect()
        };
        assert_eq!(of(&written), []);
        let asks = |permissions: &str| written.replacen(read, permissions, 1);
        let packages = asks(&format!("{read}      packages: write\n"));
        assert_eq!(of(&packages), refused_for(&["packages: write"]));
        let identity = asks("    permissions: { id-token: write }\n");
        assert_eq!(of(&identity), refused_for(&["id-token: write"]));
        let both = refused_for(&["packages: write", "id-token: write"]);
        assert_eq!(of(&asks("    permissions: write-all\n")), both);
        // Of the whole workflow, where the job names none.
        let every = asks("").replacen("\npermissions: {}\n", "\npermissions: write-all\n", 1);
        assert_eq!(of(&every), both);
        assert_eq!(
            of(&asks(&format!("{read}      packages: read\n"))),
            [],
            "one that reads"
        );

        // A pull request's run job, held to the same.
        let pr = pr().replacen(read, &format!("{read}      packages: write\n"), 1);
        let files = [(POLICY_PATH, policy.as_str()), (AT, &written), (PR, &pr)];
        assert_eq!(
            told(refused(&[pool(AT)], &files)),
            [(PR.to_string(), "packages: write".to_string())]
        );

        // Landed so already.
        let pools = [pool(OWN)];
        let files = [(POLICY_PATH, policy.as_str()), (OWN, packages.as_str())];
        let stands = beside((&pools, &files), [Some((&pools, &files)), None, None]);
        assert_eq!(told(stands), []);
    }

    const EARLIER: &str = include_str!("../../../tests/profiles/github/earlier-sluice.yml");
    const EARLIER_PR: &str = include_str!("../../../tests/profiles/github/earlier-sluice-pr.yml");

    /// satisfies: settings-check, "A workflow of sluice's is refused only
    /// where a change touches it", each scenario over the files an earlier
    /// sluice wrote, landed at the branch's own revision, at the one the head
    /// was cut from and at that of the branch it follows.
    #[test]
    fn a_workflow_is_refused_only_where_a_change_touches_it() {
        let pools = [pool(AT)];
        let policy = policy("");
        let old = [
            (POLICY_PATH, policy.as_str()),
            (AT, EARLIER),
            (PR, EARLIER_PR),
        ];
        let new = [
            (POLICY_PATH, policy.as_str()),
            (AT, &*workflows::sluice()),
            (PR, &*pr()),
        ]
        .map(|(path, text)| (path, text.to_string()));
        let new = [0, 1, 2].map(|n| (new[n].0, new[n].1.as_str()));
        // What a tree of `files` is refused for by its form, beside `had`.
        let of_form = |r: Vec<SettingsRefusal>| -> Vec<SettingsRefusal> {
            r.into_iter().filter(|r| r.rule.is_some()).collect()
        };
        let with = |path: &str, text: &str| -> Vec<(String, String)> {
            old.iter()
                .map(|(p, t)| {
                    let t = if *p == path { text } else { t };
                    (p.to_string(), t.to_string())
                })
                .collect()
        };
        let one = |r: Vec<SettingsRefusal>, file: &str, words: &[&str]| {
            assert_eq!(r.len(), 1, "{r:?}");
            assert_eq!(r[0].file, file, "{r:?}");
            for word in words {
                assert!(r[0].why.contains(word), "{word}: {}", r[0].why);
            }
            r[0].line
        };
        let room = format!("      {}\n", workflows::ROOM_OPEN);
        let own = |lines: &str| EARLIER.replacen(&room, &format!("{room}{lines}"), 1);

        for at in 0..3 {
            // Landed at the branch's own revision, or, on a branch that
            // holds this sluice's files, at the one the head was cut from
            // or at the followed one's.
            let judged = |pools: &[PoolRead], files: &[(String, String)]| {
                let files: Vec<(&str, &str)> = files
                    .iter()
                    .map(|(p, t)| (p.as_str(), t.as_str()))
                    .collect();
                let old: Holds<'_> = (&[pool(AT)], &old);
                let new: Holds<'_> = (&[pool(AT)], &new);
                let mut landed = [Some(new), None, None];
                landed[at] = Some(old);
                of_form(beside((pools, &files), landed))
            };
            // A host takes a newer sluice, and an older file is written again.
            assert_eq!(judged(&pools, &with("", "")), []);
            let again: Vec<_> = new.map(|(p, t)| (p.into(), t.into())).into();
            assert_eq!(judged(&pools, &again), []);

            // A line changed by hand.
            let changed = EARLIER.replacen("runs-on: ubuntu-latest", "runs-on: ours", 1);
            let words = ["sluice init actions --force"];
            one(judged(&pools, &with(AT, &changed)), AT, &words);

            // The repository's own steps, edited, and leaving their job.
            let step = "      - run: echo mine\n";
            assert_eq!(judged(&pools, &with(AT, &own(step))), []);
            let left = own(&format!("{step}    environment: production\n"));
            let line = left
                .lines()
                .position(|l| l == "    environment: production");
            let words = [
                "environment: production",
                "leaves the run job's steps",
                "sluice init actions --force",
            ];
            let at = one(judged(&pools, &with(AT, &left)), AT, &words);
            assert_eq!(at, line.map(|l| l + 1));

            // New runners change what sluice writes one file from alone.
            let more = policy.replace(
                "linux-x64 =",
                "linux-arm64 = \"ubuntu-24.04-arm\", linux-x64 =",
            );
            one(judged(&pools, &with(POLICY_PATH, &more)), PR, &[]);

            // One that breaks the YAML.
            let broken = EARLIER_PR.replace("jobs:\n", "jobs: [\n");
            let files = with(PR, &broken);
            one(judged(&pools, &files), PR, &["not YAML"]);
        }

        // A bolt takes main: its own is older, and `main`'s is not what this
        // sluice writes.
        let mains = workflows::sluice().replace("# Written by", "# As written by");
        let main = [(POLICY_PATH, policy.as_str()), (AT, &mains), (PR, new[2].1)];
        let landed = |files| Some((&pools[..], files));
        assert_eq!(
            beside((&pools, &main), [landed(&old[..]), None, landed(&main[..])]),
            []
        );
        let r = beside((&pools, &main), [landed(&old[..]), None, None]);
        one(r, AT, &["sluice init actions --force"]);

        // A pool added beside a file that sluice did not hold.
        let none = "[systems]\nlinux-x64 = { os = \"linux\", arch = \"x86_64\" }\n";
        let bare = [(POLICY_PATH, none)];
        let r = beside((&pools, &new[..2]), [Some((&[], &bare)), None, None]);
        one(r, PR, &["the tree does not hold it"]);

        // A policy sluice writes no workflow from: the same words.
        let short = super::tests::policy(", action = \"1d8f0b5\"");
        let refused = [(POLICY_PATH, short.as_str()), new[1], new[2]];
        let held = [landed(&refused), None, None];
        assert_eq!(beside((&pools, &refused), held), []);
        let other = super::tests::policy(", action = \"2d8f0b5\"");
        let other = [(POLICY_PATH, other.as_str()), new[1], new[2]];
        assert_eq!(beside((&pools, &other), held).len(), 2);
    }

    /// satisfies: settings-check, "A pool's workflow the branch holds broken
    /// blames no one", each scenario: what a pool's workflow lacks is passed
    /// where the branch's own revision, or the one the head was cut from, has
    /// a pool that names the same file as it was, and nowhere else.
    #[test]
    fn a_pools_workflow_the_branch_holds_broken_blames_no_one() {
        const OURS: &str = ".github/workflows/ours.yml";
        let pools = [pool(OURS)];
        let works = workflows::sluice();
        let broken = works.replace("jobs:\n", "jobs: [\n");
        let lacks = works.replace("      claim:\n", "      claims:\n");
        // Work that leaves `text` in the pool's file, beside landed trees
        // that each hold there what `landed` gives it.
        let judged_beside = |text: Option<&str>, landed: [Option<Option<&str>>; 3]| {
            fn files(text: Option<&str>) -> Vec<(&str, &str)> {
                text.map(|t| (OURS, t)).into_iter().collect()
            }
            let landed = landed.map(|l| l.map(files));
            let landed = landed.each_ref().map(|l| l.as_deref());
            beside(
                (&pools, &files(text)),
                landed.map(|l| l.map(|f| (&pools[..], f))),
            )
        };
        // The same, on a branch that holds `own` there.
        let judged = |text: Option<&str>, own: Option<&str>, followed: Option<&str>| {
            judged_beside(text, [Some(own), None, followed.map(Some)])
        };
        let one = |r: Vec<SettingsRefusal>, word: &str| {
            assert!(!r.is_empty(), "{word}");
            assert!(
                r.iter().all(|r| r.file == OURS && r.rule.is_none()),
                "{r:?}"
            );
            assert!(r.iter().any(|r| r.why.contains(word)), "{word}: {r:?}");
        };

        // Another file is changed, the repository's own steps among them.
        for held in [&broken, &lacks] {
            assert_eq!(judged(Some(held), Some(held), None), []);
        }
        let room = format!("      {}\n", workflows::ROOM_OPEN);
        let own = lacks.replacen(&room, &format!("{room}      - run: echo mine\n"), 1);
        assert_eq!(judged(Some(&own), Some(&lacks), None), []);
        // Missing in both.
        assert_eq!(judged(None, None, None), []);

        // A change breaks it, takes it away, or leaves it broken.
        one(judged(Some(&broken), Some(&works), None), "not YAML");
        one(judged(None, Some(&works), None), "does not hold");
        let more = lacks.replace("name: sluice\n", "name: ours\n");
        one(judged(Some(&more), Some(&lacks), None), "the input claim,");
        // A change mends it.
        assert_eq!(judged(Some(&works), Some(&broken), None), []);
        assert_eq!(judged(Some(&works), None, None), []);
        // Only the followed branch holds it so.
        let take = judged(Some(&broken), Some(&works), Some(&broken));
        one(take, "not YAML");

        // Broken where the head was cut and mended since: left alone, and
        // changed but left broken.
        let since = |text: Option<&str>, cut_from: Option<&str>| {
            judged_beside(text, [Some(Some(&works)), Some(cut_from), None])
        };
        for held in [&broken, &lacks] {
            assert_eq!(since(Some(held), Some(held)), []);
        }
        assert_eq!(since(None, None), []);
        one(since(Some(&more), Some(&lacks)), "the input claim,");
        one(since(Some(&broken), Some(&lacks)), "not YAML");

        // A pool turned to such a file.
        let files = [(OURS, broken.as_str())];
        let turned = beside((&pools, &files), [Some((&[], &files)), None, None]);
        one(turned, "not YAML");

        // sluice's own file, which the form passes and the pool's does not.
        let policy = policy("");
        let files = |sluice| [(POLICY_PATH, policy.as_str()), (AT, sluice)];
        let (bad, good) = (files(&broken), files(&works));
        let at = [pool(AT)];
        let r = beside((&at, &bad), [Some((&at, &good)), None, Some((&at, &bad))]);
        let of_at: Vec<_> = r.iter().filter(|r| r.file == AT).collect();
        assert_eq!(of_at.len(), 1, "{r:?}");
        assert!(of_at[0].rule.is_none() && of_at[0].why.contains("not YAML"));

        // A pool whose table names no workflow.
        let unnamed = |name: &str| PoolRead {
            name: name.into(),
            kind: ("github".into(), Setting::Tables(vec![Settings::new()])),
            runners: BTreeMap::new(),
        };
        let (forge, other) = ([unnamed("forge")], [unnamed("other")]);
        let of_forge: Holds<'_> = (&forge, &[]);
        assert_eq!(beside(of_forge, [Some(of_forge), None, None]), []);
        for own in [&other[..], &pools, &[]] {
            let own = Some((own, &[][..]));
            // At the revision the head was cut from alone.
            assert_eq!(beside(of_forge, [own, Some(of_forge), None]), []);
            let r = beside(of_forge, [own, None, Some(of_forge)]);
            assert_eq!(r.len(), 1, "{r:?}");
            assert_eq!(r[0].file, POLICY_PATH);
        }
    }

    /// sluice's two workflows and the one a pool names are opened, and no
    /// other, with a pool and with none: one of the repository's own that
    /// runs a check, and one that is not YAML, are refused for nothing, and
    /// so is a check among the repository's own steps of sluice's workflow.
    #[test]
    fn only_the_workflows_sluice_writes_are_read() {
        const CI: &str = ".github/workflows/ci.yml";
        const DOCS: &str = ".github/workflows/docs.yml";
        const OURS: &str = ".github/workflows/ours.yml";
        let ci = "on: push\njobs:\n  test:\n    steps:\n      - run: moon run app:test\n";
        let (policy, pr) = (policy(""), pr());
        let open = format!("      {}\n", workflows::ROOM_OPEN);
        let own = format!("{open}      - run: moon run app:lint\n");
        let own = workflows::sluice().replacen(&open, &own, 1);
        let files = [
            (POLICY_PATH, policy.as_str()),
            (AT, &own),
            (PR, &pr),
            (CI, ci),
            (DOCS, "jobs: ["),
            (OURS, &own),
        ];
        let asked = |pools: &[PoolRead], files: &[(&str, &str)]| {
            let tree: Files = files.iter().copied().collect();
            let of = WorkflowsOf {
                tree: TreeRead {
                    pools: pools.to_vec(),
                    tree: &tree,
                },
                own: None,
                cut_from: None,
                followed: None,
            };
            assert_eq!(refusals(&of).unwrap(), []);
            tree.asked()
        };
        for pools in [&[][..], &[pool(AT)]] {
            assert_eq!(asked(pools, &files), [POLICY_PATH, PR, AT]);
        }
        // Another that a pool names is read too.
        assert_eq!(asked(&[pool(OURS)], &files), [POLICY_PATH, OURS, PR, AT]);
        // With no file of sluice's, nothing but whether they are there.
        assert_eq!(asked(&[], &files[3..]), [PR, AT]);

        // A file of sluice's name that names no action of sluice's is
        // another tool's, whatever it holds.
        assert_eq!(asked(&[], &[(PR, "jobs: [")]), [PR, AT]);
    }

    /// This repository's own policy, and sluice's two workflows as `sluice init
    /// actions --force` writes them again over its own, are read as the check
    /// reads any tree's, and nothing of them is refused.
    #[test]
    fn this_repositorys_own_workflows_are_read() {
        crate::in_kit(|_kit, programs| {
            let checks = crate::profiles::checks::Checks::new(
                std::path::Path::new("/nonexistent/repo.git"),
                "sluice".into(),
                crate::instance::Instance::from_file(None, 4).unwrap(),
                programs.clone(),
            );
            let policy = include_str!("../../../../../.config/sluice.toml");
            let wants = workflows::pool_of(policy).unwrap().files();
            let again = |had: &str, name: &str| {
                let (_, wants) = wants.iter().find(|(n, _)| *n == name).unwrap();
                match workflows::carry(had, wants).unwrap() {
                    crate::own_steps::Carry::Carried { text, dropped } => {
                        assert!(dropped.is_empty(), "{name}: {dropped:?}");
                        text
                    }
                    left => panic!("{name}: {left:?}"),
                }
            };
            let sluice = again(
                include_str!("../../../../../.github/workflows/sluice.yml"),
                workflows::SLUICE,
            );
            let pulls = again(
                include_str!("../../../../../.github/workflows/sluice-pr.yml"),
                workflows::SLUICE_PR,
            );
            let own = Files::from([
                (POLICY_PATH, policy),
                (AT, sluice.as_str()),
                (PR, pulls.as_str()),
            ]);
            for branch in ["main", "bolt/x"] {
                let read =
                    sluice_core::settings::read(branch, &own, Landed::default(), &checks).unwrap();
                assert!(
                    matches!(read, sluice_core::settings::SettingsRead::Read(_)),
                    "{read:?}"
                );
            }
            assert_eq!(own.asked(), [POLICY_PATH, PR, AT]);
        })
    }

    /// The settings check judges sluice's own rules alone: it opens the
    /// policy and sluice's two workflows and no other file, a policy of
    /// timber's that does not parse and another workflow among them, and refuses no gate for the layers of
    /// tests it leaves out.
    #[test]
    fn the_settings_check_opens_sluices_files_alone() {
        const CI: &str = ".github/workflows/timber.yml";
        crate::in_kit(|_kit, programs| {
            let checks = crate::profiles::checks::Checks::new(
                std::path::Path::new("/nonexistent/repo.git"),
                "sluice".into(),
                crate::instance::Instance::from_file(None, 4).unwrap(),
                programs.clone(),
            );
            let tree = Files::from([
                (
                    POLICY_PATH,
                    "[tests]\nrunner = \"moon\"\n[branches.main]\nrequire = [\"#check-static\"]\n",
                ),
                (".config/timber.toml", "[components\n"),
                (".github/workflows/README.md", "jobs: ["),
                (CI, "jobs: ["),
                ("app/moon.yml", "tasks: { test: { tags: [check-fast] } }"),
            ]);
            let read =
                sluice_core::settings::read("main", &tree, Landed::default(), &checks).unwrap();
            assert!(
                matches!(read, sluice_core::settings::SettingsRead::Read(_)),
                "{read:?}"
            );
            assert_eq!(tree.asked(), [POLICY_PATH, PR, AT]);
        })
    }
}
