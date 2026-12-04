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

pub use diagram_change::{Change, Marked, Report, Status, Subject};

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

/// Whether a subject of a change is drawn, in a still diff.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Presence {
    /// Drawn: a subject of the second version.
    Drawn,
    /// Drawn faded where the first version had it: a subject removed, which
    /// muddles nothing of the second version.
    Faded,
    /// Not drawn: listed under the diagram when it is marked, as a subject
    /// removed that would muddle the second version, or one of the first
    /// version alone that nothing marks.
    Listed,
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
    /// Whether a still diff draws it.
    pub presence: Presence,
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

    /// Whether a still diff draws `item`: an element of the second version,
    /// or one of the first alone whose subject, or the subject it goes
    /// with, is drawn faded.
    pub fn drawn_still(&self, item: &DiffElement) -> bool {
        match item.role {
            Role::Old => false,
            Role::Removed => item
                .subject
                .or(item.with)
                .is_some_and(|n| self.subjects[n].presence == Presence::Faded),
            _ => true,
        }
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
        let (status, presence) = if first {
            match marked.status_before(id) {
                Status::Removed => (Status::Removed, Presence::Faded),
                status => (status, Presence::Listed),
            }
        } else {
            (marked.status(id), Presence::Drawn)
        };
        self.0.push(DiffSubject {
            id: id.to_string(),
            first,
            status,
            presence,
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
    // What a still diff shows of the first version, decided once for each
    // subject removed: one whose drawing, or anything drawn with it such as
    // a removed call's bar, would muddle the second version is listed and
    // not drawn, and so is each the marked diagram says
    // cannot be shown without one listed.
    let mut subjects = subjects.0;
    let seeds: std::collections::BTreeSet<String> = subjects
        .iter()
        .enumerate()
        .filter(|(_, subject)| subject.first && subject.presence == Presence::Faded)
        .filter(|(n, _)| {
            elements
                .iter()
                .filter(|item| item.role == Role::Removed && (item.subject == Some(*n) || item.with == Some(*n)))
                .any(|item| collides(&elements, &item.element))
        })
        .map(|(_, subject)| subject.id.clone())
        .collect();
    let unshown = marked.unshown(&seeds);
    for subject in subjects.iter_mut().filter(|subject| subject.first) {
        if unshown.contains(&subject.id) {
            subject.presence = Presence::Listed;
        }
    }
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

/// Whether `removed`, of the first version alone, sits where `elements`
/// of the second version are drawn, so that drawing it faded would muddle
/// both: a box, a dot, a text or a region over one of the second version's
/// own, which is no region; a line beside one of its lines. Only where
/// each is drawn is asked here: what goes with what is the marked
/// diagram's to say.
fn collides(elements: &[DiffElement], removed: &Element) -> bool {
    let second = elements
        .iter()
        .filter(|item| !matches!(item.role, Role::Old | Role::Removed))
        .map(|item| &item.element.shape);
    if let Shape::Line(line) = &removed.shape {
        return second
            .into_iter()
            .any(|other| matches!(other, Shape::Line(other) if beside(&line.points, &other.points)));
    }
    let bounds = removed.shape.bounds();
    second
        .into_iter()
        .filter(|other| !matches!(other, Shape::Region(_)))
        .any(|other| {
            let other = other.bounds();
            other.x < bounds.right()
                && bounds.x < other.right()
                && other.y < bounds.bottom()
                && bounds.y < other.bottom()
        })
}

/// How near two lines may run side by side before they read as one.
const BESIDE: i32 = 12;

/// Whether two routes run side by side: a stretch of one along a stretch of
/// the other, closer than [`BESIDE`], for longer than that.
fn beside(a: &[Point], b: &[Point]) -> bool {
    let span = |p: i32, q: i32| (p.min(q), p.max(q));
    a.windows(2).any(|s| {
        b.windows(2).any(|t| {
            let (s_flat, t_flat) = (s[0].y == s[1].y, t[0].y == t[1].y);
            if s_flat != t_flat {
                return false;
            }
            let (gap, (s0, s1), (t0, t1)) = if s_flat {
                ((s[0].y - t[0].y).abs(), span(s[0].x, s[1].x), span(t[0].x, t[1].x))
            } else {
                ((s[0].x - t[0].x).abs(), span(s[0].y, s[1].y), span(t[0].y, t[1].y))
            };
            gap < BESIDE && s1.min(t1) - s0.max(t0) > BESIDE
        })
    })
}
