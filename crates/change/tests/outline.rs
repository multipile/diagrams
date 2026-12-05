//! A writer that lays nothing out: every case, and every pair of versions,
//! written as a plain outline of what the file names. It reads only
//! `diagram-format` and `diagram-change`, so it shows that a writer that
//! places nothing, such as one that writes Mermaid, has all it needs from
//! them: every element, what kind it is, what the file says to show of it,
//! the two elements it joins, how it changed, and what holds it. Each
//! outline is kept in `target/tmp/e2e/outline/`, to look at.
//!
//! An element is written under the element that holds it, and an element
//! of the first version alone, which a comparison reports removed, is
//! written after the drawn elements beside it, under its holder as the
//! first version has it.

use std::path::{Path, PathBuf};

use diagram_change::{Marked, Named, Status, elements};
use diagram_format::Diagram;

fn cases_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../pipeline/cases")
}

fn out_dir() -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join("e2e").join("outline")
}

fn read(source: &str) -> Diagram {
    diagram_format::read(source).unwrap().diagram
}

fn keep(name: &str, outline: &str) {
    let path = out_dir().join(format!("{name}.txt"));
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, outline).unwrap();
}

/// One line of an outline: an element of either version, how it changed,
/// and how deep it is held.
struct Row {
    named: Named,
    status: Status,
    depth: usize,
}

/// Every element of `marked` as a row, in the order it is written: each
/// element under the first element that holds it, the drawn ones in the
/// order the file writes them, then the removed ones.
fn rows(marked: &Marked) -> Vec<Row> {
    let drawn: Vec<(Named, Status)> = elements(marked.diagram())
        .into_iter()
        .map(|named| {
            let status = marked.status(&named.id);
            (named, status)
        })
        .collect();
    let removed: Vec<(Named, Status)> = marked
        .removed()
        .into_iter()
        .map(|named| (named, Status::Removed))
        .collect();
    let all: Vec<&(Named, Status)> = drawn.iter().chain(&removed).collect();
    // A removed holder's id is never a drawn element's: `removed` names
    // each holder the drawn diagram has as it has it.
    let holder = |named: &Named| {
        named
            .within
            .first()
            .and_then(|id| all.iter().position(|(other, _)| other.id == *id))
    };
    fn place(
        at: Option<usize>,
        depth: usize,
        all: &[&(Named, Status)],
        holder: &dyn Fn(&Named) -> Option<usize>,
        rows: &mut Vec<Row>,
    ) {
        for (n, (named, status)) in all.iter().enumerate() {
            if holder(named) == at {
                rows.push(Row {
                    named: named.clone(),
                    status: *status,
                    depth,
                });
                place(Some(n), depth + 1, all, holder, rows);
            }
        }
    }
    let mut rows = Vec::new();
    place(None, 0, &all, &holder, &mut rows);
    rows
}

fn outline(marked: &Marked) -> String {
    let mut text = format!(
        "{} {:?}{}\n",
        marked.diagram().kind().word(),
        marked.diagram().frame.title,
        if marked.is_comparison() { " (compared)" } else { "" }
    );
    for row in rows(marked) {
        let named = &row.named;
        let status = match row.status {
            Status::Same => "same",
            Status::Added => "added",
            Status::Removed => "removed",
            Status::Changed => "changed",
        };
        text.push_str(&format!(
            "{}{} [{status}] {}",
            "  ".repeat(row.depth + 1),
            named.id,
            format!("{:?}", named.kind).to_lowercase()
        ));
        for piece in &named.label {
            text.push_str(&format!(" {piece:?}"));
        }
        if let Some((from, to)) = &named.ends {
            text.push_str(&format!(" {from} → {to}"));
        }
        if let Some(case) = named.case {
            text.push_str(&format!(" (case {case})"));
        }
        if named.within.len() > 1 {
            text.push_str(&format!(" (in {})", named.within[1..].join(", ")));
        }
        text.push('\n');
    }
    text
}

/// How many rows are added, removed and changed.
fn counts(rows: &[Row]) -> (usize, usize, usize) {
    let count = |status: Status| rows.iter().filter(|row| row.status == status).count();
    (count(Status::Added), count(Status::Removed), count(Status::Changed))
}

fn entries(dir: &Path) -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    paths.sort();
    paths
}

fn pair(name: &str) -> Marked {
    let dir = cases_dir().join("diff").join(name);
    let source = |version: &str| std::fs::read_to_string(dir.join(format!("{version}.diagram"))).unwrap();
    Marked::compare(read(&source("before")), read(&source("after"))).unwrap()
}

#[test]
fn every_case_is_written_with_every_element_it_names_once() {
    let mut written = 0;
    for group in entries(&cases_dir()) {
        let name = group.file_name().unwrap().to_string_lossy().to_string();
        if name == "invalid" || name == "diff" || name.starts_with('.') || !group.is_dir() {
            continue;
        }
        for path in entries(&group) {
            if path.extension().is_none_or(|e| e != "diagram") {
                continue;
            }
            let diagram = read(&std::fs::read_to_string(&path).unwrap());
            let marked = Marked::plain(diagram.clone());
            let case = format!("{name}-{}", path.file_stem().unwrap().to_string_lossy());
            keep(&case, &outline(&marked));
            assert!(!marked.is_comparison(), "{case}");
            assert!(marked.removed().is_empty(), "{case}");
            let rows = rows(&marked);
            assert_eq!(counts(&rows), (0, 0, 0), "{case}: a plain diagram marks nothing");
            let named = elements(&diagram);
            assert_eq!(rows.len(), named.len(), "{case}: every element once");
            for element in &named {
                assert_eq!(
                    rows.iter().filter(|row| row.named == *element).count(),
                    1,
                    "{case}: {}",
                    element.id
                );
                // Each end and each holder is an element the file names.
                let ids = element.ends.iter().flat_map(|(a, b)| [a, b]).chain(&element.within);
                for id in ids {
                    assert!(
                        named.iter().any(|other| other.id == *id),
                        "{case}: {} names {id}",
                        element.id
                    );
                }
            }
            written += 1;
        }
    }
    assert!(written >= 40, "{written} cases written");
}

#[test]
fn every_pair_is_written_with_what_its_header_says_changed() {
    let mut written = 0;
    for dir in entries(&cases_dir().join("diff")) {
        if !dir.is_dir() {
            continue;
        }
        let name = dir.file_name().unwrap().to_string_lossy().to_string();
        let marked = pair(&name);
        keep(&format!("diff-{name}"), &outline(&marked));
        assert!(marked.is_comparison(), "{name}");
        let rows = rows(&marked);
        // The header counts each element the file names once, as the
        // document does: an element only the layout makes is no part of it.
        let after = std::fs::read_to_string(dir.join("after.diagram")).unwrap();
        let header = after.lines().next().unwrap().strip_prefix("// diff: ").unwrap();
        let (added, removed, changed) = counts(&rows);
        assert_eq!(
            format!("added={added} removed={removed} changed={changed}"),
            header,
            "{name}\n{}",
            outline(&marked)
        );
        // Every element of either version is written once: one drawn, or
        // removed, with nothing of the first version lost.
        let drawn = elements(marked.diagram());
        let first = elements(marked.before().unwrap());
        let gone = marked.removed();
        for element in &first {
            let kept = marked.drawn(&element.id).is_some();
            let lost = gone.iter().any(|removed| removed.id == element.id);
            assert!(kept != lost, "{name}: {} is drawn or removed, once", element.id);
            if let Some(drawn) = marked.drawn(&element.id) {
                assert_eq!(marked.first(drawn), Some(element.id.as_str()), "{name}");
            }
        }
        assert_eq!(rows.len(), drawn.len() + gone.len(), "{name}");
        // What a writer lists of the change: each subject marked once, by
        // a name it can be read by, counted as the header counts.
        let changes = marked.changes();
        let count = |status: Status| changes.iter().filter(|change| change.status == status).count();
        assert_eq!(
            (count(Status::Added), count(Status::Removed), count(Status::Changed)),
            (added, removed, changed),
            "{name}"
        );
        assert!(changes.iter().all(|change| !change.name.is_empty()), "{name}");
        // The union names every subject of the drawn diagram, and every
        // one the first version alone had that was removed, each once.
        let union = marked.union();
        let mut drawn_ids: Vec<String> = Vec::new();
        let mut first_ids: Vec<String> = Vec::new();
        for (_, origin) in union.elements() {
            if origin.first {
                first_ids.push(origin.id);
            } else {
                drawn_ids.push(origin.id);
            }
        }
        let mut all_drawn: Vec<String> = drawn.iter().map(|named| named.id.clone()).collect();
        all_drawn.sort();
        drawn_ids.sort();
        assert_eq!(drawn_ids, all_drawn, "{name}");
        // A zone removed from a tier the drawn diagram still has, which a
        // zone named by its place is when a tier is inserted before it, has
        // no place to go back to.
        let mut all_gone: Vec<String> = gone
            .iter()
            .filter(|named| named.kind != diagram_change::ElementKind::Zone || first_ids.contains(&named.id))
            .map(|named| named.id.clone())
            .collect();
        all_gone.sort();
        first_ids.sort();
        assert_eq!(first_ids, all_gone, "{name}");
        written += 1;
    }
    assert!(written >= 20, "{written} pairs written");
}

#[test]
fn a_pair_is_written_with_each_element_under_what_holds_it() {
    assert_eq!(
        outline(&pair("a-tier-is-inserted-before-a-zone")),
        r#"architecture "A web app and its API" (compared)
  zone:2 [added] zone "cloud"
    box:api [same] box "api"
    box:db [same] box "database"
  box:web [same] box "web app"
  box:gate [added] box "gateway"
  line:web->gate [added] line "calls" box:web → box:gate
  line:gate->api [added] line "forwards" box:gate → box:api
  line:api->db [same] line "reads" box:api → box:db
  zone:1 [removed] zone "cloud"
  line:web->api [removed] line "calls" box:web → box:api
"#
    );
    assert_eq!(
        outline(&pair("an-alt-guard-changes")),
        r#"sequence "A read answered from the cache or storage" (compared)
  actor:client [same] actor "client"
  actor:server [same] actor "server"
  actor:storage [same] actor "storage"
  message:client->server:read [same] message "read" actor:client → actor:server
  fragment:0 [same] fragment "alt" "cached"
    fragment:0:else [changed] else "missed"
    message:server->server:read cache [same] message "read cache" actor:server → actor:server (case 0)
    message:server->storage:get [same] message "get" actor:server → actor:storage (case 1) (in fragment:0:else)
    message:storage->server:rows [same] message "rows" actor:storage → actor:server (case 1) (in fragment:0:else)
  message:server->client:page [same] message "page" actor:server → actor:client
"#
    );
}

#[test]
fn a_removed_message_is_written_under_its_fragment_and_a_repeat_with_the_one_it_is() {
    let sequence = |messages: &str| {
        read(&format!(
            "diagram sequence version=1 {{
  title \"t\"
  desc \"d\"
  actor a
  actor b
{messages}
}}"
        ))
    };
    // The first ask is removed: the one in the loop, `#2` before, is the
    // drawn `message:a->b:ask`, and the notify the loop held is removed
    // under it.
    let before = sequence(
        "  call a b \"ask\"
  loop \"again\" {
    call a b \"ask\"
    reply b a \"ok\"
    notify b a \"done\"
  }",
    );
    let after = sequence(
        "  loop \"again\" {
    call a b \"ask\"
    reply b a \"ok\"
  }",
    );
    let marked = Marked::compare(before, after).unwrap();
    assert_eq!(marked.first("message:a->b:ask"), Some("message:a->b:ask#2"));
    assert_eq!(marked.drawn("message:a->b:ask#2"), Some("message:a->b:ask"));
    assert_eq!(marked.drawn("message:a->b:ask"), None);
    assert_eq!(
        outline(&marked),
        r#"sequence "t" (compared)
  actor:a [same] actor "a"
  actor:b [same] actor "b"
  fragment:0 [same] fragment "loop" "again"
    message:a->b:ask [same] message "ask" actor:a → actor:b (case 0)
    message:b->a:ok [same] message "ok" actor:b → actor:a (case 0)
    message:b->a:done [removed] message "done" actor:b → actor:a (case 0)
  message:a->b:ask [removed] message "ask" actor:a → actor:b
"#
    );
}

#[test]
fn a_removed_element_is_written_under_its_holder_and_a_held_one_beside_its_lane() {
    let process = |lanes: &str| {
        read(&format!(
            "diagram process version=1 {{
  title \"t\"
  desc \"d\"
  column plan \"Plan\"
  column build \"Build\"
{lanes}
}}"
        ))
    };
    let before = process(
        "  lane dev \"Developers\" badge=DEV {
    task sketch \"Sketch\" column=plan
    task code \"Code\" column=build tool=\"editor\"
  }
  lane ops \"Operations\" badge=OPS {
    task ship \"Ship\" column=build
  }
  line sketch code
  line code ship trigger=#true",
    );
    let after = process(
        "  lane dev \"Developers\" badge=DEV {
    task code \"Write code\" column=build tool=\"editor\"
  }",
    );
    let marked = Marked::compare(before, after).unwrap();
    assert_eq!(
        outline(&marked),
        r#"process "t" (compared)
  column:plan [same] column "Plan"
  column:build [same] column "Build"
  lane:dev [same] lane "Developers" "DEV"
    task:code [changed] task "Write code" "editor" (in column:build)
    task:sketch [removed] task "Sketch" (in column:plan)
  lane:ops [removed] lane "Operations" "OPS"
    task:ship [removed] task "Ship" (in column:build)
  line:sketch->code [removed] handoff task:sketch → task:code
  line:code->ship [removed] handoff task:code → task:ship
"#
    );
}

#[test]
fn every_element_says_what_it_shows_and_what_it_joins() {
    let diagram = read(
        r#"diagram state version=1 {
  title "t"
  desc "d"
  state open "Open" start=#true
  state done "Done" end=#true
  transition open done on="close" guard="ready" action="notify"
  transition open open on="poke"
  any done on="cancel"
}"#,
    );
    let named = elements(&diagram);
    let find = |id: &str| named.iter().find(|named| named.id == id).unwrap();
    let close = find("transition:open->done:close");
    assert_eq!(close.label, vec!["close [ready] / notify"]);
    assert_eq!(close.ends, Some(("state:open".into(), "state:done".into())));
    let poke = find("transition:open->open:poke");
    assert_eq!(poke.ends, Some(("state:open".into(), "state:open".into())));
    let any = find("any");
    assert_eq!(any.label, vec!["cancel"]);
    assert_eq!(any.ends, Some(("any".into(), "state:done".into())));
    assert_eq!(find("state:open").label, vec!["Open"]);
    // The start and an end are subjects of their own, each joining its
    // state.
    let start = find("start");
    assert_eq!(start.kind, diagram_change::ElementKind::Start);
    assert_eq!(start.ends, Some(("start".into(), "state:open".into())));
    let end = find("end:done");
    assert_eq!(end.kind, diagram_change::ElementKind::End);
    assert_eq!(end.ends, Some(("state:done".into(), "end:done".into())));
    assert!(named.iter().all(|named| named.id != "end:open"));
}
