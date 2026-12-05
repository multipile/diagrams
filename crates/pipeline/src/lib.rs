//! Takes a diagram from its file to a picture: the file is read
//! (`diagram-format`), laid out and painted into a document
//! (`diagram-document`), and the document is written as a page
//! (`diagram-html`) or rendered as a picture (`diagram-render`). Both
//! outputs are written from the same document, so they show the same thing.
//! A change between two versions is told by a report of `diagram-change`,
//! re-exported as [`change`]. A diagram, or a change to one, is also written
//! as Mermaid (`diagram-mermaid`), which reads no document: Mermaid lays it
//! out, so it shows what the file says, and not how the page or the picture
//! look.
//!
//! The end-to-end tests of this repository live with this crate, in
//! `tests/`, and the diagrams they run are in `cases/`. [`probe`] writes
//! what every stage holds of a diagram as text, to follow one element from
//! the file to the picture.

pub mod probe;

use std::fmt;

pub use diagram_change::{self as change, Report, Subject};
pub use diagram_document::{self as document, Animation, Document, Hint};
pub use diagram_format::{self as format, Diagram, Finding, Findings, Read};
pub use diagram_html::{self as html, Options};
pub use diagram_mermaid::{self as mermaid, Written};
pub use diagram_render::{self as render, MotionFormat, Renderer, StillFormat};

#[derive(Debug)]
pub enum Error {
    /// The file breaks a rule, or is not a diagram file.
    Read(Findings),
    /// Two diagrams that cannot be compared.
    Diff(diagram_document::DiffError),
    Render(diagram_render::RenderError),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Read(findings) => write!(f, "{findings}"),
            Error::Diff(error) => write!(f, "{error}"),
            Error::Render(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<Findings> for Error {
    fn from(findings: Findings) -> Error {
        Error::Read(findings)
    }
}

impl From<diagram_document::DiffError> for Error {
    fn from(error: diagram_document::DiffError) -> Error {
        Error::Diff(error)
    }
}

impl From<diagram_render::RenderError> for Error {
    fn from(error: diagram_render::RenderError) -> Error {
        Error::Render(error)
    }
}

/// Reads a diagram file's text.
pub fn read(source: &str) -> Result<Read, Error> {
    Ok(diagram_format::read(source)?)
}

/// What a file that reads chose that draws worse than another choice
/// would, each at its line and column, with what to write instead. A hint
/// never stops the file from being drawn.
pub fn hints(source: &str) -> Result<Vec<Finding>, Error> {
    let read = read(source)?;
    Ok(diagram_document::hints(&read.diagram)
        .into_iter()
        .map(|hint| {
            let (line, column) = diagram_format::finding::locate(source, hint.span.offset);
            Finding {
                code: hint.code,
                message: hint.message,
                help: Some(hint.help),
                span: hint.span,
                line,
                column,
            }
        })
        .collect())
}

/// A diagram file's document, still or revealed.
pub fn document(source: &str, animation: Animation) -> Result<Document, Error> {
    Ok(diagram_document::document(&read(source)?.diagram, animation))
}

/// What a caller names in words: an element by its key, `storage`, or a
/// line by the keys of its two ends, `cli->storage`.
pub fn subject(named: &str) -> Subject {
    match named.split_once("->") {
        Some((from, to)) => Subject::line(from.trim(), to.trim()),
        None => Subject::element(named.trim()),
    }
}

/// What the two versions of a diagram file say differently, as
/// [`diagram_change::compare`] decides it, for its caller to read, change and
/// pass to [`diff_document`].
pub fn compare(before: &str, after: &str) -> Result<Report, Error> {
    let (before, after) = (read(before)?, read(after)?);
    Ok(diagram_document::compare(&before.diagram, &after.diagram)?)
}

/// The document of two versions of a diagram file, which draws exactly
/// what `report` says: still, the second version with what the report
/// lists marked; animated, the first becoming the second.
pub fn diff_document(before: &str, after: &str, report: &Report, animated: bool) -> Result<Document, Error> {
    let (before, after) = (read(before)?, read(after)?);
    Ok(diagram_document::diff_document(
        &before.diagram,
        &after.diagram,
        report,
        animated,
    )?)
}

/// The comparison in one go, as a caller with nothing to decide makes it:
/// the report [`compare`] gives, with each of `changed` reported as
/// changed unless the report names it already, drawn by [`diff_document`].
/// `changed` names an element by its key and a line by the keys of its two
/// ends, as [`subject`] reads them. `&[]` draws what the files say differently.
pub fn compared_document(before: &str, after: &str, animated: bool, changed: &[&str]) -> Result<Document, Error> {
    let mut report = compare(before, after)?;
    for named in changed {
        report.change(subject(named));
    }
    diff_document(before, after, &report, animated)
}

/// A diagram file's document with the elements and the lines in `changed`
/// marked as changed: an element by its key, `storage`, and a line by the
/// keys of its two ends, `cli->storage`.
pub fn changed_document(source: &str, changed: &[&str]) -> Result<Document, Error> {
    let read = read(source)?;
    let report = Report {
        changed: changed.iter().map(|named| subject(named)).collect(),
        ..Report::default()
    };
    Ok(diagram_document::changed_document(&read.diagram, &report))
}

/// A diagram file's page, still or revealed, with its fonts embedded.
pub fn page(source: &str, animation: Animation) -> Result<String, Error> {
    Ok(diagram_html::page(&document(source, animation)?, &Options::default()))
}

/// A diagram file as a still picture: the finished diagram.
pub fn still(renderer: &Renderer, source: &str, format: StillFormat) -> Result<Vec<u8>, Error> {
    Ok(renderer.still(&document(source, Animation::None)?, format, None)?)
}

/// A diagram file revealed, element by element, as an animation.
pub fn reveal(renderer: &Renderer, source: &str, format: MotionFormat, fps: u32) -> Result<Vec<u8>, Error> {
    Ok(renderer.animation(&document(source, Animation::Reveal)?, format, fps)?)
}

/// One moment of a diagram file's reveal, `at_ms` into it.
pub fn reveal_at(renderer: &Renderer, source: &str, format: StillFormat, at_ms: u32) -> Result<Vec<u8>, Error> {
    Ok(renderer.still(&document(source, Animation::Reveal)?, format, Some(at_ms))?)
}

/// The page of two versions of a diagram file, with its fonts embedded.
/// `changed` is what [`compared_document`] takes.
pub fn diff_page(before: &str, after: &str, animated: bool, changed: &[&str]) -> Result<String, Error> {
    Ok(diagram_html::page(
        &compared_document(before, after, animated, changed)?,
        &Options::default(),
    ))
}

/// Two versions of a diagram file as a still picture, their changes marked.
pub fn diff_still(
    renderer: &Renderer,
    before: &str,
    after: &str,
    format: StillFormat,
    changed: &[&str],
) -> Result<Vec<u8>, Error> {
    Ok(renderer.still(&compared_document(before, after, false, changed)?, format, None)?)
}

/// Two versions of a diagram file as an animation, from the first to the
/// second.
pub fn diff_animation(
    renderer: &Renderer,
    before: &str,
    after: &str,
    format: MotionFormat,
    fps: u32,
    changed: &[&str],
) -> Result<Vec<u8>, Error> {
    Ok(renderer.animation(&compared_document(before, after, true, changed)?, format, fps)?)
}

/// One moment of the animation from one version of a diagram file to the
/// next, `at_ms` into it.
pub fn diff_at(
    renderer: &Renderer,
    before: &str,
    after: &str,
    format: StillFormat,
    at_ms: u32,
    changed: &[&str],
) -> Result<Vec<u8>, Error> {
    Ok(renderer.still(&compared_document(before, after, true, changed)?, format, Some(at_ms))?)
}

/// A diagram file as Mermaid, with the elements and the lines in `changed`
/// marked changed, as [`changed_document`] takes them: `&[]` marks nothing.
/// `name` is what the Mermaid says it was drawn from.
pub fn mermaid(source: &str, changed: &[&str], name: Option<&str>) -> Result<Written, Error> {
    let diagram = read(source)?.diagram;
    let marked = if changed.is_empty() {
        diagram_change::Marked::plain(diagram)
    } else {
        let report = Report {
            changed: changed.iter().map(|named| subject(named)).collect(),
            ..Report::default()
        };
        diagram_change::Marked::from_report(diagram.clone(), diagram, report)?
    };
    Ok(diagram_mermaid::write(&marked, &mermaid_options(name)))
}

/// Two versions of a diagram file as Mermaid: the second, with what
/// [`compare`] says changed marked, and each of `changed` as changed too.
pub fn diff_mermaid(before: &str, after: &str, changed: &[&str], name: Option<&str>) -> Result<Written, Error> {
    let mut report = compare(before, after)?;
    for named in changed {
        report.change(subject(named));
    }
    let (before, after) = (read(before)?, read(after)?);
    let marked = diagram_change::Marked::from_report(before.diagram, after.diagram, report)?;
    Ok(diagram_mermaid::write(&marked, &mermaid_options(name)))
}

fn mermaid_options(name: Option<&str>) -> diagram_mermaid::Options {
    diagram_mermaid::Options {
        source: name.map(String::from),
    }
}
