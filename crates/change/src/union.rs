//! Two versions of a diagram as one: the drawn diagram, with each element
//! only the first version had put back where it stood ([`Marked::union`]).
//!
//! The union is a diagram of the same type, so whatever lays a diagram out
//! lays it out, and gives what was removed a place of its own beside what
//! is there now, instead of where the first version's own layout put it.
//! It is no file's: nothing reads it, and no rule holds it. Every element
//! it names is a subject of one of the two versions, which
//! [`Union::subject`] gives by the id the union names it by.
//!
//! An element removed goes back into what held it, after the last element
//! before it, in the first version, that the drawn diagram has too, or
//! first when there is none: a box into its tier, a step into its lane, a
//! message into its fragment's case, a state among the states. What it
//! holds goes back with it, as far as it was removed too: whatever the
//! drawn diagram has stays where the drawn diagram has it. A removed end
//! is put back on its state, and the start, when it was removed, on the
//! state it started. An alt's removed else case goes back as its
//! fragment's second case, with whatever of it was removed.
//!
//! What the first version alone had and nothing marks removed is not put
//! back: it is no part of the change. Two things have no place to go back
//! to, and are left out: a zone removed from a tier the drawn diagram
//! still has, which is what a zone named by its place is when a tier is
//! inserted before it, and a dependency diagram's removed cycle when the
//! drawn diagram has a cycle of its own.
//!
//! A union may hold what no file may say, such as two tasks in one cell,
//! or an `opt` with a second case: whatever lays it out takes it as it is.

use std::collections::{BTreeMap, HashMap};

use diagram_format::{
    ArchBox, Architecture, Arrow, Body, Branch, Case, Dependency, Diagram, Fragment, Item, Line, Message, Nested,
    Process, Sequence, Span, StateMachine, Swimlane, Tree, Treemap,
};

use crate::named::{ElementKind, Named, entries};
use crate::{Marked, Status, id};

/// What an element of a [`Union`] is: a subject of the drawn diagram, or
/// one only the first version had.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Origin {
    /// Its id in its own version.
    pub id: String,
    /// Whether it is the first version's alone: removed.
    pub first: bool,
}

/// Two versions of a diagram as one diagram ([`Marked::union`]).
#[derive(Debug, Clone)]
pub struct Union {
    diagram: Diagram,
    /// Each element the union names, by the id the union gives it.
    origins: BTreeMap<String, Origin>,
}

impl Union {
    /// The union: a diagram of the drawn diagram's type, to be laid out.
    pub fn diagram(&self) -> &Diagram {
        &self.diagram
    }

    /// The subject the element the union names `id` is, in its own
    /// version. None for an id the union names nothing by.
    pub fn subject(&self, id: &str) -> Option<&Origin> {
        self.origins.get(id)
    }

    /// Every element the union names, in the order its walk finds them,
    /// with what it is.
    pub fn elements(&self) -> Vec<(Named, Origin)> {
        crate::elements(&self.diagram)
            .into_iter()
            .map(|named| {
                let origin = self.origins[&named.id].clone();
                (named, origin)
            })
            .collect()
    }
}

impl Marked {
    /// The two versions as one diagram, as the module says: the drawn
    /// diagram, with each element the first version alone had that is
    /// marked removed put back where it stood. A plain diagram is its own
    /// union.
    pub fn union(&self) -> Union {
        let after = self.diagram();
        let Some(before) = self.before() else {
            return Union {
                origins: crate::elements(after)
                    .into_iter()
                    .map(|named| {
                        let origin = Origin {
                            id: named.id.clone(),
                            first: false,
                        };
                        (named.id, origin)
                    })
                    .collect(),
                diagram: after.clone(),
            };
        };
        // The first version's spans are moved past every span of the drawn
        // diagram, so that each element of the union says, by where it is
        // written, which version it is of and which element of it.
        let shift = entries(after)
            .iter()
            .map(|entry| entry.span.offset + entry.span.len)
            .max()
            .unwrap_or(0)
            + 1;
        let before = shifted(before, shift);
        let put = Put { marked: self };
        let body = match (&after.body, &before.body) {
            (Body::Architecture(a), Body::Architecture(b)) => Body::Architecture(put.architecture(a, b)),
            (Body::Sequence(a), Body::Sequence(b)) => Body::Sequence(put.sequence(a, b)),
            (Body::State(a), Body::State(b)) => Body::State(put.state(a, b)),
            (Body::Swimlane(a), Body::Swimlane(b)) => Body::Swimlane(put.swimlane(a, b)),
            (Body::Process(a), Body::Process(b)) => Body::Process(put.process(a, b)),
            (Body::Tree(a), Body::Tree(b)) => Body::Tree(put.tree(a, b)),
            (Body::Dependency(a), Body::Dependency(b)) => Body::Dependency(put.dependency(a, b)),
            (Body::Nested(a), Body::Nested(b)) => Body::Nested(put.nested(a, b)),
            (Body::Treemap(a), Body::Treemap(b)) => Body::Treemap(put.treemap(a, b)),
            _ => unreachable!("a comparison is of two diagrams of one type"),
        };
        let diagram = Diagram { body, ..after.clone() };
        let by_place = |diagram: &Diagram| -> HashMap<(ElementKind, usize, usize), String> {
            entries(diagram)
                .into_iter()
                .map(|entry| ((entry.named.kind, entry.span.offset, entry.span.len), entry.named.id))
                .collect()
        };
        let (drawn, first) = (by_place(after), by_place(&before));
        let origins = entries(&diagram)
            .into_iter()
            .map(|entry| {
                let place = (entry.named.kind, entry.span.offset, entry.span.len);
                let id = entry.named.id;
                let origin = if let Some(drawn) = drawn.get(&place) {
                    Origin {
                        id: drawn.clone(),
                        first: false,
                    }
                } else if let Some(first) = first.get(&place) {
                    Origin {
                        id: first.clone(),
                        first: true,
                    }
                } else if !self.names(&id) && self.status_before(&id) == Status::Removed {
                    // An end or a start put back on a state the drawn
                    // diagram has, which is written where the state is.
                    Origin {
                        id: id.clone(),
                        first: true,
                    }
                } else {
                    Origin {
                        id: id.clone(),
                        first: false,
                    }
                };
                (id, origin)
            })
            .collect();
        Union { diagram, origins }
    }
}

/// Puts each removed element of the first version back into the drawn one.
struct Put<'m> {
    marked: &'m Marked,
}

impl Put<'_> {
    /// Whether the element of the first version with `id` is marked
    /// removed.
    fn removed(&self, id: &str) -> bool {
        self.marked.status_before(id) == Status::Removed
    }

    /// `after`, each with its id, with every element of `before`, each
    /// with its first-version id, that is marked removed put back after
    /// the last element before it that `after` has too.
    fn back<T>(&self, after: Vec<(String, T)>, before: Vec<(String, T)>) -> Vec<T> {
        let mut follows: HashMap<Option<usize>, Vec<T>> = HashMap::new();
        let mut anchor = None;
        for (id, element) in before {
            if let Some(at) = self
                .marked
                .drawn(&id)
                .and_then(|drawn| after.iter().position(|(other, _)| other == drawn))
            {
                anchor = Some(at);
            } else if self.removed(&id) {
                follows.entry(anchor).or_default().push(element);
            }
        }
        let mut all = follows.remove(&None).unwrap_or_default();
        for (at, (_, element)) in after.into_iter().enumerate() {
            all.push(element);
            all.extend(follows.remove(&Some(at)).unwrap_or_default());
        }
        all
    }

    /// The element of `before` the drawn element `id` is, by its
    /// first-version id.
    fn was<'b, T>(&self, id: &str, before: &'b [(String, T)]) -> Option<&'b T> {
        let first = self.marked.first(id)?;
        before
            .iter()
            .find(|(other, _)| other == first)
            .map(|(_, element)| element)
    }

    fn items(&self, after: &[Item], before: &[Item], id: fn(&str) -> String) -> Vec<Item> {
        self.back(
            after.iter().map(|item| (id(&item.key), item.clone())).collect(),
            before.iter().map(|item| (id(&item.key), item.clone())).collect(),
        )
    }

    fn lines(&self, after: &[Line], before: &[Line]) -> Vec<Line> {
        self.back(
            id::lines(after).into_iter().zip(after.iter().cloned()).collect(),
            id::lines(before).into_iter().zip(before.iter().cloned()).collect(),
        )
    }

    fn architecture(&self, after: &Architecture, before: &Architecture) -> Architecture {
        let key = |held: &ArchBox| id::boxed(&held.item.key);
        let olds: Vec<(String, &ArchBox)> = before.boxes.iter().map(|held| (key(held), held)).collect();
        // A box the drawn diagram has holds what it holds now, and what it
        // held that was removed.
        let kept: Vec<(String, ArchBox)> = after
            .boxes
            .iter()
            .map(|held| {
                let holds = match self.was(&key(held), &olds) {
                    Some(old) => self.items(&held.holds, &old.holds, id::boxed),
                    None => held.holds.clone(),
                };
                (
                    key(held),
                    ArchBox {
                        item: held.item.clone(),
                        holds,
                    },
                )
            })
            .collect();
        // A box removed holds what it held that was removed too.
        let gone: Vec<(String, ArchBox)> = before
            .boxes
            .iter()
            .map(|held| {
                let holds = held
                    .holds
                    .iter()
                    .filter(|inner| self.removed(&id::boxed(&inner.key)))
                    .cloned()
                    .collect();
                (
                    key(held),
                    ArchBox {
                        item: held.item.clone(),
                        holds,
                    },
                )
            })
            .collect();
        let boxes = self.back(kept, gone);

        // Each removed box goes into the tier of the box before it in its
        // first tier that the drawn diagram has, or else of the one after
        // it; when the drawn diagram has none of its first tier, that tier
        // goes back, after the tier of the last box before it the drawn
        // diagram has.
        let mut tiers = after.tiers.clone();
        let tier_of = |tiers: &[diagram_format::Tier], key: &str| {
            tiers.iter().position(|tier| tier.keys.iter().any(|k| k == key))
        };
        let drawn_key = |key: &str| -> Option<String> {
            self.marked
                .drawn(&id::boxed(key))
                .and_then(|drawn| drawn.strip_prefix("box:"))
                .map(String::from)
        };
        let mut placed_tier: Vec<Option<usize>> = vec![None; before.tiers.len()];
        let mut last_drawn: Option<String> = None;
        for (index, tier) in before.tiers.iter().enumerate() {
            let removed: Vec<&String> = tier.keys.iter().filter(|key| self.removed(&id::boxed(key))).collect();
            let kept: Vec<String> = tier.keys.iter().filter_map(|key| drawn_key(key)).collect();
            if kept.is_empty() {
                if !removed.is_empty() {
                    let at = last_drawn
                        .as_deref()
                        .and_then(|key| tier_of(&tiers, key))
                        .map_or(0, |at| at + 1);
                    let zone = tier.zone.clone().filter(|_| self.removed(&id::zone(index)));
                    tiers.insert(
                        at,
                        diagram_format::Tier {
                            keys: removed.into_iter().cloned().collect(),
                            zone,
                            span: tier.span,
                        },
                    );
                    placed_tier[index] = Some(at);
                    last_drawn = tiers[at].keys.last().cloned().or(last_drawn);
                }
                continue;
            }
            for (n, key) in tier.keys.iter().enumerate() {
                if drawn_key(key).is_some() || !self.removed(&id::boxed(key)) {
                    continue;
                }
                let before_it = tier.keys[..n].iter().rev().find_map(|k| drawn_key(k));
                let after_it = tier.keys[n + 1..].iter().find_map(|k| drawn_key(k));
                let (anchor, offset) = match (&before_it, &after_it) {
                    (Some(k), _) => (k.clone(), 1),
                    (None, Some(k)) => (k.clone(), 0),
                    (None, None) => continue,
                };
                let Some(t) = tier_of(&tiers, &anchor) else { continue };
                let at = tiers[t].keys.iter().position(|k| *k == anchor).unwrap() + offset;
                tiers[t].keys.insert(at, key.clone());
            }
            last_drawn = kept.last().cloned();
        }
        // A removed box no tier took is no part of the union.
        let placed: Vec<&String> = tiers.iter().flat_map(|tier| &tier.keys).collect();
        let boxes = boxes
            .into_iter()
            .filter(|held| placed.contains(&&held.item.key))
            .collect();
        Architecture {
            flow: after.flow,
            boxes,
            tiers,
            lines: self.lines(&after.lines, &before.lines),
        }
    }

    fn sequence(&self, after: &Sequence, before: &Sequence) -> Sequence {
        let ids = |sequence: &Sequence| -> Ids {
            let arrows: Vec<*const Arrow> = arrows(&sequence.messages);
            let mut ids: HashMap<*const (), String> = arrows
                .into_iter()
                .zip(id::messages(sequence))
                .map(|(arrow, id)| (arrow as *const (), id))
                .collect();
            for (fragment, id) in id::fragments(sequence) {
                ids.insert(fragment as *const Fragment as *const (), id);
            }
            ids
        };
        let (a, b) = (ids(after), ids(before));
        let before_fragments: Vec<(String, &Fragment)> = id::fragments(before)
            .into_iter()
            .map(|(fragment, id)| (id, fragment))
            .collect();
        Sequence {
            actors: self.items(&after.actors, &before.actors, id::actor),
            messages: self.messages(&after.messages, &before.messages, &a, &b, &before_fragments),
        }
    }

    fn messages(
        &self,
        after: &[Message],
        before: &[Message],
        a: &Ids,
        b: &Ids,
        fragments: &[(String, &Fragment)],
    ) -> Vec<Message> {
        let kept = after
            .iter()
            .map(|message| {
                let id = a[&message_ptr(message)].clone();
                let message = match message {
                    Message::Fragment(fragment) => Message::Fragment(match self.was(&id, fragments) {
                        Some(old) => self.fragment(&id, fragment, old, a, b, fragments),
                        None => fragment.clone(),
                    }),
                    arrow => arrow.clone(),
                };
                (id, message)
            })
            .collect();
        let gone = before
            .iter()
            .map(|message| {
                let id = b[&message_ptr(message)].clone();
                let message = match message {
                    Message::Fragment(fragment) => Message::Fragment(self.gone_fragment(fragment, b)),
                    arrow => arrow.clone(),
                };
                (id, message)
            })
            .collect();
        self.back(kept, gone)
    }

    /// A fragment the drawn diagram has, `fragment`, with what was removed
    /// of `old`, its first version, put back in each case, and its else
    /// case put back when that was removed.
    fn fragment(
        &self,
        id: &str,
        fragment: &Fragment,
        old: &Fragment,
        a: &Ids,
        b: &Ids,
        fragments: &[(String, &Fragment)],
    ) -> Fragment {
        let mut cases: Vec<Case> = fragment
            .cases
            .iter()
            .enumerate()
            .map(|(n, case)| Case {
                messages: match old.cases.get(n) {
                    Some(was) => self.messages(&case.messages, &was.messages, a, b, fragments),
                    None => case.messages.clone(),
                },
                ..case.clone()
            })
            .collect();
        if cases.len() == 1
            && let Some(otherwise) = old.cases.get(1)
            && let Some(first) = self.marked.first(id)
            && self.removed(&id::fragment_else(first))
        {
            cases.push(Case {
                messages: self.gone_messages(&otherwise.messages, b),
                ..otherwise.clone()
            });
        }
        Fragment {
            cases,
            ..fragment.clone()
        }
    }

    /// A fragment the drawn diagram does not have, with what of it was
    /// removed.
    fn gone_fragment(&self, fragment: &Fragment, b: &Ids) -> Fragment {
        Fragment {
            cases: fragment
                .cases
                .iter()
                .map(|case| Case {
                    messages: self.gone_messages(&case.messages, b),
                    ..case.clone()
                })
                .collect(),
            ..fragment.clone()
        }
    }

    fn gone_messages(&self, messages: &[Message], b: &Ids) -> Vec<Message> {
        messages
            .iter()
            .filter(|message| self.removed(&b[&message_ptr(message)]))
            .map(|message| match message {
                Message::Fragment(fragment) => Message::Fragment(self.gone_fragment(fragment, b)),
                arrow => arrow.clone(),
            })
            .collect()
    }

    fn state(&self, after: &StateMachine, before: &StateMachine) -> StateMachine {
        let key = |state: &diagram_format::State| id::state(&state.item.key);
        let started = after.states.iter().any(|state| state.start);
        let olds: Vec<(String, &diagram_format::State)> =
            before.states.iter().map(|state| (key(state), state)).collect();
        let kept = after
            .states
            .iter()
            .map(|state| {
                let mut state = state.clone();
                if let Some(old) = self.was(&key(&state), &olds) {
                    state.end |= old.end && self.removed(&id::end(&old.item.key));
                    state.start |= !started && old.start && self.removed(id::START);
                }
                (key(&state), state)
            })
            .collect();
        let gone = before
            .states
            .iter()
            .map(|state| {
                let mut state = state.clone();
                state.end &= self.removed(&id::end(&state.item.key));
                state.start &= !started && self.removed(id::START);
                (key(&state), state)
            })
            .collect();
        let transitions = self.back(
            id::transitions(after)
                .into_iter()
                .zip(after.transitions.iter().cloned())
                .collect(),
            id::transitions(before)
                .into_iter()
                .zip(before.transitions.iter().cloned())
                .collect(),
        );
        let from_any = after
            .from_any
            .clone()
            .or_else(|| before.from_any.clone().filter(|_| self.removed(id::ANY)));
        StateMachine {
            flow: after.flow,
            states: self.back(kept, gone),
            transitions,
            from_any,
        }
    }

    fn swimlane(&self, after: &Swimlane, before: &Swimlane) -> Swimlane {
        let key = |lane: &diagram_format::Lane| id::lane(&lane.key);
        let olds: Vec<(String, &diagram_format::Lane)> = before.lanes.iter().map(|lane| (key(lane), lane)).collect();
        let kept = after
            .lanes
            .iter()
            .map(|lane| {
                let mut lane = lane.clone();
                if let Some(old) = self.was(&key(&lane), &olds) {
                    lane.steps = self.items(&lane.steps, &old.steps, id::step);
                }
                (key(&lane), lane)
            })
            .collect();
        let gone = before
            .lanes
            .iter()
            .map(|lane| {
                let mut lane = lane.clone();
                lane.steps.retain(|step| self.removed(&id::step(&step.key)));
                (key(&lane), lane)
            })
            .collect();
        Swimlane {
            lanes: self.back(kept, gone),
            lines: self.lines(&after.lines, &before.lines),
        }
    }

    fn process(&self, after: &Process, before: &Process) -> Process {
        let columns = self.back(
            after.columns.iter().map(|c| (id::column(&c.key), c.clone())).collect(),
            before.columns.iter().map(|c| (id::column(&c.key), c.clone())).collect(),
        );
        let key = |lane: &diagram_format::ProcessLane| id::lane(&lane.key);
        let task = |task: &diagram_format::Task| id::task(&task.item.key);
        let olds: Vec<(String, &diagram_format::ProcessLane)> =
            before.lanes.iter().map(|lane| (key(lane), lane)).collect();
        let kept = after
            .lanes
            .iter()
            .map(|lane| {
                let mut lane = lane.clone();
                if let Some(old) = self.was(&key(&lane), &olds) {
                    lane.tasks = self.back(
                        lane.tasks.iter().map(|t| (task(t), t.clone())).collect(),
                        old.tasks.iter().map(|t| (task(t), t.clone())).collect(),
                    );
                }
                (key(&lane), lane)
            })
            .collect();
        let gone = before
            .lanes
            .iter()
            .map(|lane| {
                let mut lane = lane.clone();
                lane.tasks.retain(|t| self.removed(&task(t)));
                (key(&lane), lane)
            })
            .collect();
        let lines = self.back(
            id::handoffs(after)
                .into_iter()
                .zip(after.lines.iter().cloned())
                .collect(),
            id::handoffs(before)
                .into_iter()
                .zip(before.lines.iter().cloned())
                .collect(),
        );
        Process {
            columns,
            lanes: self.back(kept, gone),
            lines,
        }
    }

    fn tree(&self, after: &Tree, before: &Tree) -> Tree {
        Tree {
            flow: after.flow,
            root: self.branch(&after.root, Some(&before.root)),
        }
    }

    /// A branch the drawn diagram has, with its children: those it has
    /// now, and those of `old`, its first version, that were removed.
    fn branch(&self, branch: &Branch, old: Option<&Branch>) -> Branch {
        let key = |branch: &Branch| id::item(&branch.item.key);
        let olds: Vec<(String, &Branch)> = old
            .map(|old| old.children.iter().map(|child| (key(child), child)).collect())
            .unwrap_or_default();
        let kept = branch
            .children
            .iter()
            .map(|child| (key(child), self.branch(child, self.was(&key(child), &olds).copied())))
            .collect();
        let gone = old
            .map(|old| {
                old.children
                    .iter()
                    .map(|child| (key(child), self.gone_branch(child)))
                    .collect()
            })
            .unwrap_or_default();
        Branch {
            item: branch.item.clone(),
            children: self.back(kept, gone),
        }
    }

    fn gone_branch(&self, branch: &Branch) -> Branch {
        Branch {
            item: branch.item.clone(),
            children: branch
                .children
                .iter()
                .filter(|child| self.removed(&id::item(&child.item.key)))
                .map(|child| self.gone_branch(child))
                .collect(),
        }
    }

    fn dependency(&self, after: &Dependency, before: &Dependency) -> Dependency {
        let cycle = after
            .cycle
            .clone()
            .or_else(|| before.cycle.clone().filter(|cycle| self.removed(&id::cycle(cycle))));
        Dependency {
            flow: after.flow,
            boxes: self.items(&after.boxes, &before.boxes, id::boxed),
            lines: self.lines(&after.lines, &before.lines),
            cycle,
        }
    }

    fn nested(&self, after: &Nested, before: &Nested) -> Nested {
        Nested {
            levels: self.items(&after.levels, &before.levels, id::level),
        }
    }

    fn treemap(&self, after: &Treemap, before: &Treemap) -> Treemap {
        Treemap {
            parts: self.back(
                after.parts.iter().map(|p| (id::part(&p.item.key), p.clone())).collect(),
                before
                    .parts
                    .iter()
                    .map(|p| (id::part(&p.item.key), p.clone()))
                    .collect(),
            ),
            ..after.clone()
        }
    }
}

/// The id of each message and fragment of a sequence, by where it is.
type Ids = HashMap<*const (), String>;

fn message_ptr(message: &Message) -> *const () {
    match message {
        Message::Arrow(arrow) => arrow as *const Arrow as *const (),
        Message::Fragment(fragment) => fragment as *const Fragment as *const (),
    }
}

/// The arrows of `messages` in time order, the order [`id::messages`]
/// numbers them in.
fn arrows(messages: &[Message]) -> Vec<*const Arrow> {
    let mut all = Vec::new();
    for message in messages {
        match message {
            Message::Arrow(arrow) => all.push(arrow as *const Arrow),
            Message::Fragment(fragment) => {
                for case in &fragment.cases {
                    all.extend(arrows(&case.messages));
                }
            }
        }
    }
    all
}

/// `diagram` with every span `by` further on.
fn shifted(diagram: &Diagram, by: usize) -> Diagram {
    let span = |span: &mut Span| span.offset += by;
    let item = |item: &mut Item| item.span.offset += by;
    let line = |line: &mut Line| line.span.offset += by;
    let mut diagram = diagram.clone();
    match &mut diagram.body {
        Body::Architecture(body) => {
            for held in &mut body.boxes {
                item(&mut held.item);
                held.holds.iter_mut().for_each(item);
            }
            body.tiers.iter_mut().for_each(|tier| span(&mut tier.span));
            body.lines.iter_mut().for_each(line);
        }
        Body::Sequence(body) => {
            body.actors.iter_mut().for_each(item);
            shift_messages(&mut body.messages, by);
        }
        Body::State(body) => {
            body.states.iter_mut().for_each(|state| item(&mut state.item));
            body.transitions.iter_mut().for_each(|t| span(&mut t.span));
            if let Some(any) = &mut body.from_any {
                span(&mut any.span);
            }
        }
        Body::Swimlane(body) => {
            for lane in &mut body.lanes {
                span(&mut lane.span);
                lane.steps.iter_mut().for_each(item);
            }
            body.lines.iter_mut().for_each(line);
        }
        Body::Process(body) => {
            body.columns.iter_mut().for_each(|c| span(&mut c.span));
            for lane in &mut body.lanes {
                span(&mut lane.span);
                lane.tasks.iter_mut().for_each(|t| item(&mut t.item));
            }
            body.lines.iter_mut().for_each(|h| span(&mut h.span));
        }
        Body::Tree(body) => shift_branch(&mut body.root, by),
        Body::Dependency(body) => {
            body.boxes.iter_mut().for_each(item);
            body.lines.iter_mut().for_each(line);
            if let Some(cycle) = &mut body.cycle {
                line(cycle);
            }
        }
        Body::Nested(body) => body.levels.iter_mut().for_each(item),
        // The measure and the source are written nowhere apart: they are
        // the drawn diagram's.
        Body::Treemap(body) => body.parts.iter_mut().for_each(|p| item(&mut p.item)),
    }
    diagram
}

fn shift_messages(messages: &mut [Message], by: usize) {
    for message in messages {
        match message {
            Message::Arrow(arrow) => arrow.span.offset += by,
            Message::Fragment(fragment) => {
                fragment.span.offset += by;
                for case in &mut fragment.cases {
                    case.span.offset += by;
                    shift_messages(&mut case.messages, by);
                }
            }
        }
    }
}

fn shift_branch(branch: &mut Branch, by: usize) {
    branch.item.span.offset += by;
    for child in &mut branch.children {
        shift_branch(child, by);
    }
}
