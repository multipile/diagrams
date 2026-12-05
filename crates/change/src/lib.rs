//! What changed between two versions of a diagram, decided from what each
//! file says before anything is laid out ([`compare`], whose doc says what
//! counts as a change), and how a change is told: what was added, removed
//! and changed, as a [`Report`] of [`Subject`]s, plain data its caller
//! reads, and may change, and the [`Status`] a report gives an element.
//! A [`Marked`] diagram is a diagram with how each element changed, which
//! `diagram-document` draws: a plain diagram is marked with nothing. Its
//! [`Union`] is the two versions as one diagram, what was removed put back
//! where it stood, for a drawing to lay out.
//!
//! A subject names an element the same way in every version of a diagram,
//! and whoever reports it: an element by its key, a line by the keys of its
//! two ends, and anything else by its id.
//!
//! Each element listed is a subject: anything the file states that a
//! change can be marked on, a state's start and end and an alt's else case
//! among them, apart from the state or the fragment they are written on.
//! Whatever draws a diagram marks each thing it draws as the subject it
//! draws, and marks nothing it draws for no subject.
//!
//! It gives the id of every element a diagram file names ([`id`]), the
//! same in every version but for the few named by their place, and lists
//! each with the subject a report names it by ([`elements`]).
//!
//! ```
//! use diagram_change::{Report, Subject};
//! let mut report = Report::default();
//! assert!(report.is_empty());
//! report.change(Subject::element("storage"));
//! report.change(Subject::element("storage"));
//! assert_eq!(report.changed, vec![Subject::element("storage")]);
//! assert!(report.names(&Subject::element("storage")));
//! ```

mod compare;
pub mod id;
mod named;
mod union;

pub use compare::{Change, DiffError, Marked, compare};
pub use named::{ElementKind, Named, elements};
pub use union::{Origin, Union};

/// What a [`Report`] names: an element or a line of a diagram.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Subject {
    /// An element the file names by a key: a box, an actor, a state, a
    /// step, a task, a part. A tree's item is named by the names on its
    /// path from the root, joined by ` / `, and a nested diagram's level by
    /// `level-1` for the outermost, `level-2` for the next.
    Element(String),
    /// A `line` or a `cycle`, by the keys of the two elements it joins.
    Line { from: String, to: String },
    /// Anything else a diagram names, by its id ([`id`]), the same in every
    /// version but for the few named by their place: a lane `lane:<key>`, a treemap's `measure`, a message
    /// `message:<from>-><to>:<label>`, a transition
    /// `transition:<from>-><to>:<on>`, a zone `zone:<n>`. An element or a
    /// line with a key can be named this way too: of two lines between the
    /// same two elements, `line:a->b` is the first and `line:a->b#2` the
    /// second.
    Shape(String),
}

impl Subject {
    pub fn element(key: impl Into<String>) -> Subject {
        Subject::Element(key.into())
    }

    pub fn line(from: impl Into<String>, to: impl Into<String>) -> Subject {
        Subject::Line {
            from: from.into(),
            to: to.into(),
        }
    }

    pub fn shape(id: impl Into<String>) -> Subject {
        Subject::Shape(id.into())
    }
}

/// What changed between two versions of a diagram, as its caller reports
/// it: plain data, to read and to change. [`compare`] gives the report of
/// what the files say differently, and whatever draws a change draws what
/// a report says.
///
/// Added and changed mark elements of the second version, and removed
/// marks only what the first version alone has: an element both versions
/// have is never drawn removed. A subject added and changed both name is
/// drawn added. A subject neither version has is not drawn.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    pub added: Vec<Subject>,
    pub removed: Vec<Subject>,
    pub changed: Vec<Subject>,
}

impl Report {
    /// Whether the report says nothing.
    pub fn is_empty(&self) -> bool {
        self.added.is_empty() && self.removed.is_empty() && self.changed.is_empty()
    }

    /// Whether any list names `subject`.
    pub fn names(&self, subject: &Subject) -> bool {
        [&self.added, &self.removed, &self.changed]
            .iter()
            .any(|list| list.contains(subject))
    }

    /// Reports `subject` as changed, unless the report names it already.
    pub fn change(&mut self, subject: Subject) {
        if !self.names(&subject) {
            self.changed.push(subject);
        }
    }
}

/// How an element changed between two versions of a diagram, as a report
/// says it did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Status {
    #[default]
    Same,
    Added,
    Removed,
    Changed,
}
