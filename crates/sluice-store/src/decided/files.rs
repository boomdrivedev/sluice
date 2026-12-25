//! The small files that a decision names by their digest, in a folder of
//! this host's own. The drive's store holds a digest and the computer that
//! has the file, and never the text or its path.

use std::io;
use std::path::PathBuf;

use sluice_core::machine::{Files, Printed};

/// The files of a folder of this host, each named by its digest.
#[derive(Clone, Debug)]
pub struct HostFiles {
    folder: PathBuf,
}

impl HostFiles {
    pub fn new(folder: impl Into<PathBuf>) -> HostFiles {
        HostFiles {
            folder: folder.into(),
        }
    }

    /// Keeps `bytes` under `digest`, whole or not at all. A decision that
    /// names a file is committed after the file is kept, so that the event's
    /// reader finds it.
    pub fn keep(&self, digest: &str, bytes: &[u8]) -> io::Result<()> {
        let path = self.path(digest).ok_or_else(not_a_digest)?;
        if path.exists() {
            return Ok(());
        }
        std::fs::create_dir_all(&self.folder)?;
        let part = self
            .folder
            .join(format!(".{digest}.{}", std::process::id()));
        std::fs::write(&part, bytes)?;
        std::fs::rename(&part, &path)
    }

    /// Keeps what a run `printed` under `digest`: whole, as the document
    /// that the digest is of, and each part of it in a file of its own
    /// beside that, which a person reads.
    pub fn keep_output(&self, digest: &str, printed: &Printed) -> io::Result<()> {
        let at = self.parts(digest)?;
        std::fs::create_dir_all(&at)?;
        for (name, text) in printed.parts() {
            std::fs::write(at.join(name), text)?;
        }
        self.keep(digest, &sluice_core::records::to_document(printed))
    }

    /// Drops the output that is kept under `digest`, where one is.
    pub fn drop_output(&self, digest: &str) -> io::Result<()> {
        let gone = |done: io::Result<()>| match done {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            done => done,
        };
        // The document first: with none, no reader names a part.
        gone(self.path(digest).map_or(Ok(()), std::fs::remove_file))?;
        gone(std::fs::remove_dir_all(self.parts(digest)?))
    }

    /// The folder, as an output's place names it.
    pub fn folder(&self) -> String {
        self.folder.to_string_lossy().into_owned()
    }

    /// The folder of the parts of the output of `digest`.
    fn parts(&self, digest: &str) -> io::Result<PathBuf> {
        let path = self.path(digest).ok_or_else(not_a_digest)?;
        Ok(path.with_extension("d"))
    }

    /// Where the file of `digest` is, or none for a text that is no digest,
    /// so that no event names a path of this host.
    fn path(&self, digest: &str) -> Option<PathBuf> {
        let hex = |b: u8| b.is_ascii_digit() || (b'a'..=b'f').contains(&b);
        (digest.len() == 64 && digest.bytes().all(hex)).then(|| self.folder.join(digest))
    }
}

/// A file that is not on this computer answers none.
impl Files for HostFiles {
    fn read(&self, digest: &str) -> Option<Vec<u8>> {
        std::fs::read(self.path(digest)?).ok()
    }

    fn output(&self, digest: &str, _: Option<&str>) -> Option<Printed> {
        let printed: Printed = serde_json::from_slice(&self.read(digest)?).ok()?;
        Some(printed.located(&self.folder(), digest))
    }
}

fn not_a_digest() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, "the file's digest is not one")
}
