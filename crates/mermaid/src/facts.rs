//! What the Mermaid shows of an element that its [`Named`] does not say:
//! the kind of a line or a message, whether a handoff triggers, and a
//! box's look, read from the version the element is in.
//!
//! [`Named`]: diagram_change::Named

use std::collections::HashMap;

use diagram_change::{Marked, id};
use diagram_format::{Arrow, ArrowKind, Body, Branch, Diagram, LineKind, Look, Message};

/// What the Mermaid reads of one element.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Fact {
    pub look: Option<Look>,
    pub line: Option<LineKind>,
    pub arrow: Option<ArrowKind>,
    pub trigger: bool,
}

/// The facts of both versions of a diagram, by id.
pub(crate) struct Facts {
    drawn: HashMap<String, Fact>,
    first: HashMap<String, Fact>,
}

impl Facts {
    pub fn of(marked: &Marked) -> Facts {
        Facts {
            drawn: facts(marked.diagram()),
            first: marked.before().map(facts).unwrap_or_default(),
        }
    }

    /// The fact of the element with `id`, in the first version when
    /// `first`, and otherwise in the drawn one.
    pub fn get(&self, id: &str, first: bool) -> Fact {
        let facts = if first { &self.first } else { &self.drawn };
        facts.get(id).copied().unwrap_or_default()
    }
}

/// A sequence's arrows, in time order, as `diagram-change` numbers them.
pub(crate) fn arrows(messages: &[Message]) -> Vec<&Arrow> {
    let mut all = Vec::new();
    for message in messages {
        match message {
            Message::Arrow(arrow) => all.push(arrow),
            Message::Fragment(fragment) => {
                for case in &fragment.cases {
                    all.extend(arrows(&case.messages));
                }
            }
        }
    }
    all
}

fn facts(diagram: &Diagram) -> HashMap<String, Fact> {
    let mut facts: HashMap<String, Fact> = HashMap::new();
    let mut look = |id: String, look: Look| facts.entry(id).or_default().look = Some(look);
    match &diagram.body {
        Body::Architecture(body) => {
            for held in &body.boxes {
                look(id::boxed(&held.item.key), held.item.look);
                for inner in &held.holds {
                    look(id::boxed(&inner.key), inner.look);
                }
            }
        }
        Body::Dependency(body) => {
            for item in &body.boxes {
                look(id::boxed(&item.key), item.look);
            }
        }
        Body::Swimlane(body) => {
            for step in body.lanes.iter().flat_map(|lane| &lane.steps) {
                look(id::step(&step.key), step.look);
            }
        }
        Body::Process(body) => {
            for task in body.lanes.iter().flat_map(|lane| &lane.tasks) {
                look(id::task(&task.item.key), task.item.look);
            }
        }
        Body::Tree(body) => {
            let branches: Vec<&Branch> = body.root.walk();
            for branch in branches {
                look(id::item(&branch.item.key), branch.item.look);
            }
        }
        Body::Nested(body) => {
            for level in &body.levels {
                look(id::level(&level.key), level.look);
            }
        }
        Body::Treemap(body) => {
            for part in &body.parts {
                look(id::part(&part.item.key), part.item.look);
            }
        }
        Body::Sequence(_) | Body::State(_) => {}
    }
    match &diagram.body {
        Body::Architecture(body) => lines(&mut facts, id::lines(&body.lines), &body.lines),
        Body::Swimlane(body) => lines(&mut facts, id::lines(&body.lines), &body.lines),
        Body::Dependency(body) => {
            lines(&mut facts, id::lines(&body.lines), &body.lines);
            if let Some(cycle) = &body.cycle {
                facts.entry(id::cycle(cycle)).or_default().line = Some(cycle.kind);
            }
        }
        Body::Process(body) => {
            for (id, line) in id::handoffs(body).into_iter().zip(&body.lines) {
                facts.entry(id).or_default().trigger = line.trigger;
            }
        }
        Body::Sequence(body) => {
            for (id, arrow) in id::messages(body).into_iter().zip(arrows(&body.messages)) {
                facts.entry(id).or_default().arrow = Some(arrow.kind);
            }
        }
        _ => {}
    }
    facts
}

fn lines(facts: &mut HashMap<String, Fact>, ids: Vec<String>, lines: &[diagram_format::Line]) {
    for (id, line) in ids.into_iter().zip(lines) {
        facts.entry(id).or_default().line = Some(line.kind);
    }
}
