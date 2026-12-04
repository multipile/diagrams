//! Two versions of a diagram drawn as one, element by element.
//!
//! What changed is decided before anything is laid out, from what each
//! file says ([`diagram_change::compare`]), and comes here as a
//! [`Marked`] diagram: the two versions, and the [`Status`] of each element
//! the file names. [`diff`] lays the two scenes side by side: it works out
//! how each element gets from the first to the second, its [`Role`], from
//! where and how each scene draws it, and gives each the status the marked
//! diagram says, by its id. It decides no status.
//!
//! An element of the second scene is the same element as the first's with
//! the id the marked diagram pairs it with, which is its own id but for a
//! repeat numbered otherwise in the two versions. An element only the
//! layout makes, such as a lifeline or a state's end dot, comes and goes
//! with the element it is drawn for, and is otherwise marked only when the
//! part of that element it draws is said differently ([`Facet`]): a state
//! renamed marks the state, and not its end dot. One drawn for none, such
//! as a treemap's legend, is the same.

pub use diagram_change::{Facet, Marked, Report, Status, Subject};

use crate::scene::*;

/// The part of the element it is drawn for that a part only the layout
/// makes draws.
fn facet(part: Part) -> Facet {
    match part {
        Part::Lifeline | Part::Activation => Facet::Presence,
        Part::Divider => Facet::Else,
        Part::Guard => Facet::ElseGuard,
        Part::Start | Part::StartLine => Facet::Start,
        Part::End | Part::EndLine => Facet::End,
        Part::Caption => Facet::Whole,
    }
}

/// The status `marked` gives an element of the second version.
fn status(marked: &Marked, element: &Element) -> Status {
    match &element.origin {
        Origin::Named => marked.status(&element.id),
        Origin::Derived {
            owner: Some(owner),
            part,
        } => marked.facet(owner, facet(*part)),
        Origin::Derived { owner: None, .. } => Status::Same,
    }
}

/// The status `marked` gives an element of the first version alone.
fn status_before(marked: &Marked, element: &Element) -> Status {
    match &element.origin {
        Origin::Named => marked.status_before(&element.id),
        Origin::Derived {
            owner: Some(owner),
            part,
        } => marked.facet_before(owner, facet(*part)),
        Origin::Derived { owner: None, .. } => Status::Same,
    }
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
    /// How the element changed, which is what it is marked as: the marked
    /// diagram's status of it, or of the part of the element it is drawn
    /// for that it draws. The layout knows nothing of it.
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
    /// The elements that stand for the elements the file names, each once:
    /// every element the file names, and an element only the layout makes
    /// for one, such as a treemap's caption of its measure, when nothing
    /// else draws that one. Neither the first version of an element drawn
    /// anew, nor what is drawn for no element the file names, is one.
    pub fn named(&self) -> Vec<&DiffElement> {
        let drawn: Vec<&DiffElement> = self.elements.iter().filter(|item| item.role != Role::Old).collect();
        let mut seen = std::collections::BTreeSet::new();
        drawn
            .iter()
            .copied()
            .filter(|item| match &item.element.origin {
                Origin::Named => true,
                Origin::Derived { owner: Some(owner), .. } => {
                    !drawn
                        .iter()
                        .any(|other| other.element.origin == Origin::Named && other.element.id == *owner)
                        && seen.insert(owner.clone())
                }
                Origin::Derived { owner: None, .. } => false,
            })
            .collect()
    }

    /// How many elements the file names have `status`, each counted once,
    /// whatever the layout draws for it.
    pub fn count(&self, status: Status) -> usize {
        self.named().iter().filter(|item| item.status == status).count()
    }
}

/// The element of the first scene that `element`, of the second, is: the
/// one with the id the marked diagram pairs its id with, for an element the
/// file names, or the same part of the element its owner is paired with,
/// for one only the layout makes, but for the start's dot and line, which
/// are the first's whichever state starts. None when the first has none,
/// as for an element added, or drawn for one added.
fn was<'s>(before: &'s Scene, marked: &Marked, element: &Element) -> Option<&'s Element> {
    let first = |id: &str| -> Option<String> {
        if marked.names(id) {
            marked.first(id).map(String::from)
        } else {
            Some(id.to_string())
        }
    };
    match &element.origin {
        Origin::Named => before.element(&first(&element.id)?),
        // A diagram has one start: its dot and its line are the same in
        // both versions, whichever state they lead into.
        Origin::Derived {
            part: part @ (Part::Start | Part::StartLine),
            ..
        } => before
            .elements
            .iter()
            .find(|old| matches!(&old.origin, Origin::Derived { part: p, .. } if p == part)),
        Origin::Derived {
            owner: Some(owner),
            part,
        } => {
            let owner = first(owner)?;
            before.elements.iter().find(
                |old| matches!(&old.origin, Origin::Derived { owner: Some(o), part: p } if *o == owner && p == part),
            )
        }
        Origin::Derived { owner: None, .. } => before.element(&element.id),
    }
}

/// The two scenes as one diff, which shows exactly what `marked` says. An
/// element is marked as the marked diagram says, and one it does not mark
/// is not, though it is drawn differently in the two scenes. Only how each
/// element gets from the first scene to the second is worked out here,
/// from where and how each scene draws it.
pub fn diff(before: &Scene, after: &Scene, marked: &Marked) -> Diff {
    let mut elements = Vec::new();
    let mut matched = std::collections::BTreeSet::new();
    for element in &after.elements {
        let status = status(marked, element);
        let Some(old) = was(before, marked, element) else {
            elements.push(DiffElement {
                element: element.clone(),
                role: Role::Added,
                status,
            });
            continue;
        };
        matched.insert(old.id.clone());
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
            // The first version under the second's id: they are one
            // element, drawn anew.
            elements.push(DiffElement {
                element: Element {
                    id: element.id.clone(),
                    ..old.clone()
                },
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
        if !matched.contains(&element.id) {
            // A removed repeat may have the id a kept one has in the second
            // version: it is drawn under its own.
            let id = if after.element(&element.id).is_some() {
                format!("{}@before", element.id)
            } else {
                element.id.clone()
            };
            elements.push(DiffElement {
                element: Element { id, ..element.clone() },
                role: Role::Removed,
                status: status_before(marked, element),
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
