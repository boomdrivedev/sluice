//! Whether this process may open no more files. A library may say of a file
//! that it could not open only that it is not there, and the words of an error
//! keep no code, so a failure that turns on it is looked at where it is made.

use std::io::Error as IoError;

/// Whether `code` says that the process, or the whole system, has as many
/// files open as it may.
fn is_shortage(code: i32) -> bool {
    matches!(code, libc::EMFILE | libc::ENFILE)
}

/// An error where this process can open no file now for want of a descriptor.
pub fn left() -> std::io::Result<()> {
    match std::fs::File::open("/dev/null") {
        Err(e) if e.raw_os_error().is_some_and(is_shortage) => Err(e),
        _ => Ok(()),
    }
}

/// The shortage that `why` tells of, one of gix's errors within it included,
/// or that there is now; `None` where there is neither.
pub fn shortage(why: &anyhow::Error) -> Option<IoError> {
    fn code(e: &(dyn std::error::Error + 'static)) -> Option<i32> {
        let code = e.downcast_ref::<IoError>()?.raw_os_error()?;
        is_shortage(code).then_some(code)
    }
    let told = why.chain().find_map(|e| {
        code(e).or_else(|| e.downcast_ref::<gix::Error>()?.iter_errors().find_map(code))
    });
    match told {
        Some(code) => Some(IoError::from_raw_os_error(code)),
        None => left().err(),
    }
}

/// The error `words`, said of the failure `why`: one that came of a shortage
/// keeps it, so it is known for one though files open again by then.
pub fn failed(words: String, why: impl Into<anyhow::Error>) -> anyhow::Error {
    match shortage(&why.into()) {
        Some(shortage) => anyhow::Error::from(shortage).context(words),
        None => anyhow::Error::msg(words),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A failure's words keep a shortage that it came of, whether the system
    /// or gix said it, and tell of none where there was none.
    #[test]
    fn a_failure_keeps_the_shortage_that_it_came_of() {
        for (code, short) in [
            (libc::EMFILE, true),
            (libc::ENFILE, true),
            (libc::EACCES, false),
        ] {
            let of = || IoError::from_raw_os_error(code);
            for why in [
                anyhow::Error::from(of()),
                anyhow::Error::from(of()).context("reading"),
                anyhow::Error::from(gix::Error::from_error(of())),
            ] {
                let failed = failed("opening the repository".into(), why);
                assert_eq!(failed.to_string(), "opening the repository");
                assert_eq!(shortage(&failed).is_some(), short, "{code}: {failed:#}");
            }
        }
    }
}
