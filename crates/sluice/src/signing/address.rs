//! A repository's address as a signed result names it, and the reader of a git
//! remote that makes it.
//!
//! The rule is Timber's, which writes the same text in each record that it
//! signs
//! (`each-claim-that-timber-signs-names-its-repository-and-its-component@073e6f40211d`).
//! This is its `crates/timber-seams/src/address.rs` at `f236d05a7a`, with its
//! cases, but for what only Timber's own records take: the `uri` of a source,
//! and a repository's owner and name. Timber builds on Sluice, so Sluice takes
//! the file and not the crate. A change of the rule is made there first
//! (`a-rule-two-tools-apply-has-one-owner@9141538ac2c2`).

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use url::Url;

/// Where a git remote says its repository is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Remote {
    /// On a computer's own disks.
    Path,
    /// At an address of the web, with no user, password, query or end `/`.
    Web(String),
    /// Behind a helper of git's own, or at text that is no address.
    Neither,
}

impl Remote {
    /// Where `remote`, as git's configuration writes it, says a repository
    /// is. An SSH address is at the same host and path over HTTPS, on
    /// HTTPS's own port, and an address of the web is at itself.
    pub fn read(remote: &str) -> Remote {
        // A helper's remote is `<helper>::<address>`.
        if remote.split_once("::").is_some_and(|(helper, _)| {
            helper
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'+' | b'.'))
        }) {
            return Remote::Neither;
        }
        let Some((scheme, rest)) = remote.split_once("://") else {
            // `[user@]host:path`, where nothing before the colon is a folder.
            return match remote.split_once(':') {
                Some((host, path)) if !host.is_empty() && !host.contains('/') => {
                    let host = host.rsplit('@').next().unwrap_or(host);
                    parsed(
                        &format!("https://{host}/{}", path.trim_start_matches('/')),
                        true,
                    )
                }
                _ => Remote::Path,
            };
        };
        match scheme.to_ascii_lowercase().as_str() {
            "file" => Remote::Path,
            "http" | "https" => parsed(remote, false),
            "ssh" | "git" | "git+ssh" | "ssh+git" => parsed(&format!("https://{rest}"), true),
            _ => Remote::Neither,
        }
    }
}

/// `address` with no user, password, query or end `/`, and with no port
/// where it has `no_port`.
fn parsed(address: &str, no_port: bool) -> Remote {
    let Ok(mut url) = Url::parse(address) else {
        return Remote::Neither;
    };
    if url.set_username("").is_err() || url.set_password(None).is_err() {
        return Remote::Neither;
    }
    if no_port && url.set_port(None).is_err() {
        return Remote::Neither;
    }
    url.set_query(None);
    url.set_fragment(None);
    Remote::Web(url.as_str().trim_end_matches('/').to_string())
}

/// A repository's address: `https://<host>/<path>`, the host in lowercase,
/// with no user, password, query, end `/` or end `.git`. Two addresses are
/// one where they are the same without case.
#[derive(Clone, Debug)]
pub struct Address(String);

impl Address {
    /// The address of the git remote `remote`, as git's configuration
    /// writes it; none for one at a path of the computer's own, one of a
    /// helper of git's, and one that names no repository of a host.
    pub fn of_remote(remote: &str) -> Option<Address> {
        let Remote::Web(web) = Remote::read(remote) else {
            return None;
        };
        let (_, rest) = web.split_once("://")?;
        let (host, path) = rest.split_once('/')?;
        let path = path.trim_end_matches('/');
        let path = path.strip_suffix(".git").unwrap_or(path);
        let path = path.trim_matches('/');
        if host.is_empty() || path.is_empty() {
            return None;
        }
        // An `@` would read as the branch's in the `uri` of a source of
        // Timber's.
        Some(Address(format!(
            "https://{host}/{}",
            path.replace('@', "%40")
        )))
    }

    /// The address that `text` writes, as a signed claim names one; none for
    /// text in any other form.
    pub fn parse(text: &str) -> Option<Address> {
        Address::of_remote(text).filter(|address| address.0 == text)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl PartialEq for Address {
    fn eq(&self, other: &Address) -> bool {
        self.0.to_lowercase() == other.0.to_lowercase()
    }
}

impl Eq for Address {}

impl fmt::Display for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Serialize for Address {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for Address {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Address, D::Error> {
        let text = String::deserialize(deserializer)?;
        Address::parse(&text)
            .ok_or_else(|| serde::de::Error::custom("this is no address of a repository"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn written(remote: &str) -> Option<String> {
        Address::of_remote(remote).map(|address| address.to_string())
    }

    #[test]
    fn names_address_is_one_for_each_way_to_write_a_remote() {
        for remote in [
            "https://github.com/acme/shop",
            "https://GitHub.com/acme/shop.git/",
            "git@github.com:acme/shop.git",
            "git@github.com:/acme/shop.git",
            "github.com:acme/shop",
            "ssh://git@github.com:22/acme/shop.git",
            "ssh://git@github.com:2222/acme/shop",
            "git+ssh://git@github.com/acme/shop.git",
            "git://github.com/acme/shop.git",
            "http://github.com/acme/shop.git",
            "https://github.com:443/acme/shop",
            "https://github.com/acme/shop.git?depth=1#readme",
        ] {
            assert_eq!(
                written(remote).as_deref(),
                Some("https://github.com/acme/shop"),
                "{remote}"
            );
        }
        assert_eq!(
            written("https://forge.example:8443/group/sub/shop.git").as_deref(),
            Some("https://forge.example:8443/group/sub/shop")
        );
    }

    #[test]
    fn names_address_is_none_for_a_path_a_helper_and_no_repository() {
        for remote in [
            "",
            "/srv/git/shop.git",
            "../shop",
            "./a:b",
            "file:///Users/ann/shop",
            "ext::ssh -i key host %S /acme/shop",
            "codecommit::eu-west-1://shop",
            "https://github.com",
            "https://github.com/",
            "s3://bucket/shop",
        ] {
            assert_eq!(written(remote), None, "{remote}");
        }
    }

    #[test]
    fn names_address_holds_no_user_password_or_query() {
        for remote in [
            "https://ci:s3cret@github.com/acme/shop.git",
            "https://ci:s3::cret@github.com/acme/shop.git",
            "https://s3cret@github.com/acme/shop.git",
            "https://github.com/acme/shop.git?token=s3cret",
            "ssh://ci:s3cret@github.com/acme/shop.git",
        ] {
            let address = Address::of_remote(remote).expect(remote);
            assert_eq!(address.as_str(), "https://github.com/acme/shop");
            for held in [
                format!("{address:?}"),
                format!("{:?}", Remote::read(remote)),
            ] {
                assert!(!held.contains("s3cret") && !held.contains("ci:"), "{held}");
            }
        }
    }

    #[test]
    fn names_address_is_equal_without_case_and_not_on_another_host() {
        let of = |remote: &str| Address::of_remote(remote).unwrap();
        let shop = of("https://github.com/acme/shop");
        assert_eq!(shop, of("https://github.com/Acme/Shop"));
        assert_ne!(shop, of("https://gitlab.com/acme/shop"));
        assert_ne!(shop, of("https://github.com/acme/site"));
    }

    #[test]
    fn names_address_reads_back_only_in_the_form_it_is_written_in() {
        let shop = Address::parse("https://github.com/acme/shop").unwrap();
        let json = serde_json::to_value(&shop).unwrap();
        assert_eq!(json, "https://github.com/acme/shop");
        assert_eq!(serde_json::from_value::<Address>(json).unwrap(), shop);
        for text in [
            "github.com/acme/shop",
            "https://github.com/acme/shop.git",
            "https://github.com/acme/shop/",
            "https://GitHub.com/acme/shop",
            "http://github.com/acme/shop",
            "https://ci@github.com/acme/shop",
            "/srv/shop",
        ] {
            assert_eq!(Address::parse(text), None, "{text}");
        }

        let at = Address::of_remote("https://forge.example/acme/a@b").unwrap();
        assert_eq!(at.as_str(), "https://forge.example/acme/a%40b");
        assert_eq!(Address::parse(at.as_str()), Some(at));
    }
}
