# diagrams

multipile's diagrams, from a file to a picture. A diagram is a `.diagram` file, written in [KDL](https://kdl.dev), that says what a diagram shows and never where. This repository reads it, paints it into one complete document, and writes that document as a self-contained HTML page with its CSS and its animation, or renders it to a still or an animated image with [takumi](https://github.com/kane50613/takumi), with no browser and nothing parsed. It also writes a diagram, or a change to one, as [Mermaid](https://mermaid.js.org), which GitHub and other review platforms draw by themselves, so that no picture has to be stored or hosted.

> [!NOTE]
> **multipile is in early development.** Commands, file formats and output can still change between releases. Try it, and [tell us what you find](https://github.com/multipile/diagrams/issues).

```kdl
diagram dependency version=1 {
  title "How the crates depend on one another"
  desc "The cli crate depends on piles and storage. Piles depends on storage."

  box cli sub="crates/pile"
  box piles sub="crates/piles"
  box storage sub="crates/storage" focal=#true

  line cli piles
  line cli storage
  line piles storage
}
```

## The pipeline

```
.diagram ─ format ─▶ diagram ─ document ─▶ document ─┬─ html   ─▶ a page, or an element to embed
                                                     └─ render ─▶ takumi's nodes ─▶ PNG, WebP, GIF, APNG

two diagrams ─ change ─▶ a marked diagram ─┬─ document ─▶ the document of the change
                                           └─ mermaid  ─▶ Mermaid, which the platform lays out and draws
```

| Step | Crate | What it does |
| --- | --- | --- |
| Read | [`diagram-format`](crates/format) | Reads a `.diagram` file into a diagram, by the version of the format it says, and holds it to the rules every diagram and its type are held to. A file that breaks one is refused with every finding, each at its line and column, with what fixes it. It keeps the file's metadata as written, and never reads it. |
| Compare | [`diagram-change`](crates/change) | Decides what changed between two versions of a diagram from what each file says, before anything is laid out, and tells it as a report of what was added, removed and changed: each element named by its key, each line by the keys of its two ends, and anything else by its id, which it gives every element a file names, the same in every version but for the few named only by their place. A marked diagram, a diagram with how each element changed, is what `diagram-document` draws. |
| Document | [`diagram-document`](crates/document) | Lays the diagram out by its type's rules, and paints it into its complete document: every node placed and styled down to its colours, borders and fonts, lines drawn as boxes, and every animation (a reveal, or the diff of two versions) a track of keyframes. It hints where the file's own choice draws worse than another would. |
| Page | [`diagram-html`](crates/html) | Writes the document as HTML that loads and runs nothing: a whole page, or one element to embed. Each node is a `<div>` with its style inline, and each track CSS keyframes. |
| Picture | [`diagram-render`](crates/render) | Builds the document as takumi's nodes, property by property, and renders it to PNG or WebP, or frame by frame to an animated GIF, WebP or APNG. Takumi parses no HTML, SVG or CSS. |
| Mermaid | [`diagram-mermaid`](crates/mermaid) | Writes a marked diagram, plain or a change, as Mermaid text: every type as the Mermaid kind closest to it, and a change as the second version with what only the first had put back, each element marked `+`, `−` or `~` in its label and coloured where Mermaid allows. It reads no layout. Every id is its own and every label written with Mermaid's entity codes, so nothing a file says becomes Mermaid syntax. |
| End to end | [`diagram-pipeline`](crates/pipeline) | The steps as one call, the `diagram` command, and the tests that run every case through every step. |
| — | [`diagram-report`](crates/report) | No step: every case as one self-contained page, for whoever develops the diagrams. Each case drawn, each pair drawn still and animated, each written as Mermaid and drawn by Mermaid, which the page embeds, and every stage probed, with any id followed through every stage that names it. The same cases give the same page, byte for byte, and it loads nothing. |

A page and a picture of one document show the same thing: the renderer works out each frame from the same tracks the page's keyframes are written from, on the same curves. Mermaid is not written from the document: Mermaid lays it out, so it shows what the file says, and can look nothing like the page or the picture.

## The format

A file holds one `diagram` node, which names its type and the version of the format: `diagram <type> version=1 { … }`. Every version stays readable: a new version, or another format, is read into the same diagram beside the old ones, so a file never has to be rewritten because the format moved.

Every diagram has a `title` (at most 60 characters), a `desc` (one sentence, for a screen reader) and may have a `note`, drawn under it. A box is written the same way in every type:

```kdl
box <key> "<name>" sub="<a second line>" as=plain focal=#true
```

`as` is `plain`, `store`, `external`, `input`, `optional` or `security`. A box with no name shows its key. At most two elements of a diagram are focal. A name is at most 24 characters, a second line 32, and a line's label 14.

| Type | Shows | Its own nodes | Limits |
| --- | --- | --- | --- |
| `architecture` | the parts of a system, and what talks to what | `flow`, `box` (which may hold up to 3 `box`), `tier <key>… zone="…" trust=#true`, `line <from> <to> label="…" kind=call\|link\|async\|optional` | 9 boxes, 12 lines, 3 zones |
| `sequence` | messages between actors, in time order | `actor`, `call`/`reply`/`notify <from> <to> "<label>"`, `self <actor> "<label>"`, `opt`/`loop "<guard>" { … }`, `alt { case "<guard>" { … } case "else" { … } }` | 5 actors, 12 messages, 1 fragment, none inside another |
| `state` | states, and the events that move between them | `flow`, `state <key> "<name>" start=#true end=#true`, `transition <from> <to> on="…" guard="…" action="…" main=#true`, `any <to> on="…"` | 9 states, 12 transitions |
| `swimlane` | the steps of a process, by who does each | `lane <key> "<name>" { step … }`, `line` | 5 lanes, 12 steps, 12 lines |
| `process` | the same, with each step's tool and data | `column <key> "<label>"`, `lane <key> "<name>" badge=ABC { task <key> "<title>" column=<key> tool="…" in=file out=table }`, `line <from> <to> trigger=#true` | 6 lanes, 12 columns, 1 focal column and task |
| `tree` | a parent and its children | `flow`, `item "<name>" { item … }` | 4 levels, 5 children of one parent |
| `dependency` | what depends on what | `flow`, `box`, `line <from> <to>`, `cycle <from> <to>` | 9 boxes, 14 lines, 4 ranks, 1 cycle |
| `nested` | scopes inside scopes | `level "<label>" { level … }` | 3 to 6 levels |
| `treemap` | how a whole splits into parts, by size | `measure "…"`, `source "…"`, `part <key> "<name>" value=<n> short=ABC` | 4 to 8 parts |

A file says what matters, and the layout makes the rest fit around it. A state diagram's states go along the row in the order the transitions reach them from the start, and `main=#true` marks the transitions of the path to read first: one chain, each from the state the one before it went to (`main-not-a-path` otherwise). Its states sit side by side, so it runs straight along the row, and every other state is placed where the fewest lines cross.

[`crates/pipeline/cases/`](crates/pipeline/cases) holds several diagrams of every type, files that must be refused, and pairs to compare.

### Metadata

A diagram can carry what its host wants to say about it: which page documents a box, which team owns a service, what the diagram was drawn from. This is **metadata**. The diagrams keep it exactly as it is written and never read it. The host that owns it gives it its meaning, and checks it.

```kdl
box storage docs:page="storage.md" docs:reviewed=#true
line cli storage docs:section=3

meta docs {
  index "crates.md" depth=2
  owners {
    team "storage" since="2026-01-12"
  }
}
```

- **On an element or a line**, metadata is a property named `<owner>:<key>`: two words of letters, digits, `_` and `-`, around one `:`. Its value is text, a number, `#true` or `#false`. Every element a type names takes it (a box, an actor, a state, a step, a task, a tree's item, a level, a part), and so does a `line` of an architecture, a swimlane or a dependency diagram, and a dependency's `cycle`.
- **For the whole diagram**, metadata is a `meta <owner> { … }` node inside `diagram`, at most one for each owner. It holds any KDL: nodes with arguments, properties and children.

The owner is the first word, so two hosts can write metadata in one file without reading each other's.

Only what makes metadata unreadable is refused: `meta-invalid` for a name that is not two words around one `:`, a value that is `#null`, or a `meta` that does not name its one owner, and `meta-twice` for a second block of one owner. Nothing inside metadata is checked, so a file that reads here may still be refused by its host.

A reader gets metadata with where it is written. For a string, it also gets where each of the string's lines starts in the file, so a host that keeps a small language in a string (in a raw string, `#"…"#`, or a multi-line one, `#"""…"""#`) can report a mistake at its line and column in the `.diagram` file.

A page writes each property of an element or a line on that element's `<div>`, as `data-<owner>-<key>="<value>"`: `data-docs-page="storage.md"`. A `meta` node is not written to the page, and no metadata changes a picture. Metadata is no part of a comparison either: two versions are compared by what their files say but metadata, so an element whose metadata alone changed is not reported. A host that finds in its own metadata that an element now stands for something else reports it as changed, and it is drawn as changed.

## Use it

### From the command line

```sh
nix run github:multipile/diagrams -- check my.diagram
nix run github:multipile/diagrams -- render my.diagram -o my.png          # a picture
nix run github:multipile/diagrams -- render my.diagram -o my.gif          # revealed, element by element
nix run github:multipile/diagrams -- render my.diagram -o my.html         # a page that loads nothing
nix run github:multipile/diagrams -- diff before.diagram after.diagram -o change.gif
nix run github:multipile/diagrams -- mermaid my.diagram                    # Mermaid, printed
nix run github:multipile/diagrams -- mermaid before.diagram after.diagram  # the change, marked
```

`check` also gives hints: where the file's own choice draws worse than another it could make, at its line and column, with what to write instead. Boxes across the flow go in the order the file writes them: an architecture diagram's tiers as each `tier` lists them, and a dependency diagram's ranks as its `box`es come. A tier or a rank whose boxes, in another order, would have fewer lines cross, touch or run together is hinted with that order (`tier-order-crosses`, `rank-order-crosses`). A hint never stops a file from being drawn, and it is drawn as written.

```
my.diagram: architecture, read
  hint: 15:3: tier-order-crosses: in this order, lines meet once (write `tier cache db`, and they meet nowhere)
```

`render` and `diff` take `--at <ms>` for one moment of an animation, `--fps` and `--scale`. In a clone, `cargo run -p diagram-pipeline --` runs the same command.

`render --changed <keys>` draws a diagram with some of it marked as changed, the way a diff marks a change: an element by its key, and a line by the keys of its two ends.

```sh
nix run github:multipile/diagrams -- render my.diagram -o my.png --changed 'storage,cli->storage'
```

`diff --changed <keys>` takes the same list, and adds those to what the two files say changed. `mermaid` takes one file, or two versions, and `--changed` as `render` and `diff` do, and prints the Mermaid, or writes it to `-o <file>`.

| Type | Mermaid |
| --- | --- |
| architecture, dependency, tree | `flowchart`, by the diagram's flow: a zone and a box that holds boxes are subgraphs, a store a cylinder |
| swimlane, process | `flowchart LR`: a lane is a subgraph of its steps or tasks; a process's columns are a row in their order, and each task names its column |
| nested | `flowchart TB`: each level a subgraph of the next |
| treemap | `flowchart TB`: the measure a subgraph of the parts, each with its value |
| sequence | `sequenceDiagram`, with `opt`, `loop`, `alt` and `else`; a marked message in a band of its mark's colour |
| state | `stateDiagram-v2`: the start and each end `[*]`, and `any` a state of its own |

What Mermaid has no way to show is left out: a focus, a look other than a store's, a trust boundary, a message's link colour, the main path, a task's data and a part's short name. `diagram_mermaid::write` says which it left out of each diagram.

### From Rust

Take the crates of the steps you need from this repository, at a commit:

```toml
[dependencies]
diagram-format = { git = "https://github.com/multipile/diagrams", rev = "<commit>" }
diagram-document = { git = "https://github.com/multipile/diagrams", rev = "<commit>" }
diagram-html = { git = "https://github.com/multipile/diagrams", rev = "<commit>" }
diagram-render = { git = "https://github.com/multipile/diagrams", rev = "<commit>" }   # only to render pictures
diagram-mermaid = { git = "https://github.com/multipile/diagrams", rev = "<commit>" }  # only to write Mermaid
```

```rust
let read = diagram_format::read(&source)?;
let document = diagram_document::document(&read.diagram, diagram_document::Animation::Reveal);
let page = diagram_html::page(&document, &diagram_html::Options::default());
let gif = diagram_render::Renderer::new().animation(&document, diagram_render::MotionFormat::Gif, 25)?;
```

A host reads a diagram's metadata from `read.diagram`: `meta` on each element and line, and `read.diagram.meta` for the blocks.

Two versions are compared, and the comparison drawn, in two steps, so that the host decides what changed:

```rust
use diagram_document::Subject;

// What the two files say differently, as plain data: `added`, `removed` and `changed`.
let mut report = diagram_document::compare(&before, &after)?;
// The host's own decision: this box is drawn the same, and stands for something else.
report.change(Subject::element("storage"));
report.change(Subject::line("cli", "storage"));
// Exactly what the report says, still or animated.
let document = diagram_document::diff_document(&before, &after, &report, false)?;
```

A report names an element by its key (`Subject::Element`), a line by the keys of its two ends (`Subject::Line`), and anything a file names by no key, such as a lane or a message, by the id `diagram-change` gives it (`Subject::Shape`). Added and changed name elements of the second version, and removed the first's. The drawing decides nothing: an element the report does not list is drawn as unchanged, though the two versions draw it differently, and one it lists as changed is marked, though they draw it the same. Each element drawn is marked as the subject of a change it draws, by the rule [below](#what-counts-as-a-change): the start and each end are subjects of their own, which a report names by id (`Subject::shape("start")`, `Subject::shape("end:done")`), so marking a state marks neither. What draws no subject, such as an actor's lifeline, is never marked.

A change, or a plain diagram, is written as Mermaid from the same marked diagram:

```rust
let marked = diagram_change::Marked::from_report(before, after, report)?; // or Marked::plain(diagram)
let written = diagram_mermaid::write(&marked, &diagram_mermaid::Options { source: Some("my.diagram".into()) });
println!("```mermaid\n{}```\n{}", written.text, diagram_mermaid::legend(&written.marks));
```

### What counts as a change

`compare` decides from the two files, before anything is laid out. What it compares are subjects: anything a file states that a change can be marked on, each once. Most are what the file writes as a node, such as a box, a message or a transition. A few are a word written on another, and a subject of their own because a drawing shows them apart: where a state machine starts (`start`), each state it ends in (`end:<key>`), and an alt's else case (`fragment:<n>:else`). A subject is added when only the second version states it, removed when only the first does, and changed when anything the file says of it differs, but for where it stands (a tier, a rank, a lane, a row, a column, or its place in an order) and its metadata. What the layout makes of a file is no part of it: a box drawn with how many depend on it, or as a store because it depends on nothing, a part's share and its short name, a lane's badge on its tasks, a column's number, a label in capitals, a line's colour from the focus of its ends. [`diagram-change`](crates/change/src/compare.rs) lists, for each type, what is compared and what is where an element stands.

A few elements are named by their place: a zone by its tier, a fragment by its place among the fragments, a nested level by its depth. Elements that repeat an id, such as one message sent twice, are lined up in the order written before any is marked, so that the one inserted is the one marked, and zones and fragments are lined up the same way, by what each says: inserting a tier before a zone, or a fragment before another, marks only the one inserted, and an else case goes with its fragment. A nested level's depth is its key, so inserting a level marks the later ones changed, and the last added.

So, by the rule:

- A box is not marked when lines are added into or out of it, though it is drawn with how many depend on it, or no longer as a store.
- A part of a treemap is not marked when another part's value moves its share, its short name or the legend.
- A lane's badge marks the lane, not its tasks; a column inserted marks only itself, not the columns numbered on after it; a task's focus marks the task, not its lines.
- A label written in other capitals, a focal line now a link, and a box now written `as=store` though it was drawn as one, are marked: the file says something else, though the drawing is the same.
- The start and each end are subjects apart from their states. Moving the start marks the start, its dot and its line, and neither state. A state that comes to end is not marked, and its end, the ringed dot and the line to it, is added; a renamed state marks the state, and not its end.
- An alt's else case is a subject apart from the fragment: its guard changed marks it, the line between the cases and the guard under it, and not the fragment.
- Each element drawn is marked as the subject it draws, and a subject is counted and listed once, whatever draws it: a treemap's measure, drawn only as a caption, is marked there. What draws no subject is never marked: an actor's lifeline, the bar of a call answered, and a treemap's legend. A renamed actor marks the actor and not its lifeline, and a call added is marked, not the bar it opens.
- What the file says of the whole diagram, its title, description, note and flow, is no element's, and is never marked.

Under the diagram, each subject marked is listed once, in the order `diagram-change` lists its subjects, then what the first version alone had, in its order, by what the file says of it: an item by its name, what joins two by their names and then its label (`Running → Failed: crash`), the start as `start → Running`, an end as `Failed → end`, a fragment by its kind and guard (`alt [cached]`), an else case by its fragment's kind and its own guard, a treemap's measure and source by what they say. `diagram-change` names each, so that the drawing guesses nothing.

A still diff draws the two versions as one diagram, which `diagram-change` makes: the second version, with every subject the first version alone had that was removed put back where it stood, in what held it and after what came before it. It is laid out as any diagram is, so each removed subject has a place of its own beside what is there now, and is drawn whole, faded and marked: a removed state among the states with the transitions into it and its end, a removed call in its place in time with its reply, a removed task stacked with the one that replaced it in its cell. Nothing marked is left out of the picture. Animated, the first version's layout moves to the second's, and what was removed fades out where it was.

Each is held by a pair in [`cases/diff/`](crates/pipeline/cases/diff).

`diagram_document::changed_document(&read.diagram, &report)` draws one diagram with what a report says marked, for a diagram whose file did not change though what it shows did.

Reading, painting and writing pages adds about 0.8 MB to a release binary. Rendering pictures adds about 5 MB more, most of it takumi.

### From Nix

The flake gives the `diagram` command as `packages.default`, and pins the Rust it is built and checked with:

```nix
inputs.diagrams.url = "github:multipile/diagrams";
```

It also gives the cases as data, as `packages.cases`, for a repository that draws diagrams with these crates and wants to test itself on every diagram they promise something about:

```sh
nix build github:multipile/diagrams#cases
```

The directory it builds holds every file of [`crates/pipeline/cases/`](crates/pipeline/cases), at the same path, and `cases.json`, which lists them. The manifest is made from the files when the directory is built: a case is added by adding its file. A flake takes the directory as it is, or builds its own from it.

```json
{
  "cases": [
    { "kind": "valid", "group": "tree", "name": "a-pile-directory", "type": "tree",
      "path": "tree/a-pile-directory.diagram" },
    { "kind": "invalid", "group": "invalid", "name": "cell-taken",
      "path": "invalid/cell-taken.diagram",
      "expect": { "code": "cell-taken", "line": 8, "column": 5 } },
    { "kind": "diff", "group": "diff", "name": "a-crate-is-added",
      "before": "diff/a-crate-is-added/before.diagram",
      "after": "diff/a-crate-is-added/after.diagram" }
  ]
}
```

| Kind | What the case is | What it carries |
| --- | --- | --- |
| `valid` | a diagram that must read and draw | `type`, its diagram type, and `path` |
| `invalid` | a file that must be refused | `path`, and `expect`: the finding its first line says, as `code`, `line` and `column` |
| `diff` | two versions of one diagram, to compare | `before` and `after` |

Every case has its `group`, the directory it is in, and its `name`. Every path is relative to the directory. [`cases.nix`](cases.nix) builds it, and refuses a case that is malformed: a file in no group, a file to refuse that does not say the finding it expects, or a pair with one version missing.

## Check it

```sh
nix develop         # the pinned Rust
nix flake check     # build, every test, clippy, rustfmt and the cases as data, as CI does
cargo test          # the same tests
nix build .#report  # every case as one page: result/index.html
cargo run -p diagram-report -- diff sequence   # the same page of some cases, in target/report.html
```

The end-to-end tests keep what they make in `target/tmp/e2e/`: each case's page, picture, reveal and diff, to look at. `diagram-change`'s own test writes each case and each pair in `target/tmp/e2e/outline/` as a plain outline, every element with its kind, what it shows, what it joins and how it changed, under what holds it, from the file alone, as a writer that lays nothing out would. The probe test writes every stage of every case and pair in `target/tmp/e2e/probe/<group>/<name>/`, one text file a stage, from what the file said to the document a writer is given, each element under the same id, with `index.json` listing them; `diagram probe [<before>] <file>` writes the same for any file or pair. `diagram-report` puts all of it on one page: each case's picture, a pair's still and animated diff, its source, and a tab for each stage, where clicking an id lists every line of every stage that names it.

CI runs `nix flake check` on every pull request ([`check`](.github/workflows/check.yml)). A second workflow, [`test diagrams`](.github/workflows/test-diagrams.yml), renders every case as a picture and every pair as its diff, and shows them in the pull request's description, between `<!-- test-diagrams -->` and `<!-- /test-diagrams -->`, with each picture no run had stored before marked new. It stores each picture on the `assets/test-diagrams` branch, named by the SHA-256 of its bytes, so a picture is stored once. A pull request from a fork has a read-only token: its pictures are rendered, and not shown.

## Where the rules come from

The diagram types, the rules every diagram is held to, and each type's limits are adapted from [Diagram Design](https://github.com/cathrynlavery/diagram-design), an agent skill by Cathryn Lavery: its catalogue of diagram types, each with when to use it, how it is laid out and how much it may hold, and its drawing rules (one idea per diagram, at most 9 boxes, 12 lines and 2 accents, lines at right angles on a 4px grid, labels of at most 14 characters). Its idea of a diff that keeps one layout for both versions, and matches elements by a stable id, shaped how this repository draws a change.

This repository takes no code from it. Its licence is in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

## Fonts and licence

Diagrams are drawn in Geist and Geist Mono, by the Geist Project Authors, under the SIL Open Font License 1.1 ([`crates/document/fonts/OFL.txt`](crates/document/fonts/OFL.txt)). A page embeds them, and the renderer registers them, since takumi loads no system fonts.

The code is under the MIT licence ([LICENSE](LICENSE)).
