//! What a branch's policy lacks to trust the computer that reads it, in
//! words that end in the lines to add.

use sluice_seams::Setting;

/// A computer that a branch's gate does not trust, while no computer that it
/// trusts leads the branch: its submissions wait.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Untrusted {
    pub branch: String,
    /// The remote that the branch lives on.
    pub remote: String,
    /// The signer that this computer signs as; none where it signs nothing.
    pub signer: Option<String>,
    /// The public half of its key; none where the key does not read.
    pub public: Option<String>,
    /// What the policy has under that signer's name.
    pub entry: Entry,
    /// The key of the `[branches]` table that gives the branch its gate.
    pub table: String,
    /// The table's `trust`, as it stands.
    pub trust: Vec<String>,
    /// The signers in it that a computer signs as.
    pub computers: Vec<String>,
}

/// The `[signers.<name>]` table of a computer's signer, as a policy has it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Entry {
    /// There is none.
    Absent,
    /// It lists the computer's key.
    Lists,
    /// Its `ssh`, given here, does not list the computer's key.
    Lacks(String),
    /// It is of this other kind, which no computer signs as.
    Kind(String),
}

impl Entry {
    /// The entry of the identity `of`, where its keys hold this computer's,
    /// or not.
    pub fn of(identity: &(String, Setting), listed: bool) -> Entry {
        match identity {
            (kind, Setting::Text(_)) if kind == "ssh" && listed => Entry::Lists,
            (kind, Setting::Text(ssh)) if kind == "ssh" => Entry::Lacks(ssh.clone()),
            (kind, _) => Entry::Kind(kind.clone()),
        }
    }
}

/// `text` as a TOML string: JSON's escapes are all TOML's too.
fn quoted(text: &str) -> String {
    serde_json::Value::from(text).to_string()
}

/// `name` as a key of a TOML table's header.
fn key(name: &str) -> String {
    let bare = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    match !name.is_empty() && name.chars().all(bare) {
        true => name.to_string(),
        false => quoted(name),
    }
}

impl Untrusted {
    /// Why nothing moves, what is missing, the lines to add, each whole, and
    /// how they reach the branch.
    pub fn words(&self) -> String {
        let branch = &self.branch;
        let waits = match self.computers.as_slice() {
            [] => format!("{branch} trusts no computer to run its queue, so its work waits"),
            names => format!(
                "{branch}'s work waits for a computer that signs as {}, and none leads {branch}",
                names.join(" or ")
            ),
        };
        let Some(signer) = &self.signer else {
            return format!(
                "{waits}. This computer signs as no one: ~/.config/sluice/config.toml has no \
                 [signing] table, whose signer and key it would sign with. A computer that only \
                 submits needs none"
            );
        };
        let Some(public) = &self.public else {
            return format!(
                "{waits}. This computer signs as {signer}, and the key that [signing] names in \
                 ~/.config/sluice/config.toml does not read"
            );
        };
        let table = format!("[signers.{}]", key(signer));
        let of_branch = format!("[branches.{}]", key(&self.table));
        // The signer's name stands for the computer's: the policy can be
        // public, and nothing reads the word.
        let line = format!("{} {public}", signer.replace(char::is_whitespace, "-"));
        let mut missing = Vec::new();
        let mut add = Vec::new();
        match &self.entry {
            Entry::Lists => {}
            Entry::Kind(kind) => {
                return format!(
                    "{waits}. This computer signs as {signer}, and {table} is a {kind} signer, \
                     which no computer signs as: give this computer a signer of its own in \
                     [signing] of ~/.config/sluice/config.toml"
                )
            }
            Entry::Absent => {
                missing.push(format!("the table {table}"));
                add.push(format!("Add:\n{table}\nssh = {}", quoted(&line)));
            }
            // Its lines themselves, or the path of a file of them.
            Entry::Lacks(ssh) => {
                missing.push(format!("this computer's key in {table}"));
                add.push(match ssh.split_whitespace().count() >= 2 {
                    true => {
                        let both = format!("{}\n{line}", ssh.trim_end());
                        format!("Its ssh becomes:\n{table}\nssh = {}", quoted(&both))
                    }
                    false => format!("Add to {ssh}:\n{line}"),
                });
            }
        }
        if !self.trust.contains(signer) {
            missing.push(format!("{signer} in the trust of {of_branch}"));
            let names = self.trust.iter().chain([signer]);
            let names: Vec<String> = names.map(|name| quoted(name)).collect();
            add.push(format!(
                "Its trust becomes:\n{of_branch}\ntrust = [{}]",
                names.join(", ")
            ));
        }
        format!(
            "{waits}. This computer signs as {signer}, which {branch} does not trust. Missing in \
             {branch}'s .config/sluice.toml: {}.\n{}\n{branch}'s own commit says whom it trusts, \
             so its queue can not land this before a computer that it trusts leads it. Without \
             one, a person pushes the change straight to {}'s {branch}",
            missing.join(", and "),
            add.join("\n"),
            self.remote,
        )
    }

    /// What a submission of the branch waits for, on its own row.
    pub fn row(&self) -> String {
        format!("waits for a computer that {} trusts", self.branch)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::policy::Policy;

    fn untrusted(entry: Entry) -> Untrusted {
        Untrusted {
            branch: "bolt/x".into(),
            remote: "origin".into(),
            signer: Some("new box".into()),
            public: Some("ssh-ed25519 KEY".into()),
            entry,
            table: "bolt/*".into(),
            trust: Vec::new(),
            computers: Vec::new(),
        }
    }

    /// The lines pasted as they are printed make a policy that trusts the
    /// signer, also where its name and the branch's pattern need quotes.
    #[test]
    fn the_lines_to_add_make_a_policy_that_trusts_the_signer() {
        let words = untrusted(Entry::Absent).words();
        let toml: String = words
            .lines()
            .filter(|l| l.starts_with('[') || l.starts_with("ssh = ") || l.starts_with("trust = "))
            .flat_map(|l| [l, "\n"])
            .collect();
        let whole = format!("{toml}require = []\nremote = \"origin\"\n");
        let whole = format!("[tests]\nrunner = \"fake\"\n\n{whole}");
        let policy = Policy::read(whole.as_bytes()).expect(&whole);
        let rules = policy.rules_for("bolt/x").unwrap().unwrap();
        assert!(rules.claims.contains_key("new box"), "{whole}");
        assert_eq!(
            policy.signers["new box"].identity.1,
            Setting::Text("new-box ssh-ed25519 KEY".into())
        );
    }

    /// A signer whose keys are in a file of the repository gets its line
    /// there, and a pool's signer is no computer's.
    #[test]
    fn a_file_of_keys_and_a_pools_signer_are_said_as_they_are() {
        let words = untrusted(Entry::Lacks(".config/keys".into())).words();
        let line = "Add to .config/keys:\nnew-box ssh-ed25519 KEY\n";
        assert!(words.contains(line), "{words}");
        let words = untrusted(Entry::Kind("github".into())).words();
        assert!(words.contains("is a github signer"), "{words}");
        assert!(!words.contains("trust = ["), "{words}");
    }
}
