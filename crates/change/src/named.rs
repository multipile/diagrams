//! Every element a diagram file names, with its id, the subject a report
//! names it by, and what holds it.

use diagram_format::{Body, Branch, Diagram, Fragment, Item, Line, Message};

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
    entries(diagram).into_iter().map(|entry| entry.named).collect()
}

/// An element the file names, with what a comparison reads of it.
#[derive(Debug, Clone)]
pub(crate) struct Entry {
    pub named: Named,
    /// Its id before it is numbered: the same for every repeat of it.
    pub base: String,
    /// What the file says of it, apart from where it stands and its
    /// metadata, as [`crate::compare`] reads it: two versions of the
    /// element that say the same are the same.
    pub said: String,
    /// The key or the two ends it has, whether or not another element
    /// shares them, which a report may still name it by.
    pub keyed: Option<Subject>,
}

/// What every item says: its name, its second line, its look and its
/// focus. Its key is what names it, and its metadata no part of it.
fn item_said(item: &Item) -> String {
    format!("{:?}|{:?}|{:?}|{}", item.name, item.sub, item.look, item.focal)
}

/// What a line says: its label, its kind and its focus. Its two ends are
/// what names it.
fn line_said(line: &Line) -> String {
    format!("{:?}|{:?}|{}", line.label, line.kind, line.focal)
}

/// Every element `diagram` names, with what a comparison reads of it.
pub(crate) fn entries(diagram: &Diagram) -> Vec<Entry> {
    let mut all = Elements::default();
    match &diagram.body {
        Body::Architecture(body) => {
            for (index, tier) in body.tiers.iter().enumerate() {
                if let Some(zone) = &tier.zone {
                    let said = format!("{:?}|{}", zone.label, zone.trust);
                    all.shape(id::zone(index), None, said, vec![]);
                }
            }
            for held in &body.boxes {
                let zone = body
                    .tiers
                    .iter()
                    .position(|tier| tier.keys.contains(&held.item.key))
                    .filter(|tier| body.tiers[*tier].zone.is_some())
                    .map(id::zone);
                all.item(
                    id::boxed(&held.item.key),
                    &held.item,
                    item_said(&held.item),
                    zone.into_iter().collect(),
                );
                for inner in &held.holds {
                    all.item(
                        id::boxed(&inner.key),
                        inner,
                        item_said(inner),
                        vec![id::boxed(&held.item.key)],
                    );
                }
            }
            all.lines(&body.lines, id::line_bases(&body.lines));
        }
        Body::Sequence(body) => {
            for actor in &body.actors {
                all.item(id::actor(&actor.key), actor, item_said(actor), vec![]);
            }
            let mut ids = id::messages(body).into_iter().zip(id::message_bases(body));
            let fragments = id::fragments(body);
            walk(&body.messages, None, &mut ids, &fragments, &mut all);
        }
        Body::State(body) => {
            for state in &body.states {
                let said = format!("{}|{}|{}", item_said(&state.item), state.start, state.end);
                all.item(id::state(&state.item.key), &state.item, said, vec![]);
            }
            let ids = id::transitions(body).into_iter().zip(id::transition_bases(body));
            for (transition, (id, base)) in body.transitions.iter().zip(ids) {
                // Whether it is on the main path only orders the states:
                // it says where they stand.
                let said = format!("{:?}|{:?}|{}", transition.guard, transition.action, transition.focal);
                all.shape(id, Some(base), said, vec![]);
            }
            if let Some(any) = &body.from_any {
                let said = format!("{:?}|{:?}", any.to, any.on);
                all.shape(id::ANY.to_string(), None, said, vec![]);
            }
        }
        Body::Swimlane(body) => {
            for lane in &body.lanes {
                all.shape(id::lane(&lane.key), None, format!("{:?}", lane.name), vec![]);
                for step in &lane.steps {
                    all.item(id::step(&step.key), step, item_said(step), vec![id::lane(&lane.key)]);
                }
            }
            all.lines(&body.lines, id::line_bases(&body.lines));
        }
        Body::Process(body) => {
            for column in &body.columns {
                // Its number is its place among the columns.
                let said = format!("{:?}|{}", column.label, column.focal);
                all.shape(id::column(&column.key), None, said, vec![]);
            }
            for lane in &body.lanes {
                let said = format!("{:?}|{:?}", lane.name, lane.badge);
                all.shape(id::lane(&lane.key), None, said, vec![]);
                for task in &lane.tasks {
                    let within = vec![id::lane(&lane.key), id::column(&task.column)];
                    let said = format!(
                        "{}|{:?}|{:?}|{:?}",
                        item_said(&task.item),
                        task.tool,
                        task.input,
                        task.output
                    );
                    all.item(id::task(&task.item.key), &task.item, said, within);
                }
            }
            let ids = id::handoffs(body).into_iter().zip(id::handoff_bases(body));
            for (line, (id, base)) in body.lines.iter().zip(ids) {
                all.shape(id, Some(base), format!("{}", line.trigger), vec![]);
            }
        }
        Body::Tree(body) => {
            items(&body.root, None, &mut all);
            for branch in body.root.walk() {
                for child in &branch.children {
                    all.shape(
                        id::tree_line(&branch.item.key, &child.item.key),
                        None,
                        String::new(),
                        vec![],
                    );
                }
            }
        }
        Body::Dependency(body) => {
            for item in &body.boxes {
                all.item(id::boxed(&item.key), item, item_said(item), vec![]);
            }
            all.lines(&body.lines, id::line_bases(&body.lines));
            if let Some(cycle) = &body.cycle {
                let id = id::cycle(cycle);
                all.line(id.clone(), id, cycle);
            }
        }
        Body::Nested(body) => {
            let mut outside: Option<String> = None;
            for level in &body.levels {
                all.item(
                    id::level(&level.key),
                    level,
                    item_said(level),
                    outside.into_iter().collect(),
                );
                outside = Some(id::level(&level.key));
            }
        }
        Body::Treemap(body) => {
            all.shape(id::MEASURE.to_string(), None, format!("{:?}", body.measure), vec![]);
            for part in &body.parts {
                let said = format!("{}|{}|{:?}", item_said(&part.item), part.value, part.short);
                all.item(id::part(&part.item.key), &part.item, said, vec![]);
            }
            all.shape(id::SOURCE.to_string(), None, format!("{:?}", body.source), vec![]);
        }
    }
    all.finish()
}

/// A tree's items, each with its parent, depth first.
fn items(branch: &Branch, parent: Option<&str>, all: &mut Elements) {
    let id = id::item(&branch.item.key);
    all.item(
        id.clone(),
        &branch.item,
        item_said(&branch.item),
        parent.map(String::from).into_iter().collect(),
    );
    for child in &branch.children {
        items(child, Some(&id), all);
    }
}

/// A sequence's messages and fragments, in time order, each with the
/// fragment it is in.
fn walk(
    messages: &[Message],
    within: Option<&str>,
    ids: &mut impl Iterator<Item = (String, String)>,
    fragments: &[(&Fragment, String)],
    all: &mut Elements,
) {
    let holder = || within.map(String::from).into_iter().collect::<Vec<_>>();
    for message in messages {
        match message {
            Message::Arrow(arrow) => {
                let (id, base) = ids.next().expect("an id for every message");
                // Its ends and its label name it; its place in time is
                // where it stands.
                let said = format!("{:?}|{}|{}", arrow.kind, arrow.link, arrow.focal);
                all.shape(id, Some(base), said, holder());
            }
            Message::Fragment(fragment) => {
                let (_, id) = fragments
                    .iter()
                    .find(|(f, _)| std::ptr::eq(*f, fragment))
                    .expect("an id for every fragment");
                let guards: Vec<&str> = fragment.cases.iter().map(|case| case.guard.as_str()).collect();
                let said = format!("{:?}|{guards:?}", fragment.kind);
                all.shape(id.clone(), None, said, holder());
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
    entries: Vec<Entry>,
}

impl Elements {
    fn item(&mut self, id: String, item: &Item, said: String, within: Vec<String>) {
        let subject = Subject::Element(item.key.clone());
        self.entries.push(Entry {
            base: id.clone(),
            named: Named {
                id,
                subject: subject.clone(),
                within,
            },
            said,
            keyed: Some(subject),
        });
    }

    fn lines(&mut self, lines: &[Line], bases: Vec<String>) {
        for ((line, id), base) in lines.iter().zip(id::lines(lines)).zip(bases) {
            self.line(id, base, line);
        }
    }

    fn line(&mut self, id: String, base: String, line: &Line) {
        let subject = Subject::line(&line.from, &line.to);
        self.entries.push(Entry {
            named: Named {
                id,
                subject: subject.clone(),
                within: Vec::new(),
            },
            base,
            said: line_said(line),
            keyed: Some(subject),
        });
    }

    fn shape(&mut self, id: String, base: Option<String>, said: String, within: Vec<String>) {
        self.entries.push(Entry {
            base: base.unwrap_or_else(|| id.clone()),
            named: Named {
                subject: Subject::Shape(id.clone()),
                id,
                within,
            },
            said,
            keyed: None,
        });
    }

    /// A subject two elements share names neither: each is named by its id.
    fn finish(mut self) -> Vec<Entry> {
        let shared = shared(self.entries.iter().map(|entry| &entry.named));
        for entry in &mut self.entries {
            if shared.contains(&entry.named.subject) {
                entry.named.subject = Subject::Shape(entry.named.id.clone());
            }
        }
        self.entries
    }
}

/// The subjects other than ids that name more than one of `named`.
pub(crate) fn shared<'n>(named: impl Iterator<Item = &'n Named> + Clone) -> Vec<Subject> {
    named
        .clone()
        .filter(|one| !matches!(one.subject, Subject::Shape(_)))
        .filter(|one| named.clone().filter(|other| other.subject == one.subject).count() > 1)
        .map(|one| one.subject.clone())
        .collect()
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
