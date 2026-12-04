//! One layout for each type of diagram.
//!
//! A layout places every element of a diagram by its type's rules: ranks
//! for a dependency diagram, lanes and columns for a process, a row of
//! lifelines for a sequence. The diagram never says where anything goes.
//! Each layout draws on a [`Canvas`] from the top left, and the canvas
//! makes room for the heading and the note when it is done. Every subject
//! the file states takes its id from `diagram_change::id`, and every element
//! says which subject it draws, or, when it draws none, what it is drawn
//! for ([`Draws`](crate::scene::Draws)).

mod architecture;
mod channel;
mod dependency;
mod nested;
mod process;
mod sequence;
mod state;
mod swimlane;
mod tree;
mod treemap;

use std::collections::BTreeSet;

use diagram_format::{Body, Diagram, Frame, Item, Line, LineKind};

use crate::geometry::{self, MARGIN};
use crate::scene::*;

/// Where the heading is drawn, above everything else.
pub const HEADING_H: i32 = 48;
/// Where the note is drawn, below everything else.
pub const NOTE_H: i32 = 32;

/// Lays a diagram out.
pub fn layout(diagram: &Diagram) -> Scene {
    let mut canvas = Canvas::default();
    match &diagram.body {
        Body::Architecture(body) => architecture::layout(body, &mut canvas),
        Body::Sequence(body) => sequence::layout(body, &mut canvas),
        Body::State(body) => state::layout(body, &mut canvas),
        Body::Swimlane(body) => swimlane::layout(body, &mut canvas),
        Body::Process(body) => process::layout(body, &mut canvas),
        Body::Tree(body) => tree::layout(body, &mut canvas),
        Body::Dependency(body) => dependency::layout(body, &mut canvas),
        Body::Nested(body) => nested::layout(body, &mut canvas),
        Body::Treemap(body) => treemap::layout(body, &mut canvas),
    }
    canvas.finish(&diagram.frame)
}

/// The elements of a scene as a layout places them.
#[derive(Debug, Default)]
pub struct Canvas {
    elements: Vec<Element>,
    ids: BTreeSet<String>,
}

impl Canvas {
    /// Places a shape that draws a subject whole, by the subject's id as
    /// `diagram_change::id` gives it. No two are the same:
    /// `diagram_format::read` refuses a key given twice, and the change
    /// pile numbers what repeats.
    pub fn push(&mut self, id: impl Into<String>, step: u32, shape: Shape) {
        self.place(id.into(), Draws::Subject, step, shape);
    }

    /// Places a shape that draws `part` of the subject of a change with
    /// the id `of`, which another shape may draw whole.
    pub fn part_of(&mut self, id: impl Into<String>, of: String, part: Part, step: u32, shape: Shape) {
        self.place(id.into(), Draws::PartOf { of, part }, step, shape);
    }

    /// Places a shape only the layout draws, as `part` of the element the
    /// file names with the id `of`, or of none. It draws no subject.
    pub fn layout(&mut self, id: impl Into<String>, of: Option<String>, part: Part, step: u32, shape: Shape) {
        self.place(id.into(), Draws::Layout { of, part }, step, shape);
    }

    fn place(&mut self, id: String, draws: Draws, step: u32, shape: Shape) {
        let new = self.ids.insert(id.clone());
        debug_assert!(new, "two elements with the id {id}");
        self.elements.push(Element { id, step, draws, shape });
    }

    /// A box for an item.
    pub fn item(&mut self, id: impl Into<String>, step: u32, item: &Item, rect: Rect) {
        self.push(id, step, Shape::Box(item_box(item, rect)));
    }

    /// A line along `points`, drawn as `kind` says.
    pub fn line(
        &mut self,
        id: impl Into<String>,
        step: u32,
        points: Vec<Point>,
        kind: LineKind,
        focal: bool,
        label: Option<&str>,
    ) {
        let (dashed, head, tone) = match kind {
            LineKind::Call => (false, Head::Arrow, Tone::Muted),
            LineKind::Link => (false, Head::Arrow, Tone::Link),
            LineKind::Async => (true, Head::Open, Tone::Muted),
            LineKind::Optional => (true, Head::Arrow, Tone::Muted),
        };
        let tone = if focal { Tone::Accent } else { tone };
        self.push(id, step, Shape::Line(line_shape(points, head, dashed, tone, label)));
    }

    /// A line the file wrote as a `line`, along `points`: drawn as it
    /// says, and carrying the keys of its two ends and its metadata.
    pub fn written_line(&mut self, id: impl Into<String>, step: u32, points: Vec<Point>, line: &Line) {
        self.line(id, step, points, line.kind, line.focal, line.label.as_deref());
        if let Some(Element {
            shape: Shape::Line(shape),
            ..
        }) = self.elements.last_mut()
        {
            shape.ends = Some((line.from.clone(), line.to.clone()));
            shape.meta = metadata(&line.meta);
        }
    }

    /// A line as [`Canvas::written_line`] draws it, its label kept off
    /// `boxes`, the boxes it passes but does not meet.
    pub fn line_past(&mut self, id: impl Into<String>, step: u32, points: Vec<Point>, line: &Line, boxes: &[Rect]) {
        self.written_line(id, step, points, line);
        if let Some(Element {
            shape: Shape::Line(line),
            ..
        }) = self.elements.last_mut()
            && let Some(label) = &mut line.label
        {
            label.at = geometry::label_point_clear(&line.points, geometry::label_width(&label.text), boxes);
        }
    }

    /// The scene: everything moved inside the margin, below the heading and
    /// above the note.
    pub fn finish(mut self, frame: &Frame) -> Scene {
        let bounds = self
            .elements
            .iter()
            .map(|element| element.shape.bounds())
            .reduce(|a, b| a.union(&b))
            .unwrap_or_default();
        let dx = MARGIN - bounds.x;
        let dy = MARGIN + HEADING_H - bounds.y;
        for element in &mut self.elements {
            element.shape.translate(dx, dy);
        }
        let heading = geometry::snap((frame.title.chars().count() as f32 * 9.6) as i32);
        let note = frame
            .note
            .as_deref()
            .map_or(0, |note| geometry::snap((note.chars().count() as f32 * 6.4) as i32));
        let width = geometry::snap(bounds.w.max(heading).max(note) + 2 * MARGIN);
        let note_h = if frame.note.is_some() { NOTE_H } else { 0 };
        let height = geometry::snap(MARGIN + HEADING_H + bounds.h + note_h + MARGIN);
        Scene {
            width,
            height,
            title: frame.title.clone(),
            desc: frame.desc.clone(),
            note: frame.note.clone(),
            elements: self.elements,
        }
    }
}

pub fn item_box(item: &Item, rect: Rect) -> BoxShape {
    let mut shape = BoxShape::new(rect, item.name.clone());
    shape.sub = item.sub.clone();
    shape.look = item.look;
    shape.focal = item.focal;
    shape.key = Some(item.key.clone());
    shape.meta = metadata(&item.meta);
    shape
}

pub fn line_shape(points: Vec<Point>, head: Head, dashed: bool, tone: Tone, label: Option<&str>) -> LineShape {
    let label = label.map(|text| Label {
        text: text.to_uppercase(),
        at: geometry::label_point(&points),
    });
    LineShape {
        points,
        head,
        dashed,
        tone,
        label,
        ends: None,
        meta: Vec::new(),
    }
}

/// The width every box of a layout is drawn at: the widest one's.
pub fn uniform_width<'i>(items: impl IntoIterator<Item = &'i Item>) -> i32 {
    items
        .into_iter()
        .map(|item| geometry::box_width(&item.name, item.sub.as_deref(), None))
        .max()
        .unwrap_or(geometry::BOX_MIN_W)
}

/// The height every box of a layout is drawn at: tall enough for a second
/// line when any box has one.
pub fn uniform_height<'i>(items: impl IntoIterator<Item = &'i Item>) -> i32 {
    let sub = items.into_iter().any(|item| item.sub.is_some());
    geometry::box_height(sub, false)
}
