# nix:test: no file of the tree carries sluice's version, and the package
# names none: it gives its build the flake's revision as SLUICE_REVISION
# and no SLUICE_VERSION
# (`a-build-names-its-revision-and-takes-nothing-from-outside-its-tree`).
# nix/check.sh evaluates with SLUICE_VERSION and SLUICE_REVISION exported,
# so a flake that read the builder's environment would give those. And
# `withVersion` gives the package at a version, its files copied and the
# version written beside the binaries, compiling nothing, and refuses what
# is not three release numbers
# (`a-tool-reads-its-version-from-the-package-that-installed-it`).
t:
let
  inherit (t)
    lib
    outputs
    self
    systems
    ;
  revision = self.rev or self.dirtyRev or "unknown";

  # What fails of a system's package, which names no version.
  unversioned =
    system:
    let
      package = outputs.packages.${system}.default;
      attrs = package.drvAttrs;
      given = attrs.SLUICE_REVISION or (attrs.env or { }).SLUICE_REVISION or null;
    in
    t.expect (
      !(package ? version)
    ) "packages.${system}.default gives the version ${package.version or ""}"
    ++
      t.expect (given == revision)
        "packages.${system}.default hands its build SLUICE_REVISION ${toString given}, where the flake's revision is ${revision}"
    ++ t.expect (
      !(attrs ? SLUICE_VERSION || (attrs.env or { }) ? SLUICE_VERSION)
    ) "packages.${system}.default hands its build SLUICE_VERSION";

  # What fails of a system's package at a version.
  versioned =
    system:
    let
      package = outputs.packages.${system}.default;
      at = package.withVersion "98.76.54";
      refused = builtins.tryEval (package.withVersion "0.88").drvPath;
      # Read as text: a pattern may refer to no store path.
      script = builtins.unsafeDiscardStringContext (at.buildCommand or "");
      copies = builtins.unsafeDiscardStringContext "cp -R ${package} \"$out\"";
    in
    t.expect (
      at.version == "98.76.54"
    ) "withVersion \"98.76.54\" on ${system} gives the version ${at.version}"
    ++ t.expect (at.pname == "sluice") "withVersion on ${system} gives the package ${at.pname}"
    ++ t.expect (lib.hasInfix copies script) "withVersion on ${system} copies not the package: ${script}"
    ++ t.expect (lib.hasInfix "printf '%s\\n' '98.76.54' > \"$out/bin/sluice.version\"" script) "withVersion on ${system} writes not 98.76.54 to bin/sluice.version: ${script}"
    ++ t.expect (!(at.drvAttrs ? cargoDeps)) "withVersion on ${system} compiles sluice again"
    ++ t.expect (!refused.success) "withVersion \"0.88\" on ${system} gives a package";
in
{
  "The package names no version" = lib.concatMap unversioned systems;
  "withVersion writes the version beside the binaries" = lib.concatMap versioned systems;
}
