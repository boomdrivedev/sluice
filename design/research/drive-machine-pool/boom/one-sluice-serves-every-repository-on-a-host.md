A host runs sluice once for all of its repositories. The set keeps one `sluice daemon` running on a host. sluice starts its own host process where none runs, and that process serves every repository that it is asked about (`the-service-manager-starts-each-resident`, `an-idle-host-process-ends`). Nothing that a host installs names one repository for sluice to serve. A repository is served when a command asks about it: a submit, a wait, an overview or a pull request's intake. A repository is served too when a drive that the host keeps registers it, so a host where no command runs, such as a machine of a pool of hosts, takes that repository's runs.

One client's boxes ran a service of `sluice run` for each repository, each set up by name, and each kept a pass of its own repository going. A host with more repositories then ran more services, and an operator configured each one.

More than one host process on a host stays allowed (`sluice-never-limits-a-host-to-one-host-process`). Each one serves every repository, and none is set up for one repository.

Breaks the rule:
- a service, a unit or an agent of sluice that a host runs for one repository
- a setting of the host that lists the repositories that sluice serves
- a `sluice run` that a host's service manager keeps running
- a host that takes no run of a repository that its drives register, because no command asked about the repository

Does not break it:
- a repository's own policy, `.config/sluice.toml`, which the repository holds
- a second host process that serves every repository, for scale
- a person who runs `sluice run` by hand in a repository
- the registered repositories that a drive's `host.toml` lists, which the cloud writes and no operator sets
