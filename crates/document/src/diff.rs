//! Two versions of a diagram drawn as one, element by element.
//!
//! What changed is decided before anything is laid out, from what each
//! file says ([`diagram_change::compare`]), and comes here as a
//! [`Marked`] diagram: the two versions, and the [`Status`] of each element
//! the file names. It decides no status.
//!
//! A still diff is [`still`]: the layout of the two versions as one
//! diagram ([`Marked::union`]), each element drawn as the subject of the
//! version it is, so that what was removed has a place of its own and
//! nothing marked is left out. An animated diff is [`diff`], which lays the
//! two versions' own scenes side by side: it works out how each element
//! gets from the first to the second, its [`Role`], from where and how
//! each scene draws it, and gives each the status the marked diagram says,
//! by its id.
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

pub use diagram_change::{Change, Marked, Origin, Report, Status, Subject, Union};

use crate::scene::*;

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

/// A subject of a change, as a diff draws it: every element that draws it,
/// whole or in part, is drawn as it says, and marked with its status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffSubject {
    /// Its id, as its own version names it.
    pub id: String,
    /// Whether it is the first version's alone.
    pub first: bool,
    /// How it changed, as the marked diagram says.
    pub status: Status,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DiffElement {
    pub element: Element,
    pub role: Role,
    /// The subject of a change it draws, in [`Diff::subjects`]: it is
    /// marked as that is. None for what draws no subject, and for the
    /// first version of an element drawn anew. The layout knows nothing
    /// of it.
    pub subject: Option<usize>,
    /// The subject it goes with, though it draws none, in
    /// [`Diff::subjects`]: what the layout drew it for, such as a removed
    /// actor's, for its lifeline. It is drawn as that is, unmarked.
    pub with: Option<usize>,
}

/// The second version's scene, and every element of both, each with its
/// role, every subject they draw, and every subject marked, as the marked
/// diagram names and counts them. A diff is always a comparison, though
/// nothing in it changed: its document says how many subjects were added,
/// removed and changed, every count 0 if none.
#[derive(Debug, Clone, PartialEq)]
pub struct Diff {
    pub scene: Scene,
    pub elements: Vec<DiffElement>,
    /// Every subject an element draws, or goes with, once.
    pub subjects: Vec<DiffSubject>,
    /// Every subject marked, each once, as [`Marked::changes`] gives them:
    /// what the document lists under the diagram, and counts.
    pub changes: Vec<Change>,
}

impl Diff {
    /// How many subjects were marked with `status`, each once, whatever
    /// the layout draws of it.
    pub fn count(&self, status: Status) -> usize {
        self.changes.iter().filter(|change| change.status == status).count()
    }

    /// How `item` is marked: as the subject it draws, or not at all.
    pub fn status(&self, item: &DiffElement) -> Status {
        item.subject.map_or(Status::Same, |n| self.subjects[n].status)
    }

    /// Whether `item` carries its subject's badge: each subject has one,
    /// on the element that draws it whole, such as an else case's divider
    /// and not its guard, or an end's dot and not the line into it. A part
    /// carries it only when nothing draws its subject whole, such as a
    /// treemap's caption of its measure.
    pub fn badged(&self, item: &DiffElement) -> bool {
        match &item.element.draws {
            Draws::Subject => true,
            Draws::PartOf { .. } => !self.elements.iter().any(|other| {
                other.role != Role::Old
                    && other.subject == item.subject
                    && matches!(other.element.draws, Draws::Subject)
            }),
            Draws::Layout { .. } => false,
        }
    }

    /// Whether a still diff draws `item`: every element but the first
    /// version of one drawn anew, which only an animated diff has.
    pub fn drawn_still(&self, item: &DiffElement) -> bool {
        item.role != Role::Old
    }
}

/// The subjects of a diff as they are found, each once.
#[derive(Default)]
struct Subjects(Vec<DiffSubject>);

impl Subjects {
    /// The subject of `marked` with `id`, of the drawn diagram or, when
    /// `first`, of the first version alone.
    fn of(&mut self, marked: &Marked, first: bool, id: &str) -> usize {
        if let Some(n) = self.0.iter().position(|s| s.first == first && s.id == id) {
            return n;
        }
        let status = if first {
            marked.status_before(id)
        } else {
            marked.status(id)
        };
        self.0.push(DiffSubject {
            id: id.to_string(),
            first,
            status,
        });
        self.0.len() - 1
    }
}

/// The element of the first scene that `element`, of the second, is: the
/// one that draws the same subject, as the marked diagram pairs it, or the
/// same part of the same subject or of the same element the file names.
/// None when the first has none, as for a subject added, or for what is
/// drawn for an element added.
fn was<'s>(before: &'s Scene, marked: &Marked, element: &Element) -> Option<&'s Element> {
    // Every subject a layout draws is one the marked diagram names, as the
    // ids test holds every layout to: it pairs each with the first
    // version's.
    let first = |id: &str| -> Option<String> {
        debug_assert!(marked.names(id), "{id} is drawn, and named by no file");
        marked.first(id).map(String::from)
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
    let mut subjects = Subjects::default();
    let mut matched = std::collections::BTreeSet::new();
    for element in &after.elements {
        let subject = element
            .draws
            .subject(&element.id)
            .map(|id| subjects.of(marked, false, id));
        let with = match &element.draws {
            Draws::Layout { of: Some(of), .. } => Some(subjects.of(marked, false, of)),
            _ => None,
        };
        let Some(old) = was(before, marked, element) else {
            elements.push(DiffElement {
                element: element.clone(),
                role: Role::Added,
                subject,
                with,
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
                subject: None,
                with: None,
            });
            elements.push(DiffElement {
                element: element.clone(),
                role: Role::New,
                subject,
                with,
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
                subject,
                with,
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
            let subject = element
                .draws
                .subject(&element.id)
                .map(|id| subjects.of(marked, true, id));
            // What draws no subject goes, faded and unmarked, with the
            // element it is drawn for, when that was removed.
            let with = match &element.draws {
                Draws::Layout { of: Some(of), .. } if marked.status_before(of) == Status::Removed => {
                    Some(subjects.of(marked, true, of))
                }
                _ => None,
            };
            elements.push(DiffElement {
                element: Element { id, ..element.clone() },
                role: Role::Removed,
                subject,
                with,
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
    let subjects = subjects.0;
    let mut scene = after.clone();
    scene.width = before.width.max(after.width);
    scene.height = before.height.max(after.height);
    Diff {
        scene,
        elements,
        subjects,
        changes: marked.changes(),
    }
}

/// The still diff of `marked`: `scene`, the layout of its union
/// ([`Marked::union`]), with each element drawn as the subject of either
/// version it is. Nothing is left out, and nothing is drawn over what is
/// there now: what only the first version had is drawn faded where the
/// union put it back, beside what the second version has, and marked
/// removed. Each element is named by its own version's id; one of the
/// first version's whose id the second version's has too is named
/// `<id>@before`.
pub fn still(scene: &Scene, union: &Union, marked: &Marked) -> Diff {
    let origin = |id: &str| {
        union.subject(id).cloned().unwrap_or(Origin {
            id: id.to_string(),
            first: false,
        })
    };
    let drawn: std::collections::BTreeSet<String> = union
        .elements()
        .into_iter()
        .filter(|(_, origin)| !origin.first)
        .map(|(_, origin)| origin.id)
        .collect();
    let named = |origin: &Origin| {
        if origin.first && drawn.contains(&origin.id) {
            format!("{}@before", origin.id)
        } else {
            origin.id.clone()
        }
    };
    let mut subjects = Subjects::default();
    let mut elements = Vec::new();
    for element in &scene.elements {
        let mut element = element.clone();
        let of = element.draws.subject(&element.id).map(origin);
        let with = match &element.draws {
            Draws::Layout { of: Some(of), .. } => Some(origin(of)),
            _ => None,
        };
        // An element is named as the subject it draws, or is drawn for, is
        // named in its own version.
        match &mut element.draws {
            Draws::Subject => element.id = named(of.as_ref().expect("a subject drawn whole")),
            Draws::PartOf { of, .. } | Draws::Layout { of: Some(of), .. } => {
                let renamed = named(&origin(of));
                element.id = element.id.replace(of.as_str(), &renamed);
                *of = renamed;
            }
            Draws::Layout { of: None, .. } => {}
        }
        let first = of.as_ref().or(with.as_ref()).is_some_and(|origin| origin.first);
        elements.push(DiffElement {
            element,
            role: if first { Role::Removed } else { Role::Kept },
            subject: of.map(|origin| subjects.of(marked, origin.first, &origin.id)),
            with: with.map(|origin| subjects.of(marked, origin.first, &origin.id)),
        });
    }
    // Regions behind lines, and lines behind boxes, as each layout draws
    // them.
    elements.sort_by_key(|item| match item.element.shape {
        Shape::Region(_) => 0,
        Shape::Line(_) => 1,
        _ => 2,
    });
    Diff {
        scene: scene.clone(),
        elements,
        subjects: subjects.0,
        changes: marked.changes(),
    }
}
