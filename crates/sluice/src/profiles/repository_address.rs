//! Where git reaches a remote, by this computer's settings, and the address of
//! the repository that is there.
//!
//! A remote's configured text is one thing and where git goes is another:
//! `url.<base>.insteadOf`, `url.<base>.pushInsteadOf` and
//! `remote.<name>.pushurl` each send a fetch or a push somewhere else, and a
//! `Host` of the SSH settings sends a name to another host. A signed result
//! names its repository
//! (`each-claim-that-timber-signs-names-its-repository-and-its-component@073e6f40211d`),
//! so the remote and where git goes are compared before one is signed or read.
//!
//! The way of a fetch or a push is worked out once ([`Way`]), and git is given
//! that value, so no setting moves it after. The rewrites are made here, over
//! the text as the settings hold it, as git makes them.
//!
//! An SSH address that git goes to is named by the host that `ssh -G` prints
//! for it, which connects to nothing. An IP address and this computer's own
//! name are the name of no forge, so an SSH address at one is refused
//! (`an-ssh-address-is-named-by-the-host-that-ssh-says@5447ea4f540e`).

use std::collections::BTreeMap;

use anyhow::{anyhow, bail, Result};

use crate::signing::address::Address;

/// git's settings as they are at one moment, in the order that git reads them.
#[derive(Clone, Debug, Default)]
pub struct Settings(Vec<Setting>);

/// One setting: its key as git writes it, the section and the name in
/// lowercase, and where it is from.
#[derive(Clone, Debug)]
struct Setting {
    section: String,
    subsection: Option<String>,
    name: String,
    value: String,
    from: String,
}

impl Settings {
    /// What `git config --list --null --show-origin` printed.
    pub fn read(printed: &[u8]) -> Settings {
        let printed = String::from_utf8_lossy(printed);
        let mut texts = printed.split('\0');
        let mut settings = Settings::default();
        while let (Some(from), Some(entry)) = (texts.next(), texts.next()) {
            let (key, value) = entry.split_once('\n').unwrap_or((entry, ""));
            settings.add(key, value, from);
        }
        settings
    }

    /// Adds the setting `key`, from `from` as git names it.
    pub(crate) fn add(&mut self, key: &str, value: &str, from: &str) {
        let Some((section, rest)) = key.split_once('.') else {
            return;
        };
        let (subsection, name) = match rest.rsplit_once('.') {
            Some((subsection, name)) => (Some(subsection.to_string()), name),
            None => (None, rest),
        };
        self.0.push(Setting {
            section: section.to_lowercase(),
            subsection,
            name: name.to_lowercase(),
            value: value.into(),
            from: match from.strip_prefix("file:") {
                Some(file) => format!("in {file}"),
                None => "in git's environment".into(),
            },
        });
    }

    /// The last value of `<section>.<name>`.
    pub fn value(&self, section: &str, name: &str) -> Option<&str> {
        let of = |s: &&Setting| s.section == section && s.subsection.is_none() && s.name == name;
        self.0.iter().rev().find(of).map(|s| s.value.as_str())
    }

    /// The settings of `remote`.
    fn of_remote<'a>(&'a self, remote: &'a str) -> impl Iterator<Item = &'a Setting> {
        let of =
            move |s: &&Setting| s.section == "remote" && s.subsection.as_deref() == Some(remote);
        self.0.iter().filter(of)
    }

    /// The values of `remote.<remote>.<name>`; an empty one clears those
    /// before it.
    fn urls(&self, remote: &str, name: &str) -> Vec<String> {
        let mut urls = Vec::new();
        for setting in self.of_remote(remote).filter(|s| s.name == name) {
            match setting.value.is_empty() {
                true => urls.clear(),
                false => urls.push(setting.value.clone()),
            }
        }
        urls
    }

    /// The address of `remote` as `remote.<remote>.url` writes it.
    pub fn configured(&self, remote: &str) -> Result<String> {
        let url = self.urls(remote, "url").into_iter().next();
        url.ok_or_else(|| anyhow!("the remote {remote:?} has no url"))
    }

    /// The rules of `key`, in git's order: those of one base together, the
    /// bases as they first come.
    fn rules(&self, key: &'static str) -> Vec<Rule> {
        let mut bases: Vec<&str> = Vec::new();
        let mut rules: Vec<(usize, Rule)> = Vec::new();
        let named = key.to_lowercase();
        for setting in &self.0 {
            let Some(base) = setting.subsection.as_deref() else {
                continue;
            };
            if setting.section != "url" || setting.name != named {
                continue;
            }
            let nth = bases.iter().position(|b| *b == base).unwrap_or_else(|| {
                bases.push(base);
                bases.len() - 1
            });
            let rule = Rule {
                base: base.into(),
                prefix: setting.value.clone(),
                key,
                from: setting.from.clone(),
            };
            rules.push((nth, rule));
        }
        rules.sort_by_key(|(nth, _)| *nth);
        rules.into_iter().map(|(_, rule)| rule).collect()
    }
}

/// One `insteadOf` or `pushInsteadOf`: an address that starts with `prefix`
/// starts with `base` in its place.
struct Rule {
    base: String,
    prefix: String,
    key: &'static str,
    from: String,
}

impl Rule {
    /// The setting as a person finds it, with no secret that it holds.
    fn words(&self) -> String {
        let (base, prefix) = (without_user(&self.base), without_user(&self.prefix));
        format!("`url.{base}.{} = {prefix}` {}", self.key, self.from)
    }
}

/// `url` by the rule of the longest prefix, the first of equal ones; `None`
/// where no rule is for it.
fn rewritten(rules: &[Rule], url: &str) -> Option<At> {
    let mut best: Option<&Rule> = None;
    for rule in rules.iter().filter(|r| url.starts_with(&r.prefix)) {
        if best.is_none_or(|held| rule.prefix.len() > held.prefix.len()) {
            best = Some(rule);
        }
    }
    best.map(|rule| At {
        url: format!("{}{}", rule.base, &url[rule.prefix.len()..]),
        by: rule.words(),
    })
}

/// An address that git reaches, and the setting that it is by.
#[derive(Clone, Debug)]
struct At {
    url: String,
    by: String,
}

/// What a call to a remote does there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Does {
    Fetch,
    Push,
}

/// The way that one fetch or push takes to a remote, worked out once from
/// git's settings: git is given its addresses and works out none again.
#[derive(Clone, Debug)]
pub struct Way {
    remote: String,
    configured: String,
    does: Does,
    /// Where it goes: one address, or each that a push of the remote is for.
    to: Vec<At>,
    /// The remote's other settings, such as its proxy, by name.
    others: Vec<(String, String)>,
}

impl Way {
    /// The way to `remote` by `settings`: as `git remote get-url <remote>`
    /// gives it for a fetch, and as `git remote get-url --push --all <remote>`
    /// does for a push. Where sluice reaches the remote as an identity of its
    /// own, at `identity`, the way is what git makes of that address, with
    /// none of the remote's own settings.
    pub fn of(
        settings: &Settings,
        remote: &str,
        does: Does,
        identity: Option<&str>,
    ) -> Result<Way> {
        let configured = settings.configured(remote)?;
        let (urls, push_urls, by) = match identity {
            Some(url) => (
                vec![url.to_string()],
                Vec::new(),
                "the address of sluice's own identity there".to_string(),
            ),
            None => (
                settings.urls(remote, "url"),
                settings.urls(remote, "pushurl"),
                format!("`remote.{remote}.url`"),
            ),
        };
        let instead = settings.rules("insteadOf");
        let at = |url: &String, by: &str| {
            rewritten(&instead, url).unwrap_or_else(|| At {
                url: url.clone(),
                by: by.into(),
            })
        };
        let mut to: Vec<At> = match does {
            Does::Fetch => urls.iter().take(1).map(|u| at(u, &by)).collect(),
            Does::Push if !push_urls.is_empty() => {
                let by = format!("`remote.{remote}.pushurl`");
                push_urls.iter().map(|u| at(u, &by)).collect()
            }
            // `pushInsteadOf` is for a remote with no `pushurl`, and where it
            // is for one of its addresses git pushes to no other.
            Does::Push => {
                let push_instead = settings.rules("pushInsteadOf");
                let aliased = urls.iter().filter_map(|u| rewritten(&push_instead, u));
                let aliased: Vec<At> = aliased.collect();
                match aliased.is_empty() {
                    true => urls.iter().map(|u| at(u, &by)).collect(),
                    false => aliased,
                }
            }
        };
        let mut others = Vec::new();
        for setting in settings.of_remote(remote).filter(|_| identity.is_none()) {
            match setting.name.as_str() {
                "url" | "pushurl" => {}
                // git's other way to write a remote behind a helper.
                "vcs" => {
                    for at in &mut to {
                        at.url = format!("{}::{}", setting.value, at.url);
                        at.by = format!("`remote.{remote}.vcs`");
                    }
                }
                name => others.push((name.into(), setting.value.clone())),
            }
        }
        Ok(Way {
            remote: remote.into(),
            configured,
            does,
            to,
            others,
        })
    }

    /// Where it goes: the first address, which is a fetch's one.
    pub fn url(&self) -> &str {
        &self.to[0].url
    }

    /// Each address that it goes to.
    pub fn urls(&self) -> Vec<&str> {
        self.to.iter().map(|at| at.url.as_str()).collect()
    }

    /// The settings by which git takes this way at the remote named `name`: a
    /// name that is made for one call, so no rule of another setting is for
    /// it. Each address is git's own rewrite of a word that only these
    /// settings hold.
    pub(crate) fn pinned(&self, name: &str) -> Vec<(String, String)> {
        let mut pinned = vec![(format!("remote.{name}.url"), name.to_string())];
        for (nth, at) in self.to.iter().enumerate() {
            let word = match self.does {
                Does::Fetch => name.to_string(),
                Does::Push => {
                    let word = format!("{name}-{nth}");
                    pinned.push((format!("remote.{name}.pushurl"), word.clone()));
                    word
                }
            };
            pinned.push((format!("url.{}.insteadOf", at.url), word));
        }
        let others = self.others.iter();
        pinned.extend(others.map(|(key, value)| (format!("remote.{name}.{key}"), value.clone())));
        pinned
    }

    /// The address of the repository that it goes to; `None` where the remote
    /// has none, such as at a path. Refused where that is another repository
    /// than the remote's configured address names, with both addresses and
    /// the setting, and where nothing gives the host of an SSH address.
    ///
    /// `ssh` gives what `ssh -G` prints for a host. It is asked of an address
    /// that git goes to over SSH, and of the configured one only where its
    /// text names another repository than git goes to, as an alias does. So a
    /// computer with no ssh reads `git@github.com:acme/shop` that it reaches
    /// over HTTPS.
    pub fn repository(&self, ssh: Ssh<'_>) -> Result<Option<Address>> {
        let mut first: Option<Named> = None;
        for at in &self.to {
            let named = self.named(at, ssh)?;
            match &first {
                Some(first) if first.address != named.address => {
                    bail!("{}", self.refused(&first.words, &named.words, &at.by))
                }
                Some(_) => {}
                None => first = Some(named),
            }
        }
        Ok(first.and_then(|first| first.address))
    }

    /// The repository at `at`, as the configured address writes it. Refused
    /// where that names another, by its text and by what ssh says of it.
    fn named(&self, at: &At, ssh: Ssh<'_>) -> Result<Named> {
        let reached = Named::of(&at.url, ssh)?;
        if at.url == self.configured {
            return Ok(reached);
        }
        let mut by_text = None;
        if let Ok(written) = Named::written(&self.configured) {
            if written.address == reached.address {
                return Ok(written);
            }
            by_text = Some(self.refused(&written.words, &reached.words, &at.by));
        }
        let configured = Named::of(&self.configured, ssh).map_err(|why| match by_text {
            Some(refused) => why.context(refused),
            None => why,
        })?;
        if configured.address != reached.address {
            bail!(
                "{}",
                self.refused(&configured.words, &reached.words, &at.by)
            );
        }
        Ok(configured)
    }

    /// The words of a refusal: the remote is at `named`, and git goes to
    /// `reached`, by the setting `by`.
    fn refused(&self, named: &str, reached: &str, by: &str) -> String {
        let goes = match self.does {
            Does::Fetch => "fetches from",
            Does::Push => "pushes to",
        };
        format!(
            "{}'s address is {named}, and git {goes} {reached}, by {by}. sluice cannot take the \
             two for one repository, so this computer signs no result of it and counts none",
            self.remote
        )
    }
}

/// What `ssh -G` prints for a host, by the settings that git's own connection
/// reads.
pub type Ssh<'a> = &'a dyn Fn(&SshHost) -> Result<String>;

/// `ssh`, asked once for each host.
pub fn asked_once<'a>(ssh: Ssh<'a>) -> impl Fn(&SshHost) -> Result<String> + 'a {
    let said = std::cell::RefCell::new(BTreeMap::<SshHost, String>::new());
    move |host| {
        if let Some(said) = said.borrow().get(host) {
            return Ok(said.clone());
        }
        let answer = ssh(host)?;
        said.borrow_mut().insert(host.clone(), answer.clone());
        Ok(answer)
    }
}

/// The host of an SSH address, as git gives it to ssh.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SshHost {
    user: Option<String>,
    pub host: String,
    port: Option<String>,
}

impl SshHost {
    /// The arguments that ask ssh for the host's settings. The host is after
    /// `--`, so ssh takes no option from it.
    pub fn arguments(&self) -> Vec<String> {
        let mut arguments = vec!["-G".to_string()];
        if let Some(port) = &self.port {
            arguments.extend(["-p".into(), port.clone()]);
        }
        arguments.push("--".into());
        arguments.push(match &self.user {
            Some(user) => format!("{user}@{}", self.host),
            None => self.host.clone(),
        });
        arguments
    }

    /// Refused where git takes no such host, or reads another in its text.
    fn checked(&self) -> Result<()> {
        let texts = [Some(&self.host), self.user.as_ref()];
        for text in texts.into_iter().flatten() {
            let odd = |c: char| c == '%' || c.is_whitespace() || c.is_control();
            if text.is_empty() || text.starts_with('-') || text.contains(odd) {
                bail!("it is no name of a host");
            }
        }
        Ok(())
    }

    /// The host and path of the SSH address `url`; `None` for any other.
    fn of(url: &str) -> Option<(SshHost, String)> {
        let (authority, path) = match url.split_once("://") {
            Some((scheme, rest)) => {
                let scheme = scheme.to_ascii_lowercase();
                if !["ssh", "git+ssh", "ssh+git"].contains(&scheme.as_str()) {
                    return None;
                }
                let (authority, path) = rest.split_once('/').unwrap_or((rest, ""));
                (authority.to_string(), path)
            }
            // `[user@]host:path`, where nothing before the colon is a folder,
            // or `[user@][host:port]:path`.
            None => {
                let open = url
                    .find('[')
                    .filter(|at| *at == 0 || url[..*at].ends_with('@'));
                let colon = match open.and_then(|_| url.find("]:")) {
                    Some(at) => at + 1,
                    None => url.find(':')?,
                };
                let (authority, path) = (&url[..colon], &url[colon + 1..]);
                if authority.is_empty() || authority.contains('/') || path.starts_with(':') {
                    return None;
                }
                let inner = authority.replace(['[', ']'], "");
                let ported = open.is_some() && inner.matches(':').count() == 1;
                let authority = if ported { inner } else { authority.to_string() };
                (authority, path)
            }
        };
        let (user, at) = match authority.rsplit_once('@') {
            Some((user, at)) => {
                // git gives ssh no password.
                (Some(user.split(':').next().unwrap_or(user).to_string()), at)
            }
            None => (None, authority.as_str()),
        };
        let (host, port) = match at.strip_prefix('[').and_then(|at| at.split_once(']')) {
            Some((host, port)) => (host, port.strip_prefix(':')),
            None => match at.split_once(':') {
                Some((host, port)) => (host, Some(port)),
                None => (at, None),
            },
        };
        let port = port.filter(|p| !p.is_empty()).map(String::from);
        let host = SshHost {
            user,
            host: host.into(),
            port,
        };
        Some((host, path.trim_start_matches('/').to_string()))
    }
}

/// The hosts that a forge serves its repositories at over SSH on HTTPS's port,
/// each with the forge that it is with port 443, and only there. Timber holds
/// the same pairs.
const SSH_OVER_HTTPS: [(&str, &str); 3] = [
    ("ssh.github.com", "github.com"),
    ("altssh.gitlab.com", "gitlab.com"),
    ("altssh.bitbucket.org", "bitbucket.org"),
];

/// A repository as its address names it once ssh has said its host.
struct Named {
    address: Option<Address>,
    /// The address for a person, with no user or password, and the name that
    /// the SSH settings give the host, where they give one.
    words: String,
}

impl Named {
    fn of(url: &str, ssh: Ssh<'_>) -> Result<Named> {
        let Some((asked, path)) = SshHost::of(url) else {
            return Ok(Named::of_text(url));
        };
        let said = asked.checked().and_then(|()| ssh(&asked));
        let (host, port) = said.and_then(|said| host_and_port(&said)).map_err(|why| {
            anyhow!(
                "ssh does not say which host `{0}` is: {why:#}. So sluice cannot tell which \
                 repository is there, and this computer signs no result of it and counts none. \
                 Write the host's own name in place of `{0}`, and name the key for this \
                 repository alone: `git config core.sshCommand \"ssh -i <key> -o \
                 IdentitiesOnly=yes\"`",
                asked.host
            )
        })?;
        let written = asked.host.trim_end_matches('.');
        let alias = !written.eq_ignore_ascii_case(&host);
        if names_no_forge(&host) && !alias {
            bail!(
                "an SSH address of this repository is at `{host}`, which names no forge: \
                 another computer can have another server there. A signed address cannot be \
                 changed later, so this computer signs no result of this repository and counts \
                 none. Write the forge's name in place of `{0}`",
                asked.host
            );
        }
        if names_no_forge(&host) {
            bail!(
                "your SSH settings say that `{0}` is `{host}`, which names no forge: another \
                 computer can have another server there. A signed address cannot be changed \
                 later, so this computer signs no result of this repository and counts none. \
                 Give the forge its name in your SSH settings: `HostName <the forge's name>` \
                 for `{0}`",
                asked.host
            );
        }
        let mut named = Named::at(host, port, &path);
        if alias {
            let alias = format!(" (`{}` in your SSH settings)", asked.host);
            named.words.push_str(&alias);
        }
        Ok(named)
    }

    /// The repository that `url` names by its text alone, with nothing asked
    /// of ssh; refused where git takes no such host, and where the text names
    /// no forge, since ssh alone can say its name then.
    fn written(url: &str) -> Result<Named> {
        let Some((asked, path)) = SshHost::of(url) else {
            return Ok(Named::of_text(url));
        };
        asked.checked()?;
        if names_no_forge(&asked.host) {
            bail!("`{}` names no forge", asked.host);
        }
        let port = asked.port.as_deref().map_or(Ok(22), str::parse)?;
        Ok(Named::at(asked.host.to_ascii_lowercase(), port, &path))
    }

    /// The repository at `url`, which is no SSH address.
    fn of_text(url: &str) -> Named {
        let address = Address::of_remote(url);
        let words = address.as_ref().map(Address::to_string);
        Named {
            words: words.unwrap_or_else(|| without_user(url)),
            address,
        }
    }

    /// The repository at `path` of `host`, over SSH at `port`.
    fn at(host: String, port: u16, path: &str) -> Named {
        let forge = SSH_OVER_HTTPS.iter().find(|(ssh, _)| *ssh == host);
        let (host, port) = match forge {
            Some((_, forge)) if port == 443 => (forge.to_string(), 22),
            _ => (host, port),
        };
        let shown = match host.contains(':') {
            true => format!("[{host}]"),
            false => host.clone(),
        };
        let address = Address::of_remote(&match port {
            22 => format!("https://{shown}/{path}"),
            port => format!("https://{shown}:{port}/{path}"),
        });
        let words = match &address {
            Some(address) => address.to_string(),
            None => format!("{shown}:{path}"),
        };
        Named { address, words }
    }
}

/// Whether `host`, as ssh says it or as a remote writes it, is an IP address or
/// this computer's own name, as the address that is signed would read it:
/// `127.1` is an IP address there too.
fn names_no_forge(host: &str) -> bool {
    match url::Host::parse(host.trim_end_matches('.')) {
        Ok(url::Host::Domain(name)) => name == "localhost" || name.ends_with(".localhost"),
        Ok(_) => true,
        // An IPv6 address has no brackets here, and no name has a colon.
        Err(_) => host.contains(':'),
    }
}

/// The `hostname` and `port` that `ssh -G` printed.
fn host_and_port(said: &str) -> Result<(String, u16)> {
    let value = |key: &str| {
        let mut lines = said.lines().filter_map(|line| line.split_once(' '));
        lines
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v.trim())
    };
    let host = value("hostname").filter(|host| !host.is_empty());
    let host = host.ok_or_else(|| anyhow!("`ssh -G` printed no hostname"))?;
    let port = value("port").and_then(|port| port.parse().ok());
    let port = port.ok_or_else(|| anyhow!("`ssh -G` printed no port"))?;
    Ok((host.trim_end_matches('.').to_ascii_lowercase(), port))
}

/// `text`, an address or the start of one, with no user, password or query
/// where it has a scheme.
fn without_user(text: &str) -> String {
    let Some((scheme, rest)) = text.split_once("://") else {
        return text.to_string();
    };
    let rest = rest.split(['?', '#']).next().unwrap_or_default();
    let host = rest.find('/').unwrap_or(rest.len());
    let from = rest[..host].rfind('@').map_or(0, |at| at + 1);
    format!("{scheme}://{}", &rest[from..])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profiles::pushed_refs::fake::{plain, settings};
    use crate::scratch_repo::ScratchRepo;

    type Read = std::result::Result<Option<String>, String>;

    /// The address of the repository at `origin` of one with `config` in its
    /// settings, by the way of a push and of a fetch, where ssh says `hosts`:
    /// each a name, and the host and port that it is, or that ssh cannot say.
    fn address_by(name: &str, config: &str, hosts: &[(&str, Option<(&str, u16)>)]) -> Read {
        let (name, config) = (name.to_string(), config.to_string());
        let of = |(alias, is): &(&str, Option<(&str, u16)>)| {
            let said = is.map(|(host, port)| format!("hostname {host}\nport {port}\n"));
            (alias.to_string(), said)
        };
        let hosts: BTreeMap<String, Option<String>> = hosts.iter().map(of).collect();
        crate::in_kit(move |kit, _| {
            let repo = ScratchRepo::new(kit.state(), &name);
            repo.config(&config);
            let ssh = |host: &SshHost| match hosts.get(&host.host) {
                Some(said) => said.clone().ok_or_else(|| anyhow!("ssh is not there")),
                None => Ok(plain(host)),
            };
            let settings = settings(&repo.git_dir()).unwrap();
            let by = |does| Way::of(&settings, "origin", does, None)?.repository(&ssh);
            by(Does::Fetch)
                .and_then(|_| by(Does::Push))
                .map(|at| at.map(|at| at.to_string()))
                .map_err(|e| format!("{e:#}"))
        })
    }

    /// As [`address_by`], where the SSH settings name no host.
    fn address(name: &str, config: &str) -> Read {
        address_by(name, config, &[])
    }

    const SHOP: &str = "https://github.com/acme/shop";
    const ORIGIN: &str = "[remote \"origin\"]\n\turl = https://github.com/acme/shop.git\n";

    fn with(rules: &str) -> String {
        format!("{ORIGIN}{rules}")
    }

    fn at(url: &str) -> String {
        format!("[remote \"origin\"]\n\turl = {url}\n")
    }

    /// A rewrite that changes the way alone leaves the repository's address as
    /// it is configured.
    #[test]
    fn a_rewrite_to_another_way_is_no_difference() {
        for rules in [
            "",
            "[url \"git@github.com:\"]\n\tinsteadOf = https://github.com/\n",
            "[url \"ssh://git@github.com/\"]\n\tpushInsteadOf = https://github.com/\n",
            "[url \"ssh://git@ssh.github.com:443/\"]\n\tinsteadOf = https://github.com/\n",
            "[url \"https://ci:s3cret@GitHub.com/\"]\n\tinsteadOf = https://github.com/\n",
            "[url \"https://github.com/Acme/Shop\"]\n\tinsteadOf = https://github.com/acme/shop\n",
            "[remote \"origin\"]\n\tpushurl = git@github.com:acme/shop.git\n",
            "[url \"https://github.com/acme/site\"]\n\tinsteadOf = https://github.com/acme/site2\n",
            // The longest prefix is the one that git takes.
            "[url \"https://evil.example/\"]\n\tinsteadOf = https://\n\
             [url \"git@github.com:\"]\n\tinsteadOf = https://github.com/\n",
        ] {
            assert_eq!(
                address("ra-same", &with(rules)),
                Ok(Some(SHOP.to_string())),
                "{rules}"
            );
        }
        // SSH turned into HTTPS, as a computer with no SSH key has it.
        let into_https = "[url \"https://github.com/\"]\n\tinsteadOf = git@github.com:\n\
                          \tinsteadOf = ssh://git@github.com/\n";
        for url in [
            "git@github.com:acme/shop.git",
            "ssh://git@github.com/acme/shop.git",
        ] {
            let config = format!("{}{into_https}", at(url));
            assert_eq!(address("ra-https", &config), Ok(Some(SHOP.to_string())));
        }
    }

    /// A rewrite to another repository is refused, in a fetch or in a push,
    /// with both addresses and the setting.
    #[test]
    fn a_rewrite_to_another_repository_is_refused_with_both_addresses() {
        let site = "https://github.com/acme/site";
        for (rules, does, reached, by) in [
            (
                "[url \"https://github.com/acme/site\"]\n\
                 \tinsteadOf = https://github.com/acme/shop\n",
                "fetches from",
                site,
                "`url.https://github.com/acme/site.insteadOf = https://github.com/acme/shop` in ",
            ),
            (
                "[url \"git@github.com:acme/site\"]\n\
                 \tpushInsteadOf = https://github.com/acme/shop\n",
                "pushes to",
                site,
                "`url.git@github.com:acme/site.pushInsteadOf = https://github.com/acme/shop` in ",
            ),
            (
                "[remote \"origin\"]\n\tpushurl = https://github.com/acme/site\n",
                "pushes to",
                site,
                "`remote.origin.pushurl`",
            ),
            (
                "[remote \"origin\"]\n\turl = https://github.com/acme/site\n",
                "pushes to",
                site,
                "`remote.origin.url`",
            ),
            (
                "[url \"https://mirror.example/\"]\n\tinsteadOf = https://github.com/\n",
                "fetches from",
                "https://mirror.example/acme/shop",
                "`url.https://mirror.example/.insteadOf = https://github.com/` in ",
            ),
            (
                "[url \"https://github.com:8443/\"]\n\tinsteadOf = https://github.com/\n",
                "fetches from",
                "https://github.com:8443/acme/shop",
                "`url.https://github.com:8443/.insteadOf = https://github.com/` in ",
            ),
            (
                "[url \"/srv/git/\"]\n\tinsteadOf = https://github.com/\n",
                "fetches from",
                "/srv/git/acme/shop.git",
                "`url./srv/git/.insteadOf = https://github.com/` in ",
            ),
            (
                "[remote \"origin\"]\n\tvcs = hg\n",
                "fetches from",
                "hg::https://github.com/acme/shop.git",
                "`remote.origin.vcs`",
            ),
        ] {
            let said = address("ra-other", &with(rules)).unwrap_err();
            let start = format!("origin's address is {SHOP}, and git {does} {reached}, by {by}");
            assert!(said.starts_with(&start), "{said}\nis not\n{start}");
            assert!(
                said.contains("signs no result of it and counts none"),
                "{said}"
            );
            assert!(!said.contains("sshCommand"), "{said}");
        }
    }

    /// git looks for a prefix in the text as it is written, so a host in
    /// capitals is found by a rule that has them, and no rule in lowercase is
    /// for it.
    #[test]
    fn a_prefix_is_found_in_the_text_as_it_is_written() {
        let origin = at("https://GitHub.com:443/acme/shop");
        let rule = |prefix: &str| {
            format!("{origin}[url \"https://evil.example/\"]\n\tinsteadOf = {prefix}\n")
        };
        let said = address("ra-raw", &rule("https://GitHub.com:443/")).unwrap_err();
        assert!(said.contains("https://evil.example/acme/shop"), "{said}");
        let other = address("ra-raw-lower", &rule("https://github.com/"));
        assert_eq!(other, Ok(Some(SHOP.to_string())));
    }

    /// A name from the SSH settings is the host that ssh says, as a rewrite and
    /// as the remote itself, whose address never holds the name.
    #[test]
    fn an_alias_is_the_host_that_ssh_says() {
        let rule = with("[url \"git@gh-work:\"]\n\tinsteadOf = https://github.com/\n");
        for is in [
            ("github.com", 22),
            ("GitHub.com", 22),
            ("ssh.github.com", 443),
        ] {
            let hosts = [("gh-work", Some(is))];
            for config in [
                rule.clone(),
                at("git@gh-work:acme/shop"),
                at("ssh://git@gh-work/acme/shop.git"),
            ] {
                let read = address_by("ra-alias", &config, &hosts);
                assert_eq!(read, Ok(Some(SHOP.to_string())), "{config} at {is:?}");
            }
        }
        // `Host github.com` with GitHub's host for SSH on HTTPS's port.
        let hosts = [("github.com", Some(("ssh.github.com", 443)))];
        let into_ssh = with("[url \"git@github.com:\"]\n\tinsteadOf = https://github.com/\n");
        for config in [into_ssh, at("git@github.com:acme/shop")] {
            let read = address_by("ra-443", &config, &hosts);
            assert_eq!(read, Ok(Some(SHOP.to_string())), "{config}");
        }
    }

    /// A name from the SSH settings that is another host is another
    /// repository, and so is a port of its own, which is another server.
    #[test]
    fn an_alias_of_another_host_or_port_is_another_repository() {
        let rule = with("[url \"git@gh-work:\"]\n\tinsteadOf = https://github.com/\n");
        for (is, reached) in [
            (("evil.example", 22), "https://evil.example/acme/shop"),
            (("github.com", 2222), "https://github.com:2222/acme/shop"),
        ] {
            let said = address_by("ra-alias-other", &rule, &[("gh-work", Some(is))]);
            let said = said.unwrap_err();
            for part in [SHOP, &format!("{reached} (`gh-work` in your SSH settings)")] {
                assert!(said.contains(part), "{part} is not in: {said}");
            }
            assert!(!said.contains("sshCommand"), "{said}");
        }
    }

    /// A name that the SSH settings give an IP address or this computer itself
    /// is refused, as a rewrite and as the remote, and the words say to give
    /// the forge its name. A name that only holds such a text is a host.
    #[test]
    fn an_alias_of_an_ip_address_or_of_localhost_is_refused() {
        let rule = with("[url \"git@gh-work:\"]\n\tinsteadOf = https://github.com/\n");
        for is in [
            "10.0.0.5",
            "127.0.0.1",
            "127.1",
            "::1",
            "fe80::1%en0",
            "localhost",
            "LocalHost.",
            "forge.localhost",
        ] {
            for config in [rule.clone(), at("git@gh-work:acme/shop")] {
                let said = address_by("ra-ip", &config, &[("gh-work", Some((is, 2222)))]);
                let said = said.unwrap_err();
                let shown = is.trim_end_matches('.').to_ascii_lowercase();
                for part in [
                    &format!("`gh-work` is `{shown}`"),
                    "signs no result of this repository and counts none",
                    "`HostName <the forge's name>` for `gh-work`",
                ] {
                    assert!(said.contains(part), "{part} is not in: {said}");
                }
            }
        }
        // `Host github.com` through a tunnel of this computer's.
        let tunnel = [("github.com", Some(("localhost", 2222)))];
        let said = address_by("ra-ip-tunnel", &at("git@github.com:acme/shop"), &tunnel);
        assert!(said.unwrap_err().contains("`github.com` is `localhost`"));
        for is in ["localhost.example", "10.0.0.5.example"] {
            let hosts = [("gh-work", Some((is, 22)))];
            let read = address_by("ra-ip-name", &at("git@gh-work:acme/shop"), &hosts);
            assert_eq!(read, Ok(Some(format!("https://{is}/acme/shop"))));
        }
    }

    /// An SSH address that itself writes an IP address, in any form, or this
    /// computer's own name is refused, and the words say to write the forge's
    /// name. So it is where git goes there over HTTPS, and where a remote over
    /// HTTPS is sent there over SSH.
    #[test]
    fn an_ssh_address_at_an_ip_address_or_at_localhost_is_refused() {
        let refused = |config: &str, host: &str| {
            let said = address("ra-ip-own", config).unwrap_err();
            for part in [
                &format!("is at `{host}`, which names no forge"),
                "signs no result of this repository and counts none",
                "Write the forge's name in place of",
            ] {
                assert!(said.contains(part), "{part} is not in: {said}\n{config}");
            }
            assert!(!said.contains("your SSH settings say"), "{said}");
        };
        for (url, host) in [
            ("git@10.0.0.5:acme/shop", "10.0.0.5"),
            ("10.0.0.5:acme/shop", "10.0.0.5"),
            ("git@[10.0.0.5:2222]:acme/shop", "10.0.0.5"),
            ("ssh://git@10.0.0.5/acme/shop", "10.0.0.5"),
            ("ssh://git@10.0.0.5:443/acme/shop", "10.0.0.5"),
            ("ssh://git@127.1/acme/shop", "127.1"),
            ("ssh://git@167772165/acme/shop", "167772165"),
            ("ssh://git@0x0A000005/acme/shop", "0x0a000005"),
            ("ssh://git@[::1]/acme/shop", "::1"),
            ("git@[fe80::1]:acme/shop", "fe80::1"),
            ("ssh://git@[::ffff:10.0.0.5]:2222/a/b", "::ffff:10.0.0.5"),
            ("git@localhost:acme/shop", "localhost"),
            ("ssh://git@LocalHost./acme/shop", "localhost"),
            ("ssh://git@forge.localhost/acme/shop", "forge.localhost"),
        ] {
            refused(&at(url), host);
        }
        for host in ["10.0.0.5", "[::1]", "localhost", "localhost."] {
            let (ssh, https) = (format!("ssh://git@{host}/"), format!("https://{host}/"));
            let bare = host.trim_matches(['[', ']', '.']);
            for (from, to) in [(&ssh, &https), (&https, &ssh)] {
                let origin = at(&format!("{from}acme/shop"));
                let rule = format!("[url \"{to}\"]\n\tinsteadOf = {from}\n");
                refused(&format!("{origin}{rule}"), bare);
            }
        }
    }

    /// An IP address that the SSH settings give the forge's name is the forge,
    /// since ssh says the host. A remote over HTTPS is at the host that it
    /// says.
    #[test]
    fn an_ip_address_that_ssh_names_and_one_over_https_are_read() {
        let hosts = [("10.0.0.5", Some(("github.com", 22)))];
        let read = address_by("ra-ip-named", &at("git@10.0.0.5:acme/shop"), &hosts);
        assert_eq!(read, Ok(Some(SHOP.to_string())));
        let web = "https://10.0.0.5/acme/shop";
        assert_eq!(address("ra-ip-web", &at(web)), Ok(Some(web.to_string())));
    }

    /// A forge's host for SSH on HTTPS's port is the forge, with port 443 and
    /// for exactly that host. Every other host keeps its port in the address;
    /// 443 is HTTPS's own, which an address leaves out.
    #[test]
    fn a_forges_host_for_ssh_on_https_port_is_the_forge() {
        for (host, is) in [
            ("ssh.github.com:443", "github.com"),
            ("altssh.gitlab.com:443", "gitlab.com"),
            ("altssh.bitbucket.org:443", "bitbucket.org"),
            ("ssh.github.com", "ssh.github.com"),
            ("ssh.github.com:2222", "ssh.github.com:2222"),
            ("altssh.gitlab.com:22", "altssh.gitlab.com"),
            ("my.ssh.github.com:443", "my.ssh.github.com"),
            (
                "ssh.github.com.evil.example:443",
                "ssh.github.com.evil.example",
            ),
            ("github.com:2222", "github.com:2222"),
            ("forge.example:7999", "forge.example:7999"),
        ] {
            let config = at(&format!("ssh://git@{host}/acme/shop"));
            let named = Ok(Some(format!("https://{is}/acme/shop")));
            assert_eq!(address("ra-pairs", &config), named, "{host}");
        }
        // Over HTTPS the host is what it says.
        let web = at("https://ssh.github.com/acme/shop");
        let named = Ok(Some("https://ssh.github.com/acme/shop".to_string()));
        assert_eq!(address("ra-pairs-web", &web), named);
    }

    /// With no ssh, an SSH address that git reaches over HTTPS is the
    /// repository that both name, and one at another host is refused with both
    /// addresses. A name that only the SSH settings know is refused too: nothing
    /// says that it is the host that git goes to.
    #[test]
    fn an_ssh_address_that_git_reaches_over_https_needs_no_ssh() {
        let none = [("github.com", None), ("gh-work", None)];
        let https = |from: &str, to: &str| {
            format!(
                "{}[url \"{to}\"]\n\tinsteadOf = {from}\n",
                at(&format!("{from}acme/shop"))
            )
        };
        for from in [
            "git@github.com:",
            "ssh://git@GitHub.com/",
            "ssh://git@ssh.github.com:443/",
        ] {
            let read = address_by("ra-none", &https(from, "https://github.com/"), &none);
            assert_eq!(read, Ok(Some(SHOP.to_string())), "{from}");
        }
        let other = https("git@github.com:", "https://evil.example/");
        let said = address_by("ra-none-other", &other, &none).unwrap_err();
        for part in [SHOP, "https://evil.example/acme/shop", ".insteadOf = "] {
            assert!(said.contains(part), "{part} is not in: {said}");
        }
        let alias = https("git@gh-work:", "https://github.com/");
        let said = address_by("ra-none-alias", &alias, &none).unwrap_err();
        assert!(said.contains("which host `gh-work` is"), "{said}");
        let known = [("gh-work", Some(("github.com", 22)))];
        let read = address_by("ra-alias-https", &alias, &known);
        assert_eq!(read, Ok(Some(SHOP.to_string())));
    }

    /// A push to two addresses is to one repository or refused, though the
    /// remote's text names the one and what ssh says of it names the other.
    #[test]
    fn a_push_to_two_repositories_is_refused() {
        let config = format!(
            "{}\tpushurl = https://github.com/acme/shop\n\tpushurl = https://evil.example/acme/shop\n",
            at("git@github.com:acme/shop")
        );
        let hosts = [("github.com", Some(("evil.example", 22)))];
        let said = address_by("ra-two", &config, &hosts).unwrap_err();
        assert!(said.contains("https://evil.example/acme/shop"), "{said}");
    }

    /// Where ssh cannot say the host, the repository is refused, with the name
    /// and with a key for this repository alone as the way out.
    #[test]
    fn a_host_that_ssh_cannot_say_is_refused_with_its_name() {
        let rule = with("[url \"git@gh-work:\"]\n\tinsteadOf = https://github.com/\n");
        for config in [rule, at("git@gh-work:acme/shop")] {
            let said = address_by("ra-no-ssh", &config, &[("gh-work", None)]).unwrap_err();
            for part in [
                "which host `gh-work` is: ssh is not there",
                "signs no result of it and counts none",
                "git config core.sshCommand",
                "IdentitiesOnly=yes",
            ] {
                assert!(said.contains(part), "{part} is not in: {said}");
            }
            assert!(!said.contains("Host github.com"), "{said}");
        }
        for printed in [
            "",
            "hostname github.com\n",
            "port 22\n",
            "hostname \nport 22\n",
        ] {
            assert!(host_and_port(printed).is_err(), "{printed:?}");
        }
    }

    /// The text of a host is never an option of ssh: one that begins as an
    /// option is not asked for, and each other is after `--`.
    #[test]
    fn a_host_is_never_an_option_of_ssh() {
        for url in [
            "ssh://-oProxyCommand=x/acme/shop",
            "ssh://-l@github.com/acme/shop",
            "-oProxyCommand=x:acme/shop",
            "ssh://%2doProxyCommand=x/acme/shop",
            "ssh:///acme/shop",
        ] {
            let ssh = |_: &SshHost| -> Result<String> { panic!("ssh was asked of {url}") };
            assert!(Named::of(url, &ssh).is_err(), "{url}");
        }
        let arguments = |url: &str| SshHost::of(url).unwrap().0.arguments().join(" ");
        for (url, asked) in [
            ("git@gh-work:acme/shop", "-G -- git@gh-work"),
            ("gh-work:acme/shop", "-G -- gh-work"),
            (
                "ssh://git@forge.example:7999/a/b",
                "-G -p 7999 -- git@forge.example",
            ),
            ("git+ssh://[::1]:7999/a/b", "-G -p 7999 -- ::1"),
            (
                "git@[forge.example:7999]:a/b",
                "-G -p 7999 -- git@forge.example",
            ),
            ("git@[::1]:a/b", "-G -- git@::1"),
        ] {
            assert_eq!(arguments(url), asked, "{url}");
        }
        for url in [
            "https://github.com/a/b",
            "/srv/a:b",
            "./a:b",
            "hg::ssh://a/b",
            "a",
        ] {
            assert_eq!(SshHost::of(url), None, "{url}");
        }
    }

    /// No user, password or token of an address or a setting is in the words.
    #[test]
    fn a_refusal_holds_no_secret() {
        let config = "[remote \"origin\"]\n\turl = https://ci:s3cret@github.com/acme/shop\n\
                      [url \"https://ci:s3cret@github.com/acme/site?t=s3cret\"]\n\
                      \tinsteadOf = https://ci:s3cret@github.com/acme/shop\n";
        let said = address("ra-secret", config).unwrap_err();
        assert!(said.contains("https://github.com/acme/site"), "{said}");
        assert!(!said.contains("s3cret") && !said.contains("ci:"), "{said}");
    }

    /// A path has no address, and neither has one that is rewritten to another
    /// path. A path that is rewritten to a forge's repository is refused.
    #[test]
    fn a_path_has_no_address() {
        let origin = at("/srv/git/shop.git");
        assert_eq!(address("ra-path", &origin), Ok(None));
        let moved = format!("{origin}[url \"/mnt/git/\"]\n\tinsteadOf = /srv/git/\n");
        assert_eq!(address("ra-path-moved", &moved), Ok(None));
        let hosted =
            format!("{origin}[url \"https://github.com/acme/\"]\n\tinsteadOf = /srv/git/\n");
        let said = address("ra-path-hosted", &hosted).unwrap_err();
        assert!(said.contains("/srv/git/shop.git"), "{said}");
        assert!(address("ra-none", "").unwrap_err().contains("has no url"));
    }

    /// The settings that `git config --list --null --show-origin` prints: a
    /// value of many lines is whole, a setting with no value is empty, and a
    /// subsection keeps its dots and its case.
    #[test]
    fn the_settings_are_read_as_git_prints_them() {
        let printed = b"file:/h/.gitconfig\0url.https://A.test/.insteadof\nb:\nc\0\
                        command line:\0remote.origin.url\nhttps://a.test/x\0\
                        file:.git/config\0core.bare\0";
        let settings = Settings::read(printed);
        let rule = &settings.rules("insteadOf")[0];
        assert_eq!(
            (rule.base.as_str(), rule.prefix.as_str()),
            ("https://A.test/", "b:\nc")
        );
        assert!(
            rule.words().ends_with("in /h/.gitconfig"),
            "{}",
            rule.words()
        );
        assert_eq!(settings.configured("origin").unwrap(), "https://a.test/x");
        assert_eq!(settings.value("core", "bare"), Some(""));
        assert_eq!(settings.0[1].from, "in git's environment");
    }
}
