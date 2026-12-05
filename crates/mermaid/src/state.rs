//! A state machine, as a `stateDiagram-v2`.

use std::collections::HashMap;

use diagram_change::ElementKind;
use diagram_format::{Body, Diagram, Flow};

use crate::Mark;
use crate::escape;
use crate::flowchart::NODE_STYLE;
use crate::order::Element;

pub(crate) fn write(diagram: &Diagram, elements: &[Element], out: &mut Vec<String>) {
    if let Body::State(body) = &diagram.body
        && body.flow == Flow::Right
    {
        out.push("  direction LR".to_string());
    }
    let mut ids: HashMap<&str, String> = HashMap::new();
    let mut classes: Vec<(Mark, String)> = Vec::new();
    for element in elements {
        let label = match element.kind() {
            ElementKind::State => element.named.label.iter().map(|p| escape::text(p)).collect::<Vec<_>>(),
            // Every state can take it: drawn as a state of its own.
            ElementKind::Any => vec!["any state".to_string()],
            _ => continue,
        };
        let id = format!("n{}", ids.len() + 1);
        let glyph = if element.kind() == ElementKind::State {
            element.glyph()
        } else {
            String::new()
        };
        out.push(format!("  state \"{glyph}{}\" as {id}", label.join("<br>")));
        if let Some(mark) = element.mark() {
            classes.push((mark, id.clone()));
        }
        ids.insert(&element.key, id);
    }
    for element in elements {
        let Some((from, to)) = &element.ends else { continue };
        let id = |key: &str| ids.get(key).cloned();
        let (from, to, said) = match element.kind() {
            ElementKind::Start => ("[*]".to_string(), id(to), "start".to_string()),
            ElementKind::End => (id(from).unwrap_or_default(), Some("[*]".to_string()), "end".to_string()),
            ElementKind::Transition | ElementKind::Any => (
                id(if element.kind() == ElementKind::Any {
                    &element.key
                } else {
                    from
                })
                .unwrap_or_default(),
                id(to),
                element
                    .named
                    .label
                    .iter()
                    .map(|p| escape::text(p))
                    .collect::<Vec<_>>()
                    .join(" "),
            ),
            _ => continue,
        };
        let Some(to) = to.filter(|_| !from.is_empty()) else {
            continue;
        };
        let starts_or_ends = matches!(element.kind(), ElementKind::Start | ElementKind::End);
        let text = if starts_or_ends && element.mark().is_none() {
            String::new()
        } else {
            format!("{}{said}", element.glyph())
        };
        if text.is_empty() {
            out.push(format!("  {from} --> {to}"));
        } else {
            out.push(format!("  {from} --> {to} : {text}"));
        }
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
}
