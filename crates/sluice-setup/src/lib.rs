//! The setups sluice knows, held by one crate that builds alone so that
//! another tool takes it whole at a revision of sluice and keeps no list
//! of setups of its own (`a-rule-two-tools-apply-has-one-owner@9141538ac2c2`).
//!
//! A pool on GitHub names the setups of its machines in the order of their
//! install, and sluice's action installs each from the release and digest
//! this crate holds (`a-pool-names-the-setup-of-its-machines@0f8ba9b0548e`).

#[cfg(test)]
mod tests {
    /// The tables of a manifest that name dependencies, at its top or
    /// under a target, in either spelling Cargo reads.
    const TABLES: [&str; 5] = [
        "dependencies",
        "dev-dependencies",
        "dev_dependencies",
        "build-dependencies",
        "build_dependencies",
    ];

    /// Each dependency of the crate's own manifest, in every table of
    /// dependencies, with the table it is in.
    fn dependencies() -> Vec<(String, String, toml::Value)> {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml");
        let text = std::fs::read_to_string(path).unwrap();
        let manifest: toml::Table = text.parse().unwrap();
        let mut tables: Vec<(String, &toml::Value)> = TABLES
            .iter()
            .filter_map(|t| manifest.get(*t).map(|v| ((*t).to_owned(), v)))
            .collect();
        if let Some(targets) = manifest.get("target").and_then(|t| t.as_table()) {
            for (cfg, target) in targets {
                for t in TABLES {
                    if let Some(v) = target.get(t) {
                        tables.push((format!("target.{cfg}.{t}"), v));
                    }
                }
            }
        }
        let mut found = Vec::new();
        for (table, value) in tables {
            for (name, dep) in value.as_table().unwrap() {
                found.push((table.clone(), name.clone(), dep.clone()));
            }
        }
        found
    }

    #[test]
    fn the_setup_crate_takes_no_other_sluice_crate() {
        let found = dependencies();
        assert!(
            found
                .iter()
                .any(|(t, n, _)| t == "dependencies" && n == "toml"),
            "the manifest's dependencies are read: {found:?}"
        );
        for (table, name, dep) in &found {
            let package = dep.get("package").and_then(|p| p.as_str()).unwrap_or(name);
            assert!(
                !name.starts_with("sluice") && !package.starts_with("sluice"),
                "{table} names {name}, a crate of sluice's"
            );
            assert!(dep.get("path").is_none(), "{table} takes {name} by path");
        }
    }
}
