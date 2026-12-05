//! Every case, and every pair of versions, written as Mermaid: each the
//! same as its expected file in `tests/expected/`, which a person reads in
//! review and the flake's `mermaid-parses` check parses with Mermaid. Run
//! with `UPDATE_EXPECTED=1` to write them again.

use std::path::{Path, PathBuf};

use diagram_change::{Marked, Named, Status};
use diagram_format::Diagram;
use diagram_mermaid::{Mark, Options, Written, write};

fn cases_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../pipeline/cases")
}

fn expected_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/expected")
}

fn read(path: &Path) -> Diagram {
    diagram_format::read(&std::fs::read_to_string(path).unwrap())
        .unwrap()
        .diagram
}

fn entries(dir: &Path) -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    paths.sort();
    paths
}

/// Holds `written` to its expected file, or writes the file when asked.
fn expect(name: &str, written: &Written) {
    let path = expected_dir().join(format!("{name}.mmd"));
    if std::env::var_os("UPDATE_EXPECTED").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &written.text).unwrap();
        return;
    }
    let expected = std::fs::read_to_string(&path)
        .unwrap_or_else(|_| panic!("{name}: no {}; run with UPDATE_EXPECTED=1", path.display()));
    assert_eq!(
        written.text, expected,
        "{name}: run with UPDATE_EXPECTED=1 to see the change"
    );
}

/// Nothing a file says becomes a statement: no line is a directive, a
/// click, a link or an accessible title the writer did not write, and no
/// tag or character drawn as nothing reaches the text.
fn safe(name: &str, text: &str) {
    for line in text.lines().map(str::trim) {
        for word in ["click", "href", "accTitle", "accDescr", "%%{", "style ", "callback"] {
            assert!(!line.starts_with(word), "{name}: a line starts {word}\n{text}");
        }
    }
    for word in ["%%{", "<img", "<script", "\u{200B}"] {
        assert!(!text.contains(word), "{name}: holds {word:?}\n{text}");
    }
}

/// The glyph `named`'s first label is written after, when it is marked.
fn shown(text: &str, named: &Named, mark: Mark) -> bool {
    // A fragment's first piece is its kind, which comes before the glyph.
    let skip = usize::from(named.kind == diagram_change::ElementKind::Fragment);
    let Some(first) = named.label.get(skip) else {
        return text.contains(mark.glyph());
    };
    // A label the writer escapes is looked for by what it starts with.
    let plain: String = first.chars().take_while(|c| c.is_alphanumeric() || *c == ' ').collect();
    text.contains(&format!("{} {}", mark.glyph(), plain.trim_end()))
}

#[test]
fn every_case_is_written_with_nothing_marked() {
    let mut written = 0;
    for group in entries(&cases_dir()) {
        let name = group.file_name().unwrap().to_string_lossy().to_string();
        if name == "invalid" || name == "diff" || !group.is_dir() {
            continue;
        }
        for path in entries(&group) {
            if path.extension().is_none_or(|e| e != "diagram") {
                continue;
            }
            let case = format!("{name}/{}", path.file_stem().unwrap().to_string_lossy());
            let source = format!("{case}.diagram");
            let out = write(&Marked::plain(read(&path)), &Options { source: Some(source) });
            assert!(out.marks.is_empty(), "{case}");
            safe(&case, &out.text);
            expect(&case, &out);
            written += 1;
        }
    }
    assert!(written >= 45, "{written} cases written");
}

#[test]
fn every_pair_is_written_with_every_change_marked() {
    let mut written = 0;
    for dir in entries(&cases_dir().join("diff")) {
        if !dir.is_dir() {
            continue;
        }
        let name = dir.file_name().unwrap().to_string_lossy().to_string();
        let marked = Marked::compare(read(&dir.join("before.diagram")), read(&dir.join("after.diagram"))).unwrap();
        let case = format!("diff/{name}");
        let out = write(
            &marked,
            &Options {
                source: Some(format!("{case}/after.diagram")),
            },
        );
        safe(&case, &out.text);
        let drawn = diagram_change::elements(marked.diagram());
        let mut marks = Vec::new();
        for named in &drawn {
            if let Some(mark) = Mark::of(marked.status(&named.id)) {
                assert!(
                    shown(&out.text, named, mark),
                    "{case}: {} is not marked\n{}",
                    named.id,
                    out.text
                );
                marks.push(mark);
            }
        }
        for named in marked.removed() {
            assert!(
                shown(&out.text, &named, Mark::Removed),
                "{case}: {} is not marked removed\n{}",
                named.id,
                out.text
            );
            marks.push(Mark::Removed);
        }
        marks.sort();
        marks.dedup();
        assert_eq!(out.marks, marks, "{case}");
        let changed = marked.report().is_empty();
        assert_eq!(out.marks.is_empty(), changed, "{case}");
        expect(&case, &out);
        written += 1;
    }
    assert!(written >= 25, "{written} pairs written");
}

#[test]
fn a_diagram_shown_for_a_change_elsewhere_marks_what_its_caller_reports() {
    let diagram = read(&cases_dir().join("dependency/the-cli-crates.diagram"));
    let key = diagram_change::elements(&diagram)
        .into_iter()
        .find(|named| named.kind == diagram_change::ElementKind::Box)
        .unwrap();
    let mut report = diagram_change::Report::default();
    report.change(key.subject.clone());
    let marked = Marked::from_report(diagram.clone(), diagram, report).unwrap();
    assert_eq!(marked.status(&key.id), Status::Changed);
    let out = write(&marked, &Options::default());
    assert_eq!(out.marks, vec![Mark::Changed]);
    assert!(out.text.contains(&format!("~ {}", key.label[0])), "{}", out.text);
    assert!(out.text.contains("Drawn from a .diagram file"), "{}", out.text);
}

#[test]
fn the_legend_names_only_the_marks_used() {
    assert_eq!(diagram_mermaid::legend(&[]), "");
    assert_eq!(
        diagram_mermaid::legend(&[Mark::Added, Mark::Changed]),
        "+ added · ~ changed"
    );
}

#[test]
fn words_that_look_like_syntax_are_written_as_entities() {
    let path = cases_dir().join("architecture/words-that-look-like-syntax.diagram");
    let out = write(&Marked::plain(read(&path)), &Options::default());
    for written in [
        "#96;#96;#96; fence",
        "--#62; end#59; click x",
        "#60;script#62;x#60;/script#62;",
        "say #34;hi#34; #35;1#59; 50#37;#37;",
        "ab #123;c#125; #91;d#93; #124;e#124;",
        "subgraph #34;x#34; end",
        "#37;#37;#123;init#125;#37;#37;",
    ] {
        assert!(out.text.contains(written), "{written}\n{}", out.text);
    }
}
