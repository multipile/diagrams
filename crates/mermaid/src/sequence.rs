//! A sequence, as a `sequenceDiagram`.

use std::collections::HashMap;

use diagram_change::ElementKind;
use diagram_format::ArrowKind;

use crate::Mark;
use crate::escape;
use crate::facts::Facts;
use crate::order::Element;

/// The band a marked message is drawn in: a message is styled by nothing
/// else.
fn band(mark: Mark) -> &'static str {
    match mark {
        Mark::Added => "rgba(45, 164, 78, 0.18)",
        Mark::Removed => "rgba(207, 34, 46, 0.14)",
        Mark::Changed => "rgba(212, 167, 44, 0.2)",
    }
}

pub(crate) fn write(elements: &[Element], facts: &Facts, out: &mut Vec<String>) {
    let mut ids: HashMap<&str, String> = HashMap::new();
    for element in elements.iter().filter(|e| e.kind() == ElementKind::Actor) {
        let id = format!("n{}", ids.len() + 1);
        let text: Vec<String> = element.named.label.iter().map(|piece| escape::text(piece)).collect();
        out.push(format!(
            "  participant {id} as {}{}",
            element.glyph(),
            text.join("<br>")
        ));
        ids.insert(&element.key, id);
    }
    let top: Vec<&Element> = elements
        .iter()
        .filter(|e| e.kind() != ElementKind::Actor && e.holder.is_none())
        .collect();
    for element in top {
        match element.kind() {
            ElementKind::Fragment => fragment(element, elements, &ids, facts, out),
            _ => message(element, &ids, facts, 1, out),
        }
    }
}

/// A fragment and what it holds: an `alt`'s first case, its `else` and its
/// second case.
fn fragment(
    fragment: &Element,
    elements: &[Element],
    ids: &HashMap<&str, String>,
    facts: &Facts,
    out: &mut Vec<String>,
) {
    let held: Vec<&Element> = elements
        .iter()
        .filter(|e| e.holder.as_deref() == Some(fragment.key.as_str()))
        .collect();
    let word = fragment.named.label.first().map(String::as_str).unwrap_or("opt");
    let guard = fragment
        .named
        .label
        .get(1)
        .map(|guard| escape::text(guard))
        .unwrap_or_default();
    out.push(format!("  {word} {}{guard}", fragment.glyph()));
    let case = |n: usize| {
        held.iter()
            .filter(move |e| e.kind() == ElementKind::Message && e.named.case.unwrap_or(0) == n)
    };
    for element in case(0) {
        message(element, ids, facts, 2, out);
    }
    let otherwise = held.iter().find(|e| e.kind() == ElementKind::Else);
    if otherwise.is_some() || case(1).next().is_some() {
        let (glyph, guard) = otherwise
            .map(|e| {
                (
                    e.glyph(),
                    e.named.label.first().map(|g| escape::text(g)).unwrap_or_default(),
                )
            })
            .unwrap_or_default();
        if word == "alt" {
            out.push(format!("  else {glyph}{guard}"));
        } else {
            // An alt that became an opt or a loop, and lost its else:
            // Mermaid takes an else only in an alt, so the case it had is
            // drawn after it, as one of its own.
            out.push("  end".to_string());
            out.push(format!("  opt {glyph}{guard}"));
        }
    }
    for element in case(1) {
        message(element, ids, facts, 2, out);
    }
    out.push("  end".to_string());
}

/// A message, in a band of its mark's colour when it is marked.
fn message(element: &Element, ids: &HashMap<&str, String>, facts: &Facts, depth: usize, out: &mut Vec<String>) {
    let Some((from, to)) = &element.ends else { return };
    let (Some(from), Some(to)) = (ids.get(from.as_str()), ids.get(to.as_str())) else {
        return;
    };
    let arrow = match facts.get(&element.named.id, element.first).arrow {
        Some(ArrowKind::Reply) => "-->>",
        Some(ArrowKind::Notify) => "-)",
        _ => "->>",
    };
    let text: Vec<String> = element.named.label.iter().map(|piece| escape::text(piece)).collect();
    let indent = "  ".repeat(depth);
    let line = format!("{from}{arrow}{to}: {}{}", element.glyph(), text.join(" "));
    match element.mark() {
        Some(mark) => {
            out.push(format!("{indent}rect {}", band(mark)));
            out.push(format!("{indent}  {line}"));
            out.push(format!("{indent}end"));
        }
        None => out.push(format!("{indent}{line}")),
    }
}
