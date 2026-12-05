//! Every element written, in the order it is written: the drawn diagram's
//! in the order its file writes them, and each element only the first
//! version had put back after the last element before it that both have.

use std::collections::HashMap;

use diagram_change::{ElementKind, Marked, Named, Status, elements as named};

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
    /// elements: the drawn id of a drawn element, and `was:<id>` for one
    /// only the first version had.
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

/// Every element of `marked` to write, in order.
pub(crate) fn elements(marked: &Marked) -> Vec<Element> {
    let drawn: Vec<Element> = named(marked.diagram())
        .into_iter()
        .map(|named| {
            let key = named.id.clone();
            Element {
                status: marked.status(&named.id),
                first: false,
                key,
                ends: named.ends.clone(),
                holder: named.within.first().cloned(),
                named,
            }
        })
        .collect();
    let removed: Vec<Named> = marked.removed();
    // Each removed element goes after the last element before it, in the
    // first version, that the drawn diagram has too.
    let mut after: HashMap<Option<String>, Vec<Element>> = HashMap::new();
    if let Some(before) = marked.before() {
        let mut anchor: Option<String> = None;
        for element in named(before) {
            if let Some(drawn) = marked.drawn(&element.id) {
                anchor = Some(drawn.to_string());
            } else if let Some(gone) = removed.iter().find(|gone| gone.id == element.id) {
                let end = |id: &String| match marked.drawn(id) {
                    Some(drawn) => drawn.to_string(),
                    None => format!("was:{id}"),
                };
                let holder = gone.within.first().map(|holder| {
                    // `removed` names a holder the drawn diagram has as it
                    // has it, and any other by its first-version id.
                    if marked.names(holder) {
                        holder.clone()
                    } else {
                        format!("was:{holder}")
                    }
                });
                after.entry(anchor.clone()).or_default().push(Element {
                    status: Status::Removed,
                    first: true,
                    key: format!("was:{}", gone.id),
                    ends: gone.ends.as_ref().map(|(from, to)| (end(from), end(to))),
                    holder,
                    named: gone.clone(),
                });
            }
        }
    }
    let mut all = after.remove(&None).unwrap_or_default();
    for element in drawn {
        let key = element.key.clone();
        all.push(element);
        all.extend(after.remove(&Some(key)).unwrap_or_default());
    }
    all
}
