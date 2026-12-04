//! The page is made the same way every time, of the cases chosen, and
//! loads nothing.

use diagram_report::{Kind, cases, default_cases_dir, report, select};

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
    assert!(
        !page.contains("http://") && !page.contains("https://"),
        "the page names an address"
    );
    assert!(!page.contains("src=\"/") && !page.contains("url(/"));
    assert!(page.contains("@font-face{font-family:\"Geist\";src:url(data:font/woff2;base64,"));
}
