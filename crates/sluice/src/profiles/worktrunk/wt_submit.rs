//! `wt-submit`: `wt submit <branch> [args]` is
//! `sluice submit <branch> [args]`, with the same output and exit; once a
//! waiting submit exits as landed and sluice's record says its submission
//! landed, the session's worktree is released with `sluice release` and
//! then removed as `wt merge` removes it
//! (`wt-submit-is-sluice-submit-and-removes-the-worktree-on-landing`),
//! unless `--no-remove` is given or worktrunk's `[merge] remove` is false.
//! A landing whose worktree it removes is confirmed on receipt, since its
//! reader goes with the worktree; any other outcome it reports stays owed
//! (`an-outcome-is-owed-to-the-entrys-work-until-its-reader-confirms`).
//!
//! A submit from one worktree first reads what stands: the worktree's last
//! submission to the branch, at the revision sluice says a submit from it
//! would send now, the remote's on a branch sluice lands on, undecided or
//! landed, or its pull request open and ready there, or landed there. A
//! pull request sent back, failed or in conflict, stands nowhere, on
//! whichever host takes the branch's pull requests in, as a failed
//! submission does. Where one stands it submits nothing: a waiting run
//! follows it with `sluice wait <branch>`, whose output and exit are its
//! own, and removes the worktree on the same terms once it lands; a
//! `--no-wait` run answers with `sluice submit <branch> --status`; a run
//! naming `--after` or `--priority` is refused, since only a new head
//! submits again. Where none stands it submits; under `--timeout`, without
//! waiting, and then follows the new submission under that limit. Where
//! what stands cannot be read, it submits nothing.

use std::ffi::OsString;
use std::io::Write as _;
use std::path::Path;

use anyhow::Result;
use sluice::profiles::worktrunk::flow::{self, Tools};
use sluice::profiles::worktrunk::{
    asked, release, remove, removes_on_landing, standing_in, Standing, Submit,
};

fn main() {
    sluice::host_process::client::installed_beside_sluice();
    let submit = Submit::parse(std::env::args_os().skip(1));
    std::process::exit(flow::run(&submit, &InProcess));
}

/// [`Tools`] in this process: `sluice`'s asks of `sluice host` run here, as
/// `sluice` runs them, and `wt remove` alone started; this process's own
/// standard output and error.
struct InProcess;

impl Tools for InProcess {
    fn sluice(&self, args: &[OsString]) -> Result<i32> {
        Ok(asked(args, &mut std::io::stdout(), &mut std::io::stderr()))
    }

    fn sluice_output(&self, args: &[OsString]) -> Result<(i32, Vec<u8>)> {
        let mut out = Vec::new();
        let code = asked(args, &mut out, &mut std::io::stderr());
        Ok((code, out))
    }

    fn standing(
        &self,
        branch: &str,
        worktree: &Path,
        expects: Option<&str>,
    ) -> std::result::Result<Standing, String> {
        standing_in(branch, worktree, expects)
    }

    fn removes_on_landing(&self, _: &Path) -> bool {
        removes_on_landing()
    }

    fn release(&self, worktree: &Path) -> Result<()> {
        release(worktree)
    }

    fn remove(&self, worktree: &Path) -> Result<()> {
        remove(worktree)
    }

    fn say(&self, line: &str) {
        eprintln!("{line}");
    }

    fn print(&self, bytes: &[u8]) {
        let _ = std::io::stdout().write_all(bytes);
    }

    fn print_err(&self, bytes: &[u8]) {
        let _ = std::io::stderr().write_all(bytes);
    }
}
