# AGENTS.md

This repository takes a multipile diagram from its `.diagram` file to a picture. [README.md](README.md) says what each crate does and how a diagram is written.

## Piles

The repository declares piles: the top, one for each crate, the cases, what runs on a pull request, and an aux pile with the type its links are of. A link says what one pile relies on of another: read a pile's links before you change it. Read a pile's `.pile/intent.md` before you change the pile, and keep it true in the same commit.

## Working here

- `nix flake check` must pass before a commit: the build, every test, `clippy --deny warnings`, `rustfmt`, the cases built as data, and, on Linux, the Mermaid of every case parsed. `nix develop` gives the same Rust it checks with.
- A change to what a file may say goes into `diagram-format`: a new word in the version it belongs to, and a new version beside the old ones when old files would read differently. Never change what an old version reads.
- A change to where a type puts its elements goes into its layout in `crates/document/src/layout/`, and comes with a test in `crates/pipeline/tests/types.rs` that says what the layout promises. A change to how anything looks or moves goes into the document (`paint.rs`, `theme.rs`), never into one writer: the page and the picture are both written from the document, and must keep showing the same thing.
- A change to how a diagram is written as Mermaid goes into `diagram-mermaid` (`crates/mermaid/`), the one writer not written from the document: it reads what `diagram-change` gives, Mermaid lays it out, and it promises nothing about how the page or the picture look. Its tests hold every case to its Mermaid in `crates/mermaid/tests/expected/`, which `UPDATE_EXPECTED=1 cargo test -p diagram-mermaid` writes again, to be read in review. The flake's `mermaid-parses` check, on Linux, parses each with Mermaid, and the `test diagrams` workflow shows each drawn by GitHub in a comment on the pull request. Text from a file enters the Mermaid only through `escape.rs`.
- A change to what counts as a change between two versions goes into `diagram-change` (`crates/change/src/compare.rs`), decided from what the files say and never from what is drawn, with a diff pair in `crates/pipeline/cases/diff/` that shows it. How a drawing shows a change asks the marked diagram anything about subjects (what one is called, the two versions as one diagram, which subject an element of it is), and asks geometry only where things are drawn: never read a model fact off a shape. A still diff draws every subject it marks: what was removed gets a place in the union, never hidden.
- Every type has several cases in `crates/pipeline/cases/<type>/`. A new type, word or rule comes with a case that uses it, and a rule with a case in `cases/invalid/` whose first line says the finding it expects: `// expect: <code> at <line>:<column>`. The flake's `cases` output gives every file there to other repositories, listed in a manifest that [`cases.nix`](cases.nix) makes from the files, so the directory holds cases and nothing else.
- Look at what you changed: the tests keep every page, picture and animation in `target/tmp/e2e/`, and `cargo run -p diagram-pipeline -- render <file> -o <out>.png` draws one. To see where a stage gets something wrong, read its probe: `target/tmp/e2e/probe/` holds every stage of every case as text, and `cargo run -p diagram-pipeline -- probe [<before>] <file>` writes one. To see every case at once, build the report: `nix build .#report`, or `cargo run -p diagram-report -- [<group> | <group>/<name>]...`, which writes `target/report.html`. The report draws each case's Mermaid with Mermaid embedded in the page, which the flake and `nix develop` hand to its build (`DIAGRAM_REPORT_MERMAID`): built outside them, it shows the Mermaid as text.

## Commits

`main` changes only by a merged pull request, and CI runs `nix flake check` on each.
