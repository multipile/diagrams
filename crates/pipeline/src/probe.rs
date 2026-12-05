//! Every stage of the pipeline as plain text, to follow one element from
//! the file to the picture.
//!
//! A probe writes what each stage holds of a diagram, or of two versions
//! of one: what the file said ([`diagram_format`]), the subjects of a
//! change and how each changed ([`diagram_change`]), each version laid out
//! ([`diagram_document::layout`]), the two versions as one diagram, the
//! union a still diff lays out ([`diagram_change::Union`]), the still diff
//! drawn from it, the two scenes paired element by element as an animated
//! diff moves them ([`diagram_document::diff`]), and the document a writer
//! is given. Each stage names an element by the
//! same id, so that a subject can be followed through all of them.
//!
//! Each line is one element: its id, then its fields, each after a tab, a
//! field that names another element written `<key>=<id>`. It decides
//! nothing: it writes what each stage made, as it made it.

use std::fmt::Write;

use diagram_change::{Marked, Named, Report, Status, Subject, elements};
use diagram_document::diff::{self, Diff, Role};
use diagram_document::document::{Content, Document, Node, Place};
use diagram_document::scene::{Draws, Element, Scene, Shape};
use diagram_document::{Animation, marked_document};
use diagram_format::{
    ArchBox, Body, Branch, Diagram, Format, Fragment, Item, Line, Message, Meta, MetaBlock, MetaNode, MetaValue,
};

use crate::{Error, hints, read};

/// What one stage of the pipeline holds, as text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stage {
    /// What the stage is. Of one file: `diagram`, `hints`, `subjects`,
    /// `scene`, `document` and `document-reveal`. Of two versions:
    /// `diagram-before`, `diagram-after`, `subjects`, `union`,
    /// `scene-before`, `scene-after`, `scene-union`, `diff` (still),
    /// `moves` (animated), `document` and `document-animated`.
    pub name: String,
    pub text: String,
}

fn stage(name: &str, text: String) -> Stage {
    Stage {
        name: name.to_string(),
        text,
    }
}

/// Every stage of a diagram file, or of two versions of one when `before`
/// is given: the first version, then `after`, the second, compared as
/// [`crate::compare`] compares them.
pub fn probe(before: Option<&str>, after: &str) -> Result<Vec<Stage>, Error> {
    match before {
        None => probe_one(after),
        Some(before) => {
            let report = crate::compare(before, after)?;
            probe_report(before, after, &report)
        }
    }
}

/// Every stage of one diagram file.
pub fn probe_one(source: &str) -> Result<Vec<Stage>, Error> {
    let read = read(source)?;
    let marked = Marked::plain(read.diagram.clone());
    let scene = diagram_document::layout(&read.diagram);
    Ok(vec![
        stage("diagram", diagram(&read.diagram, &read.format)),
        stage("hints", hints_text(&hints(source)?)),
        stage("subjects", subjects(&marked)),
        stage("scene", scene_text(&scene)),
        stage("document", document_text(&marked_document(&marked, false))),
        stage(
            "document-reveal",
            animated_text(&diagram_document::document(&read.diagram, Animation::Reveal)),
        ),
    ])
}

/// Every stage of two versions of a diagram file, drawn with `report`, as
/// [`crate::diff_document`] draws them: the report a comparison gives, or
/// one its caller changed.
pub fn probe_report(before: &str, after: &str, report: &Report) -> Result<Vec<Stage>, Error> {
    let (before, after) = (read(before)?, read(after)?);
    let marked = Marked::from_report(before.diagram.clone(), after.diagram.clone(), report.clone())?;
    let (scene_before, scene_after) = (
        diagram_document::layout(&before.diagram),
        diagram_document::layout(&after.diagram),
    );
    let union = marked.union();
    let scene_union = diagram_document::layout(union.diagram());
    let still = diff::still(&scene_union, &union, &marked);
    let moves = diff::diff(&scene_before, &scene_after, &marked);
    Ok(vec![
        stage("diagram-before", diagram(&before.diagram, &before.format)),
        stage("diagram-after", diagram(&after.diagram, &after.format)),
        stage("subjects", subjects(&marked)),
        stage("union", union_text(&marked, &union)),
        stage("scene-before", scene_text(&scene_before)),
        stage("scene-after", scene_text(&scene_after)),
        stage("scene-union", scene_text(&scene_union)),
        stage("diff", diff_text(&still)),
        stage("moves", diff_text(&moves)),
        stage("document", document_text(&marked_document(&marked, false))),
        stage("document-animated", animated_text(&marked_document(&marked, true))),
    ])
}

/// The diff a probe of two versions writes, still or `animated`, for a
/// test to hold the documents it writes to: the same as
/// [`marked_document`] paints.
pub fn diff_of(before: &str, after: &str, report: &Report, animated: bool) -> Result<(Marked, Diff), Error> {
    let (before, after) = (read(before)?, read(after)?);
    let marked = Marked::from_report(before.diagram.clone(), after.diagram.clone(), report.clone())?;
    let diff = if animated {
        diff::diff(
            &diagram_document::layout(&before.diagram),
            &diagram_document::layout(&after.diagram),
            &marked,
        )
    } else {
        let union = marked.union();
        diff::still(&diagram_document::layout(union.diagram()), &union, &marked)
    };
    Ok((marked, diff))
}

// --- What the file said -------------------------------------------------

fn quoted(text: &str) -> String {
    format!("{text:?}")
}

fn meta(out: &mut String, meta: &[Meta]) {
    for meta in meta {
        let _ = write!(out, "\tmeta {}:{}={}", meta.owner, meta.key, meta.value);
    }
}

fn item(out: &mut String, depth: usize, word: &str, item: &Item, extra: &str) {
    let _ = write!(out, "{}{word} {}", "  ".repeat(depth), item.key);
    let _ = write!(out, "\tname={}", quoted(&item.name));
    if let Some(sub) = &item.sub {
        let _ = write!(out, "\tsub={}", quoted(sub));
    }
    let _ = write!(out, "\tas={}", item.look.word());
    if item.focal {
        out.push_str("\tfocal");
    }
    out.push_str(extra);
    meta(out, &item.meta);
    out.push('\n');
}

fn line(out: &mut String, depth: usize, word: &str, line: &Line) {
    let _ = write!(out, "{}{word}\tfrom={}\tto={}", "  ".repeat(depth), line.from, line.to);
    if let Some(label) = &line.label {
        let _ = write!(out, "\tlabel={}", quoted(label));
    }
    let _ = write!(out, "\tkind={:?}", line.kind);
    if line.focal {
        out.push_str("\tfocal");
    }
    meta(out, &line.meta);
    out.push('\n');
}

fn value(value: &MetaValue) -> String {
    match value {
        MetaValue::Text(text) => quoted(&text.text),
        other => other.to_string(),
    }
}

fn meta_node(out: &mut String, depth: usize, node: &MetaNode) {
    let _ = write!(out, "{}{}", "  ".repeat(depth), node.name);
    for (arg, _) in &node.args {
        let _ = write!(out, "\t{}", value(arg));
    }
    for (key, prop, _) in &node.props {
        let _ = write!(out, "\t{key}={}", value(prop));
    }
    out.push('\n');
    for child in &node.children {
        meta_node(out, depth + 1, child);
    }
}

fn messages(out: &mut String, depth: usize, list: &[Message]) {
    for message in list {
        match message {
            Message::Arrow(arrow) => {
                let _ = write!(
                    out,
                    "{}{:?}\tfrom={}\tto={}\tlabel={}",
                    "  ".repeat(depth),
                    arrow.kind,
                    arrow.from,
                    arrow.to,
                    quoted(&arrow.label)
                );
                if arrow.link {
                    out.push_str("\tlink");
                }
                if arrow.focal {
                    out.push_str("\tfocal");
                }
                out.push('\n');
            }
            Message::Fragment(Fragment { kind, cases, .. }) => {
                let _ = writeln!(out, "{}{kind:?}", "  ".repeat(depth));
                for case in cases {
                    let _ = writeln!(out, "{}case\tguard={}", "  ".repeat(depth + 1), quoted(&case.guard));
                    messages(out, depth + 2, &case.messages);
                }
            }
        }
    }
}

fn branch(out: &mut String, depth: usize, branch: &Branch) {
    item(out, depth, "item", &branch.item, "");
    for child in &branch.children {
        self::branch(out, depth + 1, child);
    }
}

/// What the file said, as `diagram-format` read it: every element with
/// what was written of it, its metadata marked `meta`. Where each was
/// written is left out.
pub fn diagram(diagram: &Diagram, format: &Format) -> String {
    let mut out = String::new();
    let frame = &diagram.frame;
    let Format::Kdl { version } = format;
    let _ = writeln!(out, "diagram {}\tformat=kdl\tversion={version}", diagram.kind().word());
    let _ = writeln!(out, "title\t{}", quoted(&frame.title));
    let _ = writeln!(out, "desc\t{}", quoted(&frame.desc));
    if let Some(note) = &frame.note {
        let _ = writeln!(out, "note\t{}", quoted(note));
    }
    match &diagram.body {
        Body::Architecture(body) => {
            let _ = writeln!(out, "flow\t{:?}", body.flow);
            for ArchBox { item: outer, holds } in &body.boxes {
                item(&mut out, 0, "box", outer, "");
                for inner in holds {
                    item(&mut out, 1, "box", inner, "");
                }
            }
            for tier in &body.tiers {
                let _ = write!(out, "tier\t{}", tier.keys.join(" "));
                if let Some(zone) = &tier.zone {
                    let _ = write!(out, "\tzone={}", quoted(&zone.label));
                    if zone.trust {
                        out.push_str("\ttrust");
                    }
                }
                out.push('\n');
            }
            for l in &body.lines {
                line(&mut out, 0, "line", l);
            }
        }
        Body::Sequence(body) => {
            for actor in &body.actors {
                item(&mut out, 0, "actor", actor, "");
            }
            messages(&mut out, 0, &body.messages);
        }
        Body::State(body) => {
            let _ = writeln!(out, "flow\t{:?}", body.flow);
            for state in &body.states {
                let extra = format!(
                    "{}{}",
                    if state.start { "\tstart" } else { "" },
                    if state.end { "\tend" } else { "" }
                );
                item(&mut out, 0, "state", &state.item, &extra);
            }
            for t in &body.transitions {
                let _ = write!(out, "transition\tfrom={}\tto={}\ton={}", t.from, t.to, quoted(&t.on));
                if let Some(guard) = &t.guard {
                    let _ = write!(out, "\tguard={}", quoted(guard));
                }
                if let Some(action) = &t.action {
                    let _ = write!(out, "\taction={}", quoted(action));
                }
                if t.focal {
                    out.push_str("\tfocal");
                }
                if t.main {
                    out.push_str("\tmain");
                }
                out.push('\n');
            }
            if let Some(any) = &body.from_any {
                let _ = writeln!(out, "any\tto={}\ton={}", any.to, quoted(&any.on));
            }
        }
        Body::Swimlane(body) => {
            for lane in &body.lanes {
                let _ = writeln!(out, "lane {}\tname={}", lane.key, quoted(&lane.name));
                for step in &lane.steps {
                    item(&mut out, 1, "step", step, "");
                }
            }
            for l in &body.lines {
                line(&mut out, 0, "line", l);
            }
        }
        Body::Process(body) => {
            for column in &body.columns {
                let _ = write!(out, "column {}\tlabel={}", column.key, quoted(&column.label));
                if column.focal {
                    out.push_str("\tfocal");
                }
                out.push('\n');
            }
            for lane in &body.lanes {
                let _ = writeln!(
                    out,
                    "lane {}\tname={}\tbadge={}",
                    lane.key,
                    quoted(&lane.name),
                    lane.badge
                );
                for task in &lane.tasks {
                    let mut extra = format!("\tcolumn={}", task.column);
                    if let Some(tool) = &task.tool {
                        let _ = write!(extra, "\ttool={}", quoted(tool));
                    }
                    if let Some(input) = task.input {
                        let _ = write!(extra, "\tin={input:?}");
                    }
                    if let Some(output) = task.output {
                        let _ = write!(extra, "\tout={output:?}");
                    }
                    item(&mut out, 1, "task", &task.item, &extra);
                }
            }
            for handoff in &body.lines {
                let _ = write!(out, "line\tfrom={}\tto={}", handoff.from, handoff.to);
                if handoff.trigger {
                    out.push_str("\ttrigger");
                }
                out.push('\n');
            }
        }
        Body::Tree(body) => {
            let _ = writeln!(out, "flow\t{:?}", body.flow);
            branch(&mut out, 0, &body.root);
        }
        Body::Dependency(body) => {
            let _ = writeln!(out, "flow\t{:?}", body.flow);
            for b in &body.boxes {
                item(&mut out, 0, "box", b, "");
            }
            for l in &body.lines {
                line(&mut out, 0, "line", l);
            }
            if let Some(cycle) = &body.cycle {
                line(&mut out, 0, "cycle", cycle);
            }
        }
        Body::Nested(body) => {
            for (depth, level) in body.levels.iter().enumerate() {
                item(&mut out, depth, "level", level, "");
            }
        }
        Body::Treemap(body) => {
            let _ = writeln!(out, "measure\t{}", quoted(&body.measure));
            let _ = writeln!(out, "source\t{}", quoted(&body.source));
            for part in &body.parts {
                let mut extra = format!("\tvalue={}", part.value);
                if let Some(short) = &part.short {
                    let _ = write!(extra, "\tshort={short}");
                }
                item(&mut out, 0, "part", &part.item, &extra);
            }
        }
    }
    for MetaBlock { owner, nodes, .. } in &diagram.meta {
        let _ = writeln!(out, "meta {owner}");
        for node in nodes {
            meta_node(&mut out, 1, node);
        }
    }
    out
}

/// What the file chose that draws worse than another choice would, each
/// at its line and column, as `diagram check` says it.
pub fn hints_text(hints: &[diagram_format::Finding]) -> String {
    let mut out = String::new();
    for hint in hints {
        let _ = write!(
            out,
            "{}\tat={}:{}\tmessage={}",
            hint.code,
            hint.line,
            hint.column,
            quoted(&hint.message)
        );
        if let Some(help) = &hint.help {
            let _ = write!(out, "\thelp={}", quoted(help));
        }
        out.push('\n');
    }
    out
}

// --- The subjects of a change -----------------------------------------------

fn status_word(status: Status) -> &'static str {
    match status {
        Status::Same => "same",
        Status::Added => "added",
        Status::Removed => "removed",
        Status::Changed => "changed",
    }
}

fn named(out: &mut String, named: &Named, status: Status, first: Option<Option<&str>>) {
    let _ = write!(out, "{}\t{}\tkind={:?}", named.id, status_word(status), named.kind);
    if !named.label.is_empty() {
        let label: Vec<String> = named.label.iter().map(|piece| quoted(piece)).collect();
        let _ = write!(out, "\tlabel={}", label.join(" "));
    }
    if let Some((from, to)) = &named.ends {
        let _ = write!(out, "\tfrom={from}\tto={to}");
    }
    for holder in &named.within {
        let _ = write!(out, "\tin={holder}");
    }
    if let Some(case) = named.case {
        let _ = write!(out, "\tcase={case}");
    }
    let _ = write!(out, "\treport={}", report_name(&named.subject));
    match first {
        Some(None) => out.push_str("\tfirst=-"),
        Some(Some(id)) if id != named.id => {
            let _ = write!(out, "\tfirst={id}");
        }
        _ => {}
    }
    out.push('\n');
}

/// How a report names a subject: by its key, by the keys of its two ends,
/// or by its id.
fn report_name(subject: &Subject) -> String {
    match subject {
        Subject::Element(key) => format!("key {key}"),
        Subject::Line { from, to } => format!("ends {from} {to}"),
        Subject::Shape(id) => format!("id {id}"),
    }
}

/// Every subject of a change, as `diagram-change` lists it: the drawn
/// version's, each with its status and, of a comparison, the id the first
/// version names it by (`first=-` when it has none, left out when it is its
/// own); then those only the first version has.
pub fn subjects(marked: &Marked) -> String {
    let mut out = String::new();
    for subject in elements(marked.diagram()) {
        let first = marked.is_comparison().then(|| marked.first(&subject.id));
        named(&mut out, &subject, marked.status(&subject.id), first);
    }
    for subject in marked.removed() {
        named(&mut out, &subject, Status::Removed, None);
    }
    out
}

/// Every element of the union, in the order its walk finds them: the id
/// the union gives it, how it changed, its kind, and the subject it is, of
/// the second version or of the first.
pub fn union_text(marked: &Marked, union: &diagram_change::Union) -> String {
    let mut out = String::new();
    for (named, origin) in union.elements() {
        let (status, version) = if origin.first {
            (marked.status_before(&origin.id), "first")
        } else {
            (marked.status(&origin.id), "second")
        };
        let _ = writeln!(
            out,
            "{}\t{}\tkind={:?}\tis={}\tof={version}",
            named.id,
            status_word(status),
            named.kind,
            origin.id
        );
    }
    out
}

// --- Each version laid out --------------------------------------------------

fn draws(element: &Element) -> String {
    match &element.draws {
        Draws::Subject => "draws=whole".to_string(),
        Draws::PartOf { of, part } => format!("draws=part {part:?}\tof={of}"),
        Draws::Layout { of: Some(of), part } => format!("draws=layout {part:?}\tfor={of}"),
        Draws::Layout { of: None, part } => format!("draws=layout {part:?}"),
    }
}

fn metadata(text: &mut String, meta: &[(String, String)]) {
    for (key, value) in meta {
        let _ = write!(text, "\tmeta {key}={}", quoted(value));
    }
}

fn route(points: &[diagram_document::scene::Point]) -> String {
    let points: Vec<String> = points.iter().map(|p| format!("{},{}", p.x, p.y)).collect();
    format!("route={}", points.join(" "))
}

/// Where a shape is: a line by its route, anything else by its rectangle.
fn geometry(shape: &Shape) -> String {
    match shape {
        Shape::Line(line) => route(&line.points),
        _ => {
            let r = shape.bounds();
            format!("rect={},{},{},{}", r.x, r.y, r.w, r.h)
        }
    }
}

/// Everything a shape holds, as the layout made it.
fn shape(shape: &Shape) -> String {
    let at = geometry(shape);
    match shape {
        Shape::Box(b) => {
            let mut text = format!("box\t{at}\tname={}", quoted(&b.name));
            if let Some(sub) = &b.sub {
                let _ = write!(text, "\tsub={}", quoted(sub));
            }
            let _ = write!(text, "\tlook={}", b.look.word());
            if b.focal {
                text.push_str("\tfocal");
            }
            if let Some(corner) = &b.corner {
                let _ = write!(text, "\tcorner={}", quoted(corner));
            }
            if let Some(foot) = &b.foot {
                let _ = write!(text, "\tfoot={}", quoted(foot));
            }
            if !b.tags.is_empty() {
                let _ = write!(text, "\ttags={}", quoted(&b.tags.join(" ")));
            }
            if let Some(fill) = b.fill {
                let _ = write!(text, "\tfill={fill}");
            }
            if b.top {
                text.push_str("\ttop");
            }
            if let Some(value) = &b.value {
                let _ = write!(text, "\tvalue={}", quoted(value));
            }
            if let Some(key) = &b.key {
                let _ = write!(text, "\tkey={key}");
            }
            metadata(&mut text, &b.meta);
            text
        }
        Shape::Line(l) => {
            let mut text = format!("line\t{at}");
            let _ = write!(text, "\thead={:?}\ttone={:?}", l.head, l.tone);
            if l.dashed {
                text.push_str("\tdashed");
            }
            if let Some(label) = &l.label {
                let _ = write!(
                    text,
                    "\tlabel={}\tlabel-at={},{}",
                    quoted(&label.text),
                    label.at.x,
                    label.at.y
                );
            }
            if let Some((from, to)) = &l.ends {
                let _ = write!(text, "\tends={from} {to}");
            }
            metadata(&mut text, &l.meta);
            text
        }
        Shape::Region(g) => {
            let mut text = format!("region {:?}\t{at}", g.kind);
            if let Some(label) = &g.label {
                let _ = write!(text, "\tlabel={}", quoted(label));
            }
            if let Some(sub) = &g.sub {
                let _ = write!(text, "\tsub={}", quoted(sub));
            }
            if g.dashed {
                text.push_str("\tdashed");
            }
            if g.focal {
                text.push_str("\tfocal");
            }
            if let Some(key) = &g.key {
                let _ = write!(text, "\tkey={key}");
            }
            metadata(&mut text, &g.meta);
            text
        }
        Shape::Text(t) => {
            let mut text = format!("text {:?}\t{at}\ttext={}", t.style, quoted(&t.text));
            if t.focal {
                text.push_str("\tfocal");
            }
            text
        }
        Shape::Dot(d) => format!("{}\t{at}", if d.ring { "ring" } else { "dot" }),
    }
}

/// Every element of a scene in the order it is drawn: its id, what it
/// draws of a subject of a change, its shape and where, and its reveal
/// step.
pub fn scene_text(scene: &Scene) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "scene\tsize={}x{}", scene.width, scene.height);
    for element in &scene.elements {
        let _ = writeln!(
            out,
            "{}\t{}\t{}\tstep={}",
            element.id,
            draws(element),
            shape(&element.shape),
            element.step
        );
    }
    out
}

// --- The two scenes as one --------------------------------------------------

fn role(role: Role) -> String {
    match role {
        Role::Kept => "kept".to_string(),
        Role::Moved { dx, dy } => format!("moved {dx},{dy}"),
        Role::Added => "added".to_string(),
        Role::Removed => "removed".to_string(),
        Role::Old => "old".to_string(),
        Role::New => "new".to_string(),
    }
}

/// Every element of a diff in the order it is drawn: its id, how it gets
/// from the first version to the second, its status, and the subject of a
/// change it is marked as, or goes with.
pub fn diff_text(diff: &Diff) -> String {
    let mut out = String::new();
    for item in &diff.elements {
        let _ = write!(
            out,
            "{}\t{}\t{}\t{}",
            item.element.id,
            role(item.role),
            status_word(diff.status(item)),
            geometry(&item.element.shape)
        );
        if let Some(n) = item.subject {
            let _ = write!(out, "\tsubject={}", diff.subjects[n].id);
        }
        if let Some(n) = item.with {
            let _ = write!(out, "\twith={}", diff.subjects[n].id);
        }
        out.push('\n');
    }
    out
}

// --- The document -----------------------------------------------------------

fn texts(node: &Node, into: &mut Vec<String>) {
    if let Content::Text(text) = &node.content {
        into.push(text.value.clone());
    }
    for child in node.children() {
        texts(child, into);
    }
}

fn place(place: &Place) -> String {
    match place {
        Place::Absolute(r) => format!("rect={},{},{},{}", r.x, r.y, r.w, r.h),
        Place::Flow => "flow".to_string(),
        Place::Sized { w, h } => format!("size={w}x{h}"),
    }
}

fn node_fields(out: &mut String, node: &Node) {
    let _ = write!(out, "\t{}", place(&node.place));
    if let Some(opacity) = node.style.opacity {
        let _ = write!(out, "\topacity={opacity}");
    }
    for child in node.children() {
        if let Some(badge) = child.id.as_deref().filter(|id| id.starts_with("badge:")) {
            let _ = write!(out, "\tbadge={badge} {}", place(&child.place));
        }
    }
    if let Some(key) = &node.key {
        let _ = write!(out, "\tkey={key}");
    }
    if let Some((from, to)) = &node.ends {
        let _ = write!(out, "\tends={from} {to}");
    }
    metadata(out, &node.meta);
}

/// Every node of a document: its id, where it is, its opacity, its badge
/// and where that is, the keys and metadata it carries for a writer; the
/// ledger's text; and its counts.
pub fn document_text(document: &Document) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "document\tsize={}x{}", document.width, document.height);
    for node in &document.nodes {
        let id = node.id.as_deref().unwrap_or("-");
        out.push_str(id);
        node_fields(&mut out, node);
        if id.starts_with("ledger:") || matches!(id, "heading" | "note" | "-") {
            let mut words = Vec::new();
            texts(node, &mut words);
            if !words.is_empty() {
                let _ = write!(out, "\ttext={}", quoted(&words.join(" ")));
            }
        }
        out.push('\n');
    }
    if let Some(changes) = &document.changes {
        let _ = writeln!(
            out,
            "changes\tadded={}\tremoved={}\tchanged={}",
            changes.added, changes.removed, changes.changed
        );
    }
    out
}

fn track(document: &Document, track: Option<usize>) -> String {
    let Some(n) = track else {
        return "track=none".to_string();
    };
    let Some(track) = document.tracks.get(n) else {
        return format!("track={n} missing");
    };
    let keys: Vec<String> = track
        .keys
        .iter()
        .map(|key| {
            format!(
                "{}ms opacity {} dx {} dy {} {:?}",
                key.at_ms, key.pose.opacity, key.pose.dx, key.pose.dy, key.ease
            )
        })
        .collect();
    format!("track={n}\tkeys={}", keys.join("; "))
}

/// Every node of an animated document, and every node inside it that has
/// an id or a track, with each key of the track that moves it: when, at
/// what opacity, how far from its place, on what curve.
pub fn animated_text(document: &Document) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "document\tduration={}ms", document.duration_ms);
    for node in &document.nodes {
        for (depth, inner) in walk(node, 0) {
            if depth > 0 && inner.id.is_none() && inner.track.is_none() {
                continue;
            }
            let id = inner.id.as_deref().unwrap_or("-");
            let _ = writeln!(out, "{}{id}\t{}", "  ".repeat(depth), track(document, inner.track));
        }
    }
    out
}

fn walk(node: &Node, depth: usize) -> Vec<(usize, &Node)> {
    let mut all = vec![(depth, node)];
    for child in node.children() {
        all.extend(walk(child, depth + 1));
    }
    all
}
