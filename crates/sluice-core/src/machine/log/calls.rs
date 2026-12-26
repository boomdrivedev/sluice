//! A call to the outside, as its event names it: what it acts on, the run that
//! a workflow does, and where a ref goes.

use sluice_seams::ActKind;

/// What a call acts on, in the fields of its event.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Call {
    /// The one thing that it acts on.
    pub target: String,
    /// The run that the workflow does.
    pub run: Option<String>,
    /// Where the ref was.
    pub from: Option<String>,
    /// Where the ref goes.
    pub to: Option<String>,
    /// The ref that the branch is moved aside to.
    pub aside: Option<String>,
}

impl Call {
    /// The call of the kind `kind` that `target` tells. `run_id` gives the id
    /// of the run that is named so.
    pub fn of(kind: ActKind, target: &str, run_id: impl Fn(&str) -> Option<String>) -> Self {
        let whole = || Call {
            target: target.into(),
            ..Call::default()
        };
        let Some((on, rest)) = target.split_once(' ') else {
            return whole();
        };
        let target = on.to_string();
        match kind {
            ActKind::PushRef => match rest.split_once(' ') {
                Some((aside, at)) => Call {
                    target,
                    from: Some(at.into()),
                    to: Some(at.into()),
                    aside: Some(aside.into()),
                    run: None,
                },
                None => match rest.split_once("..") {
                    Some((from, to)) => Call {
                        target,
                        from: Some(from.into()),
                        to: Some(to.into()),
                        ..Call::default()
                    },
                    None => whole(),
                },
            },
            ActKind::Dispatch => Call {
                target,
                run: run_id(rest),
                ..Call::default()
            },
            _ => whole(),
        }
    }

    /// What tells this call, with the name of its run.
    pub fn told(&self, run_name: impl Fn(&str) -> Option<String>) -> String {
        let on = &self.target;
        let rest = match (&self.run, &self.aside, &self.from, &self.to) {
            (Some(run), ..) => run_name(run),
            (_, Some(aside), Some(at), _) => Some(format!("{aside} {at}")),
            (_, None, Some(from), Some(to)) => Some(format!("{from}..{to}")),
            _ => None,
        };
        match rest {
            Some(rest) => format!("{on} {rest}"),
            None => on.clone(),
        }
    }
}
