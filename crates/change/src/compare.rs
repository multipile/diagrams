//! What changed between two versions of a diagram, decided from what each
//! file says, before anything is laid out.
//!
//! What is compared is each subject: anything the file states that a change
//! can be marked on ([`crate::elements`] lists them). A subject is added
//! when the second version alone states it, removed when the first alone
//! states it, and changed when both state it and anything the file says of
//! it differs, but for two things:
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
//! | | a fragment, `fragment:<n>` | opt, loop or alt; its first case's guard | the messages it holds |
//! | | an else case, `fragment:<n>:else` | its guard | the messages it holds |
//! | state | a state | the item | its place along the flow |
//! | | the start, `start` | which state it starts | — |
//! | | an end, `end:<key>` | nothing: it is there while its state ends, or it is not | — |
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
//! Elements are matched by the id [`crate::id`] gives them. Of the
//! elements that repeat an id, such as two messages with the same ends and
//! label, `#2` in one version need not be `#2` in the other: they are lined
//! up in the order written, by the longest run the two versions share,
//! before any is marked, so that inserting a repeat marks the one
//! inserted. Zones and fragments, whose ids are their places, are lined up
//! the same way, by what each says, so that inserting a tier before a zone,
//! or a fragment before another, marks only the one inserted; an else case
//! is the else case of the fragment its fragment is. A nested level's place
//! is its key, and it is compared by its place: inserting a level marks the
//! later ones changed, and the last added.
//!
//! A state's start and its end, and an alt's else case, are subjects of
//! their own, apart from the state or the fragment the file writes them
//! on: a state renamed is changed, and its end is not; a state that comes
//! to end is not changed, and its end is added. When another state starts,
//! the start is changed.
//!
//! What a layout draws only for a subject, such as the line into an end's
//! dot, is marked as that subject is. What it draws for none, such as a
//! lifeline, the bar of a call, or a treemap's legend, is never marked.

use std::collections::{BTreeMap, BTreeSet};

use diagram_format::Diagram;

use crate::named::{ElementKind, Entry, Named, entries};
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
    /// Every element the drawn diagram names, in the order written.
    named: Vec<Named>,
    /// Every element the first version names, in the order written: none
    /// for a plain diagram.
    named_before: Vec<Named>,
}

/// One subject marked, as [`Marked::changes`] gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// Its id: in the drawn diagram, or, for a subject removed, in the
    /// first version.
    pub id: String,
    /// Whether it is the first version's alone: removed.
    pub first: bool,
    pub status: Status,
    /// What a reader calls it, from what the file says of it: an item by
    /// its name; what joins two by their names, then its label; the start
    /// as `start → <state>`, an end as `<state> → end`; a fragment as its
    /// kind and its guard, an else case as its fragment's kind and its own
    /// guard; a treemap's measure and source by what they say.
    pub name: String,
}

impl Marked {
    /// A diagram with nothing marked: no comparison.
    pub fn plain(diagram: Diagram) -> Marked {
        Marked {
            before: None,
            report: Report::default(),
            statuses: BTreeMap::new(),
            removed: BTreeSet::new(),
            first: BTreeMap::new(),
            drawn: BTreeMap::new(),
            named: entries(&diagram).into_iter().map(|entry| entry.named).collect(),
            named_before: Vec::new(),
            diagram,
        }
    }

    /// Two versions of a diagram, with what [`compare`] says changed.
    pub fn compare(before: Diagram, after: Diagram) -> Result<Marked, DiffError> {
        let report = compare(&before, &after)?;
        Marked::from_report(before, after, report)
    }

    /// Two versions of a diagram, with what `report` says changed, whatever
    /// the files say: what it names added or changed is marked so in the
    /// second version, and what it names removed in the first, but only
    /// what the first version alone has: removed marks nothing the drawn
    /// diagram has, though the report names it. An element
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
        let drawn: BTreeMap<String, String> = first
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
        // Removed marks only what the first version alone has.
        let removed = old
            .iter()
            .filter(|entry| names(&report.removed, entry) && !drawn.contains_key(&entry.named.id))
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
            named: new.into_iter().map(|entry| entry.named).collect(),
            named_before: old.into_iter().map(|entry| entry.named).collect(),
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

    /// The subject of the drawn diagram with `id`: every element it names,
    /// with what it joins, what holds it and what it shows.
    pub fn subject(&self, id: &str) -> Option<&Named> {
        self.named.iter().find(|named| named.id == id)
    }

    /// The subject of the first version with `id`, of a comparison.
    pub fn subject_before(&self, id: &str) -> Option<&Named> {
        self.named_before.iter().find(|named| named.id == id)
    }

    /// Every subject marked, each once: those of the drawn diagram added
    /// or changed, in the order the file writes them, then those of the
    /// first version removed, in its order. A writer lists these, and
    /// counts them.
    pub fn changes(&self) -> Vec<Change> {
        let drawn = self.named.iter().filter_map(|named| {
            let status = self.status(&named.id);
            (status != Status::Same).then(|| Change {
                id: named.id.clone(),
                first: false,
                status,
                name: name(named, &self.named),
            })
        });
        let removed = self
            .named_before
            .iter()
            .filter(|named| self.removed.contains(&named.id))
            .map(|named| Change {
                id: named.id.clone(),
                first: true,
                status: Status::Removed,
                name: name(named, &self.named_before),
            });
        drawn.chain(removed).collect()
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
        self.named_before
            .iter()
            .filter(|named| self.removed.contains(&named.id))
            .cloned()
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

/// What a reader calls `named`, an element of `all`, from what the file
/// says of it ([`Change::name`]).
fn name(named: &Named, all: &[Named]) -> String {
    let called = |id: &str| -> String {
        all.iter()
            .find(|other| other.id == id)
            .and_then(|other| other.label.first().cloned())
            .unwrap_or_else(|| id.to_string())
    };
    let label = |n: usize| named.label.get(n).cloned().unwrap_or_default();
    match (named.kind, &named.ends) {
        (ElementKind::Start, Some((_, to))) => format!("start → {}", called(to)),
        (ElementKind::End, Some((from, _))) => format!("{} → end", called(from)),
        (ElementKind::Any, Some((_, to))) => format!("any state → {}: {}", called(to), label(0)),
        (ElementKind::Fragment, _) => format!("{} [{}]", label(0), label(1)),
        (ElementKind::Else, _) => {
            let kind = named
                .within
                .first()
                .map(|fragment| called(fragment))
                .unwrap_or_default();
            format!("{kind} [{}]", label(0))
        }
        (ElementKind::Measure, _) => format!("measure: {}", label(0)),
        (ElementKind::Source, _) => format!("source: {}", label(0)),
        (_, Some((from, to))) => match named.label.first() {
            Some(said) => format!("{} → {}: {said}", called(from), called(to)),
            None => format!("{} → {}", called(from), called(to)),
        },
        _ => named.label.first().cloned().unwrap_or_else(|| named.id.clone()),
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
    let mut pairs = line_up(old, new);
    // An else case is the same as the one of the fragment its fragment is.
    let is_else = |entry: &Entry| entry.named.kind == ElementKind::Else;
    pairs.retain(|(b, a)| !is_else(&old[*b]) && !is_else(&new[*a]));
    for (a, entry) in new.iter().enumerate().filter(|(_, entry)| is_else(entry)) {
        let fragment = |entries: &[Entry], id: &str| entries.iter().position(|e| e.named.id == id);
        let Some(af) = fragment(new, &entry.named.within[0]) else {
            continue;
        };
        let Some(&(bf, _)) = pairs.iter().find(|(_, a)| *a == af) else {
            continue;
        };
        if let Some(b) = old
            .iter()
            .position(|e| is_else(e) && e.named.within[0] == old[bf].named.id)
        {
            pairs.push((b, a));
        }
    }
    pairs.sort();
    pairs
}

/// The pairs [`align`] starts from: each element by its id, or, for those
/// that repeat an id or are named by their place, lined up in order.
fn line_up(old: &[Entry], new: &[Entry]) -> Vec<(usize, usize)> {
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
        // A state that comes to end is the same: its end is added.
        let report = compared("state", base, &base.replace("state b\n", "state b end=#true\n"));
        assert_eq!(report.added, vec![Subject::shape("end:b")], "{report:?}");
        assert!(report.changed.is_empty() && report.removed.is_empty(), "{report:?}");
        // Another state starts: the start is changed, and neither state.
        let moved = base
            .replace("state a start=#true", "state a")
            .replace("state b\n", "state b start=#true\n");
        says("state", base, &moved, &[Subject::shape("start")]);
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
    fn a_start_an_end_and_an_else_are_subjects_of_their_own() {
        let marked =
            |kind: &str, before: &str, after: &str| Marked::compare(read(kind, before), read(kind, after)).unwrap();
        let states = |a: &str, b: &str| {
            format!(
                "  state a \"A\"{a}\n  state b \"B\"{b}\n  state c \"C\" end=#true\n  transition a b on=\"go\"\n  transition b c on=\"on\""
            )
        };
        // A state renamed is changed, and its end and the start are not.
        let renamed = marked(
            "state",
            &states(" start=#true", " end=#true"),
            &states(" start=#true", " end=#true").replace("\"B\"", "\"Bee\""),
        );
        assert_eq!(renamed.status("state:b"), Status::Changed);
        assert_eq!(renamed.status("end:b"), Status::Same);
        assert_eq!(renamed.status("start"), Status::Same);
        // A state that comes to end: its end is added, and the state is the
        // same; one that no longer ends: its end is removed.
        let ends = marked(
            "state",
            &states(" start=#true", ""),
            &states(" start=#true", " end=#true"),
        );
        assert_eq!(ends.status("end:b"), Status::Added);
        assert_eq!(ends.status("state:b"), Status::Same);
        assert_eq!(ends.status("end:c"), Status::Same);
        let stops = marked(
            "state",
            &states(" start=#true", " end=#true"),
            &states(" start=#true", ""),
        );
        assert_eq!(stops.status_before("end:b"), Status::Removed);
        assert_eq!(stops.status("state:b"), Status::Same);
        // The start moves: it is changed, and neither state is.
        let moved = marked("state", &states(" start=#true", ""), &states("", " start=#true"));
        assert_eq!(moved.status("start"), Status::Changed);
        assert_eq!(moved.status("state:a"), Status::Same);
        assert_eq!(moved.status("state:b"), Status::Same);

        // An alt: its second case's guard changed marks its else case, not
        // the fragment; an opt that becomes an alt adds an else case.
        let alt = |second: &str| {
            format!(
                "  actor a\n  actor b\n  alt {{\n    case \"hit\" {{\n      call a b \"x\"\n    }}\n    case \"{second}\" {{\n      call a b \"y\"\n    }}\n  }}"
            )
        };
        let guard = marked("sequence", &alt("miss"), &alt("else"));
        assert_eq!(guard.status("fragment:0"), Status::Same);
        assert_eq!(guard.status("fragment:0:else"), Status::Changed);
        let opt = "  actor a\n  actor b\n  opt \"hit\" {\n    call a b \"x\"\n  }";
        let grown = marked("sequence", opt, &alt("miss"));
        assert_eq!(grown.status("fragment:0"), Status::Changed, "an opt became an alt");
        assert_eq!(grown.status("fragment:0:else"), Status::Added);
        let shrunk = marked("sequence", &alt("miss"), opt);
        assert_eq!(shrunk.status_before("fragment:0:else"), Status::Removed);

        // A plain diagram marks nothing.
        let plain = Marked::plain(read("state", &states(" start=#true", "")));
        assert_eq!(plain.status("start"), Status::Same);
    }

    #[test]
    fn each_change_is_named_by_what_the_file_says() {
        let before = "  flow right\n  state wait \"Waiting\" start=#true\n  state run \"Running\"\n  state failed \"Failed\" end=#true\n  transition wait run on=\"start\"\n  transition run failed on=\"crash\" guard=\"oom\"\n  any wait on=\"reset\"";
        let after = "  flow right\n  state wait \"Waiting\"\n  state run \"Running\" start=#true\n  transition wait run on=\"start\"\n  any run on=\"reset\"";
        let marked = compared_marked("state", before, after);
        let names: Vec<(Status, String)> = marked
            .changes()
            .into_iter()
            .map(|change| (change.status, change.name))
            .collect();
        assert_eq!(
            names,
            vec![
                (Status::Changed, "start → Running".to_string()),
                (Status::Changed, "any state → Running: reset".to_string()),
                (Status::Removed, "Failed".to_string()),
                (Status::Removed, "Failed → end".to_string()),
                (Status::Removed, "Running → Failed: crash [oom]".to_string()),
            ]
        );
        let alt = |second: &str| {
            format!(
                "  actor a\n  actor b\n  alt {{\n    case \"hit\" {{\n      call a b \"x\"\n    }}\n    case \"{second}\" {{\n      call a b \"y\"\n    }}\n  }}"
            )
        };
        let guard = compared_marked("sequence", &alt("miss"), &alt("else"));
        let names: Vec<String> = guard.changes().into_iter().map(|change| change.name).collect();
        assert_eq!(names, vec!["alt [else]"]);
    }

    #[test]
    fn a_fragment_inserted_before_another_marks_only_itself() {
        let again = "  loop \"again\" {\n    call a b \"x\"\n  }";
        let before = format!("  actor a\n  actor b\n{again}");
        let after = format!("  actor a\n  actor b\n  opt \"first\" {{\n    call a b \"z\"\n  }}\n{again}");
        let marked = compared_marked("sequence", &before, &after);
        // The loop is fragment:1 now, and the same fragment as fragment:0
        // was.
        assert_eq!(marked.first("fragment:1"), Some("fragment:0"));
        assert_eq!(marked.status("fragment:1"), Status::Same);
        assert_eq!(marked.status("fragment:0"), Status::Added);
        assert!(marked.report().removed.is_empty(), "{:?}", marked.report());
    }

    #[test]
    fn a_call_is_answered_by_the_reply_that_comes_back() {
        let calls = "  actor a\n  actor b\n  actor c\n  call a b \"ask\"\n  call b c \"get\"\n  reply c b \"rows\"\n  reply b a \"ok\"";
        let named = crate::elements(&read("sequence", calls));
        let find = |id: &str| named.iter().find(|named| named.id == id).unwrap();
        assert_eq!(find("message:a->b:ask").answer.as_deref(), Some("message:b->a:ok"));
        assert_eq!(find("message:b->c:get").answer.as_deref(), Some("message:c->b:rows"));
        assert_eq!(find("message:c->b:rows").answer, None);
    }

    #[test]
    fn the_union_puts_what_was_removed_back_where_it_stood() {
        let before = "  flow right\n  state wait start=#true\n  state run\n  state failed end=#true\n  state done end=#true\n  transition wait run on=\"start\"\n  transition run failed on=\"crash\"\n  transition run done on=\"finish\"";
        let after = "  flow right\n  state wait start=#true\n  state run\n  state done end=#true\n  transition wait run on=\"start\"\n  transition run done on=\"finish\"";
        let union = compared_marked("state", before, after).union();
        let ids: Vec<(String, bool)> = union
            .elements()
            .into_iter()
            .map(|(named, origin)| (named.id, origin.first))
            .collect();
        let first = |id: &str| (id.to_string(), true);
        let drawn = |id: &str| (id.to_string(), false);
        assert_eq!(
            ids,
            vec![
                drawn("state:wait"),
                drawn("state:run"),
                first("state:failed"),
                drawn("state:done"),
                drawn("start"),
                first("end:failed"),
                drawn("end:done"),
                drawn("transition:wait->run:start"),
                first("transition:run->failed:crash"),
                drawn("transition:run->done:finish"),
            ]
        );

        // A removed else case goes back as its fragment's second case, and
        // what it held with it.
        let alt = "  actor a\n  actor b\n  alt {\n    case \"hit\" {\n      call a b \"x\"\n    }\n    case \"miss\" {\n      call a b \"y\"\n    }\n  }";
        let opt = "  actor a\n  actor b\n  opt \"hit\" {\n    call a b \"x\"\n  }";
        let union = compared_marked("sequence", alt, opt).union();
        let first: Vec<String> = union
            .elements()
            .into_iter()
            .filter(|(_, origin)| origin.first)
            .map(|(_, origin)| origin.id)
            .collect();
        assert_eq!(first, vec!["fragment:0:else", "message:a->b:y"]);

        // A plain diagram is its own union.
        let plain = Marked::plain(read("state", after)).union();
        assert!(
            plain
                .elements()
                .iter()
                .all(|(named, origin)| !origin.first && origin.id == named.id)
        );
    }

    fn compared_marked(kind: &str, before: &str, after: &str) -> Marked {
        Marked::compare(read(kind, before), read(kind, after)).unwrap()
    }
}
