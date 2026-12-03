//! Every element a diagram file names, with its id, the subject a report
//! names it by, and what holds it.

use diagram_format::{Body, Branch, Diagram, Fragment, Item, Message};

use crate::{Subject, id};

/// An element the file names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Named {
    /// Its id, as [`id`] gives it: the same in every version, but for an
    /// element named by its place.
    pub id: String,
    /// What a report names it by: an element with a key by its key, a
    /// `line` or a `cycle` by its two ends when no other line of the
    /// diagram has the same two, and anything else by its id.
    pub subject: Subject,
    /// The ids of what holds it directly: a step's lane, a task's lane and
    /// its column, the box that holds a box, or else the zone of its tier,
    /// the fragment a message is in, a tree item's parent, the level just
    /// outside a level. Empty for an element nothing the file names holds.
    /// What holds a holder is found by its own `within`.
    pub within: Vec<String>,
}

/// Every element `diagram` names: each kind in the order the file writes
/// them.
pub fn elements(diagram: &Diagram) -> Vec<Named> {
    let mut all = Elements::default();
    match &diagram.body {
        Body::Architecture(body) => {
            for (index, tier) in body.tiers.iter().enumerate() {
                if tier.zone.is_some() {
                    all.shape(id::zone(index), vec![]);
                }
            }
            for held in &body.boxes {
                let zone = body
                    .tiers
                    .iter()
                    .position(|tier| tier.keys.contains(&held.item.key))
                    .filter(|tier| body.tiers[*tier].zone.is_some())
                    .map(id::zone);
                all.item(id::boxed(&held.item.key), &held.item, zone.into_iter().collect());
                for inner in &held.holds {
                    all.item(id::boxed(&inner.key), inner, vec![id::boxed(&held.item.key)]);
                }
            }
            for (line, id) in body.lines.iter().zip(id::lines(&body.lines)) {
                all.line(id, &line.from, &line.to);
            }
        }
        Body::Sequence(body) => {
            for actor in &body.actors {
                all.item(id::actor(&actor.key), actor, vec![]);
            }
            let mut ids = id::messages(body).into_iter();
            let fragments = id::fragments(body);
            walk(&body.messages, None, &mut ids, &fragments, &mut all);
        }
        Body::State(body) => {
            for state in &body.states {
                all.item(id::state(&state.item.key), &state.item, vec![]);
            }
            for id in id::transitions(body) {
                all.shape(id, vec![]);
            }
            if body.from_any.is_some() {
                all.shape(id::ANY.to_string(), vec![]);
            }
        }
        Body::Swimlane(body) => {
            for lane in &body.lanes {
                all.shape(id::lane(&lane.key), vec![]);
                for step in &lane.steps {
                    all.item(id::step(&step.key), step, vec![id::lane(&lane.key)]);
                }
            }
            for (line, id) in body.lines.iter().zip(id::lines(&body.lines)) {
                all.line(id, &line.from, &line.to);
            }
        }
        Body::Process(body) => {
            for column in &body.columns {
                all.shape(id::column(&column.key), vec![]);
            }
            for lane in &body.lanes {
                all.shape(id::lane(&lane.key), vec![]);
                for task in &lane.tasks {
                    let within = vec![id::lane(&lane.key), id::column(&task.column)];
                    all.item(id::task(&task.item.key), &task.item, within);
                }
            }
            for id in id::handoffs(body) {
                all.shape(id, vec![]);
            }
        }
        Body::Tree(body) => {
            items(&body.root, None, &mut all);
            for branch in body.root.walk() {
                for child in &branch.children {
                    all.shape(id::tree_line(&branch.item.key, &child.item.key), vec![]);
                }
            }
        }
        Body::Dependency(body) => {
            for item in &body.boxes {
                all.item(id::boxed(&item.key), item, vec![]);
            }
            for (line, id) in body.lines.iter().zip(id::lines(&body.lines)) {
                all.line(id, &line.from, &line.to);
            }
            if let Some(cycle) = &body.cycle {
                all.line(id::cycle(cycle), &cycle.from, &cycle.to);
            }
        }
        Body::Nested(body) => {
            let mut outside: Option<String> = None;
            for level in &body.levels {
                all.item(id::level(&level.key), level, outside.into_iter().collect());
                outside = Some(id::level(&level.key));
            }
        }
        Body::Treemap(body) => {
            all.shape(id::MEASURE.to_string(), vec![]);
            for part in &body.parts {
                all.item(id::part(&part.item.key), &part.item, vec![]);
            }
            all.shape(id::SOURCE.to_string(), vec![]);
        }
    }
    all.finish()
}

/// A tree's items, each with its parent, depth first.
fn items(branch: &Branch, parent: Option<&str>, all: &mut Elements) {
    let id = id::item(&branch.item.key);
    all.item(id.clone(), &branch.item, parent.map(String::from).into_iter().collect());
    for child in &branch.children {
        items(child, Some(&id), all);
    }
}

/// A sequence's messages and fragments, in time order, each with the
/// fragment it is in.
fn walk(
    messages: &[Message],
    within: Option<&str>,
    ids: &mut impl Iterator<Item = String>,
    fragments: &[(&Fragment, String)],
    all: &mut Elements,
) {
    let holder = || within.map(String::from).into_iter().collect::<Vec<_>>();
    for message in messages {
        match message {
            Message::Arrow(_) => {
                let id = ids.next().expect("an id for every message");
                all.shape(id, holder());
            }
            Message::Fragment(fragment) => {
                let (_, id) = fragments
                    .iter()
                    .find(|(f, _)| std::ptr::eq(*f, fragment))
                    .expect("an id for every fragment");
                all.shape(id.clone(), holder());
                for case in &fragment.cases {
                    walk(&case.messages, Some(id), ids, fragments, all);
                }
            }
        }
    }
}

/// The elements as they are found, before the subjects are given.
#[derive(Default)]
struct Elements {
    named: Vec<Named>,
}

impl Elements {
    fn item(&mut self, id: String, item: &Item, within: Vec<String>) {
        self.named.push(Named {
            id,
            subject: Subject::Element(item.key.clone()),
            within,
        });
    }

    fn line(&mut self, id: String, from: &str, to: &str) {
        self.named.push(Named {
            id,
            subject: Subject::line(from, to),
            within: Vec::new(),
        });
    }

    fn shape(&mut self, id: String, within: Vec<String>) {
        self.named.push(Named {
            subject: Subject::Shape(id.clone()),
            id,
            within,
        });
    }

    /// A subject two elements share names neither: each is named by its id.
    fn finish(mut self) -> Vec<Named> {
        let shared: Vec<Subject> = self
            .named
            .iter()
            .filter(|named| !matches!(named.subject, Subject::Shape(_)))
            .filter(|named| self.named.iter().filter(|other| other.subject == named.subject).count() > 1)
            .map(|named| named.subject.clone())
            .collect();
        for named in &mut self.named {
            if shared.contains(&named.subject) {
                named.subject = Subject::Shape(named.id.clone());
            }
        }
        self.named
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(source: &str) -> Diagram {
        diagram_format::read(source).unwrap().diagram
    }

    #[test]
    fn two_lines_between_the_same_two_boxes_are_named_by_their_ids() {
        let diagram = read(
            r#"
diagram architecture version=1 {
  title "t"
  desc "d"
  flow down
  box a
  box b
  box c
  tier a
  tier b c zone="inside"
  line a b label="read"
  line a c
  line a b label="write"
}
"#,
        );
        let named = elements(&diagram);
        let find = |id: &str| named.iter().find(|named| named.id == id).unwrap();
        assert_eq!(find("line:a->b").subject, Subject::shape("line:a->b"));
        assert_eq!(find("line:a->b#2").subject, Subject::shape("line:a->b#2"));
        assert_eq!(find("line:a->c").subject, Subject::line("a", "c"));
        assert_eq!(find("box:b").subject, Subject::element("b"));
        assert_eq!(find("box:b").within, vec!["zone:1"]);
    }

    #[test]
    fn a_message_is_held_by_its_fragment() {
        let diagram = read(
            r#"
diagram sequence version=1 {
  title "t"
  desc "d"
  actor a
  actor b
  call a b "ask"
  loop "again" {
    call a b "ask"
  }
}
"#,
        );
        let named = elements(&diagram);
        let ids: Vec<(&str, Vec<String>)> = named
            .iter()
            .map(|named| (named.id.as_str(), named.within.clone()))
            .collect();
        assert_eq!(
            ids,
            vec![
                ("actor:a", vec![]),
                ("actor:b", vec![]),
                ("message:a->b:ask", vec![]),
                ("fragment:0", vec![]),
                ("message:a->b:ask#2", vec!["fragment:0".to_string()]),
            ]
        );
    }
}
