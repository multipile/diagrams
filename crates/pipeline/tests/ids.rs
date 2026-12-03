//! The ids of a diagram's elements are decided before it is laid out: the
//! layout gives every element the file names the id `diagram-change` gives
//! it, and says of every element only it makes which of those it is drawn
//! for.

mod common;

use std::collections::{BTreeMap, BTreeSet};

use common::*;
use diagram_document::scene::{Origin, Scene, Shape};
use diagram_pipeline::change::{self, id};
use diagram_pipeline::format::Body;

/// What the drawing names a shape by: the key of the element it draws, or
/// the two ends of the line.
fn subject(shape: &Shape) -> Option<change::Subject> {
    match shape {
        Shape::Box(shape) => shape.key.clone().map(change::Subject::Element),
        Shape::Region(shape) => shape.key.clone().map(change::Subject::Element),
        Shape::Line(shape) => shape.ends.clone().map(|(from, to)| change::Subject::Line { from, to }),
        _ => None,
    }
}

/// How many elements of `scene` the drawing names by `subject`.
fn count(scene: &Scene, subject: &change::Subject) -> usize {
    scene
        .elements
        .iter()
        .filter(|element| self::subject(&element.shape).as_ref() == Some(subject))
        .count()
}

fn diagram(source: &str) -> diagram_pipeline::Diagram {
    diagram_pipeline::read(source).unwrap().diagram
}

/// The ids of the elements a file may repeat, in the order the change pile
/// numbers them.
fn numbered(diagram: &diagram_pipeline::Diagram) -> Vec<String> {
    match &diagram.body {
        Body::Architecture(body) => id::lines(&body.lines),
        Body::Swimlane(body) => id::lines(&body.lines),
        Body::Dependency(body) => id::lines(&body.lines),
        Body::Process(body) => id::handoffs(body),
        Body::State(body) => id::transitions(body),
        Body::Sequence(body) => id::messages(body),
        _ => Vec::new(),
    }
}

/// Each element only the layout makes, by its id, with what it is drawn for.
fn owners(scene: &Scene) -> BTreeMap<&str, Option<&str>> {
    scene
        .elements
        .iter()
        .filter(|element| matches!(element.origin, Origin::Derived { .. }))
        .map(|element| (element.id.as_str(), element.origin.owner()))
        .collect()
}

#[test]
fn the_layout_gives_every_element_the_file_names_the_id_change_gives_it() {
    for case in all_cases() {
        let diagram = case.diagram();
        let named = change::elements(&diagram);
        let ids: Vec<&str> = named.iter().map(|named| named.id.as_str()).collect();
        let unique: BTreeSet<&str> = ids.iter().copied().collect();
        assert_eq!(unique.len(), ids.len(), "{}: an id given twice: {ids:?}", case.name);

        let scene = diagram_document::layout(&diagram);
        let laid: BTreeSet<&str> = scene
            .elements
            .iter()
            .filter(|element| element.origin == Origin::Named)
            .map(|element| element.id.as_str())
            .collect();
        let owned: BTreeSet<&str> = owners(&scene).into_values().flatten().collect();
        // Every element the file names is laid out under its id, or, when
        // the layout draws it only as something it makes, such as a
        // treemap's measure in a caption, owns what is drawn for it.
        for id in &unique {
            assert!(
                laid.contains(id) || owned.contains(id),
                "{}: {id} is named but not laid out",
                case.name
            );
        }
        let unnamed: Vec<&&str> = laid.difference(&unique).collect();
        assert!(
            unnamed.is_empty(),
            "{}: laid out, but the file names no such element: {unnamed:?}",
            case.name
        );
        for owner in &owned {
            assert!(unique.contains(owner), "{}: {owner} owns but is not named", case.name);
        }
        // What repeats is laid out in the order it is numbered in, so the
        // second of two is the second the file writes.
        let numbered = numbered(&diagram);
        let in_scene: Vec<&str> = scene
            .elements
            .iter()
            .map(|element| element.id.as_str())
            .filter(|id| numbered.iter().any(|n| n == id))
            .collect();
        assert_eq!(in_scene, numbered, "{}", case.name);
        // And a report names each by the subject the drawing does.
        for element in &scene.elements {
            let Some(named) = named.iter().find(|named| named.id == element.id) else {
                continue;
            };
            let subject = match subject(&element.shape) {
                Some(subject) if count(&scene, &subject) <= 1 => subject,
                _ => change::Subject::Shape(element.id.clone()),
            };
            assert_eq!(named.subject, subject, "{}: {}", case.name, element.id);
        }
    }
}

#[test]
fn what_only_the_layout_makes_is_drawn_for_the_element_it_belongs_to() {
    for case in all_cases() {
        let diagram = case.diagram();
        let scene = diagram_document::layout(&diagram);
        let owners = owners(&scene);
        let owner = |id: &str| -> Option<&str> {
            *owners
                .get(id)
                .unwrap_or_else(|| panic!("{}: no {id} is drawn", case.name))
        };
        match &diagram.body {
            Body::Sequence(body) => {
                for actor in &body.actors {
                    let owner = owner(&format!("lifeline:{}", actor.key));
                    assert_eq!(owner, Some(id::actor(&actor.key).as_str()), "{}", case.name);
                }
            }
            Body::State(body) => {
                let start = body.states.iter().find(|state| state.start).unwrap();
                let start = id::state(&start.item.key);
                assert_eq!(owner("start"), Some(start.as_str()), "{}", case.name);
                assert_eq!(owner("line:start"), Some(start.as_str()), "{}", case.name);
                for state in body.states.iter().filter(|state| state.end) {
                    let state_id = id::state(&state.item.key);
                    assert_eq!(owner(&format!("end:{}", state.item.key)), Some(state_id.as_str()));
                    assert_eq!(owner(&format!("line:end:{}", state.item.key)), Some(state_id.as_str()));
                }
            }
            Body::Treemap(_) => {
                let captions: Vec<&str> = scene
                    .elements
                    .iter()
                    .filter(|element| matches!(element.origin, Origin::Derived { .. }))
                    .map(|element| element.id.as_str())
                    .collect();
                let last = captions.len() - 1;
                assert_eq!(owner(captions[0]), Some(id::MEASURE), "{}", case.name);
                assert_eq!(owner(captions[last]), Some(id::SOURCE), "{}", case.name);
                for caption in &captions[1..last] {
                    assert_eq!(
                        owner(caption),
                        None,
                        "{}: the legend is drawn for no one part",
                        case.name
                    );
                }
            }
            _ => assert!(owners.is_empty(), "{}: {owners:?}", case.name),
        }
    }
}

#[test]
fn a_sequence_draws_each_bar_and_each_divider_for_what_opens_it() {
    let diagram = diagram(
        r#"
diagram sequence version=1 {
  title "t"
  desc "d"
  actor a
  actor b
  call a b "ask"
  reply b a "ok"
  alt {
    case "hit" {
      call a b "ask"
      reply b a "ok"
    }
    case "else" {
      notify a b "miss"
    }
  }
  call a b "ask"
  reply b a "ok"
}
"#,
    );
    let scene = diagram_document::layout(&diagram);
    let messages: Vec<&str> = scene
        .elements
        .iter()
        .map(|element| element.id.as_str())
        .filter(|id| id.starts_with("message:"))
        .collect();
    assert_eq!(
        messages,
        [
            "message:a->b:ask",
            "message:b->a:ok",
            "message:a->b:ask#2",
            "message:b->a:ok#2",
            "message:a->b:miss",
            "message:a->b:ask#3",
            "message:b->a:ok#3",
        ]
    );
    let owners = owners(&scene);
    let expected: BTreeMap<&str, Option<&str>> = [
        ("lifeline:a", Some("actor:a")),
        ("lifeline:b", Some("actor:b")),
        ("activation:b:0", Some("message:a->b:ask")),
        ("activation:b:1", Some("message:a->b:ask#2")),
        ("activation:b:2", Some("message:a->b:ask#3")),
        ("fragment:0:else", Some("fragment:0")),
        ("fragment:0:guard", Some("fragment:0")),
    ]
    .into_iter()
    .collect();
    assert_eq!(owners, expected);
}
