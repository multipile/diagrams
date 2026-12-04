//! Every stage of the pipeline, for every case and every pair of versions,
//! written as text where a person can follow one element from the file to
//! the picture: `target/tmp/e2e/probe/<group>/<name>/<stage>.txt`, with the
//! still picture beside them, and `target/tmp/e2e/probe/index.json`, which
//! lists them all.

mod common;

use std::collections::BTreeSet;
use std::fmt::Write;
use std::path::Path;

use common::*;
use diagram_pipeline::StillFormat;
use diagram_pipeline::probe::{Stage, probe};

/// The ids a stage names in its first field: one element a line.
fn ids(stage: &Stage) -> BTreeSet<&str> {
    stage.text.lines().filter_map(|line| line.split('\t').next()).collect()
}

/// The ids a stage names in a field `<key>=<id>`.
fn named_in(stage: &Stage, key: &str) -> BTreeSet<String> {
    let prefix = format!("{key}=");
    stage
        .text
        .lines()
        .flat_map(|line| line.split('\t').skip(1))
        .filter_map(|field| field.strip_prefix(&prefix).map(String::from))
        .collect()
}

/// Every subject of a change the subjects stage lists is drawn in a scene,
/// whole under its own id or in part, and every element a scene draws as a
/// subject's is one the subjects stage lists.
fn ids_line_up(name: &str, stages: &[Stage]) {
    let stage = |name: &str| stages.iter().find(|stage| stage.name == name);
    let subjects = ids(stage("subjects").unwrap());
    let scenes: Vec<&Stage> = stages.iter().filter(|stage| stage.name.starts_with("scene")).collect();
    let mut drawn: BTreeSet<String> = BTreeSet::new();
    for scene in &scenes {
        for line in scene.text.lines().skip(1) {
            let fields: Vec<&str> = line.split('\t').collect();
            if fields[1] == "draws=whole" {
                drawn.insert(fields[0].to_string());
            }
        }
        drawn.extend(named_in(scene, "of"));
    }
    for subject in &subjects {
        assert!(
            drawn.contains(*subject),
            "{name}: the subject {subject} is drawn in no scene"
        );
    }
    for id in &drawn {
        assert!(
            subjects.contains(id.as_str()),
            "{name}: a scene draws {id}, which is no subject"
        );
    }
    if let Some(diff) = stage("diff") {
        for subject in named_in(diff, "subject") {
            assert!(
                subjects.contains(subject.as_str()),
                "{name}: the diff marks {subject} as a subject, which is none"
            );
        }
    }
}

fn json(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

struct Probed {
    group: String,
    name: String,
    kind: &'static str,
    diagram: String,
    stages: Vec<Stage>,
}

fn keep(dir: &Path, probed: &Probed, picture: &[u8]) {
    std::fs::create_dir_all(dir).unwrap();
    for stage in &probed.stages {
        std::fs::write(dir.join(format!("{}.txt", stage.name)), &stage.text).unwrap();
    }
    std::fs::write(dir.join("still.png"), picture).unwrap();
}

#[test]
fn every_stage_of_every_case_is_written_and_names_the_same_subjects() {
    let renderer = renderer();
    let root = out_dir().join("probe");
    let mut all = Vec::new();
    for case in all_cases() {
        let (group, name) = case.name.split_once('/').unwrap();
        let stages = probe(None, &case.source).unwrap();
        ids_line_up(&case.name, &stages);
        let probed = Probed {
            group: group.to_string(),
            name: name.to_string(),
            kind: "valid",
            diagram: case.diagram().kind().word().to_string(),
            stages,
        };
        let png = diagram_pipeline::still(&renderer, &case.source, StillFormat::Png).unwrap();
        keep(&root.join(group).join(name), &probed, &png);
        all.push(probed);
    }
    let dir = cases_dir().join("diff");
    let mut pairs: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().to_string())
        .collect();
    pairs.sort();
    for name in pairs {
        let before = std::fs::read_to_string(dir.join(&name).join("before.diagram")).unwrap();
        let after = std::fs::read_to_string(dir.join(&name).join("after.diagram")).unwrap();
        let stages = probe(Some(&before), &after).unwrap();
        ids_line_up(&format!("diff/{name}"), &stages);
        let probed = Probed {
            group: "diff".to_string(),
            name: name.clone(),
            kind: "diff",
            diagram: diagram_pipeline::read(&after)
                .unwrap()
                .diagram
                .kind()
                .word()
                .to_string(),
            stages,
        };
        let png = diagram_pipeline::diff_still(&renderer, &before, &after, StillFormat::Png, &[]).unwrap();
        keep(&root.join("diff").join(&name), &probed, &png);
        all.push(probed);
    }
    let mut index = String::from("{\"cases\":[\n");
    for (n, probed) in all.iter().enumerate() {
        let stages: Vec<String> = probed
            .stages
            .iter()
            .map(|stage| format!("{{\"name\":{},\"text\":{}}}", json(&stage.name), json(&stage.text)))
            .collect();
        let _ = write!(
            index,
            "{}{{\"group\":{},\"name\":{},\"kind\":{},\"type\":{},\"still\":{},\"stages\":[{}]}}",
            if n == 0 { "" } else { ",\n" },
            json(&probed.group),
            json(&probed.name),
            json(probed.kind),
            json(&probed.diagram),
            json(&format!("{}/{}/still.png", probed.group, probed.name)),
            stages.join(",")
        );
    }
    index.push_str("\n]}\n");
    std::fs::write(root.join("index.json"), index).unwrap();
}

#[test]
fn a_probe_of_two_versions_says_what_each_stage_made_of_a_change() {
    let diagram = |second: &str| {
        format!(
            "diagram dependency version=1 {{\n  title \"t\"\n  desc \"d\"\n  box a\n  box b{second}\n  line a b\n}}"
        )
    };
    let stages = probe(Some(&diagram("")), &diagram(" \"B\"")).unwrap();
    let names: Vec<&str> = stages.iter().map(|stage| stage.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "diagram-before",
            "diagram-after",
            "subjects",
            "scene-before",
            "scene-after",
            "diff",
            "document",
            "document-animated"
        ]
    );
    let text = |name: &str| stages.iter().find(|stage| stage.name == name).unwrap().text.as_str();
    assert_eq!(
        text("subjects"),
        "box:a\tsame\tkind=Box\tlabel=\"a\"\treport=Element(\"a\")\n\
         box:b\tchanged\tkind=Box\tlabel=\"B\"\treport=Element(\"b\")\n\
         line:a->b\tsame\tkind=Line\tfrom=box:a\tto=box:b\treport=Line { from: \"a\", to: \"b\" }\n"
    );
    let diff: Vec<(&str, &str, &str)> = text("diff")
        .lines()
        .map(|line| {
            let fields: Vec<&str> = line.split('\t').collect();
            (fields[0], fields[2], *fields.last().unwrap())
        })
        .collect();
    assert!(diff.contains(&("box:b", "changed", "still=drawn")), "{diff:?}");
    assert!(diff.contains(&("box:a", "same", "still=drawn")), "{diff:?}");
    assert!(text("document").contains("box:b\t"), "{}", text("document"));
    assert!(text("document").contains("\tbadge=changed"), "{}", text("document"));
    assert!(text("document").ends_with("changes\tadded=0\tremoved=0\tchanged=1\n"));
}
