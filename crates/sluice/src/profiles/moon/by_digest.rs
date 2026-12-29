//! The archive of a task whose files moon keeps by digest alone.
//!
//! With `experiments.casOutputsCache` moon writes no archive of a task. It
//! keeps, in the checkout's `.moon/cache` or in the store that worktrees
//! share, which sluice takes no file from ([`super::Kept`]):
//!
//! ```text
//! manifests/<2>/<rest of the hash>   JSON, each file's path, mode, size and
//!                                    SHA-256
//! blobs/<2>/<rest of the digest>     a file's bytes; none for an empty file
//! ```
//!
//! [`pack`] makes the archive that moon did not write, so a pass names its
//! digest and a push gets it (`a-pass-names-the-digest-of-each-file-its-check-made@57ec1c98b5a8`).
//! Its bytes are those of Timber's own pack (its spec
//! `moon-cache-projection`): the files sorted by their paths' parts, one
//! owner, one time, and of a mode only whether the file runs. A change here
//! that changes a byte is one of Timber's too, and both repositories' tests
//! hold the same digest.
//!
//! moon promises nothing of this layout, so a manifest in any other form than
//! that of moon 2.6 is unreadable, and nothing that it names is taken.
//!
//! A file is read only where it is a regular one inside the store with every
//! link followed, and its bytes are taken only by the digest that names them.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{ErrorKind, Read as _, Write};
use std::path::{Component, Path, PathBuf};

use anyhow::{bail, Context as _, Result};
use flate2::write::GzEncoder;
use flate2::Compression;
use serde::de::IgnoredAny;
use serde::Deserialize;
use sha2::{Digest as _, Sha256};

/// The time of each file in an archive packed here, 1980-02-01T00:00:00Z,
/// Timber's.
const PACKED_AT: u64 = 318_211_200;

/// The most bytes of a manifest that is read.
const MANIFEST_MOST: u64 = 256 << 20;

/// A task's manifest, every field that moon writes named, so one that moon
/// adds is a form this reader does not know.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    files: Vec<Entry>,
    symlinks: Vec<Link>,
    #[serde(rename = "exit_code")]
    _exit_code: IgnoredAny,
    #[serde(rename = "stderr_digest")]
    _stderr_digest: IgnoredAny,
    #[serde(rename = "stdout_digest")]
    _stdout_digest: IgnoredAny,
    #[serde(rename = "upload_started_at")]
    _upload_started_at: IgnoredAny,
    #[serde(rename = "upload_completed_at")]
    _upload_completed_at: IgnoredAny,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    path: PathBuf,
    digest: FileDigest,
    is_executable: bool,
    #[serde(rename = "unix_mode")]
    _unix_mode: Option<u32>,
    #[serde(rename = "modified_at")]
    _modified_at: IgnoredAny,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Link {
    path: PathBuf,
    /// What it leads to, from the workspace's root.
    target: PathBuf,
    #[serde(rename = "unix_mode")]
    _unix_mode: IgnoredAny,
    #[serde(rename = "modified_at")]
    _modified_at: IgnoredAny,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileDigest {
    #[serde(deserialize_with = "sha256")]
    hash: String,
    size: u64,
}

/// A digest of 64 lower-case hexadecimal digits alone, so none names a path.
fn sha256<'de, D: serde::Deserializer<'de>>(from: D) -> Result<String, D::Error> {
    let hex = String::deserialize(from)?;
    match hex.len() == 64 && is_hex(&hex) {
        true => Ok(hex),
        false => Err(serde::de::Error::custom("a digest that is no SHA-256")),
    }
}

fn is_hex(text: &str) -> bool {
    text.bytes()
        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Whether `store` holds a manifest of `key`, in whatever form.
pub fn holds(store: &Path, key: &str) -> bool {
    manifest_at(store, key).is_some_and(|at| at.symlink_metadata().is_ok())
}

/// Hold each file of `key` to the digest and the size that its manifest gives
/// it, all of them to `most` bytes, and write nothing.
pub fn check(store: &Path, key: &str, most: u64) -> Result<()> {
    let found = find(store, key)?;
    for (path, entry) in found.contents(most)? {
        found.copy(path, entry, &mut std::io::sink())?;
    }
    Ok(())
}

/// Write to `to` the archive of `key` from `store`, each file held to its
/// digest and size as it is read. Files of more than `most` bytes are refused
/// before one is read.
pub fn pack(store: &Path, key: &str, most: u64, to: impl Write) -> Result<()> {
    let found = find(store, key)?;
    let packing = || format!("packing the files of {key}");
    let mut tar = tar::Builder::new(Vec::new());
    for (path, entry) in found.contents(most)? {
        let mut bytes = Vec::new();
        found.copy(path, entry, &mut bytes)?;
        let mut header = tar::Header::new_gnu();
        header.set_entry_type(tar::EntryType::Regular);
        header.set_size(bytes.len() as u64);
        header.set_mode(if entry.is_executable { 0o755 } else { 0o644 });
        header.set_uid(0);
        header.set_gid(0);
        header.set_mtime(PACKED_AT);
        tar.append_data(&mut header, path, bytes.as_slice())
            .with_context(packing)?;
    }
    let tar = tar.into_inner().with_context(packing)?;
    // Compressed in one write, as Timber does, since where a write ends can
    // change the bytes.
    let mut gz = GzEncoder::new(to, Compression::default());
    gz.write_all(&tar).with_context(packing)?;
    gz.finish()
        .and_then(|mut to| to.flush())
        .with_context(packing)
}

/// A manifest found, with the store that its blobs are in.
struct Found<'a> {
    key: &'a str,
    store: &'a Path,
    /// Where the manifest is.
    at: PathBuf,
    /// Each file outside `.moon/`, by its path from the checkout's root.
    files: BTreeMap<PathBuf, Entry>,
    /// What each link outside `.moon/` leads to, by the link's path.
    links: BTreeMap<PathBuf, PathBuf>,
}

/// Where `store` keeps the manifest of `key`; none for a key that is no hash.
fn manifest_at(store: &Path, key: &str) -> Option<PathBuf> {
    (key.len() >= 3 && is_hex(key)).then(|| store.join("manifests").join(&key[..2]).join(&key[2..]))
}

fn find<'a>(store: &'a Path, key: &'a str) -> Result<Found<'a>> {
    let none = || format!("moon keeps no manifest of {key}");
    let at = manifest_at(store, key).with_context(none)?;
    let reading = || format!("moon's manifest {} of {key}", at.display());
    let (file, size) = open(store, &at).with_context(reading)?.with_context(none)?;
    if size > MANIFEST_MOST {
        bail!("{} has {size} bytes", reading());
    }
    let mut bytes = Vec::new();
    file.take(MANIFEST_MOST)
        .read_to_end(&mut bytes)
        .with_context(reading)?;
    read(key, store, at, &bytes)
}

/// The manifest in `bytes`, read at `at` in `store`, every path that it names
/// checked.
fn read<'a>(key: &'a str, store: &'a Path, at: PathBuf, bytes: &[u8]) -> Result<Found<'a>> {
    let manifest: Manifest = serde_json::from_slice(bytes).with_context(|| {
        format!(
            "moon's manifest {} of {key} is unreadable, in a form that sluice does not know",
            at.display()
        )
    })?;
    let land = |path: &Path| match landing(path) {
        Ok(path) => Ok(path),
        Err(how) => bail!(
            "moon's manifest of {key} names {}, whose path {how}",
            path.display()
        ),
    };
    let mut links = BTreeMap::new();
    for link in manifest.symlinks {
        if let Some(path) = land(&link.path)? {
            links.insert(path, link.target);
        }
    }
    let mut files = BTreeMap::new();
    for entry in manifest.files {
        if let Some(path) = land(&entry.path)? {
            files.insert(path, entry);
        }
    }
    Ok(Found {
        key,
        store,
        at,
        files,
        links,
    })
}

/// Where `raw` lands in a checkout; none for the root itself and for what is
/// moon's own, under `.moon/`.
fn landing(raw: &Path) -> Result<Option<PathBuf>, &'static str> {
    let mut path = PathBuf::new();
    for part in raw.components() {
        match part {
            Component::Normal(name) => path.push(name),
            Component::CurDir => {}
            Component::ParentDir => {
                if !path.pop() {
                    return Err("leaves the checkout");
                }
            }
            Component::RootDir | Component::Prefix(_) => return Err("is absolute"),
        }
    }
    let moons = path.starts_with(".moon");
    Ok((!moons && !path.as_os_str().is_empty()).then_some(path))
}

/// The file at `at` of `store` with its size; none where nothing is there. One
/// that is no regular file, or that a link takes out of the store, is refused
/// unopened.
fn open(store: &Path, at: &Path) -> Result<Option<(File, u64)>> {
    let real = match at.canonicalize() {
        Ok(real) => real,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    if !real.starts_with(store.canonicalize()?) {
        bail!("{} leads out of moon's store", at.display());
    }
    let held = real.symlink_metadata()?;
    if !held.is_file() {
        bail!("{} is no regular file", at.display());
    }
    Ok(Some((File::open(&real)?, held.len())))
}

impl Found<'_> {
    /// Each path that the archive holds, with the file whose bytes it has: a
    /// link holds those of the manifest's file that it leads to. A link to
    /// anything else is refused by name, since an archive without it replays
    /// as another build. More than `most` bytes are refused.
    fn contents(&self, most: u64) -> Result<BTreeMap<&Path, &Entry>> {
        let mut contents: BTreeMap<&Path, &Entry> =
            self.files.iter().map(|(p, e)| (p.as_path(), e)).collect();
        for (link, target) in &self.links {
            let to = landing(target).ok().flatten();
            let Some(entry) = to.and_then(|to| self.files.get(&to)) else {
                bail!(
                    "the link {} of {} leads to {}, which is no file that moon's manifest {} \
                     names",
                    link.display(),
                    self.key,
                    target.display(),
                    self.at.display()
                );
            };
            contents.entry(link).or_insert(entry);
        }
        let bytes = contents
            .values()
            .fold(0u64, |sum, e| sum.saturating_add(e.digest.size));
        if bytes > most {
            bail!(
                "the files of {} are {}, and an archive is made of at most {}",
                self.key,
                crate::words::size(bytes),
                crate::words::size(most)
            );
        }
        Ok(contents)
    }

    /// Write the bytes of `entry`, the file `path`, to `to`; refused by the
    /// file and the key where its blob is missing or is another.
    fn copy(&self, path: &Path, entry: &Entry, to: &mut impl Write) -> Result<()> {
        let FileDigest { hash, size } = &entry.digest;
        let of = || format!("the file {} of {}", path.display(), self.key);
        let mut sum = Sha256::new();
        let mut held = 0;
        // moon keeps no blob of an empty file.
        if *size > 0 {
            let at = self.store.join("blobs").join(&hash[..2]).join(&hash[2..]);
            let Some((file, _)) = open(self.store, &at).with_context(of)? else {
                bail!(
                    "{} is missing from moon's store: there is no {}",
                    of(),
                    at.display()
                );
            };
            // One byte past the size tells a longer blob.
            let mut file = file.take(size.saturating_add(1));
            let mut part = vec![0; 64 * 1024];
            loop {
                let n = match file.read(&mut part) {
                    Ok(0) => break,
                    Ok(n) => n,
                    Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                    Err(e) => return Err(e).with_context(of),
                };
                sum.update(&part[..n]);
                to.write_all(&part[..n]).with_context(of)?;
                held += n as u64;
            }
        }
        let sum: String = sum.finalize().iter().map(|b| format!("{b:02x}")).collect();
        if held != *size || sum != *hash {
            bail!(
                "{} differs from what moon's manifest names, {size} bytes with the SHA-256 {hash}",
                of()
            );
        }
        Ok(())
    }
}

#[cfg(test)]
pub(in crate::profiles) mod tests {
    use std::fs;

    use serde_json::{json, Value};

    use super::*;
    use crate::signing::sha256_hex;

    const HASH: &str = "2d0b92021fe57b605be721ea3e1c2cf94ae717484f6068f2ff7253d372dbcc0c";
    const MOST: u64 = 1 << 20;

    /// Where `store` keeps the bytes `text`.
    fn blob(store: &Path, text: &str) -> PathBuf {
        let hash = sha256_hex(text.as_bytes());
        store.join("blobs").join(&hash[..2]).join(&hash[2..])
    }

    fn write(at: &Path, text: &str) {
        fs::create_dir_all(at.parent().unwrap()).unwrap();
        fs::write(at, text).unwrap();
    }

    /// A manifest's entry of the file `path` that holds `text`.
    fn entry(path: &str, text: &str) -> Value {
        json!({
            "digest": {"hash": sha256_hex(text.as_bytes()), "size": text.len()},
            "is_executable": path.ends_with(".sh"),
            "modified_at": {"secs_since_epoch": 1_767_225_600, "nanos_since_epoch": 0},
            "path": path,
            "unix_mode": 0o100_644,
        })
    }

    fn link(path: &str, target: &str) -> Value {
        json!({
            "modified_at": null, "path": path, "target": target, "unix_mode": 0o100_644,
        })
    }

    /// A manifest in the form of moon 2.6.1.
    fn manifest(files: &[Value], symlinks: &[Value]) -> Value {
        json!({
            "files": files,
            "symlinks": symlinks,
            "exit_code": 0,
            "stderr_digest": null,
            "stdout_digest": {"hash": sha256_hex(b"a log"), "size": 5},
            "upload_started_at": null,
            "upload_completed_at": null,
        })
    }

    /// Keep `files`, each a path and its text, in `store` as moon keeps the
    /// outputs of `key` by digest.
    pub(in crate::profiles) fn keep(store: &Path, key: &str, files: &[(&str, &str)]) {
        let entries: Vec<Value> = files
            .iter()
            .map(|(path, text)| {
                if !text.is_empty() {
                    write(&blob(store, text), text);
                }
                entry(path, text)
            })
            .collect();
        let at = manifest_at(store, key).unwrap();
        write(&at, &manifest(&entries, &[]).to_string());
    }

    /// Remove from `store` the bytes `text`.
    pub(in crate::profiles) fn lose(store: &Path, text: &str) {
        fs::remove_file(blob(store, text)).unwrap();
    }

    /// Put the bytes `other` in `store` where it keeps the bytes `text`.
    pub(in crate::profiles) fn replace(store: &Path, text: &str, other: &str) {
        fs::write(blob(store, text), other).unwrap();
    }

    fn packed(store: &Path) -> Result<Vec<u8>> {
        let mut bytes = Vec::new();
        let packed = pack(store, HASH, MOST, &mut bytes);
        let checked = check(store, HASH, MOST);
        assert_eq!(packed.is_ok(), checked.is_ok(), "one reading in both");
        packed.map(|()| bytes)
    }

    /// The pack is refused in words that hold each of `words`.
    fn refused(store: &Path, words: &[&str]) {
        let said = format!("{:#}", packed(store).unwrap_err());
        for word in words {
            assert!(said.contains(word), "{said} holds no {word}");
        }
    }

    /// Each entry of `archive`: its path, its mode and its text.
    fn entries(archive: &[u8]) -> Vec<(String, u32, String)> {
        let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(archive));
        tar.entries()
            .unwrap()
            .map(|entry| {
                let mut entry = entry.unwrap();
                let mut text = String::new();
                entry.read_to_string(&mut text).unwrap();
                let path = entry.path().unwrap().display().to_string();
                (path, entry.header().mode().unwrap(), text)
            })
            .collect()
    }

    /// satisfies: `a-pass-names-the-digest-of-each-file-its-check-made@57ec1c98b5a8`:
    /// the same files pack to the same bytes, whatever their times, their
    /// permissions and their order. The digest is the one that Timber's test
    /// `the_same_files_pack_to_the_same_bytes_on_every_computer`
    /// (`crates/timber-command/src/profiles/build/moon/manifest.rs`) holds for
    /// these files, so the two packs cannot part unseen: change it only with
    /// Timber's.
    #[test]
    fn the_same_files_pack_to_the_bytes_that_timber_packs() {
        crate::in_kit(|kit, _| {
            let files = [
                ("web/dist/run.sh", "#!/bin/sh"),
                ("web/dist/site.txt", "the site"),
                ("web/dist/empty.txt", ""),
                (".moon/cache/states/web/build/stdout.log", "a log"),
            ];
            for (name, modified, mode, reversed) in [
                ("one", 1_767_225_600_u64, 0o100_644, false),
                ("another", 9, 0o100_664, true),
            ] {
                let store = kit.state().join(name);
                keep(&store, HASH, &files);
                let mut named: Vec<Value> = files.iter().map(|(p, t)| entry(p, t)).collect();
                for entry in &mut named {
                    entry["modified_at"]["secs_since_epoch"] = json!(modified);
                    entry["unix_mode"] = json!(mode);
                }
                if reversed {
                    named.reverse();
                }
                let at = manifest_at(&store, HASH).unwrap();
                write(&at, &manifest(&named, &[]).to_string());

                let bytes = packed(&store).unwrap();
                assert_eq!(
                    entries(&bytes),
                    [
                        ("web/dist/empty.txt".into(), 0o644, String::new()),
                        ("web/dist/run.sh".into(), 0o755, "#!/bin/sh".into()),
                        ("web/dist/site.txt".into(), 0o644, "the site".into()),
                    ]
                );
                assert_eq!(
                    sha256_hex(&bytes),
                    "b0ffc2717f6148a882f02bd2c3dda6550d97c4d1a4e19694d29a3fb9b2cb4ba3"
                );
            }
        })
    }

    /// A file whose bytes are missing, are others or are no file of the
    /// store's is refused by its name and the hash, and so are files past the
    /// bound.
    #[test]
    fn a_missing_or_different_blob_is_refused_by_file_and_hash() {
        crate::in_kit(|kit, _| {
            let store = kit.state().join("store");
            keep(&store, HASH, &[("web/dist/site.txt", "the site")]);
            let at = blob(&store, "the site");
            for other in ["the sitE", "the site, and more", ""] {
                fs::write(&at, other).unwrap();
                refused(&store, &["web/dist/site.txt", HASH, "differs"]);
            }
            fs::remove_file(&at).unwrap();
            refused(&store, &["web/dist/site.txt", HASH, "is missing"]);

            // The right bytes, but outside the store.
            let outside = kit.state().join("outside");
            fs::write(&outside, "the site").unwrap();
            std::os::unix::fs::symlink(&outside, &at).unwrap();
            refused(&store, &["web/dist/site.txt", HASH, "leads out of"]);
            fs::remove_file(&at).unwrap();
            fs::create_dir(&at).unwrap();
            refused(&store, &["web/dist/site.txt", HASH, "no regular file"]);

            fs::remove_dir(&at).unwrap();
            fs::write(&at, "the site").unwrap();
            assert!(pack(&store, HASH, 8, std::io::sink()).is_ok());
            let e = pack(&store, HASH, 7, std::io::sink()).unwrap_err();
            assert!(e.to_string().contains("at most"), "{e:#}");
        })
    }

    #[test]
    fn a_manifest_in_another_form_is_unreadable_and_says_so() {
        crate::in_kit(|kit, _| {
            let store = kit.state().join("store");
            let site = || entry("web/dist/site.txt", "the site");
            let mut added = manifest(&[site()], &[]);
            added["directories"] = json!([]);
            let mut gone = manifest(&[site()], &[]);
            gone.as_object_mut().unwrap().remove("symlinks");
            let mut zipped = site();
            zipped["compression"] = json!("zstd");
            let mut path = site();
            path["digest"]["hash"] = json!("../../../outside");
            for text in [
                "not json".to_string(),
                added.to_string(),
                gone.to_string(),
                manifest(&[zipped], &[]).to_string(),
                manifest(&[path], &[]).to_string(),
            ] {
                write(&manifest_at(&store, HASH).unwrap(), &text);
                let words = [HASH, "unreadable", "a form that sluice does not know"];
                refused(&store, &words);
            }
        })
    }

    /// A link is packed as the manifest's file that it leads to, and one to
    /// anything else is refused by name, as is a path out of the checkout.
    #[test]
    fn a_link_packs_as_its_file_or_is_refused_by_name() {
        crate::in_kit(|kit, _| {
            let store = kit.state().join("store");
            write(&blob(&store, "the site"), "the site");
            let of = |path: &str, target: &str| {
                let text = manifest(
                    &[entry("web/dist/site.txt", "the site")],
                    &[link(path, target)],
                );
                write(&manifest_at(&store, HASH).unwrap(), &text.to_string());
            };
            of("web/dist/latest.txt", "web/dist/site.txt");
            let held = entries(&packed(&store).unwrap());
            assert_eq!(
                held,
                ["web/dist/latest.txt", "web/dist/site.txt"].map(|path| (
                    path.to_string(),
                    0o644,
                    "the site".to_string()
                ))
            );
            for target in ["web/dist", "../outside.txt", "/etc/hosts", "web/gone.txt"] {
                of("web/dist/latest.txt", target);
                refused(&store, &["web/dist/latest.txt", target, HASH]);
            }
            for path in ["../outside.txt", "web/../../outside.txt", "/outside.txt"] {
                of(path, "web/dist/site.txt");
                refused(&store, &[path, HASH]);
            }
        })
    }

    #[test]
    fn a_key_that_the_store_does_not_hold_has_no_archive() {
        crate::in_kit(|kit, _| {
            let store = kit.state().join("store");
            assert!(!holds(&store, HASH) && !holds(&store, "../../x"));
            fs::create_dir_all(&store).unwrap();
            refused(&store, &["no manifest", HASH]);
            keep(&store, HASH, &[("site.txt", "the site")]);
            assert!(holds(&store, HASH));
        })
    }
}
