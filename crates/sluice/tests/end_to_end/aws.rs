//! See the module's line in `main.rs`.
//!
//! The AWS seam's contract: the HTTPS client sluice builds for the AWS
//! SDK, over a connection, against the fake of AWS served over HTTP. What
//! sluice decides of AWS's answers is proven by the units over the same
//! fake in the test's own process (`tests/in_process/cli.rs`) and by the units of
//! `src/profiles/codebuild/sdk.rs`.

use sluice::profiles::codebuild::aws::Aws as _;
use sluice::profiles::codebuild::sdk::Sdk;
use sluice::retry::Policy;

use crate::support::aws::{FakeAws, ACCOUNT};

/// The AWS seam's contract over HTTP: the client sluice builds reaches each
/// protocol a pool's calls speak over a connection, at the address named in
/// place of AWS's, each answered as AWS answers it. STS's query is read
/// from its XML; CodeBuild's JSON is read whole; and S3's object, its
/// bucket named in the path where an address stands for S3, is read as the
/// bytes S3 keeps.
#[test]
fn the_aws_calls_over_http() {
    crate::support::in_kit(|_kit| {
        let aws = FakeAws::new();
        aws.deploy("sluice", "acme/widgets", 10);
        let object = "sluice-run-linux-x64/1/sluice-run.zip";
        let bytes = [0x50, 0x4b, 0x03, 0x04, 0xff, 0x00, 0x80, 0x0d, 0x0a];
        aws.put_object("sluice-hand-over", object, &bytes);
        let served = aws.serve();
        let sdk = Sdk::new(
            crate::support::aws::as_no_one(Some(served.url())),
            "us-east-1",
            std::sync::Arc::new(Policy::command()),
        );

        assert_eq!(
            sdk.caller_identity().unwrap(),
            format!("arn:aws:sts::{ACCOUNT}:assumed-role/sluice-start/host")
        );
        let projects = sdk.batch_get_projects(&["sluice-sign".into()]).unwrap();
        assert_eq!(projects.len(), 1, "{projects:?}");
        assert_eq!(projects[0].name, "sluice-sign");
        assert!(
            projects[0]
                .buildspec
                .as_deref()
                .is_some_and(|b| b.contains("sluice job sign")),
            "{:?}",
            projects[0].buildspec
        );
        assert_eq!(sdk.get_object("sluice-hand-over", object).unwrap(), bytes);

        let taken = served.requests();
        assert_eq!(taken.len(), 3, "each call over the connection: {taken:?}");
        assert!(
            taken[2]
                .path
                .starts_with(&format!("/sluice-hand-over/{object}")),
            "the bucket in the path: {}",
            taken[2].path
        );
    });
}

/// `sluice pool check` is a `pool-check` request, an ask of `sluice host`
/// (`a-setup-command-runs-in-sluice-host-with-the-callers-token-and-aws-profile`):
/// `sluice host` builds the AWS configuration from the profile the
/// command's `AWS_PROFILE` names, given to the SDK's loader, though its own
/// environment keeps no `AWS_PROFILE`. Only that profile names the fake's
/// address, so the check reaches the fake, reads who the host reaches AWS
/// as there, and names it. The check reads the pools against what its
/// host process's version writes, and a sluice of no version reads none,
/// so the command and its host process are a copy of sluice packaged as
/// 9.8.7 (`a-tool-reads-its-version-from-the-package-that-installed-it`).
#[cfg(feature = "tools")]
#[test]
fn pool_check_reads_aws_as_the_callers_profile() {
    use crate::support::{self, OnDisk};
    crate::support::in_kit(|kit| {
        let aws = FakeAws::new();
        aws.deploy("sluice", "acme/widgets", 10);
        let served = aws.serve();
        let home = support::folder(&kit, "pool-caller-home");
        std::fs::create_dir_all(home.join(".aws")).unwrap();
        std::fs::write(
            home.join(".aws/config"),
            format!(
                "[profile caller]\nendpoint_url = {}\nregion = us-east-1\n",
                served.url()
            ),
        )
        .unwrap();
        std::fs::write(
            home.join(".aws/credentials"),
            "[caller]\naws_access_key_id = AKIATEST\naws_secret_access_key = test\n",
        )
        .unwrap();
        let held = p256::ecdsa::SigningKey::random(&mut rand_core::OsRng);
        let policy = format!(
            "[tests]\nrunner = \"command\"\ncommand = \"true\"\n\n\
             [branches.main]\ntimeout = \"45m\"\ntrust = [\"box\", \"codebuild\"]\nremote = \"origin\"\nsystems = [\"linux-x64\"]\n\
             \n[signers.box]\nssh = \"box ssh-ed25519 AAAA\"\nsystems = []\n\
             \n[signers.codebuild]\nkms = {{ key = \"{key}\", public = \"{public}\" }}\nsystems = [\"linux-x64\"]\n\
             \n[pools.codebuild]\ncodebuild = {{ region = \"us-east-1\", sign = \"sluice-sign\" }}\nsigner = \"codebuild\"\n\
             runners = {{ linux-x64 = \"sluice-run-linux-x64\" }}\n\
             \n[systems]\nlinux-x64 = {{ os = \"linux\", arch = \"x86_64\" }}\n",
            key = crate::support::aws::KEY,
            public = crate::support::aws::public(&held)
        );
        let d = OnDisk::new(&kit, "pool-caller", &policy);
        d.repo.bare_origin();
        let sluice = support::packaged(&kit, "pool-caller-bin", Some("9.8.7\n"));
        let in_repo = |args: &[&str]| {
            let mut c = std::process::Command::new(&sluice);
            c.current_dir(d.repo.dir())
                .env_clear()
                .envs(support::env_of(&d.command(d.repo.dir())))
                .env("HOME", &home)
                .env("AWS_PROFILE", "caller")
                .env("AWS_REGION", "us-east-1")
                .args(args);
            c
        };
        let c = in_repo(&["pool", "check", "main"]);
        // A check is a read, which starts no host process
        // (`a-read-of-sluice-changes-nothing`).
        let _host = crate::support::daemon_like(&kit, &c);
        let out = d.output(c);
        // A host process of a version ends only for a sluice as new as it,
        // so the copy stops it before the kit's end.
        let stop = d.output(in_repo(&["host", "--stop"]));
        let said = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(
            stop.status.success(),
            "{}",
            String::from_utf8_lossy(&stop.stderr)
        );
        assert!(
            said.contains(&format!(
                "arn:aws:sts::{ACCOUNT}:assumed-role/sluice-start/host"
            )),
            "{said}"
        );
        assert!(
            !served.requests().is_empty(),
            "the fake was not reached: {said}"
        );
    });
}
