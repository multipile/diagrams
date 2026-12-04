//! What changed between two versions of a diagram, decided from what each
//! file says, before anything is laid out.
//!
//! An element is added when the second version alone names it, removed when
//! the first alone names it, and changed when both name it and anything the
//! file says of it differs, but for two things:
//!
//! - **where it stands**: a tier, a rank, a lane, a row, a column, or its
//!   place in an order;
//! - **its metadata**, which nothing here reads.
//!
//! What the file says of the whole diagram, its title, its description, its
//! note and its flow, is no element's, and never marked.
//!
//! What a layout adds of its own is no part of it either: how many depend on
//! a box, a box drawn as a store because it depends on nothing, a part's
//! share of the whole or its short name in a small cell, a lane's badge on
//! its tasks, a column's number, a label in capitals, a line's colour from
//! the focus of its ends.
//!
//! What each type compares, and what is where its element stands. Metadata
//! is compared nowhere.
//!
//! | Type | Element | Compared | Where it stands |
//! | --- | --- | --- | --- |
//! | every type | an item: a box, an actor, a state, a step, a task, a tree's item, a level, a part | its name, its second line, its look (`as`), its focus | as its type says, below |
//! | architecture | a box | the item | its tier, its place in the tier, the box that holds it, its place among the boxes held |
//! | | a zone, `zone:<n>` | its label, whether it is a trust boundary | the boxes of its tier |
//! | | a line | its label, its kind, its focus | its place among the lines |
//! | sequence | an actor | the item | its place in the row |
//! | | a message, `message:<from>-><to>:<label>` | call, reply, notify or self; whether it is a link; its focus | its place in time; the fragment and case it is in |
//! | | a fragment, `fragment:<n>` | opt, loop or alt; the guard of each case | the messages it holds |
//! | state | a state | the item; whether it starts; whether it ends | its place along the flow |
//! | | a transition, `transition:<from>-><to>:<on>` | its guard, its action, its focus | whether it is on the main path, which only orders the states; its place among the transitions |
//! | | `any` | the state it goes to, its event | — |
//! | swimlane | a lane | its name | its place among the lanes |
//! | | a step | the item | its lane, its place in the lane |
//! | | a line | its label, its kind, its focus | its place among the lines |
//! | process | a column | its label, its focus | its place, so its number |
//! | | a lane | its name, its badge | its place among the lanes |
//! | | a task | the item; its tool; the data it takes and gives | its column, its lane |
//! | | a line | whether it is a trigger | its place among the lines |
//! | tree | an item | the item | its depth, its place among its siblings; its parent is in its key |
//! | | a line | nothing: it is there or it is not | — |
//! | dependency | a box | the item | its rank, its place in the rank |
//! | | a line, the cycle | its label, its kind, its focus | its place among the lines |
//! | nested | a level, `level-<n>` | the item | its depth, which is also its key |
//! | treemap | a part | the item; its value; its short name | its rank by size |
//! | | `measure`, `source` | what it says | — |
//!
//! Elements are matched by the id [`crate::id`] gives them. An id named
//! by its place ([`crate::id`] says which) is compared by its place:
//! inserting a zone, a fragment or a level before another marks the later
//! ones changed, and the last added. Of the elements that repeat an id,
//! such as two messages with the same ends and label, `#2` in one version
//! need not be `#2` in the other: they are lined up in the order written,
//! by the longest run the two versions share, before any is marked, so that
//! inserting a repeat marks the one inserted.
//!
//! What a layout draws apart from an element, and only for it, such as a
//! lifeline or a state's end dot, comes and goes with the element: it is
//! added with it and removed with it. Otherwise it is marked only when the
//! part of the element it draws, its [`Facet`], is said differently, and
//! never because something else of the element changed: a state renamed
//! marks the state, and not its end dot.

use std::collections::{BTreeMap, BTreeSet};

use diagram_format::Diagram;

use crate::named::{Entry, Named, entries};
use crate::{Report, Status, Subject};

/// Why two diagrams cannot be compared.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiffError {
    /// They are of different types, so no element of one is an element of
    /// the other.
    KindsDiffer { before: &'static str, after: &'static str },
}

impl std::fmt::Display for DiffError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DiffError::KindsDiffer { before, after } => write!(
                f,
                "a {before} diagram cannot be compared with a {after} diagram: draw each on its own"
            ),
        }
    }
}

impl std::error::Error for DiffError {}

fn same_kind(before: &Diagram, after: &Diagram) -> Result<(), DiffError> {
    if before.kind() == after.kind() {
        return Ok(());
    }
    Err(DiffError::KindsDiffer {
        before: before.kind().word(),
        after: after.kind().word(),
    })
}

/// What changed between two versions of a diagram, as the module says,
/// for its caller to decide with: each element by its key, each line by
/// the keys of its two ends where no other line has the same two, and
/// anything else by its id, as [`Subject`] says. Added and changed name
/// elements of the second version, removed the first's.
///
/// The report decides nothing. A caller may draw it as it is, or change it
/// first: add what it holds changed though the file says the same of it,
/// or take out what it holds unchanged.
///
/// ```
/// use diagram_change::Subject;
/// let read = |boxes: &str| {
///     let source = format!("diagram dependency version=1 {{\n title \"t\"\n desc \"d\"\n{boxes}\n}}");
///     diagram_format::read(&source).unwrap().diagram
/// };
/// let before = read("box cli\nbox storage\nline cli storage");
/// let after = read("box cli \"the cli\"\nbox storage\nbox docs\nline cli storage\nline docs storage");
/// let report = diagram_change::compare(&before, &after).unwrap();
/// assert_eq!(report.added, vec![Subject::element("docs"), Subject::line("docs", "storage")]);
/// // Storage now has two lines into it, which its drawing says: the file
/// // says nothing else of it, so it is not changed.
/// assert_eq!(report.changed, vec![Subject::element("cli")]);
/// ```
pub fn compare(before: &Diagram, after: &Diagram) -> Result<Report, DiffError> {
    same_kind(before, after)?;
    Ok(report(&entries(before), &entries(after)))
}

/// The part of an element that a layout draws apart from it, and that
/// what it draws is marked by ([`Marked::facet`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Facet {
    /// The whole element, which nothing else draws: a treemap's measure or
    /// source, drawn as a caption. It is marked as the element is.
    Whole,
    /// Only that the element is there: an actor's lifeline, or the bar of
    /// the call that opens it. It is added and removed with the element,
    /// and never changed.
    Presence,
    /// That the state starts: the start's dot and its line. A diagram has
    /// one start, so when another state starts, they are changed, and
    /// never added or removed but with the state it starts.
    Start,
    /// That the state ends: its ringed dot and its line, added when the
    /// state comes to end, and removed when it no longer does.
    End,
    /// That an alt has a second case: the line between its cases.
    Else,
    /// The guard of an alt's second case, drawn under that line.
    ElseGuard,
}

/// A diagram, with how each element it names changed: the diagram drawn,
/// and, for a comparison, the version before it and what changed between
/// the two, which `diagram-document` draws. A plain diagram is marked with
/// nothing, and is no comparison.
#[derive(Debug, Clone)]
pub struct Marked {
    /// The version drawn: the second, of a comparison.
    diagram: Diagram,
    /// The first version, of a comparison. A comparison of a diagram with
    /// itself, which marks what its caller reports, has the same diagram
    /// here.
    before: Option<Diagram>,
    report: Report,
    /// How each element of the drawn diagram changed, by its id: those not
    /// here are the same.
    statuses: BTreeMap<String, Status>,
    /// The ids of the first version's elements the report says were
    /// removed.
    removed: BTreeSet<String>,
    /// Each element of the drawn diagram, by its id, with the id the same
    /// element has in the first version, if it has one.
    first: BTreeMap<String, Option<String>>,
    /// The inverse of `first`: each element of the first version the
    /// drawn diagram has, by its first-version id, with its drawn id.
    drawn: BTreeMap<String, String>,
    /// What each element of the drawn diagram says of each [`Facet`] it
    /// has, by its id.
    facets: BTreeMap<(String, Facet), String>,
    /// The same of the first version's elements, by their first-version
    /// ids.
    facets_before: BTreeMap<(String, Facet), String>,
}

/// What `entries` say of each facet, by the id of the element.
fn facets(entries: &[Entry]) -> BTreeMap<(String, Facet), String> {
    entries
        .iter()
        .flat_map(|entry| {
            entry
                .facets
                .iter()
                .map(|(facet, said)| ((entry.named.id.clone(), *facet), said.clone()))
        })
        .collect()
}

impl Marked {
    /// A diagram with nothing marked: no comparison.
    pub fn plain(diagram: Diagram) -> Marked {
        Marked {
            diagram,
            before: None,
            report: Report::default(),
            statuses: BTreeMap::new(),
            removed: BTreeSet::new(),
            first: BTreeMap::new(),
            drawn: BTreeMap::new(),
            facets: BTreeMap::new(),
            facets_before: BTreeMap::new(),
        }
    }

    /// Two versions of a diagram, with what [`compare`] says changed.
    pub fn compare(before: Diagram, after: Diagram) -> Result<Marked, DiffError> {
        let report = compare(&before, &after)?;
        Marked::from_report(before, after, report)
    }

    /// Two versions of a diagram, with what `report` says changed, whatever
    /// the files say: what it names added or changed is marked so in the
    /// second version, and what it names removed in the first. An element
    /// is named by its subject, by its key or its two ends though another
    /// shares them, or by its id. Of added and changed, the first that
    /// names it wins.
    pub fn from_report(before: Diagram, after: Diagram, report: Report) -> Result<Marked, DiffError> {
        same_kind(&before, &after)?;
        let (old, new) = (entries(&before), entries(&after));
        let mut first = BTreeMap::new();
        let mut matched = vec![None; new.len()];
        for (b, a) in align(&old, &new) {
            matched[a] = Some(b);
        }
        for (a, entry) in new.iter().enumerate() {
            first.insert(entry.named.id.clone(), matched[a].map(|b| old[b].named.id.clone()));
        }
        let drawn = first
            .iter()
            .filter_map(|(id, first)| first.clone().map(|first| (first, id.clone())))
            .collect();
        let mut statuses = BTreeMap::new();
        for entry in &new {
            let status = if names(&report.added, entry) {
                Status::Added
            } else if names(&report.changed, entry) {
                Status::Changed
            } else {
                continue;
            };
            statuses.insert(entry.named.id.clone(), status);
        }
        let removed = old
            .iter()
            .filter(|entry| names(&report.removed, entry))
            .map(|entry| entry.named.id.clone())
            .collect();
        Ok(Marked {
            diagram: after,
            before: Some(before),
            report,
            statuses,
            removed,
            first,
            drawn,
            facets: facets(&new),
            facets_before: facets(&old),
        })
    }

    /// The version drawn: the second, of a comparison.
    pub fn diagram(&self) -> &Diagram {
        &self.diagram
    }

    /// The first version, of a comparison.
    pub fn before(&self) -> Option<&Diagram> {
        self.before.as_ref()
    }

    /// Whether it is a comparison of two versions, though nothing in it
    /// changed.
    pub fn is_comparison(&self) -> bool {
        self.before.is_some()
    }

    /// What changed, as a report names it.
    pub fn report(&self) -> &Report {
        &self.report
    }

    /// How the element of the drawn diagram with `id` changed. An id the
    /// file names nothing by is the same.
    pub fn status(&self, id: &str) -> Status {
        self.statuses.get(id).copied().unwrap_or_default()
    }

    /// How the element of the first version with `id` changed: removed,
    /// when the report says so, and otherwise the same.
    pub fn status_before(&self, id: &str) -> Status {
        if self.removed.contains(id) {
            Status::Removed
        } else {
            Status::Same
        }
    }

    /// How what a layout draws of `facet` of the element of the drawn
    /// diagram with `id` changed. It is added when the element is, and
    /// otherwise only marked when the facet is said differently: added
    /// when the first version did not say it, changed when it said it
    /// otherwise. [`Facet::Whole`] is the element's own status,
    /// [`Facet::Presence`] is never changed, and [`Facet::Start`] is
    /// changed, and never added but with the state it starts, since a
    /// diagram always has a start.
    pub fn facet(&self, id: &str, facet: Facet) -> Status {
        if facet == Facet::Whole {
            return self.status(id);
        }
        if self.status(id) == Status::Added {
            return Status::Added;
        }
        if !self.is_comparison() || facet == Facet::Presence {
            return Status::Same;
        }
        let now = self.facets.get(&(id.to_string(), facet));
        let was = self
            .first(id)
            .and_then(|first| self.facets_before.get(&(first.to_string(), facet)));
        match (was, now) {
            (was, now) if was == now => Status::Same,
            _ if facet == Facet::Start => Status::Changed,
            (None, Some(_)) => Status::Added,
            (Some(_), Some(_)) => Status::Changed,
            (_, None) => Status::Same,
        }
    }

    /// How what a layout draws of `facet` of the element of the first
    /// version with `id` changed, when the drawn diagram does not draw it:
    /// removed when the element is, or when the drawn diagram no longer
    /// says the facet. [`Facet::Start`] is never removed but with the state
    /// it starts, since the drawn diagram has a start too.
    pub fn facet_before(&self, id: &str, facet: Facet) -> Status {
        if facet == Facet::Whole || self.status_before(id) == Status::Removed {
            return self.status_before(id);
        }
        if !self.is_comparison() || matches!(facet, Facet::Presence | Facet::Start) {
            return Status::Same;
        }
        let was = self.facets_before.get(&(id.to_string(), facet));
        let now = self
            .drawn(id)
            .and_then(|drawn| self.facets.get(&(drawn.to_string(), facet)));
        match (was, now) {
            (Some(_), None) => Status::Removed,
            _ => Status::Same,
        }
    }

    /// Whether the drawn diagram names an element by `id`.
    pub fn names(&self, id: &str) -> bool {
        self.first.contains_key(id)
    }

    /// The id the element of the drawn diagram with `id` has in the first
    /// version, if it is there: the same id but for a repeat that a repeat
    /// inserted or removed before it numbers otherwise. None for an element
    /// the first version does not have, or for an id the drawn diagram
    /// names nothing by.
    pub fn first(&self, id: &str) -> Option<&str> {
        self.first.get(id).and_then(|first| first.as_deref())
    }

    /// The inverse of [`Marked::first`]: the id the drawn diagram has for
    /// the element of the first version with `id`. None for an element the
    /// drawn diagram does not have, or an id the first version names
    /// nothing by.
    pub fn drawn(&self, id: &str) -> Option<&str> {
        self.drawn.get(id).map(String::as_str)
    }

    /// The elements of the first version the report says were removed, as
    /// [`elements`](crate::elements) gives them, in the first version's
    /// order. Each holder in `within` is named as the drawn diagram has it,
    /// when it has it, or else by its own id, as another removed element:
    /// so that a writer can put each removed element under its holder,
    /// though a repeat or an element named by its place is numbered
    /// otherwise in the drawn diagram. A holder is never a repeat, and the
    /// drawn diagram never has an element named by a removed holder's id,
    /// since an id both versions name is the same element. Empty for a
    /// plain diagram.
    pub fn removed(&self) -> Vec<Named> {
        let Some(before) = &self.before else {
            return Vec::new();
        };
        entries(before)
            .into_iter()
            .map(|entry| entry.named)
            .filter(|named| self.removed.contains(&named.id))
            .map(|mut named| {
                for holder in &mut named.within {
                    if let Some(drawn) = self.drawn(holder) {
                        *holder = drawn.to_string();
                    }
                }
                named
            })
            .collect()
    }
}

/// Whether `list` names `entry`: by its subject, by its key or its two
/// ends, or by its id.
fn names(list: &[Subject], entry: &Entry) -> bool {
    let id = Subject::Shape(entry.named.id.clone());
    list.iter()
        .any(|subject| *subject == entry.named.subject || *subject == id || Some(subject) == entry.keyed.as_ref())
}

/// The report of what changed from `old` to `new`.
fn report(old: &[Entry], new: &[Entry]) -> Report {
    // A key or two ends that name more than one element of either version
    // name none: each is reported by its id.
    let mut shared = BTreeSet::new();
    for entries in [old, new] {
        let mut seen = BTreeSet::new();
        for keyed in entries.iter().filter_map(|entry| entry.keyed.as_ref()) {
            if !seen.insert(keyed) {
                shared.insert(keyed.clone());
            }
        }
    }
    let subject = |entry: &Entry| match &entry.keyed {
        Some(keyed) if !shared.contains(keyed) => keyed.clone(),
        _ => Subject::Shape(entry.named.id.clone()),
    };
    let pairs = align(old, new);
    let mut report = Report::default();
    let mut was = vec![None; new.len()];
    let mut kept = vec![false; old.len()];
    for (b, a) in pairs {
        was[a] = Some(b);
        kept[b] = true;
    }
    for (a, entry) in new.iter().enumerate() {
        match was[a] {
            None => report.added.push(subject(entry)),
            Some(b) if old[b].said != entry.said => report.changed.push(subject(entry)),
            Some(_) => {}
        }
    }
    for (b, entry) in old.iter().enumerate() {
        if !kept[b] {
            report.removed.push(subject(entry));
        }
    }
    report
}

/// The elements of `old` and `new` that are the same element, as pairs of
/// their indices. An element whose id no other in either version repeats
/// is matched by its id. Those that repeat an id are lined up by the
/// longest run of elements, each its id and what it says, that the two
/// versions share in order, and those of one id still left are paired in
/// the order written.
fn align(old: &[Entry], new: &[Entry]) -> Vec<(usize, usize)> {
    let mut count: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for entry in old {
        count.entry(&entry.base).or_default().0 += 1;
    }
    for entry in new {
        count.entry(&entry.base).or_default().1 += 1;
    }
    let repeats = |base: &str| count.get(base).is_some_and(|(b, a)| *b > 1 || *a > 1);

    let mut pairs = Vec::new();
    for (a, entry) in new.iter().enumerate() {
        if !repeats(&entry.base)
            && let Some(b) = old.iter().position(|other| other.base == entry.base)
        {
            pairs.push((b, a));
        }
    }
    if !count.keys().any(|base| repeats(base)) {
        return pairs;
    }

    // The longest run both versions share, each element its base and what
    // it says, of which only the repeats are taken.
    let same = |b: usize, a: usize| old[b].base == new[a].base && old[b].said == new[a].said;
    let (n, m) = (old.len(), new.len());
    let mut longest = vec![vec![0usize; m + 1]; n + 1];
    for b in (0..n).rev() {
        for a in (0..m).rev() {
            longest[b][a] = if same(b, a) {
                longest[b + 1][a + 1] + 1
            } else {
                longest[b + 1][a].max(longest[b][a + 1])
            };
        }
    }
    let (mut old_used, mut new_used) = (vec![false; n], vec![false; m]);
    let (mut b, mut a) = (0, 0);
    while b < n && a < m {
        if same(b, a) && longest[b][a] == longest[b + 1][a + 1] + 1 {
            if repeats(&old[b].base) {
                pairs.push((b, a));
                old_used[b] = true;
                new_used[a] = true;
            }
            b += 1;
            a += 1;
        } else if longest[b + 1][a] >= longest[b][a + 1] {
            b += 1;
        } else {
            a += 1;
        }
    }
    // What is left of each repeated id, paired in the order written.
    for (a, entry) in new.iter().enumerate() {
        if new_used[a] || !repeats(&entry.base) {
            continue;
        }
        if let Some(b) = (0..n).find(|&b| !old_used[b] && old[b].base == entry.base) {
            pairs.push((b, a));
            old_used[b] = true;
            new_used[a] = true;
        }
    }
    pairs.sort();
    pairs
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(kind: &str, body: &str) -> Diagram {
        let source = format!("diagram {kind} version=1 {{\n  title \"t\"\n  desc \"d\"\n{body}\n}}");
        diagram_format::read(&source)
            .unwrap_or_else(|findings| panic!("{findings:?}\n{source}"))
            .diagram
    }

    fn compared(kind: &str, before: &str, after: &str) -> Report {
        compare(&read(kind, before), &read(kind, after)).unwrap()
    }

    /// A change to where an element stands marks nothing.
    fn stands(kind: &str, before: &str, after: &str) {
        assert_ne!(before, after);
        let report = compared(kind, before, after);
        assert!(report.is_empty(), "{kind}: {report:?}");
    }

    /// A change to what the file says of an element marks it changed.
    fn says(kind: &str, before: &str, after: &str, changed: &[Subject]) {
        let report = compared(kind, before, after);
        assert_eq!(report.changed, changed, "{kind}: {report:?}");
        assert!(
            report.added.is_empty() && report.removed.is_empty(),
            "{kind}: {report:?}"
        );
    }

    #[test]
    fn architecture() {
        let base = "  flow down\n  box a\n  box b\n  box c {\n    box d\n    box e\n  }\n  tier a b zone=\"inside\"\n  tier c\n  line a b label=\"read\"\n  line a d\n";
        stands(
            "architecture",
            base,
            &base.replace(
                "tier a b zone=\"inside\"\n  tier c",
                "tier a zone=\"inside\"\n  tier c b",
            ),
        );
        stands(
            "architecture",
            base,
            &base.replace("    box d\n    box e", "    box e\n    box d"),
        );
        stands("architecture", base, &base.replace("tier a b", "tier b a"));
        stands(
            "architecture",
            base,
            &base.replace(
                "line a b label=\"read\"\n  line a d",
                "line a d\n  line a b label=\"read\"",
            ),
        );
        says(
            "architecture",
            base,
            &base.replace("box a", "box a \"A\""),
            &[Subject::element("a")],
        );
        says(
            "architecture",
            base,
            &base.replace("    box d", "    box d as=store"),
            &[Subject::element("d")],
        );
        says(
            "architecture",
            base,
            &base.replace("zone=\"inside\"", "zone=\"inside\" trust=#true"),
            &[Subject::shape("zone:0")],
        );
        says(
            "architecture",
            base,
            &base.replace("\"read\"", "\"READ\""),
            &[Subject::line("a", "b")],
        );
        says(
            "architecture",
            base,
            &base.replace("line a d", "line a d kind=link"),
            &[Subject::line("a", "d")],
        );
    }

    #[test]
    fn sequence() {
        let base = "  actor a\n  actor b\n  actor c\n  call a b \"ask\"\n  opt \"miss\" {\n    call b c \"get\"\n    reply c b \"got\"\n  }\n  reply b a \"ok\"\n";
        stands(
            "sequence",
            base,
            &base.replace("  actor a\n  actor b", "  actor b\n  actor a"),
        );
        // A message moved out of its fragment, before it.
        stands(
            "sequence",
            base,
            &base.replace(
                "  opt \"miss\" {\n    call b c \"get\"\n",
                "  call b c \"get\"\n  opt \"miss\" {\n",
            ),
        );
    }

    #[test]
    fn sequence_says() {
        let base = "  actor a\n  actor b\n  actor c\n  call a b \"ask\"\n  opt \"miss\" {\n    call b c \"get\"\n    reply c b \"got\"\n  }\n  reply b a \"ok\"\n";
        says(
            "sequence",
            base,
            &base.replace("actor c", "actor c as=store"),
            &[Subject::element("c")],
        );
        says(
            "sequence",
            base,
            &base.replace("call a b \"ask\"", "notify a b \"ask\""),
            &[Subject::shape("message:a->b:ask")],
        );
        says(
            "sequence",
            base,
            &base.replace("call a b \"ask\"", "call a b \"ask\" link=#true"),
            &[Subject::shape("message:a->b:ask")],
        );
        says(
            "sequence",
            base,
            &base.replace("opt \"miss\"", "loop \"miss\""),
            &[Subject::shape("fragment:0")],
        );
        says(
            "sequence",
            base,
            &base.replace("opt \"miss\"", "opt \"empty\""),
            &[Subject::shape("fragment:0")],
        );
    }

    #[test]
    fn a_repeat_inserted_is_the_one_added() {
        let base = "  actor a\n  actor b\n  call a b \"hello\"\n  call a b \"ask\"\n  reply b a \"ok\"\n";
        let after = base.replace(
            "  call a b \"hello\"\n",
            "  call a b \"ask\"\n  reply b a \"ok\"\n  call a b \"hello\"\n",
        );
        let report = compared("sequence", base, &after);
        assert_eq!(
            report.added,
            vec![Subject::shape("message:a->b:ask"), Subject::shape("message:b->a:ok")]
        );
        assert!(report.removed.is_empty() && report.changed.is_empty(), "{report:?}");
        let marked = Marked::compare(read("sequence", base), read("sequence", &after)).unwrap();
        assert_eq!(marked.first("message:a->b:ask"), None);
        assert_eq!(marked.first("message:a->b:ask#2"), Some("message:a->b:ask"));
        // Removed again, the first is the one removed.
        let report = compared("sequence", &after, base);
        assert_eq!(
            report.removed,
            vec![Subject::shape("message:a->b:ask"), Subject::shape("message:b->a:ok")]
        );
        assert!(report.added.is_empty() && report.changed.is_empty(), "{report:?}");
        let marked = Marked::compare(read("sequence", &after), read("sequence", base)).unwrap();
        assert_eq!(marked.first("message:a->b:ask"), Some("message:a->b:ask#2"));
        assert_eq!(marked.status_before("message:a->b:ask"), Status::Removed);
        assert_eq!(marked.status("message:a->b:ask"), Status::Same);
    }

    #[test]
    fn state() {
        let base = "  flow right\n  state a start=#true\n  state b\n  state c end=#true\n  transition a b on=\"go\" main=#true\n  transition b c on=\"done\" main=#true\n  transition a c on=\"skip\" guard=\"empty\"\n  any a on=\"reset\"\n";
        stands(
            "state",
            base,
            &base.replace("  state a start=#true\n  state b", "  state b\n  state a start=#true"),
        );
        stands("state", base, &base.replace(" main=#true", ""));
        stands(
            "state",
            base,
            &base.replace(
                "transition a b on=\"go\" main=#true\n  transition b c on=\"done\" main=#true",
                "transition b c on=\"done\" main=#true\n  transition a b on=\"go\" main=#true",
            ),
        );
        says(
            "state",
            base,
            &base.replace("state b\n", "state b end=#true\n"),
            &[Subject::element("b")],
        );
        says(
            "state",
            base,
            &base.replace("guard=\"empty\"", "guard=\"none\""),
            &[Subject::shape("transition:a->c:skip")],
        );
        says(
            "state",
            base,
            &base.replace("on=\"reset\"", "on=\"restart\""),
            &[Subject::shape("any")],
        );
        // A state's name, drawn in the note of `any`, is the state's alone.
        says(
            "state",
            base,
            &base.replace("state a start=#true", "state a \"Alpha\" start=#true"),
            &[Subject::element("a")],
        );
    }

    #[test]
    fn swimlane() {
        let base = "  lane one \"One\" {\n    step a\n    step b\n  }\n  lane two \"Two\" {\n    step c\n  }\n  line a b\n  line b c label=\"hand\"\n";
        stands(
            "swimlane",
            base,
            &base.replace(
                "    step b\n  }\n  lane two \"Two\" {\n    step c",
                "  }\n  lane two \"Two\" {\n    step b\n    step c",
            ),
        );
        stands(
            "swimlane",
            base,
            &base.replace("    step a\n    step b", "    step b\n    step a"),
        );
        says(
            "swimlane",
            base,
            &base.replace("\"Two\"", "\"Second\""),
            &[Subject::shape("lane:two")],
        );
        says(
            "swimlane",
            base,
            &base.replace("step c", "step c focal=#true"),
            &[Subject::element("c")],
        );
        says(
            "swimlane",
            base,
            &base.replace("label=\"hand\"", "label=\"pass\""),
            &[Subject::line("b", "c")],
        );
    }

    #[test]
    fn process() {
        let base = "  column s1 \"start\"\n  column s2 \"end\"\n  lane ops \"Ops\" badge=OPS {\n    task a \"Ask\" column=s1 tool=\"mail\" in=file\n  }\n  lane dev \"Dev\" badge=DEV {\n    task b \"Build\" column=s2 out=table\n  }\n  line a b\n";
        stands(
            "process",
            base,
            &base
                .replace(
                    "column s1 \"start\"\n  column s2 \"end\"",
                    "column s2 \"end\"\n  column s1 \"start\"",
                )
                .replace("column=s1", "column=s2")
                .replace("\"Build\" column=s2", "\"Build\" column=s1"),
        );
        says(
            "process",
            base,
            &base.replace("badge=OPS", "badge=OPR"),
            &[Subject::shape("lane:ops")],
        );
        says(
            "process",
            base,
            &base.replace("\"end\"", "\"finish\""),
            &[Subject::shape("column:s2")],
        );
        says(
            "process",
            base,
            &base.replace("tool=\"mail\"", "tool=\"chat\""),
            &[Subject::element("a")],
        );
        says(
            "process",
            base,
            &base.replace("in=file", "in=web"),
            &[Subject::element("a")],
        );
        // A task's focus colours its lines, which say nothing new.
        says(
            "process",
            base,
            &base.replace("\"Ask\" column=s1", "\"Ask\" column=s1 focal=#true"),
            &[Subject::element("a")],
        );
        says(
            "process",
            base,
            &base.replace("line a b", "line a b trigger=#true"),
            &[Subject::shape("line:a->b")],
        );
    }

    #[test]
    fn tree() {
        let base = "  item root {\n    item a\n    item b sub=\"b\"\n  }\n";
        stands(
            "tree",
            base,
            &base.replace("    item a\n    item b sub=\"b\"", "    item b sub=\"b\"\n    item a"),
        );
        says(
            "tree",
            base,
            &base.replace("sub=\"b\"", "sub=\"bee\""),
            &[Subject::element("root / b")],
        );
    }

    #[test]
    fn dependency() {
        let base = "  box a\n  box b\n  box c\n  box d\n  line a c\n  line b d\n";
        // c gains a second line into it, and d its first line out: neither
        // is changed, though c is drawn with how many depend on it and d no
        // longer as a store.
        let report = compared("dependency", base, &format!("{base}  line b c\n  line d c\n"));
        assert_eq!(report.added, vec![Subject::line("b", "c"), Subject::line("d", "c")]);
        assert!(report.changed.is_empty() && report.removed.is_empty(), "{report:?}");
        stands(
            "dependency",
            base,
            &base.replace("  box a\n  box b", "  box b\n  box a"),
        );
        says(
            "dependency",
            base,
            &base.replace("box d", "box d as=store"),
            &[Subject::element("d")],
        );
    }

    #[test]
    fn nested() {
        let base = "  level \"Outer\" {\n    level \"Inner\" {\n      level \"Core\"\n    }\n  }\n";
        says(
            "nested",
            base,
            &base.replace("\"Inner\"", "\"In\""),
            &[Subject::element("level-2")],
        );
    }

    #[test]
    fn treemap() {
        let base = "  measure \"lines\"\n  source \"wc\"\n  part a \"alpha\" value=10\n  part b \"beta\" value=2 short=BET\n  part c \"gamma\" value=1\n  part d \"delta\" value=1\n";
        // b's share, and so whether it shows its short name, is what the
        // layout makes of a's value.
        says(
            "treemap",
            base,
            &base.replace("value=10", "value=40"),
            &[Subject::element("a")],
        );
        says(
            "treemap",
            base,
            &base.replace("short=BET", "short=BTA"),
            &[Subject::element("b")],
        );
        says(
            "treemap",
            base,
            &base.replace("\"lines\"", "\"bytes\""),
            &[Subject::shape("measure")],
        );
        says(
            "treemap",
            base,
            &base.replace("\"wc\"", "\"du\""),
            &[Subject::shape("source")],
        );
    }

    #[test]
    fn metadata_is_no_part_of_it() {
        stands(
            "dependency",
            "  box a\n  box b\n  line a b\n",
            "  box a docs:page=\"a.md\"\n  box b\n  line a b docs:n=1\n",
        );
    }

    #[test]
    fn a_report_marks_what_it_names_in_its_version() {
        let before = read("dependency", "  box a\n  box b\n  line a b\n");
        let after = read("dependency", "  box a\n  box c\n  line a c\n");
        let report = compare(&before, &after).unwrap();
        let marked = Marked::from_report(before.clone(), after.clone(), report).unwrap();
        assert!(marked.is_comparison());
        assert_eq!(marked.status("box:c"), Status::Added);
        assert_eq!(marked.status("box:a"), Status::Same);
        assert_eq!(marked.status_before("box:b"), Status::Removed);
        assert_eq!(marked.status_before("line:a->b"), Status::Removed);
        assert!(!Marked::plain(after).is_comparison());
    }

    #[test]
    fn a_facet_is_marked_only_when_it_is_said_differently() {
        let marked =
            |kind: &str, before: &str, after: &str| Marked::compare(read(kind, before), read(kind, after)).unwrap();
        let states = |a: &str, b: &str| {
            format!(
                "  state a \"A\"{a}\n  state b \"B\"{b}\n  state c \"C\" end=#true\n  transition a b on=\"go\"\n  transition b c on=\"on\""
            )
        };
        // A state renamed is changed, and its end and its start are not.
        let renamed = marked(
            "state",
            &states(" start=#true", " end=#true"),
            &states(" start=#true", " end=#true").replace("\"B\"", "\"Bee\""),
        );
        assert_eq!(renamed.status("state:b"), Status::Changed);
        assert_eq!(renamed.facet("state:b", Facet::End), Status::Same);
        assert_eq!(renamed.facet("state:a", Facet::Start), Status::Same);
        // A state that comes to end: its end is added; one that no longer
        // ends: its end is removed.
        let ends = marked(
            "state",
            &states(" start=#true", ""),
            &states(" start=#true", " end=#true"),
        );
        assert_eq!(ends.facet("state:b", Facet::End), Status::Added);
        assert_eq!(ends.facet("state:c", Facet::End), Status::Same);
        let stops = marked(
            "state",
            &states(" start=#true", " end=#true"),
            &states(" start=#true", ""),
        );
        assert_eq!(stops.facet_before("state:b", Facet::End), Status::Removed);
        assert_eq!(stops.facet_before("state:c", Facet::End), Status::Same);
        // The start moves: it is changed where it is now, and never removed.
        let moved = marked("state", &states(" start=#true", ""), &states("", " start=#true"));
        assert_eq!(moved.facet("state:b", Facet::Start), Status::Changed);
        assert_eq!(moved.facet_before("state:a", Facet::Start), Status::Same);

        // A lifeline is only there: an actor renamed does not change it, an
        // actor added adds it, and one removed removes it.
        let actors = |b: &str| format!("  actor a\n  actor b{b}\n  call a b \"ask\"");
        let renamed = marked("sequence", &actors(""), &actors(" \"bee\""));
        assert_eq!(renamed.status("actor:b"), Status::Changed);
        assert_eq!(renamed.facet("actor:b", Facet::Presence), Status::Same);
        let one = "  actor a\n  self a \"think\"";
        let added = marked("sequence", one, &actors(""));
        assert_eq!(added.facet("actor:b", Facet::Presence), Status::Added);
        let removed = marked("sequence", &actors(""), one);
        assert_eq!(removed.facet_before("actor:b", Facet::Presence), Status::Removed);

        // An alt: its second case's guard changed marks the guard, not the
        // divider; an opt that becomes an alt adds both.
        let alt = |second: &str| {
            format!(
                "  actor a\n  actor b\n  alt {{\n    case \"hit\" {{\n      call a b \"x\"\n    }}\n    case \"{second}\" {{\n      call a b \"y\"\n    }}\n  }}"
            )
        };
        let guard = marked("sequence", &alt("miss"), &alt("else"));
        assert_eq!(guard.status("fragment:0"), Status::Changed);
        assert_eq!(guard.facet("fragment:0", Facet::ElseGuard), Status::Changed);
        assert_eq!(guard.facet("fragment:0", Facet::Else), Status::Same);
        let opt = "  actor a\n  actor b\n  opt \"hit\" {\n    call a b \"x\"\n  }";
        let grown = marked("sequence", opt, &alt("miss"));
        assert_eq!(grown.facet("fragment:0", Facet::Else), Status::Added);
        assert_eq!(grown.facet("fragment:0", Facet::ElseGuard), Status::Added);

        // A treemap's measure is drawn whole by its caption.
        let parts = |measure: &str| {
            format!(
                "  measure \"{measure}\"\n  source \"s\"\n  part a value=4\n  part b value=3\n  part c value=2\n  part d value=1"
            )
        };
        let measure = marked("treemap", &parts("lines"), &parts("bytes"));
        assert_eq!(measure.facet(crate::id::MEASURE, Facet::Whole), Status::Changed);
        assert_eq!(measure.facet(crate::id::SOURCE, Facet::Whole), Status::Same);

        // A plain diagram marks no facet.
        let plain = Marked::plain(read("state", &states(" start=#true", "")));
        assert_eq!(plain.facet("state:a", Facet::Start), Status::Same);
    }
}
