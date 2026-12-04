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
//! Each element of a scene draws a subject of a change ([`Draws`]), or
//! none: it is marked as the subject is, and not at all when it draws
//! none. A state's end dot and the line into it draw the end, a subject
//! apart from the state, so a state renamed marks the state, and neither of
//! them; a lifeline, the bar of a call, and a treemap's legend draw no
//! subject, and are never marked.
//!
//! An element of the second scene is the same element as the first's that
//! draws the same: the subject the marked diagram pairs its subject with,
//! which is its own id but for a repeat numbered otherwise in the two
//! versions, or the same part of the same subject, or of the element the
//! file names that the layout drew it for.

pub use diagram_change::{Marked, Report, Status, Subject};

use crate::scene::*;

/// The id of the subject of a change `element` draws, if any, as its own
/// version names it.
fn subject(element: &Element) -> Option<String> {
    element.draws.subject(&element.id).map(String::from)
}

/// The status `marked` gives an element of the second version: that of the
/// subject of a change it draws, or the same when it draws none.
fn status(marked: &Marked, element: &Element) -> Status {
    element
        .draws
        .subject(&element.id)
        .map_or(Status::Same, |subject| marked.status(subject))
}

/// The status `marked` gives an element of the first version alone.
fn status_before(marked: &Marked, element: &Element) -> Status {
    element
        .draws
        .subject(&element.id)
        .map_or(Status::Same, |subject| marked.status_before(subject))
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
    /// diagram's status of the subject of a change it draws, or the same
    /// when it draws none. The layout knows nothing of it.
    pub status: Status,
    /// The id of the subject of a change it draws, if any: of the second
    /// version, or, for an element the first version alone has, of the
    /// first, whatever id it is drawn under.
    pub subject: Option<String>,
    /// Whether it is drawn faded though unmarked: an element of the first
    /// version alone that draws no subject, drawn for an element the file
    /// names that was removed, such as a removed actor's lifeline. It goes
    /// with that element, and is neither badged nor counted.
    pub ghost: bool,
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
    /// The elements of each subject drawn, a subject once, in the order
    /// first drawn: what the second version draws of it, or, for one the
    /// first version alone has, what that draws. Neither the first version
    /// of an element drawn anew, nor what draws no subject, is one.
    pub fn subjects(&self) -> Vec<Vec<&DiffElement>> {
        let mut groups: Vec<((bool, &str), Vec<&DiffElement>)> = Vec::new();
        for item in self.elements.iter().filter(|item| item.role != Role::Old) {
            let Some(subject) = item.subject.as_deref() else {
                continue;
            };
            // A subject the first version alone has is named by its
            // first-version id, which the second may give another.
            let key = (item.role == Role::Removed, subject);
            match groups.iter_mut().find(|(k, _)| *k == key) {
                Some((_, group)) => group.push(item),
                None => groups.push((key, vec![item])),
            }
        }
        groups.into_iter().map(|(_, group)| group).collect()
    }

    /// How many subjects drawn have `status`, each counted once, whatever
    /// the layout draws of it.
    pub fn count(&self, status: Status) -> usize {
        self.subjects().iter().filter(|group| group[0].status == status).count()
    }
}

/// The element of the first scene that `element`, of the second, is: the
/// one that draws the same subject, as the marked diagram pairs it, or the
/// same part of the same subject or of the same element the file names.
/// None when the first has none, as for a subject added, or for what is
/// drawn for an element added.
fn was<'s>(before: &'s Scene, marked: &Marked, element: &Element) -> Option<&'s Element> {
    let first = |id: &str| -> Option<String> {
        if marked.names(id) {
            marked.first(id).map(String::from)
        } else {
            Some(id.to_string())
        }
    };
    match &element.draws {
        Draws::Subject => before.element(&first(&element.id)?),
        Draws::PartOf { of, part } => {
            let subject = first(of)?;
            before
                .elements
                .iter()
                .find(|old| matches!(&old.draws, Draws::PartOf { of: s, part: p } if *s == subject && p == part))
        }
        Draws::Layout { of, part } => {
            let of = match of {
                Some(of) => Some(first(of)?),
                None => None,
            };
            before
                .elements
                .iter()
                .find(|old| matches!(&old.draws, Draws::Layout { of: o, part: p } if *o == of && p == part))
        }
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
                subject: subject(element),
                ghost: false,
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
                subject: None,
                ghost: false,
            });
            elements.push(DiffElement {
                element: element.clone(),
                role: Role::New,
                status,
                subject: subject(element),
                ghost: false,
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
                subject: subject(element),
                ghost: false,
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
            // What draws no subject goes, faded and unmarked, with the
            // element it is drawn for, when that was removed.
            let ghost = matches!(&element.draws, Draws::Layout { of: Some(of), .. }
                if marked.status_before(of) == Status::Removed);
            elements.push(DiffElement {
                subject: subject(element),
                element: Element { id, ..element.clone() },
                role: Role::Removed,
                status: status_before(marked, element),
                ghost,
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
