//! A diagram written as [Mermaid](https://mermaid.js.org), text that a
//! review platform such as GitHub draws by itself, so that no picture is
//! stored or hosted for it.
//!
//! It writes a [`Marked`] diagram: a plain one, or two versions of one with
//! what changed, decided by `diagram-change` from what each file says. It
//! reads nothing of a layout: Mermaid places everything, so the drawing can
//! differ from the page and the picture `diagram-document` paints, and
//! promises nothing about how they look. The `.diagram` file stays the
//! source: what is written here is a view of it, made when it is asked for.
//!
//! Every type is written, as the Mermaid kind closest to it:
//!
//! | Type | Mermaid | How |
//! | --- | --- | --- |
//! | architecture | `flowchart`, by its flow | a box is a node, a box that holds boxes and a zone are subgraphs, a line an arrow, dotted when it is async or optional |
//! | dependency | `flowchart`, by its flow | a box is a node, a store a cylinder; a line an arrow, the cycle a dotted one |
//! | tree | `flowchart`, by its flow | an item is a node, joined to its parent |
//! | swimlane | `flowchart LR` | a lane is a subgraph of its steps; a line an arrow |
//! | process | `flowchart LR` | the columns are a row of nodes in their order; a lane is a subgraph of its tasks, each with its tool; a line an arrow, thick when it triggers |
//! | nested | `flowchart TB` | each level a subgraph of the next, the innermost a node |
//! | treemap | `flowchart TB` | the measure a subgraph of the parts, each with its value; the source a node |
//! | sequence | `sequenceDiagram` | an actor a participant, a message an arrow by its kind, a fragment `opt`, `loop` or `alt` and `else` |
//! | state | `stateDiagram-v2`, by its flow | a state is a state; the start and each end `[*]`; `any` a state of its own that leads to its target |
//!
//! A change is drawn in one drawing: the second version, with what only
//! the first had put back beside where it stood. Each element marked is
//! marked in its label, `+` added, `−` removed and `~` changed, which every
//! kind shows, and coloured where the kind lets an element be coloured:
//! nodes and arrows of a flowchart, states, and the messages of a sequence,
//! each in a band of its own. [`Written::marks`] says which marks it used,
//! for a legend, and [`legend`] writes one.
//!
//! Text from the file never becomes Mermaid syntax: every id is made here
//! (`n1`, `n2`, …), every label is written with Mermaid's entity codes for
//! any character that could end it, and nothing written is a directive, a
//! link or a script.

mod escape;
mod facts;
mod flowchart;
mod order;
mod sequence;
mod state;

use diagram_change::{Marked, Status};
use diagram_format::{Body, Kind, Look};

/// How a diagram is written.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Options {
    /// Where the diagram was read from, as its reader names it: a path,
    /// or a diagram's name. The comment at the top says it.
    pub source: Option<String>,
}

/// How an element is marked: added, removed or changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Mark {
    Added,
    Removed,
    Changed,
}

impl Mark {
    pub const ALL: [Mark; 3] = [Mark::Added, Mark::Removed, Mark::Changed];

    /// The glyph put before the label of an element so marked.
    pub fn glyph(self) -> &'static str {
        match self {
            Mark::Added => "+",
            Mark::Removed => "−",
            Mark::Changed => "~",
        }
    }

    /// The word for it.
    pub fn word(self) -> &'static str {
        match self {
            Mark::Added => "added",
            Mark::Removed => "removed",
            Mark::Changed => "changed",
        }
    }

    /// The mark of an element with `status`: none for one that is the same.
    pub fn of(status: Status) -> Option<Mark> {
        match status {
            Status::Same => None,
            Status::Added => Some(Mark::Added),
            Status::Removed => Some(Mark::Removed),
            Status::Changed => Some(Mark::Changed),
        }
    }
}

/// A diagram written as Mermaid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    /// The Mermaid, with no fence around it.
    pub text: String,
    /// The marks it used, in the order of [`Mark::ALL`]: none for a plain
    /// diagram, or a comparison in which nothing changed.
    pub marks: Vec<Mark>,
    /// What the file says that this Mermaid does not show, each once, in
    /// the order of [`DROPPED`]'s words: a focus, a box's look other than
    /// a store's, a trust boundary, a message's link colour, the main path
    /// of a state machine, a task's data, a part's short name.
    pub dropped: Vec<&'static str>,
}

/// Every word [`Written::dropped`] can hold, in its order.
pub const DROPPED: [&str; 7] = ["focal", "look", "trust", "link", "main", "data", "short"];

/// One line that says what each of `marks` means, such as
/// `+ added · ~ changed`; empty when there are none.
pub fn legend(marks: &[Mark]) -> String {
    marks
        .iter()
        .map(|mark| format!("{} {}", mark.glyph(), mark.word()))
        .collect::<Vec<_>>()
        .join(" · ")
}

/// `marked` written as Mermaid.
pub fn write(marked: &Marked, options: &Options) -> Written {
    let elements = order::elements(marked);
    let facts = facts::Facts::of(marked);
    let diagram = marked.diagram();
    let mut lines = Vec::new();
    let kind = diagram.kind();
    lines.push(match kind {
        Kind::Sequence => "sequenceDiagram".to_string(),
        Kind::State => "stateDiagram-v2".to_string(),
        _ => format!("flowchart {}", flowchart::direction(diagram)),
    });
    lines.push(format!("  %% {}", escape::comment(&diagram.frame.title)));
    if let Some(note) = &diagram.frame.note {
        lines.push(format!("  %% {}", escape::comment(note)));
    }
    let source = options
        .source
        .as_deref()
        .map(escape::comment)
        .unwrap_or_else(|| "a .diagram file".to_string());
    lines.push(format!(
        "  %% Drawn from {source}: Mermaid lays it out, so it can differ from the picture. Edit the .diagram file, not this."
    ));
    match kind {
        Kind::Sequence => sequence::write(&elements, &facts, &mut lines),
        Kind::State => state::write(diagram, &elements, &mut lines),
        _ => flowchart::write(diagram, &elements, &facts, &mut lines),
    }
    let mut marks: Vec<Mark> = elements.iter().filter_map(|element| element.mark()).collect();
    marks.sort();
    marks.dedup();
    let mut text = lines.join("\n");
    text.push('\n');
    Written {
        text,
        marks,
        dropped: dropped(marked),
    }
}

/// What either version says that the Mermaid does not show.
fn dropped(marked: &Marked) -> Vec<&'static str> {
    let mut said = Vec::new();
    for diagram in std::iter::once(marked.diagram()).chain(marked.before()) {
        let mut items = Vec::new();
        let mut focal = false;
        match &diagram.body {
            Body::Architecture(body) => {
                for held in &body.boxes {
                    items.push(&held.item);
                    items.extend(&held.holds);
                }
                if body
                    .tiers
                    .iter()
                    .any(|tier| tier.zone.as_ref().is_some_and(|zone| zone.trust))
                {
                    said.push("trust");
                }
                focal |= body.lines.iter().any(|line| line.focal);
            }
            Body::Sequence(body) => {
                items.extend(&body.actors);
                let arrows = facts::arrows(&body.messages);
                focal |= arrows.iter().any(|arrow| arrow.focal);
                if arrows.iter().any(|arrow| arrow.link) {
                    said.push("link");
                }
            }
            Body::State(body) => {
                items.extend(body.states.iter().map(|state| &state.item));
                focal |= body.transitions.iter().any(|t| t.focal);
                if body.transitions.iter().any(|t| t.main) {
                    said.push("main");
                }
            }
            Body::Swimlane(body) => {
                items.extend(body.lanes.iter().flat_map(|lane| &lane.steps));
                focal |= body.lines.iter().any(|line| line.focal);
            }
            Body::Process(body) => {
                focal |= body.columns.iter().any(|column| column.focal);
                for task in body.lanes.iter().flat_map(|lane| &lane.tasks) {
                    items.push(&task.item);
                    if task.input.is_some() || task.output.is_some() {
                        said.push("data");
                    }
                }
            }
            Body::Tree(body) => items.extend(body.root.walk().into_iter().map(|branch| &branch.item)),
            Body::Dependency(body) => {
                items.extend(&body.boxes);
                focal |= body.lines.iter().chain(&body.cycle).any(|line| line.focal);
            }
            Body::Nested(body) => items.extend(&body.levels),
            Body::Treemap(body) => {
                items.extend(body.parts.iter().map(|part| &part.item));
                if body.parts.iter().any(|part| part.short.is_some()) {
                    said.push("short");
                }
            }
        }
        if focal || items.iter().any(|item| item.focal) {
            said.push("focal");
        }
        // A store is drawn as a cylinder; every other look is dropped.
        if items.iter().any(|item| !matches!(item.look, Look::Plain | Look::Store)) {
            said.push("look");
        }
    }
    DROPPED.into_iter().filter(|word| said.contains(word)).collect()
}
