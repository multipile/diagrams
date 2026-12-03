//! Two versions of a diagram, element by element, in two steps.
//!
//! [`compare`] says what is drawn differently, as a [`Report`]: plain data
//! its caller reads, and may change. [`diff`] takes the two versions and a
//! report, and gives every element its place in the drawing of exactly
//! what the report says, and the [`Status`] the report gives it. Nothing
//! between the two decides what changed: that is the caller's, who may pass
//! the report on as it is.
//!
//! A report names an element by its key, a line by its two ends, or
//! anything by its id: [`subject`] gives what a report names a shape by,
//! and [`count`] how many elements of a scene it names so.
//!
//! Elements are matched by id, which a layout gives from what the diagram
//! names: `box:cli` is the box with the key `cli` in both versions. To
//! [`compare`], an element in the second version only was added, and one in
//! the first only was removed. An element in both is drawn differently when
//! what it draws differs, its signature: its name, its look, its label.
//! Where it is drawn is no difference: an element that only moved is drawn
//! moving, and is not reported. Neither is its metadata, which nothing here
//! reads.

pub use diagram_change::{Report, Status, Subject};

use crate::scene::*;

/// What a report names a shape by: the key the file names an element by,
/// or the keys of the two elements a line joins. None for a shape the file
/// names by no key, which a report names by its id.
pub fn subject(shape: &Shape) -> Option<Subject> {
    match shape {
        Shape::Box(shape) => shape.key.clone().map(Subject::Element),
        Shape::Region(shape) => shape.key.clone().map(Subject::Element),
        Shape::Line(shape) => shape.ends.clone().map(|(from, to)| Subject::Line { from, to }),
        _ => None,
    }
}

/// How many elements of `scene` a report names by `subject`.
pub fn count(scene: &Scene, subject: &Subject) -> usize {
    scene
        .elements
        .iter()
        .filter(|element| self::subject(&element.shape).as_ref() == Some(subject))
        .count()
}

/// What `report` says of an element: by its key or its two ends, or by
/// its id.
fn status(report: &Report, element: &Element) -> Status {
    let keyed = subject(&element.shape);
    let shape = Subject::Shape(element.id.clone());
    let named = |list: &[Subject]| {
        list.iter()
            .any(|subject| Some(subject) == keyed.as_ref() || *subject == shape)
    };
    if named(&report.added) {
        Status::Added
    } else if named(&report.removed) {
        Status::Removed
    } else if named(&report.changed) {
        Status::Changed
    } else {
        Status::Same
    }
}

/// What is drawn differently between two scenes: each element the second
/// has alone as added, each the first has alone as removed, and each both
/// have whose signatures differ as changed.
///
/// An element is reported by its key and a line by its two ends, where the
/// file gives them and they name one element of each scene. Anything else
/// is reported by its id.
pub fn compare(before: &Scene, after: &Scene) -> Report {
    let named = |element: &Element| match subject(&element.shape) {
        Some(subject) if [before, after].iter().all(|scene| count(scene, &subject) <= 1) => subject,
        _ => Subject::Shape(element.id.clone()),
    };
    let mut report = Report::default();
    for element in &after.elements {
        match before.element(&element.id) {
            None => report.added.push(named(element)),
            Some(old) if old.shape.signature() != element.shape.signature() => report.changed.push(named(element)),
            Some(_) => {}
        }
    }
    for element in &before.elements {
        if after.element(&element.id).is_none() {
            report.removed.push(named(element));
        }
    }
    report
}

/// What an element does as one version becomes the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// The same, in the same place.
    Kept,
    /// The same, elsewhere: it slides from `dx, dy` away to where it is now.
    Moved { dx: i32, dy: i32 },
    /// In the second version only: it appears.
    Added,
    /// In the first version only: it fades.
    Removed,
    /// The first version of an element the two versions draw differently,
    /// fading out as its second version fades in.
    Old,
    /// The second version of such an element.
    New,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DiffElement {
    pub element: Element,
    pub role: Role,
    /// How the report says the element changed, which is what it is marked
    /// as. The layout knows nothing of it.
    pub status: Status,
}

/// The second version's scene, and every element of both, each with its
/// role and its status. A diff is always a comparison, though nothing in it
/// changed: its document says how many elements were added, removed and
/// changed, every count 0 if none.
#[derive(Debug, Clone, PartialEq)]
pub struct Diff {
    pub scene: Scene,
    pub elements: Vec<DiffElement>,
}

impl Diff {
    /// How many elements have `status`.
    pub fn count(&self, status: Status) -> usize {
        self.elements
            .iter()
            .filter(|item| item.role != Role::Old && item.status == status)
            .count()
    }
}

/// The two scenes as one diff, which shows exactly what `report` says. An
/// element is marked as the report names it, and one the report does not
/// name is not marked, though it is drawn differently in the two scenes.
/// Only how each element gets from the first scene to the second is worked
/// out here, from where and how each scene draws it.
pub fn diff(before: &Scene, after: &Scene, report: &Report) -> Diff {
    let mut elements = Vec::new();
    for element in &after.elements {
        let status = status(report, element);
        let Some(old) = before.element(&element.id) else {
            elements.push(DiffElement {
                element: element.clone(),
                role: Role::Added,
                status,
            });
            continue;
        };
        let (was, is) = (old.shape.bounds(), element.shape.bounds());
        let redrawn = old.shape.signature() != element.shape.signature();
        let reshaped = match (&old.shape, &element.shape) {
            (Shape::Line(a), Shape::Line(b)) => {
                let moved_by = (b.points[0].x - a.points[0].x, b.points[0].y - a.points[0].y);
                let same_route = a.points.len() == b.points.len()
                    && a.points
                        .iter()
                        .zip(&b.points)
                        .all(|(p, q)| (q.x - p.x, q.y - p.y) == moved_by);
                !same_route
            }
            _ => was.w != is.w || was.h != is.h,
        };
        if redrawn || reshaped {
            elements.push(DiffElement {
                element: old.clone(),
                role: Role::Old,
                status: Status::Same,
            });
            elements.push(DiffElement {
                element: element.clone(),
                role: Role::New,
                status,
            });
        } else {
            let role = if was.x != is.x || was.y != is.y {
                Role::Moved {
                    dx: was.x - is.x,
                    dy: was.y - is.y,
                }
            } else {
                Role::Kept
            };
            elements.push(DiffElement {
                element: element.clone(),
                role,
                status,
            });
        }
    }
    for element in &before.elements {
        if after.element(&element.id).is_none() {
            elements.push(DiffElement {
                element: element.clone(),
                role: Role::Removed,
                status: status(report, element),
            });
        }
    }
    // Regions behind lines, and lines behind boxes, as each layout draws
    // them.
    elements.sort_by_key(|item| match item.element.shape {
        Shape::Region(_) => 0,
        Shape::Line(_) => 1,
        _ => 2,
    });
    let mut scene = after.clone();
    scene.width = before.width.max(after.width);
    scene.height = before.height.max(after.height);
    Diff { scene, elements }
}
