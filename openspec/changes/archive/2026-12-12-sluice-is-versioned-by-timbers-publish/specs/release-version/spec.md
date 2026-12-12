## REMOVED Requirements

### Requirement: Main's tree names no release

**Reason**: No file of the tree carries a version, not even `0.0.0`
(`no-file-of-a-tree-carries-a-version@05cb6ae7f0ac`).
**Migration**: `versioning`'s "No file of the tree carries sluice's
version". `root:versions` now fails a manifest that gives any version.

### Requirement: The marketplace names no version

**Reason**: It is one case of the rule that no file of the tree carries
a version.
**Migration**: `versioning`'s "No file of the tree carries sluice's
version" names the marketplace's entries.

### Requirement: Every plugin manifest is among the files the writer writes

**Reason**: No writer writes a version into the tree any more, so no
manifest is listed for one.
**Migration**: None. `set-version.sh` is removed.

### Requirement: set-version.sh writes a release's version into every file that carries sluice's version

**Reason**: No commit writes a version
(`a-versions-tag-names-the-commit-that-main-landed@ade12a012b73`).
timber writes the version into each package it packs.
**Migration**: An installer that takes a version's tag uses the flake's
`withVersion` (`versioning`).

### Requirement: A build takes sluice's version from its tree alone

**Reason**: A binary names its revision and its build, never a version
(`a-build-names-its-revision-and-takes-nothing-from-outside-its-tree@07614aabced1`).
**Migration**: `versioning`'s "sluice --version names its revision and
its build", "The flake's package names no version" and "A running sluice
reads its version from its package".

### Requirement: A release's tag names a release commit cut from the pushed commit

**Reason**: A version's tag names a commit that `main` landed, and timber
makes it
(`a-versions-tag-names-the-commit-that-main-landed@ade12a012b73`).
**Migration**: `versioning`'s "Only timber names, tags and releases a
version", and `releases`' "Main's publish job publishes and follows each
landing".

### Requirement: Nothing of a release reaches main, and no tag moves

**Reason**: sluice's CI makes no release. timber tags the landed commit.
**Migration**: `versioning`'s "Only timber names, tags and releases a
version", and `releases`' "Main's publish job publishes and follows each
landing".

### Requirement: A release's binaries are built from the tree its tag names, with nothing given

**Reason**: timber publishes the bytes that the gate built, and no job of
sluice's CI builds a release.
**Migration**: `releases`' "Each archive is built on its own system" and
"Main's gate requires the archives, built on the pool".

### Requirement: CI reckons the next release from the newest tag by version

**Reason**: git-cliff, in timber's publish, names each version
(`a-version-is-timbers-name-for-a-landing-and-beta-and-stable-share-it@d130dd4a3ec3`).
**Migration**: None in sluice. `release-preview` still shows git-cliff's
next version and notes under `cliff.toml`.

### Requirement: Two pushes never reckon one tag

**Reason**: sluice's CI reckons no version.
**Migration**: None.
