//! What a landing commit names: the signed result of each required check that
//! makes files
//! (`a-landing-commit-names-the-signed-result-of-each-check-that-makes-files@1ba0b71e8f78`).

use std::collections::{BTreeMap, BTreeSet};

use sluice_seams::{Outcome, TasksHeld};

use crate::policy::{CheckPlace, Rules};
use crate::records::{ResultKind, ResultLine};
use crate::verdict::recent;

/// The system that a trailer says where the policy names none for its check.
pub const ANY_SYSTEM: &str = "any";

/// The SHA-256 of each signed result that a commit names, by the check, under
/// its own name, and the system.
pub type Trailers = BTreeMap<(String, String), String>;

/// What a landing commit says of the signed results that it rests on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Names {
    /// These.
    Results(Trailers),
    /// There is nothing to name.
    None,
    /// The last commit of its landing names them.
    LaterEntry,
}

/// A required check that makes files, under its own name, on a system that the
/// gate asks it on.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Asked {
    pub task: String,
    /// None where the gate asks it on no named system.
    pub system: Option<String>,
    /// The required check that holds it, as the policy names it.
    pub by: String,
}

impl Asked {
    /// Where its result may be signed: the places of the required check that
    /// holds it, whatever the others of the gate say.
    pub fn places(&self, rules: &Rules) -> Option<BTreeSet<CheckPlace>> {
        rules.places_of_task(&self.task, std::slice::from_ref(&self.by))
    }

    /// Whether `system` is one that it is asked on.
    fn is_on(&self, system: Option<&str>) -> bool {
        self.system.is_none() || self.system.as_deref() == system
    }
}

/// The pass `by` of a run by `--again`, of the check, system and key of the
/// signed result `of`, a copied one.
#[derive(Clone, Debug)]
pub struct Repair {
    pub of: String,
    pub by: ResultLine,
}

/// What one landing commit is decided by.
#[derive(Clone, Copy, Debug)]
pub struct LandingOf<'l> {
    /// It lands on the verdict of a later entry of the same landing.
    pub later: bool,
    /// The branch pushes its runs' files.
    pub pushes: bool,
    pub asked: &'l [Asked],
    /// The passes that count for its own combination, each with the system
    /// that it is read on.
    pub counted: &'l [ResultLine],
    /// What the branch's revision names, which the push moves the branch from.
    pub before: &'l Trailers,
    /// The checks that this host read, from the change between that revision
    /// and the combination, that the combination cannot change. A trailer is
    /// copied for no other.
    pub unchanged: &'l BTreeSet<String>,
    /// What the last commit before it in the same push names; none where it
    /// is the first that names results.
    pub earlier: &'l Trailers,
    pub repairs: &'l [Repair],
    pub now: &'l str,
}

/// The checks that a landing can name no signed result of: nothing lands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lacks(pub Vec<Asked>);

/// What the landing commit of `land` names. Every host that reads the same
/// records gives the same.
pub fn names(land: &LandingOf) -> Result<Names, Lacks> {
    if land.later {
        return Ok(Names::LaterEntry);
    }
    if !land.pushes || land.asked.is_empty() {
        return Ok(Names::None);
    }
    let (mut named, mut lacks) = (Trailers::new(), Vec::new());
    for asked in land.asked {
        match named_for(land, asked) {
            Some((system, hash)) => {
                named.insert((asked.task.clone(), system), hash);
            }
            None => lacks.push(asked.clone()),
        }
    }
    match lacks.is_empty() {
        true => Ok(Names::Results(named)),
        false => Err(Lacks(lacks)),
    }
}

/// The signed result of `asked`, with its system: the last signed of those
/// that count, an equal time decided by the greater hash; else, for a check
/// that this host read as unchanged, the one that the branch's revision names,
/// or the newest that `--again` made of the same. None where that reading was
/// not made, or where an earlier commit of the same push names another: that no
/// result counts never says by itself that the work cannot change the check.
fn named_for(land: &LandingOf, asked: &Asked) -> Option<(String, String)> {
    let last = |of: &mut dyn Iterator<Item = &ResultLine>| -> Option<(Option<String>, String)> {
        let of = of.filter(|r| r.task == asked.task && asked.is_on(r.system.as_deref()));
        let of = of.filter_map(|r| Some((r, r.made.as_ref()?)));
        let of = of.filter(|(_, made)| made.pushed && !made.signed.is_empty());
        let at = |r: &ResultLine| chrono::DateTime::parse_from_rfc3339(&r.at).ok();
        let last = of.max_by_key(|(r, made)| (at(r), made.signed.clone()));
        last.map(|(r, made)| (r.system.clone(), made.signed.clone()))
    };
    let system = |found: Option<String>| {
        let system = asked.system.clone().or(found);
        system.unwrap_or_else(|| ANY_SYSTEM.into())
    };
    if let Some((on, hash)) = last(&mut land.counted.iter()) {
        return Some((system(on), hash));
    }
    if !land.unchanged.contains(&asked.task) {
        return None;
    }
    let ((_, on), copied) = copied(land.before, asked)?;
    let repairs = land.repairs.iter().filter(|r| r.of == *copied);
    let repairs = repairs.map(|r| &r.by).filter(|r| {
        r.again
            && r.kind == ResultKind::Ran
            && r.outcome == Outcome::Pass
            && recent(&r.at, land.now)
    });
    let hash = last(&mut { repairs }).map_or_else(|| copied.clone(), |(_, hash)| hash);
    let earlier = self::copied(land.earlier, asked);
    let another = earlier.is_some_and(|(_, named)| *named != hash);
    (!another).then(|| (on.clone(), hash))
}

/// The trailer of `before` for `asked`.
pub fn copied<'t>(
    before: &'t Trailers,
    asked: &Asked,
) -> Option<(&'t (String, String), &'t String)> {
    let mut of = before.iter();
    of.find(|((task, on), _)| *task == asked.task && asked.is_on(Some(on)))
}

/// Those of `checks` that `before` has no trailer for, each of which runs for
/// every combination on that revision, whether or not it changes them.
pub fn missing(before: &Trailers, checks: &[Asked]) -> Vec<Asked> {
    let lacks = |asked: &&Asked| copied(before, asked).is_none();
    checks.iter().filter(lacks).cloned().collect()
}

/// The required checks of `rules` that make files, by their own names, on each
/// system that the gate asks them on, where `held` gives the tasks of each.
/// None on a branch that does not push its runs' files.
pub fn asked(rules: &Rules, held: &BTreeMap<String, TasksHeld>) -> Vec<Asked> {
    asked_of(&rules.require, rules, held)
}

/// What [`asked`] gives for `checks` alone, some of the required ones: a task
/// that a check outside of them holds too is asked for by one of these.
pub fn asked_of(
    checks: &[String],
    rules: &Rules,
    held: &BTreeMap<String, TasksHeld>,
) -> Vec<Asked> {
    let mut found: BTreeMap<(String, Option<String>), String> = BTreeMap::new();
    for check in checks.iter().filter(|_| rules.pushes) {
        let making = held.get(check).map(|h| &h.makes_files[..]);
        for task in making.unwrap_or_default() {
            let systems = rules.systems_of(check);
            let mut on: BTreeSet<Option<String>> = systems.iter().cloned().map(Some).collect();
            if on.is_empty() {
                on.insert(None);
            }
            for system in on {
                let by = found.entry((task.clone(), system));
                let by = by.or_insert_with(|| check.clone());
                // Its own places hold where the gate names it too.
                if check == task {
                    by.clone_from(check);
                }
            }
        }
    }
    // One that is asked for on a named system is on some system too.
    let named: BTreeSet<String> = found
        .keys()
        .filter(|(_, system)| system.is_some())
        .map(|(task, _)| task.clone())
        .collect();
    let of = found.into_iter();
    let of = of.filter(|((task, system), _)| system.is_some() || !named.contains(task));
    of.map(|((task, system), by)| Asked { task, system, by })
        .collect()
}

#[cfg(test)]
mod tests;
