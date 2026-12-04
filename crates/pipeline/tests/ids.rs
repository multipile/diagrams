//! The ids of a diagram's elements are decided before it is laid out: the
//! layout draws every subject `diagram-change` names under its id, and says
//! of every element it draws which subject it draws, or, for what draws
//! none, which element it is drawn for.

mod common;

use std::collections::{BTreeMap, BTreeSet};

use common::*;
use diagram_document::scene::{Draws, Part, Scene, Shape};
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

/// What each element of `scene` that draws no subject whole draws, by its
/// id.
fn parts(scene: &Scene) -> BTreeMap<&str, &Draws> {
    scene
        .elements
        .iter()
        .filter(|element| element.draws != Draws::Subject)
        .map(|element| (element.id.as_str(), &element.draws))
        .collect()
}

fn part_of(subject: &str, part: Part) -> Draws {
    Draws::PartOf {
        of: subject.to_string(),
        part,
    }
}

fn layout(of: Option<&str>, part: Part) -> Draws {
    Draws::Layout {
        of: of.map(String::from),
        part,
    }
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
        let whole: BTreeSet<&str> = scene
            .elements
            .iter()
            .filter(|element| element.draws == Draws::Subject)
            .map(|element| element.id.as_str())
            .collect();
        let drawn: BTreeSet<&str> = scene
            .elements
            .iter()
            .filter_map(|element| element.draws.subject(&element.id))
            .collect();
        // Every subject is drawn: under its id, or, such as a treemap's
        // measure in a caption, only as a part.
        for id in &unique {
            assert!(drawn.contains(id), "{}: {id} is named but not drawn", case.name);
        }
        // And nothing is drawn as a subject the file does not state.
        let unnamed: Vec<&&str> = drawn.difference(&unique).collect();
        assert!(
            unnamed.is_empty(),
            "{}: drawn as a subject, but the file states no such one: {unnamed:?}",
            case.name
        );
        for draws in parts(&scene).values() {
            if let Draws::Layout { of: Some(of), .. } = draws {
                assert!(
                    unique.contains(of.as_str()),
                    "{}: drawn for {of}, which is not named",
                    case.name
                );
            }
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
        for element in scene
            .elements
            .iter()
            .filter(|element| whole.contains(element.id.as_str()))
        {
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
fn what_draws_no_subject_whole_says_what_it_draws_or_is_drawn_for() {
    for case in all_cases() {
        let diagram = case.diagram();
        let scene = diagram_document::layout(&diagram);
        let parts = parts(&scene);
        let draws = |id: &str| -> &Draws {
            parts
                .get(id)
                .copied()
                .unwrap_or_else(|| panic!("{}: no {id} is drawn as a part", case.name))
        };
        match &diagram.body {
            Body::Sequence(body) => {
                for actor in &body.actors {
                    let expected = layout(Some(&id::actor(&actor.key)), Part::Lifeline);
                    assert_eq!(draws(&format!("lifeline:{}", actor.key)), &expected, "{}", case.name);
                }
            }
            Body::State(body) => {
                assert!(
                    !parts.contains_key(id::START),
                    "{}: the start's dot draws it",
                    case.name
                );
                assert_eq!(
                    draws("line:start"),
                    &part_of(id::START, Part::StartLine),
                    "{}",
                    case.name
                );
                for state in body.states.iter().filter(|state| state.end) {
                    let end = id::end(&state.item.key);
                    assert!(!parts.contains_key(end.as_str()), "{}: {end}'s dot draws it", case.name);
                    assert_eq!(draws(&format!("line:{end}")), &part_of(&end, Part::EndLine));
                }
                assert_eq!(
                    parts.len(),
                    1 + body.states.iter().filter(|s| s.end).count(),
                    "{}",
                    case.name
                );
            }
            Body::Treemap(_) => {
                let captions: Vec<&str> = scene
                    .elements
                    .iter()
                    .filter(|element| matches!(element.shape, Shape::Text(_)))
                    .map(|element| element.id.as_str())
                    .collect();
                let last = captions.len() - 1;
                assert_eq!(
                    draws(captions[0]),
                    &part_of(id::MEASURE, Part::Caption),
                    "{}",
                    case.name
                );
                assert_eq!(
                    draws(captions[last]),
                    &part_of(id::SOURCE, Part::Caption),
                    "{}",
                    case.name
                );
                for caption in &captions[1..last] {
                    assert_eq!(
                        draws(caption),
                        &layout(None, Part::Legend),
                        "{}: the legend is drawn for no one part",
                        case.name
                    );
                }
            }
            _ => assert!(parts.is_empty(), "{}: {parts:?}", case.name),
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
    let parts = parts(&scene);
    let expected: BTreeMap<&str, Draws> = [
        ("lifeline:a", layout(Some("actor:a"), Part::Lifeline)),
        ("lifeline:b", layout(Some("actor:b"), Part::Lifeline)),
        ("activation:b:0", layout(Some("message:a->b:ask"), Part::Activation)),
        ("activation:b:1", layout(Some("message:a->b:ask#2"), Part::Activation)),
        ("activation:b:2", layout(Some("message:a->b:ask#3"), Part::Activation)),
        ("fragment:0:guard", part_of("fragment:0:else", Part::Guard)),
    ]
    .into_iter()
    .collect();
    let parts: BTreeMap<&str, Draws> = parts.into_iter().map(|(id, draws)| (id, draws.clone())).collect();
    assert_eq!(parts, expected);
    // The line between the cases draws the else case whole.
    assert_eq!(scene.element("fragment:0:else").unwrap().draws, Draws::Subject);
}
