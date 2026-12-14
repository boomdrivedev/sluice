# The host settings module's file, over options.nix evaluated alone: each of
# settings.nix's cases renders the text of its file under nix/tests/files,
# byte for byte; a key the module does not declare is written as given; a
# value the file cannot hold fails, naming its option; a key in the store, a
# key's text or a key given as a Nix path fails evaluation; so does a forge
# credential given as a string or holding a token's text; each telemetry
# option says its unit and values; and each clones and conflicts option says
# its default.
t:
let
  inherit (t) lib;
  settings = import ./settings.nix;
  pkgs = t.inputs.nixpkgs.legacyPackages.x86_64-linux;

  # options.nix enabled with `given`, beside a system's `assertions`.
  evaluation =
    given:
    lib.evalModules {
      modules = [
        (import ../modules/options.nix { inherit (t.outputs) packages; })
        {
          options.assertions = lib.mkOption {
            type = lib.types.listOf lib.types.unspecified;
            default = [ ];
          };
        }
        {
          _module.args = { inherit pkgs; };
          services.sluice = {
            enable = true;
            settings = given;
          };
        }
      ];
    };
  evaluated = given: (evaluation given).config;

  # The description of `settings.telemetry.<name>`, from the evaluated
  # module's options.
  telemetry =
    ((evaluation { }).options.services.sluice.settings.type.getSubOptions [ ])
    .telemetry.type.getSubOptions
      [ ];
  describes =
    name: words:
    lib.concatMap (
      w:
      t.expect (lib.hasInfix w
        telemetry.${name}.description
      ) "settings.telemetry.${name}'s description says no ${w}: ${telemetry.${name}.description}"
    ) words;

  # The description of `settings.<table>.<name>`, `table` one of `clones`
  # and `conflicts`, from the evaluated module's options.
  optionsOf =
    table:
    ((evaluation { }).options.services.sluice.settings.type.getSubOptions [ ])
    .${table}.type.getSubOptions
      [ ];
  describesIn =
    table: name: words:
    lib.concatMap (
      w:
      t.expect (lib.hasInfix w
        (optionsOf table).${name}.description
      ) "settings.${table}.${name}'s description says no ${w}: ${(optionsOf table).${name}.description}"
    ) words;

  # The messages of the assertions `given` fails.
  failures = given: map (a: a.message) (lib.filter (a: !a.assertion) (evaluated given).assertions);
  says = given: words: lib.hasInfix words (toString (failures given));

  # The text the module writes for `given`.
  text = given: (evaluated given).services.sluice.text;

  # The text of `name`'s settings, held to its file.
  rendersAs =
    name:
    t.expect (text settings.${name} == builtins.readFile ./files/${name}.toml)
      "${name}'s settings render ${
        builtins.toJSON (text settings.${name})
      }, not nix/tests/files/${name}.toml"
    ++
      t.expect (failures settings.${name} == [ ])
        "${name}'s settings fail: ${toString (failures settings.${name})}";

  # A float, which no key of the file takes. Evaluation can catch a
  # failure but not read its words, so the words are read from the
  # renderer imported with its `throw` writing them into the text.
  float = {
    runs.share = 1.5;
  };
  cannot = builtins.tryEval (builtins.seq (text float) true);
  shown = builtins.scopedImport { throw = words: "<failure: ${words}>"; } ../modules/toml.nix {
    inherit lib;
  } (evaluated float).services.sluice.settings;

  # A key under the store directory, a key's text, and a key given as a
  # Nix path value: a file that is there, so that the option's type alone
  # can refuse it.
  inStore = table: {
    ${table}.key = "${builtins.storeDir}/0000000000000000000000000000000-app.pem";
  };
  keyText = {
    signing.key = "-----BEGIN OPENSSH PRIVATE KEY-----";
  };
  nixPath = builtins.tryEval (
    builtins.seq (evaluated { forge.key = ./settings.nix; }).services.sluice.settings.forge.key true
  );

  # A credential command written as a shell line, which the option's type
  # refuses, naming the option; and one holding a token's text.
  shellLine = builtins.tryEval (
    builtins.seq
      (evaluated {
        forge.credential = "token-helper --app sluice";
      }).services.sluice.settings.forge.credential
      true
  );
  tokenText = {
    forge.credential = [
      "/opt/forge/bin/token-helper"
      "ghs_notarealtoken"
    ];
  };

  refused =
    given: option: words:
    t.expect (failures given != [ ]) "${option} evaluates"
    ++ lib.concatMap (
      w: t.expect (says given w) "the failure names no ${w}: ${toString (failures given)}"
    ) ([ option ] ++ words);
in
{
  "No settings" =
    rendersAs "empty"
    ++ t.expect (
      lib.length (lib.splitString "\n" (text settings.empty)) == 2
    ) "the empty settings render more than the header: ${builtins.toJSON (text settings.empty)}";

  "Every key" = rendersAs "every";

  "A key the module does not declare" =
    let
      given = {
        runs = {
          later = "soon";
          max = 1;
        };
      };
    in
    t.expect (lib.hasInfix ''
      [runs]
      later = "soon"
      max = 1
    '' (text given)) "the file's [runs] is not later, then max: ${builtins.toJSON (text given)}";

  "A value the file cannot hold" =
    t.expect (!cannot.success) "a file with settings.runs.share = 1.5 evaluates"
    ++ t.expect (lib.hasInfix "<failure: services.sluice.settings.runs.share is a float" shown) "the failure names no services.sluice.settings.runs.share: ${builtins.toJSON shown}";

  "A forge key in the store" = refused (inStore "forge") "services.sluice.settings.forge.key" [
    "Nix store, which every user reads"
  ];

  "A signing key in the store" = refused (inStore "signing") "services.sluice.settings.signing.key" [
    "Nix store, which every user reads"
  ];

  "A key's text" = refused keyText "services.sluice.settings.signing.key" [
    "no path"
    "Nix store, which every user reads"
  ];

  "The telemetry options say their units and values" =
    describes "logs" [
      "off"
      "summary"
      "tail"
    ]
    ++ describes "logs_tail_bytes" [
      "bytes"
      "65536"
    ]
    ++ describes "collector" [
      "http://"
      "send = true"
    ]
    ++ describes "send" [
      "false"
      "collector"
    ];

  "The clones and conflicts options say their defaults" =
    describesIn "clones" "root" [
      "~/"
      "[host] clones"
    ]
    ++ describesIn "clones" "refresh" [ "false" ]
    ++ describesIn "clones" "refresh_interval" [
      "\"5m\""
      "\"1m\""
    ]
    ++ describesIn "conflicts" "early_check" [
      "true"
      "false"
    ]
    ++ describesIn "conflicts" "early_check_interval" [
      "\"5m\""
      "\"1m\""
    ];

  "A key given as a Nix path" = t.expect (
    !nixPath.success
  ) "services.sluice.settings.forge.key evaluates as the Nix path ./settings.nix";

  "A forge credential command" = rendersAs "credential";

  "A token's text in the credential" = refused tokenText "services.sluice.settings.forge.credential" [
    "Nix store, which every user reads"
  ];

  "A credential given as a string" = t.expect (
    !shellLine.success
  ) "services.sluice.settings.forge.credential evaluates as the string \"token-helper --app sluice\"";
}
