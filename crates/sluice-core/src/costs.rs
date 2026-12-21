//! A run's cost: the cores and memory it counts against a host's
//! allocation (`a-hosts-room-is-the-gates-allocation-less-the-costs-it-holds@ac139e14d944`).
//!
//! The policy's `[costs]` declare what a check costs; a run declares the
//! largest cores and the largest memory of its checks, and whether a check
//! of it declares none ([`declared`]). The host that holds the run
//! resolves that on its own allocation ([`resolve`]): a check with no
//! declared cost takes the host's even share, the allocation's cores
//! divided by its `[runs] max`, and a cost larger than the allocation is
//! cut to it, so the run starts once it can run alone. One function
//! resolves every cost, so the host's room and the lead's read of another
//! host's sign of life agree
//! (`each-run-gets-the-cores-of-its-cost@8dc90c05b3bb`).

use std::collections::BTreeMap;

pub use sluice_seams::{Cost, DeclaredCost, HostRoom};

use crate::policy::names;

/// The keys of `costs` that name `check` as a run holds it, each with its
/// cost: the same task or tag, or a pattern that matches the task. A key
/// names no task the run reaches only through a tag.
pub fn keys_naming<'a>(costs: &'a BTreeMap<String, Cost>, check: &str) -> Vec<(&'a str, Cost)> {
    costs
        .iter()
        .filter(|(key, _)| names(key, check))
        .map(|(key, cost)| (key.as_str(), *cost))
        .collect()
}

/// The cost `costs` declare for `check`: the largest cores and the largest
/// memory of the keys that name it; none where no key does.
pub fn of_check(costs: &BTreeMap<String, Cost>, check: &str) -> Option<Cost> {
    keys_naming(costs, check)
        .into_iter()
        .map(|(_, cost)| cost)
        .reduce(|a, b| Cost {
            cores: a.cores.max(b.cores),
            memory: a.memory.max(b.memory),
        })
}

/// A run's declared part, from the policy's `costs` and the run's
/// `checks` as the run holds them: the largest cores and memory its checks
/// declare, and whether a check of it, or a run of none, declares none.
pub fn declared<'a>(
    costs: &BTreeMap<String, Cost>,
    checks: impl IntoIterator<Item = &'a str>,
) -> DeclaredCost {
    let mut run = DeclaredCost {
        cores: 0,
        memory: 0,
        undeclared: false,
    };
    let mut any = false;
    for check in checks {
        any = true;
        match of_check(costs, check) {
            None => run.undeclared = true,
            Some(cost) => {
                run.cores = run.cores.max(cost.cores);
                run.memory = run.memory.max(cost.memory);
            }
        }
    }
    if !any {
        run.undeclared = true;
    }
    run
}

/// The even share on an allocation of `cores` with `[runs] max` of `max`:
/// the cores a check with no declared cost takes, never less than one.
pub fn even_share(cores: usize, max: usize) -> usize {
    (cores / max.max(1)).max(1)
}

/// The cost `declared` takes on a host whose allocation is `allocation`
/// and whose even share is `share`: the largest of its declared cores and,
/// where a check of it declares none, the even share; its declared memory;
/// each cut to the allocation, and never less than one core.
pub fn resolve(declared: &DeclaredCost, allocation: &Cost, share: usize) -> Cost {
    let even = if declared.undeclared { share } else { 0 };
    Cost {
        cores: declared.cores.max(even).max(1).min(allocation.cores.max(1)),
        memory: declared.memory.min(allocation.memory),
    }
}

/// The cost `declared` takes on the host whose room is `room`, where it
/// fits what that room leaves free; `None` where it does not.
pub fn fits(room: &HostRoom, declared: &DeclaredCost) -> Option<Cost> {
    let cost = resolve(declared, &room.allocation, room.share);
    cost.fits(&room.free()).then_some(cost)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GIB: u64 = 1 << 30;

    /// The costs of a policy that gives `text` as its `[costs]`.
    fn costs(text: &str) -> BTreeMap<String, Cost> {
        crate::policy::Policy::parse(&format!("[branches.main]\n\n[costs]\n{text}"))
            .unwrap()
            .costs
    }

    /// A check takes the largest cost whose key names it, a pattern among
    /// them, and no cost from a key that names a task under its tag; a run
    /// costs the largest cores and memory of its checks, and the even share
    /// where a check of it declares none.
    #[test]
    fn a_run_costs_the_largest_of_its_checks() {
        let twelve = Cost {
            cores: 12,
            memory: 48 * GIB,
        };
        let share = even_share(12, 3);
        let policy = costs(
            "\"#check-static\" = { cores = 1 }\n\
             \"cli:dist-*\" = { cores = 8, memory = \"12G\" }\n\
             \"root:licenses\" = { cores = 2 }\n",
        );
        // A pattern names a task of the gate.
        assert_eq!(
            of_check(&policy, "cli:dist-aarch64-linux"),
            Some(Cost {
                cores: 8,
                memory: 12 * GIB
            })
        );
        // Static checks and a release build.
        let run = declared(&policy, ["#check-static", "cli:dist-aarch64-linux"]);
        assert_eq!(
            run,
            DeclaredCost {
                cores: 8,
                memory: 12 * GIB,
                undeclared: false
            }
        );
        assert_eq!(
            resolve(&run, &twelve, share),
            Cost {
                cores: 8,
                memory: 12 * GIB
            }
        );
        // A check with no cost: the even share, and no memory.
        let run = declared(&policy, ["#check-static", "cli:build"]);
        assert!(run.undeclared);
        assert_eq!(
            resolve(&run, &twelve, share),
            Cost {
                cores: 4,
                memory: 0
            }
        );
        // A task under a tag: the tag takes no declared cost from it.
        let under = costs("\"root:licenses\" = { cores = 2 }\n");
        assert_eq!(of_check(&under, "#check-static"), None);
        assert_eq!(
            declared(&under, ["#check-static"]),
            DeclaredCost::EVEN_SHARE
        );
        // Several keys name one check: the largest cores and memory of theirs.
        let several = costs(
            "\"cli:*\" = { cores = 2, memory = \"8G\" }\n\
             \"cli:dist-*\" = { cores = 8, memory = \"4G\" }\n",
        );
        assert_eq!(
            of_check(&several, "cli:dist-x"),
            Some(Cost {
                cores: 8,
                memory: 8 * GIB
            })
        );
        assert_eq!(keys_naming(&several, "cli:dist-x").len(), 2);
        // A run of no checks takes the even share.
        assert_eq!(declared(&policy, []), DeclaredCost::EVEN_SHARE);
    }

    /// A check with no declared cost takes the even share and no memory;
    /// a declared cost is its own; a cost above the allocation is cut to
    /// it, in cores and in memory alike.
    #[test]
    fn a_cost_resolves_on_the_hosts_allocation() {
        let twelve = Cost {
            cores: 12,
            memory: 48 * GIB,
        };
        let share = even_share(12, 3);
        assert_eq!(share, 4);
        assert_eq!(even_share(16, 32), 1);
        assert_eq!(even_share(18, 3), 6);
        // A check with no cost: the even share, no memory.
        assert_eq!(
            resolve(&DeclaredCost::EVEN_SHARE, &twelve, share),
            Cost {
                cores: 4,
                memory: 0
            }
        );
        // Static checks at one core.
        let one = DeclaredCost {
            cores: 1,
            memory: 0,
            undeclared: false,
        };
        assert_eq!(resolve(&one, &twelve, share).cores, 1);
        // One core declared and a check with none: the even share.
        let mixed = DeclaredCost {
            undeclared: true,
            ..one
        };
        assert_eq!(resolve(&mixed, &twelve, share).cores, 4);
        // A release build.
        let release = DeclaredCost {
            cores: 8,
            memory: 12 * GIB,
            undeclared: false,
        };
        assert_eq!(
            resolve(&release, &twelve, share),
            Cost {
                cores: 8,
                memory: 12 * GIB
            }
        );
        // A release build on a small host takes the whole allocation.
        let small = Cost {
            cores: 8,
            memory: 16 * GIB,
        };
        let big = DeclaredCost {
            cores: 12,
            memory: 12 * GIB,
            undeclared: false,
        };
        assert_eq!(
            resolve(&big, &small, even_share(8, 2)),
            Cost {
                cores: 8,
                memory: 12 * GIB
            }
        );
        let huge = DeclaredCost {
            cores: 2,
            memory: 64 * GIB,
            undeclared: false,
        };
        assert_eq!(resolve(&huge, &small, 4).memory, 16 * GIB);
    }
}
