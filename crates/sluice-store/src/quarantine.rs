//! A repository's list of quarantined tests, kept in sluice's store of the
//! drive whose `host.toml` registers the repository, else of the drive
//! `local`: the rows of the store's table `quarantine` for that repository
//! alone, and the events that `sluice host` commits to it after a
//! combination's verdict, all in one commit
//! (`a-flaky-test-is-quarantined-by-the-gate-and-keeps-running@5fbb3f7f0039`).
//! Each is an event of the repository's default branch, whose lead decides on
//! the list.

use std::sync::Arc;

use anyhow::{anyhow, Context, Result};
use serde_json::Value;
use sluice_core::line::Line;
use sluice_core::machine::{new_id, BranchKey};
use sluice_core::told;
use sluice_seams::{Quarantine, QuarantineEvent, QuarantineRow, QuarantineState, Snapshot};

use crate::drive::{Drive, Stores};
use crate::read::live_files;
use sluice_events::{v8, Event};

/// Who asks for the quarantine of a test that a computer found flaky by
/// itself.
const ITSELF: &str = "sluice";

/// Whether a branch has a remote, or why that cannot be read.
type HasRemote = Box<dyn Fn(&str) -> Result<bool> + Send + Sync>;

/// The list of one repository in the stores `stores` keeps.
pub struct StoreQuarantine {
    stores: Arc<Stores>,
    has_remote: HasRemote,
    repository: String,
    host: String,
    default_branch: Option<String>,
}

impl StoreQuarantine {
    /// The list of `repository`, as sluice names it, whose default branch,
    /// its HEAD, is `default_branch`, as the computer `host` writes it.
    /// `has_remote` says whether a branch has a remote.
    pub fn new(
        stores: Arc<Stores>,
        has_remote: impl Fn(&str) -> Result<bool> + Send + Sync + 'static,
        repository: &str,
        host: &str,
        default_branch: Option<String>,
    ) -> StoreQuarantine {
        StoreQuarantine {
            stores,
            has_remote: Box::new(has_remote),
            repository: repository.to_owned(),
            host: host.to_owned(),
            default_branch,
        }
    }

    /// The drive whose store keeps the list, and the repository's name there
    /// ([`Stores::drive_of`]).
    fn held(&self) -> Result<(Drive, String)> {
        self.stores.drive_of(&self.repository)
    }

    /// The default branch in `drive`'s store, which has the repository as
    /// `repository`; `None` where the repository has no default branch.
    fn default_in(&self, drive: &Drive, repository: &str) -> Result<Option<BranchKey>> {
        let Some(branch) = &self.default_branch else {
            return Ok(None);
        };
        let owner = match (self.has_remote)(branch)? {
            true => None,
            false => Some(self.stores.open(drive)?.client_id().into()),
        };
        Ok(Some(BranchKey {
            repository: repository.into(),
            owner,
            branch: branch.clone(),
        }))
    }

    /// The term that this host leads `branch` in; `None` where it does not
    /// lead it.
    fn term(&self, drive: &Drive, branch: &BranchKey) -> Result<Option<i64>> {
        let store = self.stores.open(drive)?;
        let tables = store.tables();
        let tables = tables.ok_or_else(|| anyhow!("the store {} is shut", drive.store()))?;
        let files = live_files(&tables, branch)
            .map_err(|why| anyhow!("{} could not be read: {why}", drive.store()))?;
        let line = Line::load(&branch.branch, Snapshot { version: 0, files })?;
        let lead = line
            .doc
            .named
            .lead
            .filter(|l| l.client == store.client_id());
        Ok(lead.and_then(|lead| i64::try_from(lead.term).ok()))
    }

    /// `events` as the store's events of the default branch `on`.
    fn written(
        &self,
        drive: &Drive,
        on: &BranchKey,
        events: &[QuarantineEvent],
    ) -> Result<Vec<Event>> {
        let branch = on.branch.as_str();
        let term = self.term(drive, on)?;
        let lead = || {
            term.ok_or_else(|| {
                let host = &self.host;
                anyhow!("{host} does not lead {branch}, whose lead decides on quarantined tests")
            })
        };
        // `$name`, which `Event` holds as `$event`, with the fields that
        // every event has, and these.
        macro_rules! say {
            ($at:expr, $cause:expr, $task:expr, $test:expr, $event:ident: $name:ident { $($field:ident: $value:expr),* }) => {
                Event::$event(v8::$name {
                    event_id: new_id(&self.host, branch),
                    repository: on.repository.clone(),
                    branch: branch.into(),
                    branch_has_remote: on.owner.is_none(),
                    host: self.host.clone(),
                    cause: $cause.clone(),
                    at: $at.clone(),
                    check: told::name($task),
                    test: told::name($test),
                    $($field: $value,)*
                })
            };
        }
        let written = |event: &QuarantineEvent| -> Result<Event> {
            Ok(match event {
                QuarantineEvent::Flaky {
                    task,
                    test,
                    branch: found_on,
                    revision,
                    combination,
                    found_at,
                    cause,
                } => say!(
                    found_at,
                    cause,
                    task,
                    test,
                    FlakyTestFound: FlakyTestFound {
                        found_on_branch: found_on.clone(),
                        revision: revision.clone(),
                        combination_id: Some(combination.clone()),
                        lead_term: lead()?
                    }
                ),
                QuarantineEvent::Requested {
                    task,
                    test,
                    branch: found_on,
                    revision,
                    combination,
                    requested_at,
                    cause,
                } => say!(
                    requested_at,
                    cause,
                    task,
                    test,
                    TestQuarantineRequested: TestQuarantineRequested {
                        requested_by: ITSELF.into(),
                        found_on_branch: Some(found_on.clone()),
                        revision: Some(revision.clone()),
                        combination_id: Some(combination.clone())
                    }
                ),
                QuarantineEvent::Quarantined {
                    task,
                    test,
                    approvals,
                    quarantined_at,
                    cause,
                } => say!(
                    quarantined_at,
                    cause,
                    task,
                    test,
                    V8TestQuarantined: TestQuarantined {
                        approvals: approvals
                            .iter()
                            .map(|a| v8::TestQuarantinedApprovalsItem {
                                approved_by: a.approver.clone(),
                                approved_at: a.at.clone(),
                                approved_entry_sha256: a.artifact.clone(),
                                signature: a.signature.clone(),
                            })
                            .collect(),
                        lead_term: lead()?
                    }
                ),
                QuarantineEvent::Released {
                    task,
                    test,
                    passes,
                    released_at,
                    cause,
                } => say!(
                    released_at,
                    cause,
                    task,
                    test,
                    V8TestReleased: TestReleased {
                        passes_in_a_row: i64::try_from(*passes).unwrap_or(i64::MAX),
                        lead_term: lead()?
                    }
                ),
            })
        };
        events.iter().map(written).collect()
    }
}

/// A row of the store's table `quarantine`, whose default branch is
/// `default_branch` now.
fn row(row: &serde_json::Map<String, Value>, default_branch: &str) -> Result<QuarantineRow> {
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
        branch: maybe("branch"),
        combination: maybe("combination"),
        found_at: text("found_at")?,
        quarantined_at: maybe("quarantined_at"),
        approvers,
        passes: row.get("passes").and_then(Value::as_u64).unwrap_or(0),
        released_at: maybe("released_at"),
        moved: state == QuarantineState::Quarantined && text("default_branch")? != default_branch,
        cause: maybe("cause"),
    })
}

impl Quarantine for StoreQuarantine {
    /// As its drive registers it, which the events name it by too, so that an
    /// approval of an entry counts whichever clone asked for it.
    fn repository(&self) -> String {
        self.held()
            .map_or(self.repository.clone(), |(_, name)| name)
    }

    fn drive(&self) -> Result<String> {
        Ok(self.held()?.0.id().to_owned())
    }

    fn default_branch(&self) -> Option<String> {
        self.default_branch.clone()
    }

    fn leads(&self) -> Result<bool> {
        let (drive, repository) = self.held()?;
        match self.default_in(&drive, &repository)? {
            Some(branch) => Ok(self.term(&drive, &branch)?.is_some()),
            None => Ok(false),
        }
    }

    /// The rows of this repository alone, the store opened where it is not;
    /// none where its folder holds no store yet, which a read opens no store
    /// for.
    fn list(&self) -> Result<Vec<QuarantineRow>> {
        let (drive, repository) = self.held()?;
        if !self.stores.folder(&drive).exists() {
            return Ok(Vec::new());
        }
        let Some(on) = self.default_in(&drive, &repository)? else {
            return Ok(Vec::new());
        };
        let quoted = |text: &str| text.replace('\'', "''");
        let sql = format!(
            "select * from quarantine where repository = '{}' and owner = '{}' \
             order by task, test",
            quoted(&on.repository),
            quoted(on.owner.as_deref().unwrap_or_default())
        );
        self.stores
            .rows(&drive, &sql)
            .and_then(|rows| rows.iter().map(|r| row(r, &on.branch)).collect())
            .with_context(|| format!("{} could not be read", drive.store()))
    }

    /// The events committed in one commit, all or none, the store opened at
    /// its first.
    fn add(&self, events: &[QuarantineEvent]) -> Result<()> {
        let (drive, repository) = self.held()?;
        let written = || {
            let on = self.default_in(&drive, &repository)?.ok_or_else(|| {
                anyhow!("{repository} has no default branch, whose lead decides on its tests")
            })?;
            self.written(&drive, &on, events)
        };
        written()
            .and_then(|events| self.stores.commit(&drive, events))
            .with_context(|| format!("{} could not be written", drive.store()))
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use weir_resident::kit::Kit;

    use sluice_seams::Approval;

    use super::*;
    use crate::drive::tests::{attach, MemoryKeys};
    use crate::drive::{host_calls, Accounts, SPOKEN};

    const TEST: &str = "app::cli::a_refund_is_refused";
    const COMBINATION: &str = "c17";
    /// The event that each of these follows.
    const CAUSE: &str = "0190b1c2-006b-7c3e-9e21-4f0d6b7c8a91";
    const REVISION: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";

    /// The list of `repository`, whose default branch is `main` on a remote.
    fn list_of(stores: &Arc<Stores>, repository: &str) -> StoreQuarantine {
        let main = Some("main".into());
        StoreQuarantine::new(stores.clone(), |_| Ok(true), repository, "studio", main)
    }

    /// The store of `drive` holds that its host leads `main` of `repository`
    /// in `term`.
    fn lead(stores: &Stores, drive: &Drive, repository: &str, term: i64) -> Result<()> {
        let mut led = crate::published::file(8, "LeadAcquired")["examples"][0].clone();
        led["event_id"] = new_id("studio", "main").into();
        led["repository"] = repository.into();
        led["lead_term"] = term.into();
        stores.commit(
            drive,
            vec![Event::LeadAcquired(serde_json::from_value(led)?)],
        )
    }

    fn flaky(test: &str) -> QuarantineEvent {
        QuarantineEvent::Flaky {
            task: "app:test".into(),
            test: test.into(),
            branch: "bolt/x".into(),
            revision: REVISION.into(),
            combination: COMBINATION.into(),
            found_at: "2026-12-14T10:00:00Z".into(),
            cause: Some(CAUSE.into()),
        }
    }

    /// An approval by `approver` of the entry of `TEST`.
    fn approval(approver: &str) -> Approval {
        Approval {
            artifact: "d55f56422e921adf4736b543f5ddc6e764df36889332f378f5aaac5ad5e0ba71".into(),
            approver: approver.into(),
            at: "2026-12-14T12:28:40+01:00".into(),
            signature:
                "-----BEGIN SSH SIGNATURE-----\nU1NIU0lHAAAAAQ==\n-----END SSH SIGNATURE-----\n"
                    .into(),
        }
    }

    /// The kit's state folders for a host and its accounts, made.
    fn folders(kit: &Kit) -> (PathBuf, PathBuf) {
        let (host, accounts) = (kit.state().join("host"), kit.state().join("accounts"));
        std::fs::create_dir_all(&host).unwrap();
        std::fs::create_dir_all(&accounts).unwrap();
        (host, accounts)
    }

    /// The stores of `host`, attached through `accounts`, speaking what the
    /// host speaks.
    fn attached(kit: &Kit, host: &std::path::Path, accounts: &std::path::Path) -> Arc<Stores> {
        Arc::new(
            Stores::new(host, kit.tasks(), SPOKEN, crate::drive::tests::build()).attached(
                Accounts {
                    folder: accounts.to_path_buf(),
                    keys: Arc::new(MemoryKeys::default()),
                    words: host_calls(),
                },
            ),
        )
    }

    /// A repository that no `host.toml` registers keeps its list in the
    /// store of the drive `local`, whose events and rows hold it.
    #[test]
    fn a_repository_no_drive_registers_keeps_its_list_in_the_local_store() {
        crate::drive::tests::run(|kit| async move {
            let (host, accounts) = folders(&kit);
            // A drive that registers another repository.
            let file = attach(&accounts, "acct-1", "http://127.0.0.1:9", &["d1"]);
            let mut toml = std::fs::read_to_string(&file).unwrap();
            toml.push_str("\n[registered_repositories]\nd1 = [\"o/other\"]\n");
            std::fs::write(&file, toml).unwrap();
            let stores = attached(&kit, &host, &accounts);
            let list = list_of(&stores, "acme/shop");
            let s = stores.clone();
            let (drive, rows, events) = kit
                .tasks()
                .core(move |_| {
                    lead(&s, &Drive::local(), "acme/shop", 7)?;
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
            assert_eq!(events.len(), 2);
            let (name, found) = &events[1];
            assert_eq!(name, "v8.FlakyTestFound");
            assert_eq!(found["repository"], "acme/shop");
            assert_eq!(found["branch"], "main");
            assert_eq!(found["branch_has_remote"], true);
            assert_eq!(found["host"], "studio");
            assert_eq!(found["cause"], CAUSE);
            assert_eq!(found["found_on_branch"], "bolt/x");
            assert_eq!(found["revision"], REVISION);
            assert_eq!(found["combination_id"], COMBINATION);
            assert_eq!(found["lead_term"], 7);
            stores.shut().await;
        });
    }

    /// A repository a drive's `host.toml` registers keeps its list in that
    /// drive's store, and the store of `local` holds none of it.
    #[test]
    fn a_registered_repository_keeps_its_list_in_its_drives_store() {
        crate::drive::tests::run(|kit| async move {
            let (host, accounts) = folders(&kit);
            let file = attach(&accounts, "acct-1", "http://127.0.0.1:9", &["d1"]);
            let mut toml = std::fs::read_to_string(&file).unwrap();
            toml.push_str("\n[registered_repositories]\nd1 = [\"acme/shop\"]\n");
            std::fs::write(&file, toml).unwrap();
            let stores = attached(&kit, &host, &accounts);
            let list = list_of(&stores, "acme/shop");
            let s = stores.clone();
            let (drive, rows, local) = kit
                .tasks()
                .core(move |_| {
                    lead(&s, &Drive::named("d1"), "acme/shop", 7)?;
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
    /// another repository's; its events of one add are one commit, and a
    /// quarantine's event keeps each approval it was made on whole.
    #[test]
    fn the_list_is_the_repositorys_rows_alone() {
        crate::drive::tests::run(|kit| async move {
            let (host, _) = folders(&kit);
            let stores = Arc::new(Stores::new(
                &host,
                kit.tasks(),
                SPOKEN,
                crate::drive::tests::build(),
            ));
            let shop = list_of(&stores, "acme/shop");
            let other = list_of(&stores, "acme/other");
            let s = stores.clone();
            let rows = kit
                .tasks()
                .core(move |_| {
                    let none = shop.list()?;
                    lead(&s, &Drive::local(), "acme/shop", 7)?;
                    lead(&s, &Drive::local(), "acme/other", 3)?;
                    shop.add(&[
                        flaky(TEST),
                        flaky("app::cli::totals_add_up"),
                        QuarantineEvent::Quarantined {
                            task: "app:test".into(),
                            test: TEST.into(),
                            approvals: vec![approval("member-7f3a")],
                            quarantined_at: "2026-12-14T10:01:00Z".into(),
                            cause: Some(CAUSE.into()),
                        },
                    ])?;
                    other.add(&[flaky("api::it_runs")])?;
                    let events = s.events(&Drive::local())?;
                    Ok::<_, anyhow::Error>((none, shop.list()?, other.list()?, events))
                })
                .await
                .unwrap();
            assert!(rows.0.is_empty());
            let (name, quarantined) = &rows.3[4];
            let given = approval("member-7f3a");
            assert_eq!(name, "v8.TestQuarantined");
            assert_eq!(
                quarantined["approvals"],
                serde_json::json!([{
                    "approved_by": given.approver,
                    "approved_at": given.at,
                    "approved_entry_sha256": given.artifact,
                    "signature": given.signature,
                }])
            );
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
        crate::drive::tests::run(|kit| async move {
            let (host, _) = folders(&kit);
            let stores = Arc::new(Stores::new(
                &host,
                kit.tasks(),
                SPOKEN,
                crate::drive::tests::build(),
            ));
            // The store's folder is a file, so no store opens there.
            let folder = stores.folder(&Drive::local());
            std::fs::create_dir_all(folder.parent().unwrap()).unwrap();
            std::fs::write(&folder, "no store").unwrap();
            let list = list_of(&stores, "acme/shop");
            let (read, added) = kit
                .tasks()
                .core(move |_| {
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

    /// A host that does not lead the default branch writes no decision on the
    /// list, saying why, and its ask for a quarantine puts the test there. A
    /// lead of the branch of that name that this computer alone has is
    /// another's.
    #[test]
    fn a_host_that_does_not_lead_only_asks() {
        crate::drive::tests::run(|kit| async move {
            let (host, _) = folders(&kit);
            let stores = Arc::new(Stores::new(
                &host,
                kit.tasks(),
                SPOKEN,
                crate::drive::tests::build(),
            ));
            let list = list_of(&stores, "acme/shop");
            let main = Some("main".into());
            let own =
                StoreQuarantine::new(stores.clone(), |_| Ok(false), "acme/shop", "studio", main);
            let s = stores.clone();
            let (refused, rows, leads, asked) = kit
                .tasks()
                .core(move |_| {
                    let refused = list.add(&[flaky(TEST)]).unwrap_err();
                    list.add(&[QuarantineEvent::Requested {
                        task: "app:test".into(),
                        test: TEST.into(),
                        branch: "bolt/x".into(),
                        revision: REVISION.into(),
                        combination: COMBINATION.into(),
                        requested_at: "2026-12-14T10:00:00Z".into(),
                        cause: Some(CAUSE.into()),
                    }])?;
                    let asked = s.events(&Drive::local())?.remove(0);
                    let before = list.leads()?;
                    lead(&s, &Drive::local(), "acme/shop", 7)?;
                    let leads = [before, list.leads()?, own.leads()?];
                    Ok::<_, anyhow::Error>((format!("{refused:#}"), list.list()?, leads, asked))
                })
                .await
                .unwrap();
            assert!(refused.contains("studio does not lead main"), "{refused}");
            assert_eq!(rows.len(), 1);
            assert_eq!(
                (rows[0].state, rows[0].branch.as_deref()),
                (QuarantineState::Flaky, Some("bolt/x"))
            );
            let (name, asked) = &asked;
            assert_eq!(name, "v8.TestQuarantineRequested");
            assert_eq!(
                [&asked["requested_by"], &asked["host"]],
                ["sluice", "studio"]
            );
            assert_eq!(asked["cause"], CAUSE);
            assert_eq!(
                [
                    &asked["found_on_branch"],
                    &asked["revision"],
                    &asked["combination_id"]
                ],
                ["bolt/x", REVISION, COMBINATION]
            );
            assert_eq!(leads, [false, true, false]);
            stores.shut().await;
        });
    }
}
