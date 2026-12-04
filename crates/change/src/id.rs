//! The id of every element a diagram file names, the same in every version
//! of the diagram for the same element, but for the few named by their
//! place, below.
//!
//! An element with a key is named by its key: `box:cli`, `state:open`.
//! Anything the file names by no key is named by what it says: a line by
//! its two ends, `line:cli->storage`, a message by its ends and its label,
//! `message:client->server:read`, a transition by its ends and its event.
//! Of two such elements with the same id, the second in the order the file
//! writes them is given `#2`, the third `#3`: `line:a->b#2`.
//!
//! A few ids are positional, since the file names the element by nothing
//! else: a zone by the index of its tier, `zone:<n>`, a fragment of a
//! sequence by its place among the fragments, `fragment:<n>` (see
//! [`fragments`]), and a nested
//! diagram's level by its depth, `level:level-<n>`, since its key is
//! `level-<n>`. Inserting one before another gives the later ones the ids
//! the earlier ones had: compared, the later ones are changed, and the last
//! is added.
//!
//! A tree's item is keyed by the names on its path from the root, so
//! renaming an item gives it and every item under it another id.

use std::collections::BTreeMap;

use diagram_format::{Arrow, ArrowKind, Fragment, Line, Message, Sequence};

/// The ids of `bases`, in order: the second of the same id given `#2`, the
/// third `#3`.
pub fn numbered(bases: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    bases
        .into_iter()
        .map(|base| {
            let n = seen.entry(base.clone()).or_default();
            *n += 1;
            if *n == 1 { base } else { format!("{base}#{n}") }
        })
        .collect()
}

/// A box of an architecture or a dependency diagram.
pub fn boxed(key: &str) -> String {
    format!("box:{key}")
}

pub fn actor(key: &str) -> String {
    format!("actor:{key}")
}

pub fn state(key: &str) -> String {
    format!("state:{key}")
}

/// A step of a swimlane.
pub fn step(key: &str) -> String {
    format!("step:{key}")
}

/// A task of a process.
pub fn task(key: &str) -> String {
    format!("task:{key}")
}

/// An item of a tree, by its key: the names on its path from the root.
pub fn item(key: &str) -> String {
    format!("item:{key}")
}

/// A part of a treemap.
pub fn part(key: &str) -> String {
    format!("part:{key}")
}

/// A level of a nested diagram, by its key: `level-<n>`, its depth.
pub fn level(key: &str) -> String {
    format!("level:{key}")
}

/// A lane of a swimlane or a process.
pub fn lane(key: &str) -> String {
    format!("lane:{key}")
}

/// A column of a process.
pub fn column(key: &str) -> String {
    format!("column:{key}")
}

/// The zone around the tier at `tier`, counted from 0 along the flow.
/// Positional: see the module's doc.
pub fn zone(tier: usize) -> String {
    format!("zone:{tier}")
}

/// The `n`th fragment of a sequence, counted from 0 in the order the
/// fragments end, which is the order written, since none is inside
/// another. Positional: see the module's doc.
pub fn fragment(n: usize) -> String {
    format!("fragment:{n}")
}

/// The else case of the fragment with the id `fragment`: an alt's second
/// case, drawn as the line between its cases and its guard under it.
pub fn fragment_else(fragment: &str) -> String {
    format!("{fragment}:else")
}

/// The transition every state of a state machine can make.
pub const ANY: &str = "any";

/// Where a state machine starts: the dot it starts from, and the line from
/// it into the state the file says starts.
pub const START: &str = "start";

/// Where the state with `key` ends: the ringed dot it leads to, there only
/// while the file says the state ends.
pub fn end(key: &str) -> String {
    format!("end:{key}")
}

/// What a treemap's area stands for.
pub const MEASURE: &str = "measure";

/// Where a treemap's numbers come from.
pub const SOURCE: &str = "source";

/// A line of a tree, from a parent to a child, by their keys. A child has
/// one parent, so no two are the same.
pub fn tree_line(parent: &str, child: &str) -> String {
    format!("line:{parent}->{child}")
}

/// The ids of `lines`, in the order written: the `line`s of an
/// architecture, a swimlane or a dependency diagram.
pub fn lines(lines: &[Line]) -> Vec<String> {
    numbered(line_bases(lines))
}

/// The id each of `lines` has before it is numbered.
pub(crate) fn line_bases(lines: &[Line]) -> Vec<String> {
    between(lines.iter().map(|line| (&line.from, &line.to)))
}

/// `line:<from>-><to>` for each pair of ends, not yet numbered.
fn between<'k>(ends: impl Iterator<Item = (&'k String, &'k String)>) -> Vec<String> {
    ends.map(|(from, to)| format!("line:{from}->{to}")).collect()
}

/// The id of a dependency diagram's cycle.
pub fn cycle(cycle: &Line) -> String {
    format!("cycle:{}->{}", cycle.from, cycle.to)
}

/// The ids of a process's lines, in the order written.
pub fn handoffs(process: &diagram_format::Process) -> Vec<String> {
    numbered(handoff_bases(process))
}

/// The id each of a process's lines has before it is numbered.
pub(crate) fn handoff_bases(process: &diagram_format::Process) -> Vec<String> {
    between(process.lines.iter().map(|line| (&line.from, &line.to)))
}

/// The ids of a state machine's transitions, in the order written.
pub fn transitions(machine: &diagram_format::StateMachine) -> Vec<String> {
    numbered(transition_bases(machine))
}

/// The id each transition has before it is numbered.
pub(crate) fn transition_bases(machine: &diagram_format::StateMachine) -> Vec<String> {
    machine
        .transitions
        .iter()
        .map(|t| format!("transition:{}->{}:{}", t.from, t.to, t.on))
        .collect()
}

/// The ids of a sequence's messages in time order, the messages of a
/// fragment where it is written.
pub fn messages(sequence: &Sequence) -> Vec<String> {
    numbered(message_bases(sequence))
}

/// The id each message has before it is numbered, in time order.
pub(crate) fn message_bases(sequence: &Sequence) -> Vec<String> {
    arrows(&sequence.messages)
        .iter()
        .map(|arrow| format!("message:{}->{}:{}", arrow.from, arrow.to, arrow.label))
        .collect()
}

/// Which reply answers each message, by their places in time order, the
/// order [`messages`] gives: for a call from one actor to another, the
/// first later reply from the actor called back to the caller, if there is
/// one; for any other message, none. A layout holds the actor called active
/// from the call to its answer, and a call and its answer are shown
/// together.
pub fn answers(sequence: &Sequence) -> Vec<Option<usize>> {
    let all = arrows(&sequence.messages);
    all.iter()
        .enumerate()
        .map(|(n, arrow)| {
            if arrow.kind != ArrowKind::Call || arrow.from == arrow.to {
                return None;
            }
            all[n + 1..]
                .iter()
                .position(|reply| reply.kind == ArrowKind::Reply && reply.from == arrow.to && reply.to == arrow.from)
                .map(|k| n + 1 + k)
        })
        .collect()
}

/// A sequence's fragments with their ids, in the order they end, which is
/// the order [`fragment`] counts them in.
pub fn fragments(sequence: &Sequence) -> Vec<(&Fragment, String)> {
    let mut ended = Vec::new();
    ends(&sequence.messages, &mut ended);
    ended.into_iter().enumerate().map(|(n, f)| (f, fragment(n))).collect()
}

fn ends<'s>(messages: &'s [Message], ended: &mut Vec<&'s Fragment>) {
    for message in messages {
        if let Message::Fragment(f) = message {
            for case in &f.cases {
                ends(&case.messages, ended);
            }
            ended.push(f);
        }
    }
}

/// The messages in time order.
fn arrows(messages: &[Message]) -> Vec<&Arrow> {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_repeated_id_is_numbered_in_the_order_written() {
        let bases = ["line:a->b", "line:b->c", "line:a->b", "line:a->b", "line:b->c"].map(String::from);
        assert_eq!(
            numbered(bases),
            vec!["line:a->b", "line:b->c", "line:a->b#2", "line:a->b#3", "line:b->c#2"]
        );
    }

    #[test]
    fn messages_are_numbered_in_time_order_through_a_fragment() {
        let read = diagram_format::read(
            r#"
diagram sequence version=1 {
  title "t"
  desc "d"
  actor a
  actor b
  call a b "ask"
  opt "again" {
    call a b "ask"
  }
  call a b "ask"
}
"#,
        )
        .unwrap();
        let diagram_format::Body::Sequence(body) = &read.diagram.body else {
            panic!("a sequence")
        };
        assert_eq!(
            messages(body),
            vec!["message:a->b:ask", "message:a->b:ask#2", "message:a->b:ask#3"]
        );
    }
}
