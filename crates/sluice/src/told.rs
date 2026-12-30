//! What a command could not do, said so its reader can act on it. With
//! `--json`, one `{"error": ...}` document goes to stdout in place of the
//! one the command would have printed, so a reader that asked for JSON
//! always gets JSON; without it, the text is what it always was.

use std::io::Write;

use anyhow::Result;

/// Why a command did not do what it was asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// It was asked something sluice will not do: a refusal (exit 2).
    Refused,
    /// What it was asked about does not exist (exit 1).
    NotFound,
    /// sluice itself failed (exit 3).
    Internal,
    /// A push that sluice made got no answer (exit 3): whether the remote
    /// holds what it set is not known, and nobody refused it.
    Unanswered,
    /// A submission of a claimed worktree or branch that did not come from
    /// its submitter: nothing was submitted, and no command of the reader's
    /// moves it on (`a-worktree-names-its-one-submitter`).
    Claimed,
}

impl Kind {
    fn word(self) -> &'static str {
        match self {
            Kind::Refused => "refused",
            Kind::NotFound => "not_found",
            Kind::Internal => "internal",
            Kind::Unanswered => "unanswered",
            Kind::Claimed => "claimed",
        }
    }
}

/// The error document: `{"error":{"kind","message","next"}}`, where
/// `next` holds the commands that would move the reader on.
pub fn document(kind: Kind, text: &str, next: &[String]) -> serde_json::Value {
    let message = text.strip_prefix("refused: ").unwrap_or(text);
    serde_json::json!({
        "error": { "kind": kind.word(), "message": message, "next": next }
    })
}

/// The error document of `e`, which ended a command with exit 3. A push that
/// got no answer is of kind `unanswered`, with the `ref` and the `head` that
/// the remote may hold; anything else is sluice failing itself.
pub fn failure(e: &anyhow::Error) -> serde_json::Value {
    let text = format!("{e:#}");
    let Some(push) = sluice_seams::push_unanswered(e) else {
        return document(Kind::Internal, &text, &[]);
    };
    let mut doc = document(Kind::Unanswered, &text, &[]);
    doc["error"]["ref"] = push.name.as_str().into();
    doc["error"]["head"] = push.head.as_str().into();
    doc
}

/// Say `text`, or with `json` its document, on `out`.
pub fn tell(
    out: &mut dyn Write,
    json: bool,
    kind: Kind,
    text: &str,
    next: &[String],
) -> Result<()> {
    if json {
        writeln!(out, "{}", crate::json::line(&document(kind, text, next)))?;
    } else {
        writeln!(out, "{text}")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_loses_its_prefix_and_keeps_its_next_steps() {
        let d = document(
            Kind::Refused,
            "refused: no branch nosuch",
            &["sluice overview".to_string()],
        );
        assert_eq!(
            d,
            serde_json::json!({"error": {
                "kind": "refused",
                "message": "no branch nosuch",
                "next": ["sluice overview"],
            }})
        );
    }

    /// A claimed worktree's refusal is of kind `claimed`, and names no next
    /// step: only the submitter submits.
    #[test]
    fn a_claimed_refusal_has_no_next_step() {
        let d = document(
            Kind::Claimed,
            "refused: only the submitter at /s.sock submits change/x, from /w; nothing was submitted",
            &[],
        );
        assert_eq!(d["error"]["kind"], "claimed");
        assert_eq!(d["error"]["next"], serde_json::json!([]));
        assert_eq!(
            d["error"]["message"],
            "only the submitter at /s.sock submits change/x, from /w; nothing was submitted"
        );
    }

    /// A push that got no answer is of its own kind, with the ref and the
    /// head that the remote may hold, whatever was said around it; a push
    /// that the remote refused is `internal`, and names neither.
    #[test]
    fn a_push_with_no_answer_is_told_apart_from_a_refused_one() {
        let name = "refs/sluice/heads/c0ffee";
        let said = format!("pushing {name} to origin failed: the push went unanswered");
        let unanswered = sluice_seams::PushUnanswered {
            said: said.clone(),
            remote: "origin".into(),
            name: name.into(),
            head: sluice_seams::Rev::new("c0ffee"),
        };
        let e = anyhow::Error::from(unanswered).context("submitting");
        assert_eq!(
            failure(&e),
            serde_json::json!({"error": {
                "kind": "unanswered",
                "message": format!(
                    "submitting: {said}; origin may hold {name} at c0ffee all the same"
                ),
                "next": [],
                "ref": name,
                "head": "c0ffee",
            }})
        );
        let refused = format!("pushing {name} to origin failed: declined");
        assert_eq!(
            failure(&anyhow::anyhow!("{refused}")),
            serde_json::json!({"error": {
                "kind": "internal", "message": refused, "next": [],
            }})
        );
    }

    #[test]
    fn without_json_the_text_is_unchanged() {
        let mut out = Vec::new();
        tell(&mut out, false, Kind::NotFound, "no submission 9", &[]).unwrap();
        assert_eq!(String::from_utf8(out).unwrap(), "no submission 9\n");
    }
}
