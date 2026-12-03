//! The folders that a test makes under the kit's state folder.

use std::path::PathBuf;

use weir_resident::kit::Kit;

/// The folder `name` under the kit's state folder, made once, by its real
/// path, as git and sluice name the folders that they read.
pub fn folder(kit: &Kit, name: &str) -> PathBuf {
    let dir = kit.state().join(name);
    if let Some(parent) = dir.parent() {
        std::fs::create_dir_all(parent).expect("the kit's folder's parent");
    }
    std::fs::create_dir(&dir).unwrap_or_else(|e| panic!("the kit's folder {name}: {e}"));
    std::fs::canonicalize(&dir).expect("the kit's folder, resolved")
}
