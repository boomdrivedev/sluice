//! See the module's line in `main.rs`.
//!
//! The AWS seam's contract: the HTTPS client sluice builds for the AWS
//! SDK, over a connection, against the fake of AWS served over HTTP. What
//! sluice decides of AWS's answers is proven by the units over the same
//! fake in the test's own process (`tests/cli.rs`) and by the units of
//! `src/profiles/codebuild/sdk.rs`.

use sluice::profiles::codebuild::aws::Aws as _;
use sluice::profiles::codebuild::sdk::Sdk;
use sluice::retry::Policy;

use crate::support::aws::{FakeAws, ACCOUNT};

/// The AWS seam's contract over HTTP (record 0119, design D9): the client
/// sluice builds reaches each protocol a pool's calls speak over a
/// connection, at the address named in place of AWS's, each answered as
/// AWS answers it. STS's query is read from its XML; CodeBuild's JSON is
/// read whole; and S3's object, its bucket named in the path where an
/// address stands for S3, is read as the bytes S3 keeps.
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
