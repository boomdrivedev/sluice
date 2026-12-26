//! Where the tests find the published schemas of sluice's stores: the folders
//! under `stores/` of the commit of boomdrivedev/schemas that `devenv.yaml`
//! pins, which the devenv shell names in `SLUICE_PUBLISHED_SCHEMAS`.
//! `stores/sluice/` is of each drive's store, and `stores/sluice-host-store/`
//! of the computer's own.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// The variable the devenv shell names the pinned folder in.
pub const VARIABLE: &str = "SLUICE_PUBLISHED_SCHEMAS";

/// The folder of the store `store` in the folder that `value`, the variable's
/// value, names, or, where it is unset or empty, what the tests lack.
pub fn store_in(value: Option<OsString>, store: &str) -> Result<PathBuf, String> {
    match value {
        Some(folder) if !folder.is_empty() => Ok(Path::new(&folder).join("stores").join(store)),
        _ => Err(format!(
            "{VARIABLE} names no folder: the devenv shell sets it to the published schemas that \
             devenv.yaml pins, so run this test in the devenv shell"
        )),
    }
}

/// The folder of the store `store` in the pinned set.
pub fn store(store: &str) -> PathBuf {
    store_in(std::env::var_os(VARIABLE), store).unwrap_or_else(|lacks| panic!("{lacks}"))
}

/// The file of `event` in version `version` of the store `of`, as JSON.
pub fn file_of(of: &str, version: u32, event: &str) -> serde_json::Value {
    let path = store(of).join(format!("v{version}/{event}.schema.json"));
    let text =
        std::fs::read(&path).unwrap_or_else(|error| panic!("reading {}: {error}", path.display()));
    serde_json::from_slice(&text)
        .unwrap_or_else(|error| panic!("{} is no JSON: {error}", path.display()))
}

/// The file of `event` in version `version` of a drive's store, as JSON.
pub fn file(version: u32, event: &str) -> serde_json::Value {
    file_of("sluice", version, event)
}
