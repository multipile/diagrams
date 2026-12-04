//! A diagram as a complete document, which every output is written from.
//!
//! A layout places every element of a diagram by its type's rules
//! ([`layout`]), into a [`Scene`]. The scene is painted into a [`Document`]
//! ([`document()`]): every node it draws, placed and styled down to its
//! colours, borders and fonts, and every animation a track of keyframes. A
//! writer only translates a document: `diagram-html` into a page, and
//! `diagram-render` into takumi's nodes, so both draw the same thing.
//!
//! What changed between two versions is decided before any of this, from
//! the files ([`compare`]), and comes as a [`Marked`] diagram, which
//! [`marked_document`] draws: a layout never decides a change.
//!
//! ```
//! let read = diagram_format::read(r#"
//! diagram dependency version=1 {
//!   title "How the crates depend on one another"
//!   desc "The cli crate depends on storage."
//!   box cli
//!   box storage
//!   line cli storage
//! }
//! "#).unwrap();
//! let document = diagram_document::document(&read.diagram, diagram_document::Animation::Reveal);
//! assert!(document.walk().iter().any(|node| node.id.as_deref() == Some("box:storage")));
//! assert!(document.duration_ms > 0);
//! ```

pub mod diff;
pub mod document;
pub mod fonts;
pub mod geometry;
pub mod hint;
pub mod layout;
pub mod paint;
pub mod scene;
pub mod theme;

use diagram_format::Diagram;

pub use diagram_change::{Report, Status, Subject};
pub use diff::Diff;
pub use document::Document;
pub use hint::{Hint, hints};
pub use layout::layout;
pub use scene::Scene;

/// How a document moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Animation {
    /// It does not: the finished picture.
    #[default]
    None,
    /// Its elements appear in the order their layout gives: a dependency
    /// diagram rank by rank, a sequence message by message.
    Reveal,
}

/// A diagram's document.
pub fn document(diagram: &Diagram, animation: Animation) -> Document {
    paint::document(&layout(diagram), animation)
}

/// What changed between two versions of a diagram, decided from what each
/// file says, before anything is laid out: [`diagram_change::compare`],
/// which says what counts as a change.
pub use diagram_change::{DiffError, Marked, compare};

/// The document of a marked diagram. A plain one is the diagram's own
/// document, still or revealed as `animated` says. A comparison draws
/// exactly what its marks say, as [`diff_document`] does.
pub fn marked_document(marked: &Marked, animated: bool) -> Document {
    if !marked.is_comparison() {
        let animation = if animated { Animation::Reveal } else { Animation::None };
        return document(marked.diagram(), animation);
    }
    let before = marked.before().expect("a comparison has a first version");
    let diff = diff::diff(&layout(before), &layout(marked.diagram()), marked);
    paint::diff_document(&diff, animated)
}

/// The document of two versions of a diagram, which draws exactly what
/// `report` says. Still, it is the second version with what the report
/// lists as added, removed and changed marked, and listed under it.
/// Animated, it moves from the first version to the second, and then marks
/// the same.
///
/// It decides nothing. An element the report does not list is drawn as
/// unchanged, though the two versions draw it differently: still, it is
/// the second version's, with no mark. An element the report lists as
/// changed is marked, though both versions draw it the same. A subject of
/// the first version alone is drawn, faded, only when the report lists it,
/// and, still, only where it muddles nothing of the second version. Each
/// subject is drawn whole or not at all: one whose drawing covers an
/// element of the second version, or runs beside one of its lines, is only
/// listed, and so is every subject removed that the marked diagram says
/// cannot be shown without one listed ([`Marked::unshown`]): what joins it,
/// what it holds, and a call with the reply that answers it.
/// What the report names added or changed is of the second version, and
/// what it names removed of the first. Each element drawn is marked as the
/// subject of a change it draws: a state's end dot and its line as the end.
/// The start and each end are subjects apart from their states, which a
/// report names by id (`Subject::shape("start")`,
/// `Subject::shape("end:done")`): a report that marks a state marks
/// neither. What draws no subject, such as a lifeline, is never marked; a
/// removed actor's lifeline fades with it, unmarked.
/// [`compare`] gives the report of what the files say differently.
pub fn diff_document(
    before: &Diagram,
    after: &Diagram,
    report: &Report,
    animated: bool,
) -> Result<Document, DiffError> {
    let marked = Marked::from_report(before.clone(), after.clone(), report.clone())?;
    Ok(marked_document(&marked, animated))
}

/// A diagram's document with what `report` says marked: the diagram
/// compared with itself, as [`diff_document`] draws it, still. Each element
/// and each line the report lists as added or changed is outlined and
/// badged, and listed under the diagram. What it lists as removed marks
/// nothing: removed marks only what a first version alone has, and here
/// the first version is the diagram itself. A state's start and end are
/// subjects of their own, named by id (`Subject::shape("end:done")`), so
/// marking a state does not mark its end.
///
/// This is how a review shows a diagram whose own file a change did not
/// touch, though it touched what the diagram shows. What makes an element
/// changed is its caller's to say: the diagram knows only its keys.
pub fn changed_document(diagram: &Diagram, report: &Report) -> Document {
    let marked =
        Marked::from_report(diagram.clone(), diagram.clone(), report.clone()).expect("a diagram is of its own type");
    marked_document(&marked, false)
}
