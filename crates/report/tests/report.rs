//! The page is made the same way every time, of the cases chosen, and
//! loads nothing.

use std::path::{Path, PathBuf};

use diagram_report::{Kind, cases, default_cases_dir, report, select};

/// A cases' directory of its own for one test, under the test's own
/// target directory: `<group>/<file>` for each of `files`.
fn own_cases(test: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("report").join(test);
    let _ = std::fs::remove_dir_all(&dir);
    for (path, text) in files {
        let path = dir.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    dir
}

fn chosen(selectors: &[&str]) -> Vec<diagram_report::Case> {
    let all = cases(&default_cases_dir()).unwrap();
    select(&all, &selectors.iter().map(|s| s.to_string()).collect::<Vec<_>>()).unwrap()
}

#[test]
fn every_case_is_found_pairs_first_then_the_types_then_the_files_to_refuse() {
    let all = cases(&default_cases_dir()).unwrap();
    assert!(all.iter().any(|case| case.kind == Kind::Diff));
    assert!(all.iter().any(|case| case.kind == Kind::Valid));
    assert!(all.iter().any(|case| case.kind == Kind::Invalid));
    let kinds: Vec<Kind> = all.iter().map(|case| case.kind).collect();
    let mut sorted = kinds.clone();
    sorted.sort();
    assert_eq!(kinds, sorted);
    assert!(
        all.iter().all(|case| !case.name.starts_with('.')),
        "a pile's files are no case"
    );
    let pair = all.iter().find(|case| case.key() == "diff/a-crate-is-added").unwrap();
    assert_eq!(pair.files.len(), 2);
}

#[test]
fn a_selector_names_a_group_or_one_case_and_one_that_names_nothing_is_refused() {
    let all = cases(&default_cases_dir()).unwrap();
    let state = select(&all, &["state".to_string()]).unwrap();
    assert!(!state.is_empty() && state.iter().all(|case| case.group == "state"));
    let one = select(&all, &["diff/a-crate-is-added".to_string()]).unwrap();
    assert_eq!(one.len(), 1);
    let error = select(&all, &["nothing/here".to_string()]).unwrap_err();
    assert!(error.0.contains("nothing/here"), "{error}");
}

#[test]
fn the_same_cases_give_the_same_page_byte_for_byte() {
    let selection = chosen(&[
        "diff/a-state-that-ends-is-removed",
        "state/an-issue",
        "invalid/cell-taken",
    ]);
    assert_eq!(selection.len(), 3);
    let first = report(&selection);
    let second = report(&selection);
    assert!(first == second, "two pages of the same cases differ");
    for key in [
        "diff/a-state-that-ends-is-removed",
        "state/an-issue",
        "invalid/cell-taken",
    ] {
        assert!(
            first.contains(&format!("<section class=\"case\" id=\"{key}\"")),
            "{key}"
        );
    }
    // The pair's still and animated diff, the case's picture, every stage.
    assert!(first.contains("data:image/gif;base64,"));
    assert_eq!(first.matches("data:image/png;base64,").count(), 2);
    for stage in [
        "subjects",
        "scene-before",
        "scene-after",
        "diff",
        "document-animated",
        "document-reveal",
    ] {
        assert!(first.contains(&format!("data-stage=\"{stage}\"")), "{stage}");
    }
    // An id is marked for the trace wherever a stage names it.
    assert!(first.contains("data-id=\"state:failed\""));
    // The file to refuse is refused as its first line expects.
    assert!(first.contains("class=\"held\""));
    assert!(!first.contains("class=\"broken\""));
}

#[test]
fn the_page_loads_nothing() {
    let page = report(&chosen(&["tree/a-pile-directory"]));
    for load in ["src=\"http", "href=\"http", "url(http", "src=\"/", "url(/", "src=\"//"] {
        assert!(!page.contains(load), "the page loads {load}");
    }
    assert!(page.contains("@font-face{font-family:\"Geist\";src:url(data:font/woff2;base64,"));
}

#[test]
fn what_a_case_says_is_shown_as_text_and_never_as_markup() {
    let source = "diagram dependency version=1 {\n  title \"<b>bold</b> & \\\"so\\\"\"\n  desc \"A box named in markup.\"\n  box a \"<i>a</i> & 'b'\"\n  box c\n  line a c\n}\n";
    let dir = own_cases("escaping", &[("dependency/markup.diagram", source)]);
    let page = report(&cases(&dir).unwrap());
    assert!(
        !page.contains("<b>bold</b>") && !page.contains("<i>a</i>"),
        "markup leaked into the page"
    );
    assert!(
        page.contains("&lt;b&gt;bold&lt;/b&gt; &amp; \\&quot;so\\&quot;"),
        "the source is shown escaped"
    );
    assert!(
        page.contains("&lt;i&gt;a&lt;/i&gt; &amp; &#39;b&#39;"),
        "the label is shown escaped"
    );
    assert!(page.contains("data:image/png;base64,"), "the case is still drawn");
}

#[test]
fn a_pair_missing_a_version_is_shown_broken_and_the_rest_is_made() {
    let source = std::fs::read_to_string(default_cases_dir().join("state/an-issue.diagram")).unwrap();
    let dir = own_cases(
        "missing",
        &[
            ("diff/half/before.diagram", &source),
            ("state/an-issue.diagram", &source),
        ],
    );
    let all = cases(&dir).unwrap();
    let half = all.iter().find(|case| case.key() == "diff/half").unwrap();
    assert!(
        half.problem
            .as_deref()
            .is_some_and(|problem| problem.contains("after.diagram"))
    );
    let page = report(&all);
    assert!(page.contains("1 broken"), "the header counts it");
    assert!(
        page.contains("data-case=\"diff/half\" class=\"broken\""),
        "the list flags it"
    );
    assert!(page.contains("data:image/png;base64,"), "the other case is still drawn");
}

#[test]
fn anything_in_the_cases_that_is_no_case_is_refused() {
    let dir = own_cases(
        "stray",
        &[("state/notes.md", "no case"), ("state/.pile/config", "kind = gitpile")],
    );
    let error = cases(&dir).unwrap_err();
    assert!(error.0.contains("notes.md"), "{error}");
    let dir = own_cases("pile", &[(".pile/config", "kind = gitpile")]);
    assert!(cases(&dir).unwrap().is_empty(), "a pile's own files are no case");
}

#[test]
fn two_runs_of_the_command_write_the_same_page() {
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join("report");
    std::fs::create_dir_all(&out).unwrap();
    let run = |name: &str| {
        let path = out.join(name);
        let status = std::process::Command::new(env!("CARGO_BIN_EXE_diagram-report"))
            .arg("-o")
            .arg(&path)
            .args(["diff/a-crate-is-added", "invalid/cell-taken"])
            .status()
            .unwrap();
        assert!(status.success());
        std::fs::read(path).unwrap()
    };
    assert!(
        run("first.html") == run("second.html"),
        "two runs wrote different pages"
    );
}

#[test]
fn every_case_but_a_file_to_refuse_shows_its_mermaid_and_the_page_holds_mermaid_when_built_with_it() {
    let page = report(&chosen(&[
        "diff/a-call-is-inserted",
        "state/an-issue",
        "invalid/cell-taken",
    ]));
    assert_eq!(page.matches("<div class=\"card mermaid\">").count(), 2);
    assert!(page.contains("<pre class=\"mermaid-text\">sequenceDiagram\n"));
    assert!(page.contains("<pre class=\"mermaid-text\">stateDiagram-v2\n"));
    // A pair is written with what changed marked.
    assert!(page.contains("n1-&gt;&gt;n2: + sign in"));
    let embedded = page.contains("globalThis[\"mermaid\"]");
    match option_env!("DIAGRAM_REPORT_MERMAID") {
        Some(path) if !path.is_empty() => {
            assert!(embedded, "built with {path}, the page holds Mermaid");
            assert!(page.contains("<div class=\"mermaid-drawn img\"></div>"));
        }
        _ => {
            assert!(!embedded);
            assert!(page.contains("This page was built without Mermaid"));
        }
    }
}
