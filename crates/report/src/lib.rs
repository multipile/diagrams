//! Every case of `crates/pipeline/cases/` shown as one self-contained page,
//! for whoever develops the diagrams: each case's picture, a pair's still
//! and animated diff, its Mermaid, drawn, its source, and what every stage of the pipeline
//! holds of it, as the probes write it, with any id followed through every
//! stage that names it.
//!
//! The page is made the same way every time: the cases in order of their
//! group and their name, every picture embedded as it is rendered, and
//! nothing that names the machine, the time or a path. The same cases give
//! the same bytes. It loads nothing: its fonts, its pictures, its styles and
//! its script are all in the file, and Mermaid too, when the build was given
//! it (`DIAGRAM_REPORT_MERMAID`, which the flake and its shell set): without
//! it, each case's Mermaid is shown as text.
//!
//! ```no_run
//! let cases = diagram_report::cases(std::path::Path::new("crates/pipeline/cases")).unwrap();
//! let chosen = diagram_report::select(&cases, &["diff/a-crate-is-added".to_string()]).unwrap();
//! let page = diagram_report::report(&chosen);
//! assert!(page.contains("a-crate-is-added"));
//! ```

mod page;

use std::fmt;
use std::path::{Path, PathBuf};

use diagram_pipeline::probe::{self, Stage};
use diagram_pipeline::{Error as PipelineError, MotionFormat, Renderer, StillFormat};

/// Why a page could not be made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error(pub String);

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

/// What a case is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// Two versions of one diagram, in `diff/<name>/`.
    Diff,
    /// A diagram that must read and draw, in `<type>/`.
    Valid,
    /// A file that must be refused, in `invalid/`.
    Invalid,
}

impl Kind {
    pub fn word(self) -> &'static str {
        match self {
            Kind::Diff => "diff",
            Kind::Valid => "valid",
            Kind::Invalid => "invalid",
        }
    }
}

/// One case: a file, or the two versions of a pair.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Case {
    /// The directory it is in: `diff`, `invalid`, or a diagram type.
    pub group: String,
    pub name: String,
    pub kind: Kind,
    /// Its file, or a pair's `before` and `after`, each with its text.
    pub files: Vec<(String, String)>,
    /// Why a file of it could not be read, if one could not: it is shown
    /// in the case's place, and the rest of the page is made.
    pub problem: Option<String>,
}

impl Case {
    /// `<group>/<name>`: how a selector, and the page, name it.
    pub fn key(&self) -> String {
        format!("{}/{}", self.group, self.name)
    }
}

fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))
}

/// A case of the files at `paths`, each read, or the first that could
/// not be, kept as its problem.
fn case(group: &str, name: String, kind: Kind, paths: Vec<(String, PathBuf)>) -> Case {
    let mut files = Vec::new();
    let mut problem = None;
    for (label, path) in paths {
        match read(&path) {
            Ok(text) => files.push((label, text)),
            Err(error) => {
                problem.get_or_insert(error);
                files.push((label, String::new()));
            }
        }
    }
    Case {
        group: group.to_string(),
        name,
        kind,
        files,
        problem,
    }
}

fn entries(dir: &Path) -> Result<Vec<PathBuf>, Error> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|error| Error(format!("{}: {error}", dir.display())))?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        // A pile's own files are not cases.
        .filter(|path| path.file_name().is_none_or(|name| name != ".pile"))
        .collect();
    paths.sort();
    Ok(paths)
}

fn stem(path: &Path) -> String {
    path.file_stem().unwrap_or_default().to_string_lossy().to_string()
}

/// Every case in `dir`, the cases' directory: each pair of `diff/`, each
/// file of `invalid/`, and each file of every other directory, a diagram
/// type. Pairs come first, then the types in order of their name, then the
/// files to refuse; each group in order of its cases' names. Anything there
/// that is no case, but a pile's own `.pile/`, is refused, as the cases'
/// manifest refuses it. A file that cannot be read is kept as its case's
/// problem, and shown in the case's place.
pub fn cases(dir: &Path) -> Result<Vec<Case>, Error> {
    let stray = |path: &Path, why: &str| Err(Error(format!("{}: {why}", path.display())));
    let mut all = Vec::new();
    for group_dir in entries(dir)? {
        if !group_dir.is_dir() {
            return stray(&group_dir, "the cases' directory holds only groups of cases");
        }
        let group = group_dir.file_name().unwrap_or_default().to_string_lossy().to_string();
        for path in entries(&group_dir)? {
            let name = |path: &Path| path.file_name().unwrap_or_default().to_string_lossy().to_string();
            if group == "diff" {
                if !path.is_dir() {
                    return stray(&path, "`diff/` holds only pairs, a directory each");
                }
                all.push(case(
                    &group,
                    name(&path),
                    Kind::Diff,
                    vec![
                        ("before".to_string(), path.join("before.diagram")),
                        ("after".to_string(), path.join("after.diagram")),
                    ],
                ));
            } else {
                if path.extension().is_none_or(|extension| extension != "diagram") {
                    return stray(&path, "a group holds only `.diagram` files");
                }
                let kind = if group == "invalid" { Kind::Invalid } else { Kind::Valid };
                all.push(case(&group, stem(&path), kind, vec![(name(&path), path.clone())]));
            }
        }
    }
    all.sort_by(|a, b| (a.kind, &a.group, &a.name).cmp(&(b.kind, &b.group, &b.name)));
    Ok(all)
}

/// The cases `selectors` name, in the order [`cases`] gives: a selector is
/// a group, `sequence` or `diff`, or one case, `diff/a-crate-is-added`. No
/// selector chooses every case. A selector that names no case is refused.
pub fn select(cases: &[Case], selectors: &[String]) -> Result<Vec<Case>, Error> {
    if selectors.is_empty() {
        return Ok(cases.to_vec());
    }
    for selector in selectors {
        if !cases
            .iter()
            .any(|case| case.group == *selector || case.key() == *selector)
        {
            return Err(Error(format!(
                "{selector}: no case is named so: name a group, such as `diff`, or a case, such as `diff/a-crate-is-added`"
            )));
        }
    }
    Ok(cases
        .iter()
        .filter(|case| {
            selectors
                .iter()
                .any(|selector| case.group == *selector || case.key() == *selector)
        })
        .cloned()
        .collect())
}

/// What the page shows of one case, as the pipeline makes it.
pub(crate) struct Shown {
    pub case: Case,
    /// The still picture: the diagram, or a pair's still diff.
    pub still: Result<Vec<u8>, String>,
    /// A pair's diff, animated.
    pub animation: Option<Result<Vec<u8>, String>>,
    /// The case written as Mermaid: a pair as its second version with what
    /// changed marked. None for a file to refuse.
    pub mermaid: Option<Result<String, String>>,
    pub stages: Result<Vec<Stage>, String>,
    /// A file to refuse: the finding its first line expects, and the
    /// findings the reader gave.
    pub refused: Option<Refused>,
}

impl Shown {
    /// Whether the page should flag the case: something of it could not be
    /// made, or a file to refuse is not refused as it expects.
    pub fn broken(&self) -> bool {
        match &self.refused {
            Some(refused) => !refused.held,
            None => {
                self.still.is_err()
                    || self.stages.is_err()
                    || self.animation.as_ref().is_some_and(|animation| animation.is_err())
                    || self.mermaid.as_ref().is_some_and(|mermaid| mermaid.is_err())
            }
        }
    }
}

pub(crate) struct Refused {
    pub expected: String,
    pub found: Vec<String>,
    pub held: bool,
}

/// How fast a pair's animation is drawn: as the end-to-end tests draw it.
const FPS: u32 = 10;

fn text(error: PipelineError) -> String {
    error.to_string()
}

fn show(renderer: &Renderer, case: &Case) -> Shown {
    if let Some(problem) = &case.problem {
        return Shown {
            case: case.clone(),
            still: Err(problem.clone()),
            animation: (case.kind == Kind::Diff).then(|| Err(problem.clone())),
            mermaid: (case.kind != Kind::Invalid).then(|| Err(problem.clone())),
            stages: Err(problem.clone()),
            refused: None,
        };
    }
    match case.kind {
        Kind::Diff => {
            let (before, after) = (&case.files[0].1, &case.files[1].1);
            Shown {
                case: case.clone(),
                still: diagram_pipeline::diff_still(renderer, before, after, StillFormat::Png, &[]).map_err(text),
                animation: Some(
                    diagram_pipeline::diff_animation(renderer, before, after, MotionFormat::Gif, FPS, &[])
                        .map_err(text),
                ),
                mermaid: Some(
                    diagram_pipeline::diff_mermaid(before, after, &[], Some(&case.key()))
                        .map(|written| written.text)
                        .map_err(text),
                ),
                stages: probe::probe(Some(before), after).map_err(text),
                refused: None,
            }
        }
        Kind::Valid => {
            let source = &case.files[0].1;
            Shown {
                case: case.clone(),
                still: diagram_pipeline::still(renderer, source, StillFormat::Png).map_err(text),
                animation: None,
                mermaid: Some(
                    diagram_pipeline::mermaid(source, &[], Some(&case.key()))
                        .map(|written| written.text)
                        .map_err(text),
                ),
                stages: probe::probe(None, source).map_err(text),
                refused: None,
            }
        }
        Kind::Invalid => {
            let source = &case.files[0].1;
            let expected = source
                .lines()
                .next()
                .and_then(|line| line.strip_prefix("// expect: "))
                .unwrap_or("")
                .trim()
                .to_string();
            let found: Vec<String> = match diagram_pipeline::read(source) {
                Ok(_) => Vec::new(),
                Err(PipelineError::Read(findings)) => findings
                    .0
                    .iter()
                    .map(|finding| {
                        format!(
                            "{} at {}:{}: {}",
                            finding.code, finding.line, finding.column, finding.message
                        )
                    })
                    .collect(),
                Err(error) => vec![error.to_string()],
            };
            let held = !expected.is_empty() && found.iter().any(|line| line.starts_with(&format!("{expected}: ")));
            Shown {
                case: case.clone(),
                still: Err("refused: a file to refuse is not drawn".to_string()),
                animation: None,
                mermaid: None,
                stages: Err("refused: a file to refuse has no stages".to_string()),
                refused: Some(Refused { expected, found, held }),
            }
        }
    }
}

/// The page of `cases`: each drawn, animated when it is a pair, and probed
/// at every stage, as [`diagram_pipeline`] draws and probes it. What the
/// pipeline refuses of a case is shown in its place, so the page is made
/// whatever a case holds.
pub fn report(cases: &[Case]) -> String {
    // At the page's own size, as the end-to-end tests draw.
    let renderer = Renderer::new().with_scale(1.0);
    let shown: Vec<Shown> = cases.iter().map(|case| show(&renderer, case)).collect();
    page::page(&shown)
}

/// The repository this crate was built in.
pub fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The cases' directory of the repository this crate was built in.
pub fn default_cases_dir() -> PathBuf {
    repository().join("crates/pipeline/cases")
}
