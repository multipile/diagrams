//! Every type but a sequence and a state machine, as a `flowchart`.

use std::collections::HashMap;

use diagram_change::ElementKind;
use diagram_format::{Body, Diagram, Flow, LineKind, Look};

use crate::Mark;
use crate::escape;
use crate::facts::Facts;
use crate::order::Element;

/// The style of each mark, on a node and on a line: mid tones, which read
/// on a light page and a dark one.
pub(crate) const NODE_STYLE: [(Mark, &str); 3] = [
    (Mark::Added, "fill:#2da44e33,stroke:#2da44e,stroke-width:2px"),
    (
        Mark::Removed,
        "fill:#cf222e1a,stroke:#cf222e,stroke-width:2px,stroke-dasharray:5 3",
    ),
    (Mark::Changed, "fill:#d4a72c33,stroke:#d4a72c,stroke-width:2px"),
];

const LINE_STYLE: [(Mark, &str); 3] = [
    (Mark::Added, "stroke:#2da44e,stroke-width:2px"),
    (Mark::Removed, "stroke:#cf222e,stroke-width:2px,stroke-dasharray:5 3"),
    (Mark::Changed, "stroke:#d4a72c,stroke-width:2px"),
];

/// Which way the flowchart runs.
pub(crate) fn direction(diagram: &Diagram) -> &'static str {
    let flow = match &diagram.body {
        Body::Architecture(body) => body.flow,
        Body::Dependency(body) => body.flow,
        Body::Tree(body) => body.flow,
        Body::Swimlane(_) | Body::Process(_) => Flow::Right,
        _ => Flow::Down,
    };
    match flow {
        Flow::Down => "TB",
        Flow::Right => "LR",
    }
}

/// Whether an element of `kind` is a line between two others.
fn is_line(kind: ElementKind) -> bool {
    matches!(
        kind,
        ElementKind::Line | ElementKind::Cycle | ElementKind::TreeLine | ElementKind::Handoff
    )
}

/// Whether an element of `kind` is drawn around what it holds.
fn holds(kind: ElementKind) -> bool {
    matches!(
        kind,
        ElementKind::Zone | ElementKind::Lane | ElementKind::Box | ElementKind::Level | ElementKind::Measure
    )
}

/// The label of a node, each piece escaped, on lines of its own. A task
/// says its column last, by the label `columns` gives it.
fn label(element: &Element, columns: &HashMap<String, String>) -> String {
    let mut pieces: Vec<String> = match element.kind() {
        // A process lane's name and its badge.
        ElementKind::Lane if element.named.label.len() == 2 => {
            vec![format!("{} · {}", element.named.label[0], element.named.label[1])]
        }
        ElementKind::Source => vec![format!("source: {}", element.named.label.join(" "))],
        _ => element.named.label.clone(),
    };
    if element.kind() == ElementKind::Task
        && let Some(column) = element.named.within.get(1)
    {
        // A removed task's column is named as the drawn diagram has it,
        // or else as only the first version had it.
        if let Some(label) = columns.get(column).or_else(|| columns.get(&format!("was:{column}"))) {
            pieces.push(format!("in {label}"));
        }
    }
    let mut lines: Vec<String> = pieces.iter().map(|piece| escape::text(piece)).collect();
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines[0] = format!("{}{}", element.glyph(), lines[0]);
    lines.join("<br>")
}

pub(crate) fn write(diagram: &Diagram, elements: &[Element], facts: &Facts, out: &mut Vec<String>) {
    let treemap = matches!(diagram.body, Body::Treemap(_));
    // A treemap's parts are drawn inside its measure; a tree's items are
    // joined by lines, not drawn inside their parents.
    let holder = |element: &Element| -> Option<String> {
        match element.kind() {
            ElementKind::Part if treemap => elements
                .iter()
                .find(|other| other.kind() == ElementKind::Measure)
                .map(|measure| measure.key.clone()),
            ElementKind::Item => None,
            _ => element.holder.clone(),
        }
    };
    let nodes: Vec<&Element> = elements.iter().filter(|element| !is_line(element.kind())).collect();
    let mut ids: HashMap<&str, String> = HashMap::new();
    for (n, element) in nodes.iter().enumerate() {
        ids.insert(&element.key, format!("n{}", n + 1));
    }
    let children: HashMap<Option<String>, Vec<&Element>> =
        nodes.iter().fold(HashMap::new(), |mut children, element| {
            let holder = holder(element).filter(|holder| ids.contains_key(holder.as_str()));
            children.entry(holder).or_default().push(element);
            children
        });
    let columns: HashMap<String, String> = nodes
        .iter()
        .filter(|element| element.kind() == ElementKind::Column)
        .map(|element| (element.key.clone(), element.named.label.join(" ")))
        .collect();
    let mut classes: Vec<(Mark, String)> = Vec::new();
    let mut writer = Nodes {
        children: &children,
        ids: &ids,
        columns: &columns,
        facts,
        classes: &mut classes,
    };
    writer.nest(None, 1, out);

    // The lines, counted as Mermaid counts them, to style each marked one.
    let mut styles: Vec<(Mark, usize)> = Vec::new();
    let mut count = 0;
    // A process's columns, in a row in their order.
    let columns: Vec<&String> = nodes
        .iter()
        .filter(|element| element.kind() == ElementKind::Column)
        .map(|element| &ids[element.key.as_str()])
        .collect();
    for pair in columns.windows(2) {
        out.push(format!("  {} ~~~ {}", pair[0], pair[1]));
        count += 1;
    }
    for element in elements.iter().filter(|element| is_line(element.kind())) {
        let Some((from, to)) = &element.ends else { continue };
        let (Some(from), Some(to)) = (ids.get(from.as_str()), ids.get(to.as_str())) else {
            continue;
        };
        let fact = facts.get(&element.named.id, element.first);
        let arrow = match element.kind() {
            ElementKind::TreeLine => "---",
            ElementKind::Handoff if fact.trigger => "==>",
            ElementKind::Cycle => "-.->",
            _ => match fact.line {
                Some(LineKind::Async | LineKind::Optional) => "-.->",
                _ => "-->",
            },
        };
        let mut text: Vec<String> = element.named.label.iter().map(|piece| escape::text(piece)).collect();
        if element.kind() == ElementKind::Cycle {
            text.push("cycle".to_string());
        }
        let text = format!("{}{}", element.glyph(), text.join(" "));
        let text = text.trim_end();
        if text.is_empty() {
            out.push(format!("  {from} {arrow} {to}"));
        } else {
            out.push(format!("  {from} {arrow}|\"{text}\"| {to}"));
        }
        if let Some(mark) = element.mark() {
            styles.push((mark, count));
        }
        count += 1;
    }
    for (mark, style) in NODE_STYLE {
        let marked: Vec<&str> = classes
            .iter()
            .filter(|(m, _)| *m == mark)
            .map(|(_, id)| id.as_str())
            .collect();
        if !marked.is_empty() {
            out.push(format!("  classDef {} {style}", mark.word()));
            out.push(format!("  class {} {}", marked.join(","), mark.word()));
        }
    }
    for (mark, style) in LINE_STYLE {
        let marked: Vec<String> = styles
            .iter()
            .filter(|(m, _)| *m == mark)
            .map(|(_, n)| n.to_string())
            .collect();
        if !marked.is_empty() {
            out.push(format!("  linkStyle {} {style}", marked.join(",")));
        }
    }
}

/// What the nodes are written with.
struct Nodes<'a> {
    children: &'a HashMap<Option<String>, Vec<&'a Element>>,
    ids: &'a HashMap<&'a str, String>,
    columns: &'a HashMap<String, String>,
    facts: &'a Facts,
    classes: &'a mut Vec<(Mark, String)>,
}

impl Nodes<'_> {
    /// The nodes held by `holder`, each inside what holds it.
    fn nest(&mut self, holder: Option<String>, depth: usize, out: &mut Vec<String>) {
        let indent = "  ".repeat(depth);
        let children = self.children;
        for element in children.get(&holder).into_iter().flatten() {
            let id = self.ids[element.key.as_str()].clone();
            let text = label(element, self.columns);
            if let Some(mark) = element.mark() {
                self.classes.push((mark, id.clone()));
            }
            let key = Some(element.key.clone());
            if holds(element.kind()) && children.contains_key(&key) {
                out.push(format!("{indent}subgraph {id} [\"{text}\"]"));
                self.nest(key, depth + 1, out);
                out.push(format!("{indent}end"));
            } else {
                let look = self.facts.get(&element.named.id, element.first).look;
                out.push(match look {
                    Some(Look::Store) => format!("{indent}{id}[(\"{text}\")]"),
                    _ => format!("{indent}{id}[\"{text}\"]"),
                });
            }
        }
    }
}
