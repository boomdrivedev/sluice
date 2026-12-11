# The nix-darwin module, darwinModules.default: services.sluice's file
# linked at ~/.config/sluice/config.toml for nix-darwin's primary user, the
# user who runs sluice, and sluice in the system profile
# (`sluices-flake-module-writes-the-hosts-own-settings-alone`). sluice reads
# the file at its next command, so the module adds no agent, no daemon and
# nothing else for sluice to run, but the agent that keeps `sluice daemon`
# running where the host sets `services.sluice.daemon.enable`: a launchd
# agent of the primary user's login, since nix-darwin installs user agents
# for that user alone, as Boomdrive's runner's agent is kept. Once the Nix
# store is mounted, it runs the system profile's sluice, where the module
# installs its package, or the one its PATH finds where the package is null,
# holding the job's own process by exec. nix-darwin loads its agents before
# it links /run/current-system, so the agent waits until the switch has put
# its program in place. The agent's line names no package,
# so a new package changes no agent and nix-darwin reloads none: the
# activation has the running daemon start afresh as the new sluice, which
# keeps its runs.
{ packages }:
{
  config,
  lib,
  pkgs,
  ...
}:
let
  cfg = config.services.sluice;
  file = pkgs.writeText "sluice-config.toml" cfg.text;

  user = config.system.primaryUser;
  home = if user == null then null else config.users.users.${user}.home or null;

  # The daemon's line: once the store's volume is mounted and its program is
  # in place, the system profile's sluice, or the PATH's where the package is
  # null, by exec, so a stop's signal reaches it. nix-darwin loads its agents
  # before it links /run/current-system, its activation's last step, so at a
  # Mac's first switch the agent waits until the switch has put its program
  # in place, says once in its log what it waits for, and checks again once a
  # second (`sluices-agent-on-a-mac-starts-once-the-switch-has-put-sluice-in-place@9f30f71b601e`).
  program = if cfg.package == null then "sluice" else "/run/current-system/sw/bin/sluice";
  inPlace =
    if cfg.package == null then
      "command -v sluice >/dev/null"
    else
      "[ -x ${lib.escapeShellArg program} ]";
  waitingFor =
    if cfg.package == null then "sluice on the PATH" else "${program}, which a switch puts in place";
  daemonLine = "/bin/wait4path /nix/store && if ! ${inPlace}; then echo ${lib.escapeShellArg "sluice daemon: waiting for ${waitingFor}"}; until ${inPlace}; do sleep 1; done; fi && exec ${lib.escapeShellArg program} daemon";

  # The hand-over's program: the system profile's sluice of the system that
  # the activation activates, or the PATH's where the package is null.
  handOverProgram = if cfg.package == null then "sluice" else ''"$systemConfig/sw/bin/sluice"'';

  # The profiles, then the operating system's folders: never a package's
  # own folder, so the daemon and a person's shell run one copy of each
  # tool.
  path = [
    "/etc/profiles/per-user/${user}/bin"
    "${home}/.nix-profile/bin"
    "${home}/.local/state/nix/profile/bin"
    "/run/current-system/sw/bin"
    "/nix/var/nix/profiles/default/bin"
    "/usr/local/bin"
    "/usr/bin"
    "/bin"
    "/usr/sbin"
    "/sbin"
  ];
in
{
  imports = [ (import ./options.nix { inherit packages; }) ];

  config = lib.mkIf cfg.enable {
    system.requiresPrimaryUser = [ "services.sluice.enable" ];

    assertions = [
      {
        assertion = user == null || home != null;
        message = "services.sluice links ~/.config/sluice/config.toml for nix-darwin's primary user ${toString user}, whose home users.users.${toString user}.home is not set: set it, as the home the file is linked in.";
      }
    ];

    environment.systemPackages = lib.optional (cfg.package != null) cfg.package;

    # Activation runs as root, with root's HOME, so the link is made as the
    # primary user under their own home. A link that fails says why and
    # stops nothing else of the system's activation.
    # With the daemon on, the daemon that runs another sluice than the
    # profile's starts afresh as the profile's, keeping its runs, in place
    # of a restart. postActivation runs before nix-darwin links
    # /run/current-system, so the hand-over names the system that the
    # activation activates, by the activation's own $systemConfig, which
    # the activation's shell expands: the text holds no store path, so it
    # is the same for every package. With no package, the hand-over runs
    # the sluice its PATH finds.
    system.activationScripts.postActivation.text = ''
      sudo --user=${lib.escapeShellArg user} -- /usr/bin/env HOME=${lib.escapeShellArg home} /bin/sh ${./activate.sh} link ${file} || true
    ''
    + lib.optionalString cfg.daemon.enable ''
      sudo --user=${lib.escapeShellArg user} -- /usr/bin/env HOME=${lib.escapeShellArg home} PATH=${lib.escapeShellArg (lib.concatStringsSep ":" path)} ${handOverProgram} hand-over || true
    '';

    launchd.user.agents.sluice = lib.mkIf cfg.daemon.enable {
      serviceConfig = {
        ProgramArguments = [
          "/bin/sh"
          "-c"
          daemonLine
        ];
        RunAtLoad = true;
        KeepAlive = true;
        # A daemon that exits is started again no more than twice a minute.
        ThrottleInterval = 30;
        ProcessType = "Interactive";
        # A stop ends the job's process group: the daemon ends its runs as
        # it stops, and launchd ends what is left of the group
        # (`sluices-runs-end-with-its-host-process@e814b716f3b1`).
        AbandonProcessGroup = false;
        # The time its tasks are given to finish their rounds, and a margin.
        ExitTimeOut = 75;
        EnvironmentVariables = {
          HOME = home;
          PATH = lib.concatStringsSep ":" path;
        };
        # What it says before it holds the host and sends its output to
        # the host process's log.
        StandardOutPath = "${home}/Library/Logs/sluice-daemon.log";
        StandardErrorPath = "${home}/Library/Logs/sluice-daemon.log";
      };
    };
  };
}
