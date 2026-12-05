{
  description = "multipile's diagrams: a .diagram file read, built into self-contained HTML, and rendered with takumi";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
    crane.url = "github:ipetkov/crane";
  };

  outputs =
    {
      self,
      nixpkgs,
      rust-overlay,
      crane,
    }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
        "x86_64-darwin"
        "aarch64-darwin"
      ];
      forAll =
        f:
        nixpkgs.lib.genAttrs systems (
          system:
          let
            pkgs = import nixpkgs {
              inherit system;
              overlays = [ rust-overlay.overlays.default ];
            };
            # One Rust for building, checking and working here.
            toolchain = pkgs.rust-bin.stable."1.99.1".default.override {
              extensions = [
                "clippy"
                "rustfmt"
                "rust-src"
              ];
            };
            craneLib = (crane.mkLib pkgs).overrideToolchain toolchain;
            src = pkgs.lib.cleanSourceWith {
              src = ./.;
              # The crates read more than Cargo's own files: the fonts they
              # embed and their licence, the cases the tests run, and the
              # Markdown the docs include, and the styles and script the
              # report's page embeds.
              filter =
                path: type:
                (craneLib.filterCargoSources path type)
                || pkgs.lib.hasSuffix ".diagram" path
                || pkgs.lib.hasSuffix ".woff2" path
                || pkgs.lib.hasSuffix ".txt" path
                || pkgs.lib.hasSuffix ".md" path
                # The Mermaid each case is written as, which its tests and
                # the mermaid-parses check read.
                || pkgs.lib.hasSuffix ".mmd" path
                # The report's page: its styles and its script.
                || pkgs.lib.hasSuffix ".css" path
                || pkgs.lib.hasSuffix ".js" path;
            };
            # Mermaid, which the report's page embeds to draw each case's
            # Mermaid: the release mermaid-cli draws with in the
            # mermaid-parses check, so the two draw the same.
            mermaid =
              pkgs.runCommand "mermaid-12.0.0"
                {
                  src = pkgs.fetchurl {
                    url = "https://registry.npmjs.org/mermaid/-/mermaid-12.0.0.tgz";
                    hash = "sha256-ffHn3lctJup6yl6qew539cqstjVnAG9Ad8J1PXMP/Z0=";
                  };
                }
                ''
                  tar -xzf $src -C $TMPDIR
                  mkdir -p $out
                  cp $TMPDIR/package/dist/mermaid.min.js $TMPDIR/package/LICENSE $out/
                '';
            common = {
              # The report's build embeds it.
              DIAGRAM_REPORT_MERMAID = "${mermaid}/mermaid.min.js";
              inherit src;
              strictDeps = true;
              pname = "diagrams";
              version = "0.1.0";
              # `nix run` runs the diagram command.
              meta.mainProgram = "diagram";
            };
            cargoArtifacts = craneLib.buildDepsOnly common;
            # Every crate built, with every test run: the diagram command,
            # and the report's.
            diagrams = craneLib.buildPackage (common // { inherit cargoArtifacts; });
            # Every case as one page, to look at while developing:
            # index.html, the same byte for byte for the same cases.
            report = pkgs.runCommand "diagram-report" { } ''
              mkdir -p $out
              ${diagrams}/bin/diagram-report --cases ${src}/crates/pipeline/cases -o $out/index.html
            '';
            # The cases as data, for another repository's tests: every case
            # file and cases.json, which lists them. cases.nix says its
            # shape. It is the same on every system.
            cases = pkgs.callPackage ./cases.nix { };
          in
          f {
            inherit
              mermaid
              pkgs
              toolchain
              craneLib
              common
              cargoArtifacts
              cases
              diagrams
              report
              ;
          }
        );
    in
    {
      packages = forAll (
        {
          cases,
          diagrams,
          report,
          ...
        }:
        {
          # The diagram command, built with every test run.
          default = diagrams;
          inherit cases report;
        }
      );

      checks = forAll (
        {
          pkgs,
          craneLib,
          common,
          cargoArtifacts,
          cases,
          diagrams,
          report,
          ...
        }:
        {
          # The same derivation as packages.default, so it is built once.
          build = diagrams;
          # The page of every case is made, whatever a case holds.
          inherit report;
          test = craneLib.cargoTest (common // { inherit cargoArtifacts; });
          clippy = craneLib.cargoClippy (
            common
            // {
              inherit cargoArtifacts;
              cargoClippyExtraArgs = "--workspace --all-targets -- --deny warnings";
            }
          );
          fmt = craneLib.cargoFmt { inherit (common) src pname version; };
          # Building the cases refuses a case that is malformed. This holds
          # what was built to the files: the manifest lists every file the
          # directory holds, and holds every file it lists.
          cases = pkgs.runCommand "diagram-cases-check" { nativeBuildInputs = [ pkgs.jq ]; } ''
            cd ${cases}
            jq -r '.cases[] | .path // (.before, .after)' cases.json | sort > $TMPDIR/listed
            find . -type f ! -path ./cases.json | sed 's|^\./||' | sort > $TMPDIR/held
            if ! diff $TMPDIR/listed $TMPDIR/held; then
              echo "cases.json and the files beside it differ: < is listed only, > is a file only" >&2
              exit 1
            fi
            for kind in valid invalid diff; do
              jq -e --arg kind "$kind" 'any(.cases[]; .kind == $kind)' cases.json > /dev/null \
                || { echo "cases.json lists no $kind case" >&2; exit 1; }
            done
            touch $out
          '';
        }
        # Every Mermaid the writer is held to parses with Mermaid, as
        # nixpkgs' mermaid-cli brings it, in the headless browser it
        # bundles: only on Linux, where that browser is built.
        // pkgs.lib.optionalAttrs pkgs.stdenv.hostPlatform.isLinux {
          mermaid-parses =
            pkgs.runCommand "diagram-mermaid-parses"
              {
                nativeBuildInputs = [ pkgs.mermaid-cli ];
                # The browser measures text with a font, and the sandbox
                # has none: without one, a sequence is not drawn.
                FONTCONFIG_FILE = pkgs.makeFontsConf { fontDirectories = [ pkgs.dejavu_fonts ]; };
              }
              ''
                export HOME=$TMPDIR
                echo '{"args": ["--no-sandbox"]}' > $TMPDIR/puppeteer.json
                mmdc --version
                # Every file a block of one Markdown file, drawn in one
                # browser: a browser for each file takes minutes.
                files=$(cd ${common.src} && find crates/mermaid/tests/expected -name '*.mmd' | sort)
                for file in $files; do
                  printf '%s\n\n```mermaid\n' "$file"
                  cat "${common.src}/$file"
                  printf '```\n\n'
                done > $TMPDIR/all.md
                mkdir $TMPDIR/out
                if ! mmdc -q -p $TMPDIR/puppeteer.json -i $TMPDIR/all.md -o $TMPDIR/out/all.md; then
                  # Name each file that does not parse.
                  for file in $files; do
                    mmdc -q -p $TMPDIR/puppeteer.json -i "${common.src}/$file" -o $TMPDIR/one.svg \
                      || echo "does not parse: $file" >&2
                  done
                  exit 1
                fi
                drawn=$(ls $TMPDIR/out/*.svg | wc -l)
                echo "$drawn of $(echo "$files" | wc -l) files drawn"
                [ "$drawn" = "$(echo "$files" | wc -l)" ]
                touch $out
              '';
        }
      );

      devShells = forAll (
        {
          pkgs,
          toolchain,
          mermaid,
          ...
        }:
        {
          default = pkgs.mkShell {
            packages = [ toolchain ];
            # The report's build embeds Mermaid from here, as the flake's does.
            DIAGRAM_REPORT_MERMAID = "${mermaid}/mermaid.min.js";
          };
        }
      );

      formatter = forAll ({ pkgs, ... }: pkgs.nixfmt);
    };
}
