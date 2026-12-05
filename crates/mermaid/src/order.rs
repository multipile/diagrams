//! Every element written, in the order it is written: the elements of the
//! two versions as one diagram, as `diagram-change` puts them together.

use diagram_change::{ElementKind, Marked, Named, Status};

use crate::Mark;

/// An element to write, of either version.
#[derive(Debug, Clone)]
pub(crate) struct Element {
    /// What the file names it by, in its version.
    pub named: Named,
    pub status: Status,
    /// Whether only the first version has it: it is written removed.
    pub first: bool,
    /// What the rest of the writer names it by, the same for no two
    /// elements: the id the union gives it.
    pub key: String,
    /// The keys of the two elements it joins, when it joins two.
    pub ends: Option<(String, String)>,
    /// The key of the element it is drawn inside, if any.
    pub holder: Option<String>,
}

impl Element {
    pub fn kind(&self) -> ElementKind {
        self.named.kind
    }

    pub fn mark(&self) -> Option<Mark> {
        Mark::of(self.status)
    }

    /// The glyph before its label, with a space after it, or nothing.
    pub fn glyph(&self) -> String {
        self.mark().map(|mark| format!("{} ", mark.glyph())).unwrap_or_default()
    }
}

/// Every element of `marked` to write, in order: those of its union
/// ([`Marked::union`]), the drawn diagram with each element only the
/// first version had put back where it stood.
pub(crate) fn elements(marked: &Marked) -> Vec<Element> {
    marked
        .union()
        .elements()
        .into_iter()
        .map(|(named, origin)| {
            let status = if origin.first {
                marked.status_before(&origin.id)
            } else {
                marked.status(&origin.id)
            };
            Element {
                status,
                first: origin.first,
                key: named.id.clone(),
                ends: named.ends.clone(),
                holder: named.within.first().cloned(),
                // Named as its own version names it, which the facts of
                // that version are kept by.
                named: Named { id: origin.id, ..named },
            }
        })
        .collect()
}
