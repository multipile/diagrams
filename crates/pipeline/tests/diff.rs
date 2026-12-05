//! Two versions of a diagram, drawn as one: still, the second with what was
//! added, removed and changed marked; animated, the first becoming the
//! second. Each case in `cases/diff/<name>/` holds `before.diagram` and
//! `after.diagram`, and the second says in its first line what changed:
//! `// diff: added=<n> removed=<n> changed=<n>`.

mod common;

use common::*;
use diagram_pipeline::{Error, MotionFormat, Report, StillFormat, Subject};

struct DiffCase {
    name: String,
    before: String,
    after: String,
}

fn diff_cases() -> Vec<DiffCase> {
    let dir = cases_dir().join("diff");
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().to_string())
        .collect();
    names.sort();
    names
        .into_iter()
        .map(|name| DiffCase {
            before: std::fs::read_to_string(dir.join(&name).join("before.diagram")).unwrap(),
            after: std::fs::read_to_string(dir.join(&name).join("after.diagram")).unwrap(),
            name,
        })
        .collect()
}

fn counted(html: &str, what: &str) -> usize {
    let key = format!("data-{what}=\"");
    let start = html.find(&key).unwrap() + key.len();
    html[start..start + html[start..].find('"').unwrap()].parse().unwrap()
}

fn keep(name: &str, extension: &str, bytes: &[u8]) {
    let path = out_dir().join("diff").join(format!("{name}.{extension}"));
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

#[test]
fn a_diff_counts_what_was_added_removed_and_changed() {
    let cases = diff_cases();
    assert!(cases.len() >= 5);
    for case in cases {
        let first = case.after.lines().next().unwrap();
        let expected = first
            .strip_prefix("// diff: ")
            .expect("the first line says what changed");
        let html = diagram_pipeline::diff_page(&case.before, &case.after, false, &[]).unwrap();
        keep(&case.name, "html", html.as_bytes());
        let found = format!(
            "added={} removed={} changed={}",
            counted(&html, "added"),
            counted(&html, "removed"),
            counted(&html, "changed")
        );
        assert_eq!(found, expected, "{}", case.name);
    }
}

#[test]
fn an_unchanged_diagram_marks_nothing() {
    for kind in TYPES {
        let case = &cases(kind)[0];
        let html = diagram_pipeline::diff_page(&case.source, &case.source, false, &[]).unwrap();
        for what in ["added", "removed", "changed"] {
            assert_eq!(counted(&html, what), 0, "{}: {what}", case.name);
        }
        assert!(
            !html.contains("class=\"ledger"),
            "{}: a ledger with nothing in it",
            case.name
        );
    }
}

#[test]
fn a_still_diff_marks_each_change_and_lists_it_under_the_diagram() {
    let renderer = renderer();
    let case = diff_cases().into_iter().find(|c| c.name == "a-crate-is-added").unwrap();
    let html = diagram_pipeline::diff_page(&case.before, &case.after, false, &[]).unwrap();
    assert!(html.contains("data-id=\"badge:added\""));
    assert!(html.contains("data-id=\"badge:changed\""));
    assert!(
        html.contains("ADDED: diagrams · pile → diagrams · diagrams → storage"),
        "{html}"
    );
    assert!(html.contains("REMOVED: guide · pile → guide"));
    assert!(html.contains("CHANGED: storage"));
    let png = diagram_pipeline::diff_still(&renderer, &case.before, &case.after, StillFormat::Png, &[]).unwrap();
    keep(&case.name, "png", &png);
    let picture = Picture::png(&png);
    let green = picture
        .pixels()
        .filter(|p| p[1] > 100 && p[1] as i32 - p[0] as i32 > 40 && p[1] as i32 - p[2] as i32 > 20)
        .count();
    assert!(green > 50, "the added crate is marked green: {green} pixels");
}

#[test]
fn an_element_that_only_moved_is_not_marked() {
    let case = diff_cases().into_iter().find(|c| c.name == "a-box-moves-tier").unwrap();
    let html = diagram_pipeline::diff_page(&case.before, &case.after, false, &[]).unwrap();
    // The comment moved to the last tier: it is drawn there, and not marked.
    let comment = html.split("data-id=\"box:comment\"").nth(1).unwrap();
    let comment = &comment[..comment.find("</div>\n").unwrap()];
    assert!(!comment.contains("badge:"), "the moved box is marked: {comment}");
    assert!(html.contains("CHANGED: the action → sticky comment: summary"));
}

#[test]
fn a_diff_animation_starts_on_the_first_version_and_ends_on_the_second() {
    let renderer = renderer();
    for case in diff_cases() {
        let gif =
            diagram_pipeline::diff_animation(&renderer, &case.before, &case.after, MotionFormat::Gif, 10, &[]).unwrap();
        keep(&case.name, "gif", &gif);
        let frames = gif_frames(&gif);
        assert!(frames.len() > 20, "{}: {} frames", case.name, frames.len());
        let first = Picture::png(
            &diagram_pipeline::diff_at(&renderer, &case.before, &case.after, StillFormat::Png, 0, &[]).unwrap(),
        );
        let before = Picture::png(&diagram_pipeline::still(&renderer, &case.before, StillFormat::Png).unwrap());
        // The first moment is the first version, on the larger of the two
        // pictures: each of its pixels is the first version's.
        let differing = (0..before.height.min(first.height))
            .flat_map(|y| (0..before.width.min(first.width)).map(move |x| (x, y)))
            .filter(|&(x, y)| {
                let (a, b) = (first.at(x, y), before.at(x, y));
                (0..3).any(|i| (a[i] as i32 - b[i] as i32).abs() > 40)
            })
            .count();
        let share = differing as f32 / (before.width * before.height) as f32;
        assert!(
            share < 0.01,
            "{}: the first moment differs from the first version in {:.1}% of it",
            case.name,
            share * 100.0
        );
        let last = Picture::png(
            &diagram_pipeline::diff_at(&renderer, &case.before, &case.after, StillFormat::Png, 99_999, &[]).unwrap(),
        );
        // A pair whose two versions are drawn the same, and marked with
        // nothing, shows nothing happening. A pair that marks nothing may
        // still move: a step drawn in another lane is no change.
        let after = Picture::png(&diagram_pipeline::still(&renderer, &case.after, StillFormat::Png).unwrap());
        let unmarked = case.after.starts_with("// diff: added=0 removed=0 changed=0\n");
        if unmarked && before.rgba == after.rgba {
            assert_eq!(first.rgba, last.rgba, "{}: nothing drawn changed", case.name);
        } else {
            assert_ne!(first.rgba, last.rgba, "{}: the animation changes nothing", case.name);
        }
    }
}

#[test]
fn two_diagrams_of_different_types_are_not_compared() {
    let tree = &cases("tree")[0];
    let state = &cases("state")[0];
    let error = diagram_pipeline::diff_page(&tree.source, &state.source, false, &[]).unwrap_err();
    assert!(matches!(error, Error::Diff(_)));
    assert!(
        error
            .to_string()
            .contains("a tree diagram cannot be compared with a state diagram"),
        "{error}"
    );
}

#[test]
fn every_type_can_be_diffed_against_a_changed_copy_of_itself() {
    let renderer = renderer();
    for kind in TYPES {
        let case = &cases(kind)[0];
        // The same diagram with its title changed: nothing in it changed.
        let after = case.source.replacen("title \"", "title \"Now: ", 1);
        let html = diagram_pipeline::diff_page(&case.source, &after, true, &[]).unwrap();
        assert_eq!(counted(&html, "changed"), 0, "{}", case.name);
        let gif = diagram_pipeline::diff_animation(&renderer, &case.source, &after, MotionFormat::Gif, 5, &[]).unwrap();
        assert!(gif_frames(&gif).len() > 5, "{}", case.name);
    }
}

#[test]
fn a_diagram_marks_the_elements_a_change_touched_by_key() {
    let renderer = renderer();
    let case = cases("dependency")
        .into_iter()
        .find(|c| c.name.ends_with("the-cli-crates"))
        .unwrap();
    let document = diagram_pipeline::changed_document(&case.source, &["storage", "nothing"]).unwrap();
    let html = diagram_html::page(&document, &diagram_pipeline::Options::default());
    assert_eq!(
        counted(&html, "changed"),
        1,
        "only the element the diagram shows is marked"
    );
    assert_eq!(counted(&html, "added") + counted(&html, "removed"), 0);
    assert!(html.contains("CHANGED: storage"), "it is listed under the diagram");
    assert_eq!(document.duration_ms, 0, "it is still");
    let png = renderer.still(&document, StillFormat::Png, None).unwrap();
    keep("the-cli-crates-storage-changed", "png", &png);
    let unmarked = diagram_pipeline::changed_document(&case.source, &[]).unwrap();
    assert!(!diagram_html::page(&unmarked, &diagram_pipeline::Options::default()).contains("data-id=\"badge:"));
    // Marked with nothing, it is still drawn as a comparison, which changed
    // nothing; drawn on its own, it is no comparison at all.
    let changes = unmarked.changes.expect("a comparison");
    assert_eq!((changes.added, changes.removed, changes.changed), (0, 0, 0));
    let plain = diagram_pipeline::document(&case.source, diagram_pipeline::Animation::None).unwrap();
    assert!(plain.changes.is_none());
    // Only a key names a box, never what it shows.
    let by_sub = diagram_pipeline::changed_document(&case.source, &["crates/storage"]).unwrap();
    assert_eq!(by_sub.changes.unwrap().changed, 0);
}

#[test]
fn a_diagram_marks_a_line_by_the_keys_of_its_two_ends() {
    let renderer = renderer();
    let case = cases("dependency")
        .into_iter()
        .find(|c| c.name.ends_with("its-elements-carry-metadata"))
        .unwrap();
    let document =
        diagram_pipeline::changed_document(&case.source, &["command->reader", "reader->command", "model->command"])
            .unwrap();
    assert_eq!(
        document.changes.unwrap().changed,
        2,
        "the line and the cycle, and no line the other way"
    );
    let marked: Vec<&str> = document
        .nodes
        .iter()
        .filter(|node| {
            node.children()
                .iter()
                .any(|child| child.id.as_deref() == Some("badge:changed"))
        })
        .filter_map(|node| node.id.as_deref())
        .filter(|id| !id.starts_with("ledger:"))
        .collect();
    assert_eq!(marked, vec!["line:command->reader", "cycle:model->command"]);
    let html = diagram_html::page(&document, &diagram_pipeline::Options::default());
    assert!(
        html.contains("CHANGED: command → reader · model → command"),
        "they are listed under the diagram"
    );
    let png = renderer.still(&document, StillFormat::Png, None).unwrap();
    keep("a-line-and-a-cycle-changed", "png", &png);
}

#[test]
fn the_command_marks_the_keys_and_the_lines_it_is_given() {
    let case = cases("swimlane")
        .into_iter()
        .find(|c| c.name.ends_with("its-elements-carry-metadata"))
        .unwrap();
    let out = out_dir().join("diff").join("a-refund-marked-by-the-command.html");
    std::fs::create_dir_all(out.parent().unwrap()).unwrap();
    let status = std::process::Command::new(env!("CARGO_BIN_EXE_diagram"))
        .arg("render")
        .arg(&case.path)
        .arg("-o")
        .arg(&out)
        .args(["--changed", "pay, open->approve"])
        .status()
        .unwrap();
    assert!(status.success());
    let html = std::fs::read_to_string(&out).unwrap();
    assert_eq!(counted(&html, "changed"), 2);
    assert!(
        html.contains("CHANGED: Pay · Open the refund → Approve"),
        "{}",
        case.name
    );
}

#[test]
fn a_nested_level_is_marked_by_its_place_from_the_outside() {
    let case = cases("nested")
        .into_iter()
        .find(|c| c.name.ends_with("which-pile-a-path-is-in"))
        .unwrap();
    let document = diagram_pipeline::changed_document(&case.source, &["level-3"]).unwrap();
    let html = diagram_html::page(&document, &diagram_pipeline::Options::default());
    assert_eq!(counted(&html, "changed"), 1);
    assert!(html.contains("CHANGED: @html"));
}

#[test]
fn metadata_that_changes_alone_is_not_a_change() {
    let case = cases("swimlane")
        .into_iter()
        .find(|c| c.name.ends_with("its-elements-carry-metadata"))
        .unwrap();
    let diagram = |source: &str| diagram_pipeline::read(source).unwrap().diagram;
    let compared = |before: &str, after: &str| {
        assert_ne!(before, after);
        let report = diagram_document::compare(&diagram(before), &diagram(after)).unwrap();
        assert!(report.is_empty(), "{report:?}");
        let document = diagram_document::diff_document(&diagram(before), &diagram(after), &report, false).unwrap();
        let html = diagram_html::page(&document, &diagram_pipeline::Options::default());
        assert!(!html.contains("data-id=\"badge:"), "an element is marked");
        assert!(!html.contains("class=\"ledger"), "a ledger with nothing in it");
        let changes = document.changes.unwrap();
        (changes.added, changes.removed, changes.changed)
    };
    let step = case.source.replace("sla:hours=4\n", "sla:hours=8\n");
    assert_eq!(compared(&case.source, &step), (0, 0, 0), "a step's");
    let line = case.source.replace("sla:queue=\"refunds\"", "sla:queue=\"returns\"");
    assert_eq!(compared(&case.source, &line), (0, 0, 0), "a line's");
    let gained = case
        .source
        .replace("label=\"approved\"", "label=\"approved\" sla:queue=\"payouts\"");
    assert_eq!(compared(&case.source, &gained), (0, 0, 0), "a line that gains some");
    assert_eq!(compared(&gained, &case.source), (0, 0, 0), "a line that loses some");
    let nested = cases("nested")
        .into_iter()
        .find(|c| c.name.ends_with("its-elements-carry-metadata"))
        .unwrap();
    let level = nested.source.replace("policy:rank=3", "policy:rank=4");
    assert_eq!(compared(&nested.source, &level), (0, 0, 0), "a level's");
}

#[test]
fn two_versions_that_differ_only_in_metadata_compare_as_unchanged() {
    let dir = cases_dir().join("diff").join("only-the-metadata-changes");
    let before = std::fs::read_to_string(dir.join("before.diagram")).unwrap();
    let after = std::fs::read_to_string(dir.join("after.diagram")).unwrap();
    let html = diagram_pipeline::diff_page(&before, &after, false, &[]).unwrap();
    for what in ["added", "removed", "changed"] {
        assert_eq!(counted(&html, what), 0, "{what}");
    }
    assert!(!html.contains("data-id=\"badge:"), "an element is marked");
    assert!(!html.contains("class=\"ledger"), "a ledger with nothing in it");
    // The second version's metadata is still passed on.
    assert!(html.contains("data-docs-page=\"storage.md\""), "{html}");
}

#[test]
fn a_diff_marks_what_its_caller_adds_to_the_report() {
    let renderer = renderer();
    let dir = cases_dir().join("diff").join("only-the-metadata-changes");
    let before = std::fs::read_to_string(dir.join("before.diagram")).unwrap();
    let after = std::fs::read_to_string(dir.join("after.diagram")).unwrap();
    let diagram = |source: &str| diagram_pipeline::read(source).unwrap().diagram;
    let mut report = diagram_document::compare(&diagram(&before), &diagram(&after)).unwrap();
    assert!(report.is_empty(), "{report:?}");
    report.change(Subject::element("storage"));
    report.change(Subject::line("cli", "piles"));
    let document = diagram_document::diff_document(&diagram(&before), &diagram(&after), &report, false).unwrap();
    let changes = document.changes.unwrap();
    assert_eq!((changes.added, changes.removed, changes.changed), (0, 0, 2));
    let marked: Vec<&str> = document
        .nodes
        .iter()
        .filter(|node| {
            node.children()
                .iter()
                .any(|child| child.id.as_deref() == Some("badge:changed"))
        })
        .filter_map(|node| node.id.as_deref())
        .filter(|id| !id.starts_with("ledger:"))
        .collect();
    assert_eq!(marked, vec!["line:cli->piles", "box:storage"]);
    let html = diagram_html::page(&document, &diagram_pipeline::Options::default());
    assert!(html.contains("CHANGED: storage · cli → piles"), "{html}");
    let png = renderer.still(&document, StillFormat::Png, None).unwrap();
    keep("only-the-metadata-changes-storage-marked", "png", &png);

    // Beside what the files say differently, and never what one version lacks.
    let case = diff_cases().into_iter().find(|c| c.name == "a-crate-is-added").unwrap();
    let plain = diagram_pipeline::compared_document(&case.before, &case.after, false, &[]).unwrap();
    let plain = plain.changes.unwrap();
    let marked =
        diagram_pipeline::compared_document(&case.before, &case.after, false, &["pile", "diagrams", "guide"]).unwrap();
    let marked = marked.changes.unwrap();
    assert_eq!(
        (marked.added, marked.removed, marked.changed),
        (plain.added, plain.removed, plain.changed + 1),
        "the kept box is marked, the added and the removed stay as they are"
    );

    // Animated, an element reported as changed is marked at the end.
    let animated = diagram_pipeline::compared_document(&before, &after, true, &["storage"]).unwrap();
    assert!(animated.duration_ms > 0);
    assert_eq!(animated.changes.unwrap().changed, 1);
}

#[test]
fn the_diff_command_marks_the_keys_and_the_lines_it_is_given() {
    let dir = cases_dir().join("diff").join("only-the-metadata-changes");
    let out = out_dir()
        .join("diff")
        .join("only-the-metadata-changes-marked-by-the-command.html");
    std::fs::create_dir_all(out.parent().unwrap()).unwrap();
    let run = |changed: &[&str]| {
        let status = std::process::Command::new(env!("CARGO_BIN_EXE_diagram"))
            .arg("diff")
            .arg(dir.join("before.diagram"))
            .arg(dir.join("after.diagram"))
            .arg("-o")
            .arg(&out)
            .args(changed)
            .status()
            .unwrap();
        assert!(status.success());
        std::fs::read_to_string(&out).unwrap()
    };
    assert_eq!(counted(&run(&[]), "changed"), 0);
    let html = run(&["--changed", "storage, cli->piles"]);
    assert_eq!(counted(&html, "changed"), 2);
    assert!(html.contains("CHANGED: storage · cli → piles"), "{html}");
}

#[test]
fn a_comparison_reports_each_difference_by_key_or_by_id() {
    let case = diff_cases().into_iter().find(|c| c.name == "a-crate-is-added").unwrap();
    let report = diagram_pipeline::compare(&case.before, &case.after).unwrap();
    assert_eq!(
        report,
        Report {
            added: vec![
                Subject::element("diagrams"),
                Subject::line("pile", "diagrams"),
                Subject::line("diagrams", "storage"),
            ],
            removed: vec![Subject::element("guide"), Subject::line("pile", "guide")],
            changed: vec![Subject::element("storage")],
        }
    );
    // What a file names by no key is reported by the id its layout gives.
    let sequence =
        "diagram sequence version=1 {\n  title \"t\"\n  desc \"d\"\n  actor a\n  actor b\n  call a b \"ask\"\n}";
    let report = diagram_pipeline::compare(sequence, &sequence.replace("\"ask\"", "\"tell\"")).unwrap();
    assert_eq!(report.added, vec![Subject::shape("message:a->b:tell")]);
    assert_eq!(report.removed, vec![Subject::shape("message:a->b:ask")]);
    // Two lines between the same two boxes are told apart by id.
    let twice = |second: &str| {
        format!(
            "diagram architecture version=1 {{\n  title \"t\"\n  desc \"d\"\n  flow down\n  box a\n  box b\n  tier a\n  tier b\n  line a b label=\"read\"\n{second}}}"
        )
    };
    let report = diagram_pipeline::compare(&twice(""), &twice("  line a b label=\"write\"\n")).unwrap();
    assert_eq!(report.added, vec![Subject::shape("line:a->b#2")]);
    assert!(report.removed.is_empty() && report.changed.is_empty(), "{report:?}");
}

#[test]
fn a_diff_draws_what_its_report_says_and_decides_nothing() {
    let case = diff_cases().into_iter().find(|c| c.name == "a-crate-is-added").unwrap();
    let marked = |report: &Report, animated: bool| {
        let document = diagram_pipeline::diff_document(&case.before, &case.after, report, animated).unwrap();
        let changes = document.changes.unwrap();
        let html = diagram_html::page(&document, &diagram_pipeline::Options::default());
        ((changes.added, changes.removed, changes.changed), html)
    };
    // An empty report: the second version, with nothing marked, though the
    // two versions are drawn differently.
    for animated in [false, true] {
        let (counts, html) = marked(&Report::default(), animated);
        assert_eq!(counts, (0, 0, 0));
        assert!(!html.contains("data-id=\"badge:"), "an element is marked");
        assert!(!html.contains("data-id=\"ledger:"), "a ledger with nothing in it");
        assert!(
            html.contains("data-id=\"box:diagrams\""),
            "the second version's box is drawn"
        );
        assert_eq!(
            html.contains("data-id=\"box:guide\""),
            animated,
            "the first version's box is drawn only to fade"
        );
    }
    // What the report lists is marked as listed, whatever the two versions
    // draw: a box both draw the same as changed, the added box not at all.
    let report = Report {
        changed: vec![Subject::element("pile"), Subject::shape("line:pile->piles")],
        removed: vec![Subject::element("guide")],
        ..Report::default()
    };
    for animated in [false, true] {
        let (counts, html) = marked(&report, animated);
        assert_eq!(counts, (0, 1, 2));
        assert!(html.contains("CHANGED: pile · pile → piles"), "{html}");
        assert!(html.contains("REMOVED: guide"), "{html}");
        assert!(!html.contains("data-id=\"badge:added\""));
    }
    // Passed back as it came, the report draws what a comparison shows.
    let report = diagram_pipeline::compare(&case.before, &case.after).unwrap();
    assert_eq!(marked(&report, false).0, (3, 2, 1));
}

#[test]
fn a_still_diff_draws_a_removed_crate_beside_the_one_added() {
    // guide is removed where diagrams is added: the still diff lays the two
    // versions out as one, so guide and the line to it are drawn faded in a
    // place of their own, and listed.
    let case = diff_cases().into_iter().find(|c| c.name == "a-crate-is-added").unwrap();
    let report = diagram_pipeline::compare(&case.before, &case.after).unwrap();
    let document = diagram_pipeline::diff_document(&case.before, &case.after, &report, false).unwrap();
    let ids: Vec<&str> = document.nodes.iter().filter_map(|node| node.id.as_deref()).collect();
    assert!(ids.contains(&"box:guide"), "{ids:?}");
    assert!(ids.contains(&"line:pile->guide"), "{ids:?}");
    assert!(ids.contains(&"box:diagrams"), "{ids:?}");
    let html = diagram_html::page(&document, &diagram_pipeline::Options::default());
    assert!(html.contains("REMOVED: guide · pile → guide"));
}

#[test]
fn a_still_diff_puts_each_lines_badge_clear_of_every_other_line() {
    use diagram_document::document::Place;
    for case in diff_cases() {
        let report = diagram_pipeline::compare(&case.before, &case.after).unwrap();
        let document = diagram_pipeline::diff_document(&case.before, &case.after, &report, false).unwrap();
        // The still diff draws the union of the two versions.
        let marked = diagram_pipeline::change::Marked::compare(
            diagram_pipeline::read(&case.before).unwrap().diagram,
            diagram_pipeline::read(&case.after).unwrap().diagram,
        )
        .unwrap();
        let scene = diagram_document::layout(marked.union().diagram());
        for node in &document.nodes {
            let (Some(id), Place::Absolute(at)) = (node.id.as_deref(), &node.place) else {
                continue;
            };
            if !id.starts_with("line:") {
                continue;
            }
            for badge in node
                .children()
                .iter()
                .filter(|child| child.id.as_deref().is_some_and(|id| id.starts_with("badge:")))
            {
                let Place::Absolute(rect) = badge.place else { continue };
                let rect = rect.translate(at.x, at.y);
                for other in &scene.elements {
                    let diagram_document::scene::Shape::Line(line) = &other.shape else {
                        continue;
                    };
                    if other.id == id {
                        continue;
                    }
                    assert!(
                        line.points.windows(2).all(|s| !rect.crossed_by(s[0], s[1])),
                        "{}: the badge of {id} sits on {}",
                        case.name,
                        other.id
                    );
                }
            }
        }
    }
}

/// The ids of the elements a still diff of the pair `name` marks, each with
/// its mark.
fn marked_ids(name: &str) -> Vec<(String, String)> {
    let case = diff_cases().into_iter().find(|c| c.name == name).unwrap();
    let report = diagram_pipeline::compare(&case.before, &case.after).unwrap();
    let document = diagram_pipeline::diff_document(&case.before, &case.after, &report, false).unwrap();
    let mut marked = Vec::new();
    for node in document.walk() {
        let Some(id) = node.id.as_deref() else { continue };
        if id.starts_with("ledger:") || id.starts_with("badge:") {
            continue;
        }
        for child in node.children() {
            if let Some(mark) = child.id.as_deref().and_then(|id| id.strip_prefix("badge:")) {
                marked.push((id.to_string(), mark.to_string()));
            }
        }
    }
    marked.sort();
    marked
}

#[test]
fn a_change_is_marked_on_what_the_file_says_changed() {
    let expect: &[(&str, &[(&str, &str)])] = &[
        // A box nobody touched gains a line into it, and drawn with how
        // many depend on it; another gains its first line out, and is no
        // longer drawn as a store. Only the lines are marked.
        (
            "a-box-gains-a-line",
            &[("line:format->fonts", "added"), ("line:render->fonts", "added")],
        ),
        // The file now says the box is a store, as it was drawn.
        ("a-store-is-written", &[("box:cache", "changed")]),
        // A label written in other capitals, and a focal line now a link,
        // are drawn the same, but the file says something else.
        (
            "a-label-changes-case",
            &[("line:api->db", "changed"), ("line:web->api", "changed")],
        ),
        // The repeat inserted is the one marked. The bar its call opens
        // draws no subject, and is not.
        (
            "a-repeated-message-is-inserted",
            &[
                ("message:client->server:ask", "added"),
                ("message:server->client:ok", "added"),
            ],
        ),
        // No bar is marked: the bars after the call inserted are numbered
        // on, and the call's own bar draws no subject.
        (
            "a-call-is-inserted",
            &[
                ("message:client->server:sign in", "added"),
                ("message:server->client:token", "added"),
            ],
        ),
        // A lifeline draws no subject, so a renamed actor's is not marked.
        ("an-actor-is-renamed", &[("actor:client", "changed")]),
        // The second case's guard changed: the else case is changed, drawn
        // as the divider and the guard under it, and the fragment is not.
        (
            "an-alt-guard-changes",
            &[("fragment:0:else", "changed"), ("fragment:0:guard", "changed")],
        ),
        // An opt becomes an alt with a second case: the fragment is
        // changed, and the else case, its divider and guard, and its
        // messages are added. The bar its call opens is not marked.
        (
            "an-alt-gains-an-else",
            &[
                ("fragment:0", "changed"),
                ("fragment:0:else", "added"),
                ("fragment:0:guard", "added"),
                ("message:server->storage:get", "added"),
                ("message:storage->server:rows", "added"),
            ],
        ),
        // A diagram has one start: when another state starts, the start,
        // its dot and line, is changed, and neither state is.
        ("the-start-moves", &[("line:start", "changed"), ("start", "changed")]),
        // The note of `any` names the state renamed, and is not marked;
        // nor is the state's end dot, since it still ends.
        ("the-target-of-any-is-renamed", &[("state:cancelled", "changed")]),
        // A state that comes to end is the same, and its end, the ringed
        // dot and the line to it, is added.
        (
            "a-state-becomes-an-end",
            &[("end:failed", "added"), ("line:end:failed", "added")],
        ),
        // A state that no longer ends is the same, and its end is removed.
        (
            "a-state-stops-ending",
            &[("end:failed", "removed"), ("line:end:failed", "removed")],
        ),
        // An alt becomes an opt: its else case goes, with its divider, its
        // guard and its messages. The bar its call opened is not marked.
        (
            "an-alt-loses-its-else",
            &[
                ("fragment:0", "changed"),
                ("fragment:0:else", "removed"),
                ("fragment:0:guard", "removed"),
                ("message:server->storage:get", "removed"),
                ("message:storage->server:rows", "removed"),
            ],
        ),
        // A removed actor is drawn faded, with its lifeline, and its call
        // and the reply that answers it keep their place in time. The bar
        // between them draws no subject, and is not marked.
        (
            "an-actor-is-removed",
            &[
                ("actor:storage", "removed"),
                ("message:server->server:read cache", "added"),
                ("message:server->storage:get rows", "removed"),
                ("message:storage->server:rows", "removed"),
            ],
        ),
        // A state that ends is removed: it is put back among the states,
        // with its end, a subject of its own, and the transition into it.
        (
            "a-state-that-ends-is-removed",
            &[
                ("end:failed", "removed"),
                ("line:end:failed", "removed"),
                ("state:failed", "removed"),
                ("transition:running->failed:crash", "removed"),
            ],
        ),
        // A task replaced in its cell: the two stack there, each with its
        // handoffs.
        (
            "a-task-is-replaced",
            &[
                ("line:check->publish", "removed"),
                ("line:collect->audit", "added"),
                ("line:collect->check", "removed"),
                ("task:audit", "added"),
                ("task:check", "removed"),
            ],
        ),
        // A removed call keeps its place in time, before the notices.
        (
            "a-call-gives-way-to-notices",
            &[
                ("message:a->b:x", "removed"),
                ("message:b->a:ok", "removed"),
                ("message:b->c:m1", "added"),
                ("message:b->c:m2", "added"),
            ],
        ),
        // An alt becomes an opt: its else case goes back as the second
        // case, with its divider, its guard and the message in it.
        (
            "an-alt-is-unwound",
            &[
                ("fragment:0", "changed"),
                ("fragment:0:else", "removed"),
                ("fragment:0:guard", "removed"),
                ("message:a->b:p", "added"),
                ("message:a->b:q", "added"),
                ("message:a->b:w", "added"),
                ("message:a->b:y", "removed"),
            ],
        ),
        // The measure is drawn only as its caption.
        ("a-measure-changes", &[("caption:0", "changed")]),
        // The other parts' shares, short names and the legend are the
        // layout's.
        ("a-part-grows", &[("part:pile", "changed")]),
        // A lane's badge is drawn on its tasks, which are not marked.
        ("a-lane-badge-changes", &[("lane:data", "changed")]),
        // The later columns are numbered on, and not marked.
        ("a-column-is-inserted", &[("column:plan", "added")]),
        // A focal task's lines are drawn in the accent, and not marked.
        ("a-task-becomes-focal", &[("task:publish", "changed")]),
        // Where an element stands is no change.
        ("a-step-changes-lane", &[]),
        ("the-main-path-moves", &[]),
        // A zone is named by the place of its tier: its old id is only
        // listed, since the zone is still there, and its new one added.
        // The line the gateway took the place of is drawn removed.
        (
            "a-tier-is-inserted-before-a-zone",
            &[
                ("box:gate", "added"),
                ("line:gate->api", "added"),
                ("line:web->api", "removed"),
                ("line:web->gate", "added"),
                ("zone:2", "added"),
            ],
        ),
    ];
    for (name, marks) in expect {
        let marks: Vec<(String, String)> = marks
            .iter()
            .map(|(id, mark)| (id.to_string(), mark.to_string()))
            .collect();
        assert_eq!(marked_ids(name), marks, "{name}");
    }
}

#[test]
fn a_removed_repeat_is_drawn_under_its_own_id() {
    // Of two lines between the same boxes, the first is removed: the one
    // left is `line:a->b` in the second version, as the removed one was in
    // the first.
    let lines = |lines: &str| {
        format!(
            "diagram architecture version=1 {{\n  title \"t\"\n  desc \"d\"\n  flow down\n  box a\n  box b\n  tier a\n  tier b\n{lines}}}"
        )
    };
    let before = lines("  line a b label=\"read\"\n  line a b label=\"write\"\n");
    let after = lines("  line a b label=\"write\"\n");
    let report = diagram_pipeline::compare(&before, &after).unwrap();
    assert_eq!(report.removed, vec![Subject::shape("line:a->b")]);
    assert!(report.added.is_empty() && report.changed.is_empty(), "{report:?}");
    for animated in [false, true] {
        let document = diagram_pipeline::diff_document(&before, &after, &report, animated).unwrap();
        assert_eq!(document.changes.unwrap().removed, 1);
        // Every element is a node of its own; a badge is a part of one.
        let ids: Vec<&str> = document.nodes.iter().filter_map(|node| node.id.as_deref()).collect();
        let unique: std::collections::BTreeSet<&str> = ids.iter().copied().collect();
        assert_eq!(unique.len(), ids.len(), "two nodes share an id: {ids:?}");
        if animated {
            assert!(ids.contains(&"line:a->b@before"), "{ids:?}");
        }
    }
}

#[test]
fn what_only_the_layout_makes_moves_with_what_it_is_drawn_for() {
    use diagram_document::diff::Role;
    // A call inserted first numbers every bar after it on: each bar is
    // still its own call's, and slides with it.
    let case = diff_cases()
        .into_iter()
        .find(|c| c.name == "a-call-is-inserted")
        .unwrap();
    let (before, after) = (
        diagram_pipeline::read(&case.before).unwrap().diagram,
        diagram_pipeline::read(&case.after).unwrap().diagram,
    );
    let marked = diagram_pipeline::change::Marked::compare(before.clone(), after.clone()).unwrap();
    let diff = diagram_document::diff::diff(
        &diagram_document::layout(&before),
        &diagram_document::layout(&after),
        &marked,
    );
    let role = |id: &str| {
        diff.elements
            .iter()
            .filter(|item| item.element.id == id && item.role != Role::Old)
            .map(|item| item.role)
            .collect::<Vec<_>>()
    };
    // The bar of the call inserted appears; the others were there.
    assert_eq!(role("activation:server:0"), vec![Role::Added]);
    assert!(
        !matches!(role("activation:server:1")[..], [Role::Added]),
        "{:?}",
        role("activation:server:1")
    );
    assert!(
        !matches!(role("activation:storage:2")[..], [Role::Added]),
        "{:?}",
        role("activation:storage:2")
    );
    assert!(
        !diff.elements.iter().any(|item| item.role == Role::Removed),
        "a bar of a call kept is removed"
    );
}

#[test]
fn a_moved_start_slides_to_the_state_it_now_starts() {
    // A diagram has one start: when another state starts, its dot and its
    // line are the same elements in both versions, moved and marked, and
    // never drawn faded from the first version.
    let case = diff_cases().into_iter().find(|c| c.name == "the-start-moves").unwrap();
    let report = diagram_pipeline::compare(&case.before, &case.after).unwrap();
    for animated in [false, true] {
        let document = diagram_pipeline::diff_document(&case.before, &case.after, &report, animated).unwrap();
        let ids: Vec<&str> = document.nodes.iter().filter_map(|node| node.id.as_deref()).collect();
        for id in ["start", "line:start"] {
            assert_eq!(ids.iter().filter(|other| **other == id).count(), 1, "{id}: {ids:?}");
        }
        assert!(!ids.iter().any(|id| id.ends_with("@before")), "{ids:?}");
    }
}

/// The ids of the nodes a still diff of the pair `name` draws.
fn drawn_ids(name: &str) -> Vec<String> {
    let case = diff_cases().into_iter().find(|c| c.name == name).unwrap();
    let report = diagram_pipeline::compare(&case.before, &case.after).unwrap();
    let document = diagram_pipeline::diff_document(&case.before, &case.after, &report, false).unwrap();
    document.nodes.iter().filter_map(|node| node.id.clone()).collect()
}

#[test]
fn what_draws_no_subject_fades_unmarked_with_what_it_is_drawn_for() {
    // A removed actor's lifeline, and the bar of a removed call, are drawn
    // faded, with no badge, and counted nowhere.
    let drawn = drawn_ids("an-actor-is-removed");
    assert!(drawn.iter().any(|id| id == "lifeline:storage"), "{drawn:?}");
    // The bar goes with its call, drawn faded with it.
    assert!(drawn.iter().any(|id| id.starts_with("activation:storage")), "{drawn:?}");
    let marked = marked_ids("an-actor-is-removed");
    assert!(
        marked
            .iter()
            .all(|(id, _)| !id.starts_with("lifeline:") && !id.starts_with("activation:")),
        "{marked:?}"
    );
    let drawn = drawn_ids("an-alt-loses-its-else");
    assert!(drawn.iter().any(|id| id == "activation:storage:1"), "{drawn:?}");
    // A lifeline whose actor is kept is not drawn twice.
    assert_eq!(drawn.iter().filter(|id| *id == "lifeline:server").count(), 1);
}

#[test]
fn the_ledger_names_each_subject_by_what_the_file_says_of_it() {
    let ledger = |name: &str| {
        let case = diff_cases().into_iter().find(|c| c.name == name).unwrap();
        diagram_pipeline::diff_page(&case.before, &case.after, false, &[]).unwrap()
    };
    assert!(ledger("a-state-becomes-an-end").contains("ADDED: Failed → end"));
    assert!(ledger("the-start-moves").contains("CHANGED: start → Running"));
    assert!(ledger("an-alt-guard-changes").contains("CHANGED: alt [missed]"));
    // What joins two by their names, then its label, as the file writes it.
    assert!(
        ledger("a-state-that-ends-is-removed").contains("REMOVED: Failed · Failed → end · Running → Failed: crash")
    );
    assert!(ledger("a-call-is-inserted").contains("ADDED: client → server: sign in · server → client: token"));
    assert!(ledger("a-measure-changes").contains("CHANGED: measure: lines of Rust"));
    // A column by its label, not by the number its place gives it.
    assert!(ledger("a-column-is-inserted").contains("ADDED: Plan"));
}

#[test]
fn a_still_diff_draws_every_subject_of_both_versions_and_covers_nothing() {
    use diagram_document::diff::Role;
    use diagram_document::scene::Shape;
    for case in diff_cases() {
        let (before, after) = (
            diagram_pipeline::read(&case.before).unwrap().diagram,
            diagram_pipeline::read(&case.after).unwrap().diagram,
        );
        let marked = diagram_pipeline::change::Marked::compare(before, after).unwrap();
        let union = marked.union();
        let diff = diagram_document::diff::still(&diagram_document::layout(union.diagram()), &union, &marked);
        // Every subject the drawn diagram names is drawn, and every one the
        // union put back.
        for (_, origin) in union.elements() {
            assert!(
                diff.subjects
                    .iter()
                    .any(|subject| subject.id == origin.id && subject.first == origin.first),
                "{}: {} is not drawn",
                case.name,
                origin.id
            );
        }
        // Nothing removed is drawn over a box, a dot or a text the second
        // version has: it has a place of its own.
        let solid = |shape: &Shape| matches!(shape, Shape::Box(_) | Shape::Dot(_) | Shape::Text(_));
        for removed in diff
            .elements
            .iter()
            .filter(|item| item.role == Role::Removed && solid(&item.element.shape))
        {
            let a = removed.element.shape.bounds();
            for kept in diff
                .elements
                .iter()
                .filter(|item| item.role != Role::Removed && solid(&item.element.shape))
            {
                let b = kept.element.shape.bounds();
                let overlaps = a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom();
                assert!(
                    !overlaps,
                    "{}: {} is drawn over {}",
                    case.name, removed.element.id, kept.element.id
                );
            }
        }
    }
}

#[test]
fn a_removed_state_is_drawn_in_its_place_with_what_goes_with_it() {
    // Failed is removed, and Cancelled is drawn where it was in the first
    // version: in the union Failed has a place of its own, and the
    // transition into it and its end are drawn faded with it.
    let drawn = drawn_ids("a-state-that-ends-is-removed");
    for id in [
        "state:failed",
        "transition:running->failed:crash",
        "end:failed",
        "line:end:failed",
        "state:cancelled",
    ] {
        assert!(drawn.iter().any(|drawn| drawn == id), "{id}: {drawn:?}");
    }
    let case = diff_cases()
        .into_iter()
        .find(|c| c.name == "a-state-that-ends-is-removed")
        .unwrap();
    let html = diagram_pipeline::diff_page(&case.before, &case.after, false, &[]).unwrap();
    assert!(html.contains("REMOVED: Failed · Failed → end · Running → Failed: crash"));
    assert_eq!(counted(&html, "removed"), 3);
}

#[test]
fn a_removed_call_and_a_removed_else_case_are_drawn_in_time_order() {
    // A removed call keeps its place in time, before the notices that came
    // after it, with its reply and its bar.
    let drawn = drawn_ids("a-call-gives-way-to-notices");
    for id in [
        "message:a->b:x",
        "message:b->a:ok",
        "message:b->c:m1",
        "message:b->c:m2",
    ] {
        assert!(drawn.iter().any(|drawn| drawn == id), "{id}: {drawn:?}");
    }
    assert!(drawn.iter().any(|id| id.starts_with("activation:")), "{drawn:?}");
    // A removed else case goes back as its fragment's second case, with the
    // message it held.
    let drawn = drawn_ids("an-alt-is-unwound");
    for id in ["fragment:0:else", "fragment:0:guard", "message:a->b:y"] {
        assert!(drawn.iter().any(|drawn| drawn == id), "{id}: {drawn:?}");
    }
}

#[test]
fn a_report_that_names_a_kept_element_removed_marks_nothing() {
    // Removed names only what the first version alone has: of a diagram
    // compared with itself, nothing.
    let case = cases("dependency")
        .into_iter()
        .find(|c| c.name.ends_with("the-cli-crates"))
        .unwrap();
    let diagram = diagram_pipeline::read(&case.source).unwrap().diagram;
    let report = diagram_pipeline::Report {
        removed: vec![diagram_pipeline::Subject::element("storage")],
        ..Default::default()
    };
    let document = diagram_document::changed_document(&diagram, &report);
    let changes = document.changes.unwrap();
    assert_eq!((changes.added, changes.removed, changes.changed), (0, 0, 0));
    let html = diagram_html::page(&document, &diagram_pipeline::Options::default());
    assert!(!html.contains("data-id=\"badge:"), "an element is marked");
}
