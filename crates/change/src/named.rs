//! Every element a diagram file names, with its id, the subject a report
//! names it by, and what holds it.

use diagram_format::{Body, Branch, Diagram, Fragment, FragmentKind, Item, Line, Message};

use crate::{Facet, Subject, id};

/// An element the file names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Named {
    /// Its id, as [`id`] gives it: the same in every version, but for an
    /// element named by its place.
    pub id: String,
    /// What kind of element it is.
    pub kind: ElementKind,
    /// What the file says to show of it, in order, each piece as written:
    /// an item's name and its second line; a task's tool after them; a
    /// part's value; a line's label; a message's label; a transition's
    /// event, guard and action as `on [guard] / action`; a zone's label; a
    /// lane's name, and a process lane's badge; a column's label; a
    /// fragment's kind (`opt`, `loop`, `alt`) and each case's guard; the
    /// event of `any`; a treemap's measure or source. Empty for what the
    /// file gives nothing to show, such as a line with no label.
    pub label: Vec<String>,
    /// The ids of the two elements it joins, from and to, when it joins
    /// two: a line, a cycle, a message (both the same actor's for a call
    /// to itself), a transition, a process's handoff, a tree's line, and
    /// `any`, which joins every state to one: its `from` is its own id,
    /// standing for every state.
    pub ends: Option<(String, String)>,
    /// What a report names it by: an element with a key by its key, a
    /// `line` or a `cycle` by its two ends when no other line of the
    /// diagram has the same two, and anything else by its id.
    pub subject: Subject,
    /// The ids of what holds it directly, the one it is drawn inside first:
    /// a step's lane, a task's lane and then its column, the box that holds
    /// a box, or else the zone of its tier, the fragment a message is in, a
    /// tree item's parent, the level just outside a level. A writer that
    /// nests elements nests each under the first; the rest only say what
    /// else holds it. Empty for an element nothing the file names holds.
    /// What holds a holder is found by its own `within`.
    pub within: Vec<String>,
    /// Which case of the fragment that holds it a message is in, counted
    /// from 0 in the order written: of an `alt`, 0 for its first case and
    /// 1 for its `else`. None for what no fragment holds.
    pub case: Option<usize>,
}

/// What kind of element a [`Named`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ElementKind {
    /// An architecture's or a dependency diagram's box.
    Box,
    /// The zone around an architecture's tier.
    Zone,
    /// A `line` of an architecture, a swimlane or a dependency diagram.
    Line,
    /// A dependency diagram's one line that runs back.
    Cycle,
    Actor,
    /// A call, a reply, a notify or a call to itself.
    Message,
    /// An opt, a loop or an alt.
    Fragment,
    State,
    Transition,
    /// The transition every state can make.
    Any,
    /// A swimlane's or a process's lane.
    Lane,
    /// A swimlane's step.
    Step,
    /// A process's column.
    Column,
    /// A process's task.
    Task,
    /// A line from one task of a process to another.
    Handoff,
    /// A tree's item.
    Item,
    /// The line from a tree's item to a child.
    TreeLine,
    /// A nested diagram's level.
    Level,
    /// A treemap's part.
    Part,
    /// What a treemap's area stands for.
    Measure,
    /// Where a treemap's numbers come from.
    Source,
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
    /// What it says of each [`Facet`] a layout draws apart from it, when it
    /// says it: a state that starts or ends, an alt's second case and its
    /// guard.
    pub facets: Vec<(Facet, String)>,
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
                    let label = vec![zone.label.clone()];
                    all.shape(id::zone(index), None, ElementKind::Zone, label, None, said, vec![]);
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
                    ElementKind::Box,
                    &held.item,
                    item_said(&held.item),
                    zone.into_iter().collect(),
                );
                for inner in &held.holds {
                    all.item(
                        id::boxed(&inner.key),
                        ElementKind::Box,
                        inner,
                        item_said(inner),
                        vec![id::boxed(&held.item.key)],
                    );
                }
            }
            all.lines(&body.lines, id::line_bases(&body.lines), id::boxed);
        }
        Body::Sequence(body) => {
            for actor in &body.actors {
                all.item(
                    id::actor(&actor.key),
                    ElementKind::Actor,
                    actor,
                    item_said(actor),
                    vec![],
                );
            }
            let mut ids = id::messages(body).into_iter().zip(id::message_bases(body));
            let fragments = id::fragments(body);
            walk(&body.messages, None, &mut ids, &fragments, &mut all);
        }
        Body::State(body) => {
            for state in &body.states {
                let said = format!("{}|{}|{}", item_said(&state.item), state.start, state.end);
                all.item(
                    id::state(&state.item.key),
                    ElementKind::State,
                    &state.item,
                    said,
                    vec![],
                );
                let facets = &mut all.entries.last_mut().unwrap().facets;
                if state.start {
                    facets.push((Facet::Start, String::new()));
                }
                if state.end {
                    facets.push((Facet::End, String::new()));
                }
            }
            let ids = id::transitions(body).into_iter().zip(id::transition_bases(body));
            for (transition, (id, base)) in body.transitions.iter().zip(ids) {
                // Whether it is on the main path only orders the states:
                // it says where they stand.
                let said = format!("{:?}|{:?}|{}", transition.guard, transition.action, transition.focal);
                let ends = Some((id::state(&transition.from), id::state(&transition.to)));
                let label = vec![transition.label()];
                all.shape(id, Some(base), ElementKind::Transition, label, ends, said, vec![]);
            }
            if let Some(any) = &body.from_any {
                let said = format!("{:?}|{:?}", any.to, any.on);
                let label = vec![any.on.clone()];
                let ends = Some((id::ANY.to_string(), id::state(&any.to)));
                all.shape(id::ANY.to_string(), None, ElementKind::Any, label, ends, said, vec![]);
            }
        }
        Body::Swimlane(body) => {
            for lane in &body.lanes {
                let (said, label) = (format!("{:?}", lane.name), vec![lane.name.clone()]);
                all.shape(id::lane(&lane.key), None, ElementKind::Lane, label, None, said, vec![]);
                for step in &lane.steps {
                    let within = vec![id::lane(&lane.key)];
                    all.item(id::step(&step.key), ElementKind::Step, step, item_said(step), within);
                }
            }
            all.lines(&body.lines, id::line_bases(&body.lines), id::step);
        }
        Body::Process(body) => {
            for column in &body.columns {
                // Its number is its place among the columns.
                let said = format!("{:?}|{}", column.label, column.focal);
                let label = vec![column.label.clone()];
                all.shape(
                    id::column(&column.key),
                    None,
                    ElementKind::Column,
                    label,
                    None,
                    said,
                    vec![],
                );
            }
            for lane in &body.lanes {
                let said = format!("{:?}|{:?}", lane.name, lane.badge);
                let label = vec![lane.name.clone(), lane.badge.clone()];
                all.shape(id::lane(&lane.key), None, ElementKind::Lane, label, None, said, vec![]);
                for task in &lane.tasks {
                    let within = vec![id::lane(&lane.key), id::column(&task.column)];
                    let said = format!(
                        "{}|{:?}|{:?}|{:?}",
                        item_said(&task.item),
                        task.tool,
                        task.input,
                        task.output
                    );
                    all.item(id::task(&task.item.key), ElementKind::Task, &task.item, said, within);
                    all.entries.last_mut().unwrap().named.label.extend(task.tool.clone());
                }
            }
            let ids = id::handoffs(body).into_iter().zip(id::handoff_bases(body));
            for (line, (id, base)) in body.lines.iter().zip(ids) {
                let ends = Some((id::task(&line.from), id::task(&line.to)));
                let said = format!("{}", line.trigger);
                all.shape(id, Some(base), ElementKind::Handoff, vec![], ends, said, vec![]);
            }
        }
        Body::Tree(body) => {
            items(&body.root, None, &mut all);
            for branch in body.root.walk() {
                for child in &branch.children {
                    all.shape(
                        id::tree_line(&branch.item.key, &child.item.key),
                        None,
                        ElementKind::TreeLine,
                        vec![],
                        Some((id::item(&branch.item.key), id::item(&child.item.key))),
                        String::new(),
                        vec![],
                    );
                }
            }
        }
        Body::Dependency(body) => {
            for item in &body.boxes {
                all.item(id::boxed(&item.key), ElementKind::Box, item, item_said(item), vec![]);
            }
            all.lines(&body.lines, id::line_bases(&body.lines), id::boxed);
            if let Some(cycle) = &body.cycle {
                let id = id::cycle(cycle);
                all.line(id.clone(), id, ElementKind::Cycle, cycle, id::boxed);
            }
        }
        Body::Nested(body) => {
            let mut outside: Option<String> = None;
            for level in &body.levels {
                all.item(
                    id::level(&level.key),
                    ElementKind::Level,
                    level,
                    item_said(level),
                    outside.into_iter().collect(),
                );
                outside = Some(id::level(&level.key));
            }
        }
        Body::Treemap(body) => {
            let (said, label) = (format!("{:?}", body.measure), vec![body.measure.clone()]);
            all.shape(
                id::MEASURE.to_string(),
                None,
                ElementKind::Measure,
                label,
                None,
                said,
                vec![],
            );
            for part in &body.parts {
                let said = format!("{}|{}|{:?}", item_said(&part.item), part.value, part.short);
                all.item(id::part(&part.item.key), ElementKind::Part, &part.item, said, vec![]);
                all.entries.last_mut().unwrap().named.label.push(part.value.to_string());
            }
            let (said, label) = (format!("{:?}", body.source), vec![body.source.clone()]);
            all.shape(
                id::SOURCE.to_string(),
                None,
                ElementKind::Source,
                label,
                None,
                said,
                vec![],
            );
        }
    }
    all.finish()
}

/// A tree's items, each with its parent, depth first.
fn items(branch: &Branch, parent: Option<&str>, all: &mut Elements) {
    let id = id::item(&branch.item.key);
    all.item(
        id.clone(),
        ElementKind::Item,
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
    within: Option<(&str, usize)>,
    ids: &mut impl Iterator<Item = (String, String)>,
    fragments: &[(&Fragment, String)],
    all: &mut Elements,
) {
    let holder = || within.map(|(id, _)| id.to_string()).into_iter().collect::<Vec<_>>();
    let case = within.map(|(_, case)| case);
    for message in messages {
        match message {
            Message::Arrow(arrow) => {
                let (id, base) = ids.next().expect("an id for every message");
                // Its ends and its label name it; its place in time is
                // where it stands.
                let said = format!("{:?}|{}|{}", arrow.kind, arrow.link, arrow.focal);
                let ends = Some((id::actor(&arrow.from), id::actor(&arrow.to)));
                let label = vec![arrow.label.clone()];
                all.shape(id, Some(base), ElementKind::Message, label, ends, said, holder());
                all.entries.last_mut().unwrap().named.case = case;
            }
            Message::Fragment(fragment) => {
                let (_, id) = fragments
                    .iter()
                    .find(|(f, _)| std::ptr::eq(*f, fragment))
                    .expect("an id for every fragment");
                let guards: Vec<&str> = fragment.cases.iter().map(|case| case.guard.as_str()).collect();
                let said = format!("{:?}|{guards:?}", fragment.kind);
                let word = match fragment.kind {
                    FragmentKind::Opt => "opt",
                    FragmentKind::Loop => "loop",
                    FragmentKind::Alt => "alt",
                };
                let label = std::iter::once(word.to_string())
                    .chain(guards.iter().map(|guard| guard.to_string()))
                    .collect();
                all.shape(id.clone(), None, ElementKind::Fragment, label, None, said, holder());
                let entry = all.entries.last_mut().unwrap();
                entry.named.case = case;
                if let Some(second) = fragment.cases.get(1) {
                    entry.facets.push((Facet::Else, String::new()));
                    entry.facets.push((Facet::ElseGuard, second.guard.clone()));
                }
                for (n, case) in fragment.cases.iter().enumerate() {
                    walk(&case.messages, Some((id, n)), ids, fragments, all);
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
    fn item(&mut self, id: String, kind: ElementKind, item: &Item, said: String, within: Vec<String>) {
        let subject = Subject::Element(item.key.clone());
        let label = std::iter::once(item.name.clone()).chain(item.sub.clone()).collect();
        self.entries.push(Entry {
            base: id.clone(),
            named: Named {
                id,
                kind,
                label,
                ends: None,
                subject: subject.clone(),
                within,
                case: None,
            },
            said,
            keyed: Some(subject),
            facets: Vec::new(),
        });
    }

    /// The lines the file writes, each joining the elements `end` gives
    /// the ids of by their keys.
    fn lines(&mut self, lines: &[Line], bases: Vec<String>, end: fn(&str) -> String) {
        for ((line, id), base) in lines.iter().zip(id::lines(lines)).zip(bases) {
            self.line(id, base, ElementKind::Line, line, end);
        }
    }

    fn line(&mut self, id: String, base: String, kind: ElementKind, line: &Line, end: fn(&str) -> String) {
        let subject = Subject::line(&line.from, &line.to);
        self.entries.push(Entry {
            named: Named {
                id,
                kind,
                label: line.label.clone().into_iter().collect(),
                ends: Some((end(&line.from), end(&line.to))),
                subject: subject.clone(),
                within: Vec::new(),
                case: None,
            },
            base,
            said: line_said(line),
            keyed: Some(subject),
            facets: Vec::new(),
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn shape(
        &mut self,
        id: String,
        base: Option<String>,
        kind: ElementKind,
        label: Vec<String>,
        ends: Option<(String, String)>,
        said: String,
        within: Vec<String>,
    ) {
        self.entries.push(Entry {
            base: base.unwrap_or_else(|| id.clone()),
            named: Named {
                subject: Subject::Shape(id.clone()),
                id,
                kind,
                label,
                ends,
                within,
                case: None,
            },
            said,
            keyed: None,
            facets: Vec::new(),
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
