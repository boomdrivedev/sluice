//! A repository's list of quarantined tests, kept in sluice's store of the
//! drive whose `host.toml` registers the repository, else of the drive
//! `local`: the rows of the store's table `quarantine` for that repository
//! alone, and the version 6 events that `sluice host` commits to it after a
//! combination's verdict, all in one commit
//! (`a-flaky-test-is-quarantined-by-the-gate-and-keeps-running@5fbb3f7f0039`).
//! Until the cloud's pin marks version 6 spoken, weir refuses each such
//! commit, which fails the add naming the store.

use std::sync::Arc;

use anyhow::{anyhow, Context, Result};
use serde_json::Value;
use sluice_seams::{Quarantine, QuarantineEvent, QuarantineRow, QuarantineState, TestResult};

use crate::drive::{Drive, Stores};
use crate::events::v6;
use crate::written::Event;

/// The list of one repository in the stores `stores` keeps.
pub struct StoreQuarantine {
    stores: Arc<Stores>,
    repository: String,
    default_branch: Option<String>,
}

impl StoreQuarantine {
    /// The list of `repository`, as sluice names it, whose default branch,
    /// its HEAD, is `default_branch`.
    pub fn new(
        stores: Arc<Stores>,
        repository: &str,
        default_branch: Option<String>,
    ) -> StoreQuarantine {
        StoreQuarantine {
            stores,
            repository: repository.to_owned(),
            default_branch,
        }
    }

    /// The drive whose store keeps the list: the one whose `host.toml`
    /// registers the repository, by [`crate::drive::Accounts::holding`],
    /// else `local`, as for a host that is not attached.
    fn store_drive(&self) -> Result<Drive> {
        let Some(accounts) = self.stores.accounts() else {
            return Ok(Drive::local());
        };
        let (holding, _) = accounts.holding(&self.repository)?;
        Ok(match holding {
            Some(h) if h.registers => Drive::named(&h.drive),
            _ => Drive::local(),
        })
    }

    /// `event` as the store's event of version 6, of this repository.
    fn written(&self, event: &QuarantineEvent) -> Event {
        let repository = v6::Repository(self.repository.clone());
        match event {
            QuarantineEvent::Flaky {
                task,
                test,
                branch,
                combination,
                found_at,
            } => Event::TestFlaky(v6::TestFlaky {
                repository,
                task: v6::Task(task.clone()),
                test: v6::Test(test.clone()),
                branch: v6::Branch(branch.clone()),
                combination: v6::Combination(combination.clone()),
                found_at: v6::Time(found_at.clone()),
            }),
            QuarantineEvent::Quarantined {
                task,
                test,
                approvers,
                quarantined_at,
            } => Event::TestQuarantined(v6::TestQuarantined {
                repository,
                task: v6::Task(task.clone()),
                test: v6::Test(test.clone()),
                approvers: approvers.iter().cloned().map(v6::Member).collect(),
                quarantined_at: v6::Time(quarantined_at.clone()),
            }),
            QuarantineEvent::Ran {
                task,
                test,
                branch,
                combination,
                result,
                toward_release,
                ran_at,
            } => Event::QuarantinedTestRan(v6::QuarantinedTestRan {
                repository,
                task: v6::Task(task.clone()),
                test: v6::Test(test.clone()),
                branch: v6::Branch(branch.clone()),
                combination: v6::Combination(combination.clone()),
                result: match result {
                    TestResult::Passed => v6::QuarantinedTestRanResult::Passed,
                    TestResult::Failed => v6::QuarantinedTestRanResult::Failed,
                    TestResult::Flaky => v6::QuarantinedTestRanResult::Flaky,
                    TestResult::Absent => v6::QuarantinedTestRanResult::Absent,
                },
                toward_release: *toward_release,
                ran_at: v6::Time(ran_at.clone()),
            }),
            QuarantineEvent::Released {
                task,
                test,
                passes,
                released_at,
            } => Event::TestReleased(v6::TestReleased {
                repository,
                task: v6::Task(task.clone()),
                test: v6::Test(test.clone()),
                passes: i64::try_from(*passes).unwrap_or(i64::MAX),
                released_at: v6::Time(released_at.clone()),
            }),
        }
    }
}

/// A row of the store's table `quarantine`.
fn row(row: &serde_json::Map<String, Value>) -> Result<QuarantineRow> {
    let text = |column: &str| -> Result<String> {
        row.get(column)
            .and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or_else(|| anyhow!("a row of quarantine holds no {column}"))
    };
    let maybe = |column: &str| row.get(column).and_then(Value::as_str).map(str::to_owned);
    let state = match text("state")?.as_str() {
        "flaky" => QuarantineState::Flaky,
        "quarantined" => QuarantineState::Quarantined,
        "released" => QuarantineState::Released,
        other => {
            return Err(anyhow!(
                "a row of quarantine is in no state sluice keeps: {other}"
            ))
        }
    };
    // The column holds the approvers as JSON's text, or nothing.
    let approvers = match maybe("approvers") {
        Some(json) => serde_json::from_str(&json).context("a row of quarantine's approvers")?,
        None => Vec::new(),
    };
    Ok(QuarantineRow {
        task: text("task")?,
        test: text("test")?,
        state,
        branch: text("branch")?,
        combination: text("combination")?,
        found_at: text("found_at")?,
        quarantined_at: maybe("quarantined_at"),
        approvers,
        passes: row.get("passes").and_then(Value::as_u64).unwrap_or(0),
        released_at: maybe("released_at"),
    })
}

impl Quarantine for StoreQuarantine {
    fn repository(&self) -> String {
        self.repository.clone()
    }

    fn drive(&self) -> Result<String> {
        Ok(self.store_drive()?.id().to_owned())
    }

    fn default_branch(&self) -> Option<String> {
        self.default_branch.clone()
    }

    /// The rows of this repository alone, the store opened where it is not;
    /// none where its folder holds no store yet, which a read opens no store
    /// for.
    fn list(&self) -> Result<Vec<QuarantineRow>> {
        let drive = self.store_drive()?;
        if !self.stores.folder(&drive).exists() {
            return Ok(Vec::new());
        }
        let sql = format!(
            "select * from quarantine where repository = '{}' order by task, test",
            self.repository.replace('\'', "''")
        );
        self.stores
            .rows(&drive, &sql)
            .and_then(|rows| rows.iter().map(row).collect())
            .with_context(|| format!("{} could not be read", drive.store()))
    }

    /// The events committed in one commit, all or none, the store opened at
    /// its first.
    fn add(&self, events: &[QuarantineEvent]) -> Result<()> {
        let drive = self.store_drive()?;
        let events = events.iter().map(|e| self.written(e)).collect();
        self.stores
            .commit(&drive, events)
            .with_context(|| format!("{} could not be written", drive.store()))
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use weir_resident::kit::{self, Kit, Setup};

    use super::*;
    use crate::drive::tests::{attach, MemoryKeys};
    use crate::drive::{host_calls, Accounts, SPOKEN_WITH_6};

    const TEST: &str = "app::cli::a_refund_is_refused";
    const COMBINATION: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";

    fn flaky(test: &str) -> QuarantineEvent {
        QuarantineEvent::Flaky {
            task: "app:test".into(),
            test: test.into(),
            branch: "bolt/x".into(),
            combination: COMBINATION.into(),
            found_at: "2026-12-14T10:00:00Z".into(),
        }
    }

    /// The kit's state folders for a host and its accounts, made.
    fn folders(kit: &Kit) -> (PathBuf, PathBuf) {
        let (host, accounts) = (kit.state().join("host"), kit.state().join("accounts"));
        std::fs::create_dir_all(&host).unwrap();
        std::fs::create_dir_all(&accounts).unwrap();
        (host, accounts)
    }

    /// The stores of `host`, attached through `accounts`, speaking 1 to 6.
    fn attached(kit: &Kit, host: &std::path::Path, accounts: &std::path::Path) -> Arc<Stores> {
        Arc::new(
            Stores::new(host, kit.tasks(), SPOKEN_WITH_6).attached(Accounts {
                folder: accounts.to_path_buf(),
                keys: Arc::new(MemoryKeys::default()),
                words: host_calls(),
            }),
        )
    }

    /// A repository that no `host.toml` registers keeps its list in the
    /// store of the drive `local`, whose events and rows hold it.
    #[test]
    fn a_repository_no_drive_registers_keeps_its_list_in_the_local_store() {
        kit::run(Setup::default(), |kit| async move {
            let (host, accounts) = folders(&kit);
            // A drive that registers another repository.
            let file = attach(&accounts, "acct-1", "http://127.0.0.1:9", &["d1"]);
            let mut toml = std::fs::read_to_string(&file).unwrap();
            toml.push_str("\n[registered_repositories]\nd1 = [\"o/other\"]\n");
            std::fs::write(&file, toml).unwrap();
            let stores = attached(&kit, &host, &accounts);
            let list = StoreQuarantine::new(stores.clone(), "acme/shop", Some("main".into()));
            let s = stores.clone();
            let (drive, rows, events) = kit
                .tasks()
                .core(move || {
                    list.add(&[flaky(TEST)])?;
                    let events = s.events(&Drive::local())?;
                    Ok::<_, anyhow::Error>((list.drive()?, list.list()?, events))
                })
                .await
                .unwrap();
            assert_eq!(drive, "local");
            assert_eq!(rows.len(), 1);
            assert_eq!(
                (rows[0].test.as_str(), rows[0].state),
                (TEST, QuarantineState::Flaky)
            );
            assert_eq!(events.len(), 1);
            assert_eq!(events[0].0, "v6.TestFlaky");
            assert_eq!(events[0].1["repository"], "acme/shop");
            stores.shut().await;
        });
    }

    /// A repository a drive's `host.toml` registers keeps its list in that
    /// drive's store, and the store of `local` holds none of it.
    #[test]
    fn a_registered_repository_keeps_its_list_in_its_drives_store() {
        kit::run(Setup::default(), |kit| async move {
            let (host, accounts) = folders(&kit);
            let file = attach(&accounts, "acct-1", "http://127.0.0.1:9", &["d1"]);
            let mut toml = std::fs::read_to_string(&file).unwrap();
            toml.push_str("\n[registered_repositories]\nd1 = [\"acme/shop\"]\n");
            std::fs::write(&file, toml).unwrap();
            let stores = attached(&kit, &host, &accounts);
            let list = StoreQuarantine::new(stores.clone(), "acme/shop", Some("main".into()));
            let s = stores.clone();
            let (drive, rows, local) = kit
                .tasks()
                .core(move || {
                    list.add(&[flaky(TEST)])?;
                    let local = s.folder(&Drive::local()).exists();
                    Ok::<_, anyhow::Error>((list.drive()?, list.list()?, local))
                })
                .await
                .unwrap();
            assert_eq!(drive, "d1");
            assert_eq!(rows.len(), 1);
            assert!(!local, "the store of local was opened");
            assert!(stores.folder(&Drive::named("d1")).is_dir());
            stores.shut().await;
        });
    }

    /// The list is the repository's rows alone, though the store holds
    /// another repository's; its events of one add are one commit.
    #[test]
    fn the_list_is_the_repositorys_rows_alone() {
        kit::run(Setup::default(), |kit| async move {
            let (host, _) = folders(&kit);
            let stores = Arc::new(Stores::new(&host, kit.tasks(), SPOKEN_WITH_6));
            let shop = StoreQuarantine::new(stores.clone(), "acme/shop", None);
            let other = StoreQuarantine::new(stores.clone(), "acme/other", None);
            let rows = kit
                .tasks()
                .core(move || {
                    let none = shop.list()?;
                    shop.add(&[
                        flaky(TEST),
                        flaky("app::cli::totals_add_up"),
                        QuarantineEvent::Quarantined {
                            task: "app:test".into(),
                            test: TEST.into(),
                            approvers: vec!["member-7f3a".into()],
                            quarantined_at: "2026-12-14T10:01:00Z".into(),
                        },
                    ])?;
                    other.add(&[flaky("api::it_runs")])?;
                    Ok::<_, anyhow::Error>((none, shop.list()?, other.list()?))
                })
                .await
                .unwrap();
            assert!(rows.0.is_empty());
            let shop: Vec<(&str, QuarantineState, &[String])> = rows
                .1
                .iter()
                .map(|r| (r.test.as_str(), r.state, r.approvers.as_slice()))
                .collect();
            assert_eq!(
                shop,
                [
                    (
                        TEST,
                        QuarantineState::Quarantined,
                        &["member-7f3a".to_string()][..]
                    ),
                    ("app::cli::totals_add_up", QuarantineState::Flaky, &[][..]),
                ]
            );
            assert_eq!(rows.2.len(), 1);
            assert_eq!(rows.2[0].test, "api::it_runs");
            stores.shut().await;
        });
    }

    /// A list whose store cannot be opened fails each read naming the
    /// store, and each add too.
    #[test]
    fn a_list_in_a_store_that_is_not_open_says_why() {
        kit::run(Setup::default(), |kit| async move {
            let (host, _) = folders(&kit);
            let stores = Arc::new(Stores::new(&host, kit.tasks(), SPOKEN_WITH_6));
            // The store's folder is a file, so no store opens there.
            let folder = stores.folder(&Drive::local());
            std::fs::create_dir_all(folder.parent().unwrap()).unwrap();
            std::fs::write(&folder, "no store").unwrap();
            let list = StoreQuarantine::new(stores.clone(), "acme/shop", None);
            let (read, added) = kit
                .tasks()
                .core(move || {
                    let read = format!("{:#}", list.list().unwrap_err());
                    let added = format!("{:#}", list.add(&[flaky(TEST)]).unwrap_err());
                    Ok::<_, anyhow::Error>((read, added))
                })
                .await
                .unwrap();
            assert!(read.starts_with("sluice_local could not be read"), "{read}");
            assert!(
                added.starts_with("sluice_local could not be written"),
                "{added}"
            );
            stores.shut().await;
        });
    }
}
