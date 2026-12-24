//! Where the tests find the published schema of sluice's store: the
//! folder `stores/sluice/` of the commit of boomdrivedev/schemas that
//! `devenv.yaml` pins, which the devenv shell names in
//! `SLUICE_PUBLISHED_SCHEMAS`.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// The variable the devenv shell names the pinned folder in.
pub const VARIABLE: &str = "SLUICE_PUBLISHED_SCHEMAS";

/// `stores/sluice/` of the folder that `value`, the variable's value,
/// names, or, where it is unset or empty, what the tests lack.
pub fn store_in(value: Option<OsString>) -> Result<PathBuf, String> {
    match value {
        Some(folder) if !folder.is_empty() => Ok(Path::new(&folder).join("stores/sluice")),
        _ => Err(format!(
            "{VARIABLE} names no folder: the devenv shell sets it to the published schemas that \
             devenv.yaml pins, so run this test in the devenv shell"
        )),
    }
}

/// `stores/sluice/` of the pinned folder.
pub fn store() -> PathBuf {
    store_in(std::env::var_os(VARIABLE)).unwrap_or_else(|lacks| panic!("{lacks}"))
}

/// The file of `event` in version `version` of the pinned set, as JSON.
pub fn file(version: u32, event: &str) -> serde_json::Value {
    let path = store().join(format!("v{version}/{event}.schema.json"));
    let text =
        std::fs::read(&path).unwrap_or_else(|error| panic!("reading {}: {error}", path.display()));
    serde_json::from_slice(&text)
        .unwrap_or_else(|error| panic!("{} is no JSON: {error}", path.display()))
}
