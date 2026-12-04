//! The page: one HTML file with every case in it, its fonts, styles,
//! pictures and script inline, written the same way for the same cases.

use std::collections::BTreeSet;
use std::fmt::Write;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use diagram_pipeline::document::fonts;
use diagram_pipeline::probe::Stage;

use crate::{Kind, Shown};

const STYLE: &str = include_str!("page.css");
const SCRIPT: &str = include_str!("page.js");

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

fn data_uri(mime: &str, bytes: &[u8]) -> String {
    format!("data:{mime};base64,{}", STANDARD.encode(bytes))
}

/// The ids a case's stages name its elements by: the first field of each
/// line of its subjects and of its scenes, the stages that give them.
fn ids(stages: &[Stage]) -> BTreeSet<String> {
    stages
        .iter()
        .filter(|stage| stage.name == "subjects" || stage.name.starts_with("scene"))
        .flat_map(|stage| stage.text.lines())
        .filter_map(|line| line.split('\t').next())
        .filter(|id| !id.is_empty() && *id != "scene")
        .map(str::to_string)
        .collect()
}

/// The id a field names, if it names one of `ids`: the field itself, or
/// its value after `key=`, with a first version's `@before` taken off. A
/// diagram stage's `state failed` names `state:failed`.
fn named<'i>(field: &str, ids: &'i BTreeSet<String>) -> Option<(usize, &'i String)> {
    let found = |text: &str| ids.get(text.strip_suffix("@before").unwrap_or(text));
    if let Some(id) = found(field) {
        return Some((0, id));
    }
    if let Some((key, value)) = field.split_once('=')
        && !key.contains(' ')
        && let Some(id) = found(value)
    {
        return Some((key.len() + 1, id));
    }
    if let Some((kind, key)) = field.split_once(' ')
        && let Some(id) = ids.get(&format!("{kind}:{key}"))
    {
        return Some((0, id));
    }
    None
}

/// A stage's text as lines, each id in it marked for the trace.
fn stage_lines(text: &str, ids: &BTreeSet<String>) -> String {
    let mut out = String::new();
    for line in text.lines() {
        out.push_str("<span class=\"ln\">");
        for (n, field) in line.split('\t').enumerate() {
            if n > 0 {
                out.push('\t');
            }
            match named(field, ids) {
                Some((at, id)) => {
                    out.push_str(&escape(&field[..at]));
                    let _ = write!(
                        out,
                        "<span class=\"id\" data-id=\"{}\">{}</span>",
                        escape(id),
                        escape(&field[at..])
                    );
                }
                None => out.push_str(&escape(field)),
            }
        }
        out.push_str("</span>");
    }
    out
}

/// What each line of `a` and of `b` is to the other: kept, or only in one.
/// The longest run of lines both keep, in order.
fn line_diff<'t>(a: &[&'t str], b: &[&'t str]) -> (Vec<bool>, Vec<bool>) {
    let (n, m) = (a.len(), b.len());
    let mut lcs = vec![vec![0usize; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            lcs[i][j] = if a[i] == b[j] {
                lcs[i + 1][j + 1] + 1
            } else {
                lcs[i + 1][j].max(lcs[i][j + 1])
            };
        }
    }
    let (mut kept_a, mut kept_b) = (vec![false; n], vec![false; m]);
    let (mut i, mut j) = (0, 0);
    while i < n && j < m {
        if a[i] == b[j] {
            kept_a[i] = true;
            kept_b[j] = true;
            i += 1;
            j += 1;
        } else if lcs[i + 1][j] >= lcs[i][j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    (kept_a, kept_b)
}

fn source(lines: &[&str], kept: Option<&[bool]>, mark: &str) -> String {
    let mut out = String::from("<pre class=\"src\">");
    for (n, line) in lines.iter().enumerate() {
        let class = match kept {
            Some(kept) if !kept[n] => mark,
            _ => "",
        };
        let _ = write!(out, "<span class=\"ln {class}\">{}</span>", escape(line));
    }
    out.push_str("</pre>");
    out
}

fn sources(shown: &Shown) -> String {
    let files = &shown.case.files;
    let mut out = String::from("<div class=\"cols\">");
    if let [(_, before), (_, after)] = files.as_slice() {
        let (a, b): (Vec<&str>, Vec<&str>) = (before.lines().collect(), after.lines().collect());
        let (kept_a, kept_b) = line_diff(&a, &b);
        let _ = write!(
            out,
            "<figure><figcaption>before.diagram</figcaption>{}</figure><figure><figcaption>after.diagram</figcaption>{}</figure>",
            source(&a, Some(&kept_a), "gone"),
            source(&b, Some(&kept_b), "new")
        );
    } else {
        for (name, text) in files {
            let lines: Vec<&str> = text.lines().collect();
            let _ = write!(
                out,
                "<figure><figcaption>{}</figcaption>{}</figure>",
                escape(name),
                source(&lines, None, "")
            );
        }
    }
    out.push_str("</div>");
    out
}

fn picture(caption: &str, mime: &str, bytes: &Result<Vec<u8>, String>, alt: &str) -> String {
    match bytes {
        Ok(bytes) => format!(
            "<figure><figcaption>{}</figcaption><div class=\"img\"><img src=\"{}\" alt=\"{}\"></div></figure>",
            escape(caption),
            data_uri(mime, bytes),
            escape(alt)
        ),
        Err(error) => format!(
            "<figure><figcaption>{}</figcaption><pre class=\"error\">{}</pre></figure>",
            escape(caption),
            escape(error)
        ),
    }
}

fn section(shown: &Shown) -> String {
    let case = &shown.case;
    let key = case.key();
    let mut out = String::new();
    let _ = write!(
        out,
        "<section class=\"case\" id=\"{key}\" hidden><header class=\"head\"><h2>{name}</h2><span class=\"tag\">{group} · {kind}</span></header>",
        key = escape(&key),
        name = escape(&case.name),
        group = escape(&case.group),
        kind = case.kind.word()
    );
    if let Some(refused) = &shown.refused {
        let _ = write!(
            out,
            "<div class=\"card\"><h3>Refused</h3><p class=\"{held}\">{verdict}</p><dl><dt>Expected</dt><dd><code>{expected}</code></dd><dt>Found</dt><dd>{found}</dd></dl></div>",
            held = if refused.held { "held" } else { "broken" },
            verdict = if refused.held {
                "The reader refuses the file with the finding its first line expects."
            } else {
                "The reader does not refuse the file with the finding its first line expects."
            },
            expected = escape(&refused.expected),
            found = if refused.found.is_empty() {
                "<em>nothing: the file reads</em>".to_string()
            } else {
                refused
                    .found
                    .iter()
                    .map(|finding| format!("<code>{}</code>", escape(finding)))
                    .collect::<Vec<_>>()
                    .join("<br>")
            }
        );
    } else {
        out.push_str("<div class=\"card\"><div class=\"cols\">");
        let still = if case.kind == Kind::Diff {
            "Still diff"
        } else {
            "Picture"
        };
        out.push_str(&picture(still, "image/png", &shown.still, &format!("{key}, still")));
        if let Some(animation) = &shown.animation {
            out.push_str(&picture(
                "Animated diff",
                "image/gif",
                animation,
                &format!("{key}, animated"),
            ));
        }
        out.push_str("</div></div>");
    }
    let _ = write!(
        out,
        "<details class=\"card\"{open}><summary>Source</summary>{}</details>",
        sources(shown),
        open = if case.kind == Kind::Valid { "" } else { " open" }
    );
    match &shown.stages {
        Ok(stages) => {
            let ids = ids(stages);
            out.push_str("<div class=\"card\"><div class=\"tabs\" role=\"tablist\">");
            for (n, stage) in stages.iter().enumerate() {
                let _ = write!(
                    out,
                    "<button type=\"button\" role=\"tab\" data-tab=\"{name}\" aria-selected=\"{selected}\">{name}</button>",
                    name = escape(&stage.name),
                    selected = n == 0
                );
            }
            out.push_str("</div>");
            for (n, stage) in stages.iter().enumerate() {
                let _ = write!(
                    out,
                    "<pre class=\"stage\" data-stage=\"{name}\"{hidden}>{lines}</pre>",
                    name = escape(&stage.name),
                    hidden = if n == 0 { "" } else { " hidden" },
                    lines = stage_lines(&stage.text, &ids)
                );
            }
            out.push_str(
                "<div class=\"trace\" hidden><h3>Trace <code class=\"traced\"></code></h3><div class=\"found\"></div></div></div>",
            );
        }
        Err(error) if shown.refused.is_none() => {
            let _ = write!(
                out,
                "<div class=\"card\"><pre class=\"error\">{}</pre></div>",
                escape(error)
            );
        }
        Err(_) => {}
    }
    out.push_str("</section>");
    out
}

fn nav(shown: &[Shown]) -> String {
    let mut out = String::new();
    let mut group: Option<&str> = None;
    for item in shown {
        let case = &item.case;
        if group != Some(case.group.as_str()) {
            if group.is_some() {
                out.push_str("</ul>");
            }
            let _ = write!(out, "<h2>{}</h2><ul>", escape(&case.group));
            group = Some(&case.group);
        }
        let flag = match &item.refused {
            Some(refused) if !refused.held => " broken",
            _ if item.still.is_err() && item.refused.is_none() => " broken",
            _ => "",
        };
        let _ = write!(
            out,
            "<li><a href=\"#{key}\" data-case=\"{key}\" class=\"{flag}\">{name}</a></li>",
            key = escape(&case.key()),
            flag = flag.trim(),
            name = escape(&case.name)
        );
    }
    if group.is_some() {
        out.push_str("</ul>");
    }
    out
}

fn fonts_css() -> String {
    fonts::FONTS
        .iter()
        .map(|font| {
            format!(
                "@font-face{{font-family:\"{}\";src:url({}) format(\"woff2\");font-weight:100 900;font-display:block}}\n",
                font.family,
                data_uri("font/woff2", font.woff2)
            )
        })
        .collect()
}

/// The whole page of the cases shown, in the order given.
pub(crate) fn page(shown: &[Shown]) -> String {
    let count = |kind: Kind| shown.iter().filter(|item| item.case.kind == kind).count();
    let broken = shown
        .iter()
        .filter(|item| match &item.refused {
            Some(refused) => !refused.held,
            None => item.still.is_err() || item.stages.is_err(),
        })
        .count();
    let mut out = String::new();
    out.push_str("<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n");
    out.push_str("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1, viewport-fit=cover\">\n");
    out.push_str("<title>Diagram Report</title>\n<style>\n");
    out.push_str(&fonts_css());
    out.push_str(STYLE);
    out.push_str("</style>\n</head>\n<body>\n<div class=\"shell\">\n<nav class=\"side\" aria-label=\"Cases\">");
    let _ = write!(
        out,
        "<h1>Diagram report</h1><p class=\"sub\">{pairs} pairs · {valid} cases · {invalid} files to refuse{broken}</p>",
        pairs = count(Kind::Diff),
        valid = count(Kind::Valid),
        invalid = count(Kind::Invalid),
        broken = if broken > 0 {
            format!(" · <span class=\"broken\">{broken} broken</span>")
        } else {
            String::new()
        }
    );
    out.push_str("<label class=\"pick\"><span>Case</span><select id=\"pick\">");
    for item in shown {
        let _ = write!(
            out,
            "<option value=\"{key}\">{key}</option>",
            key = escape(&item.case.key())
        );
    }
    out.push_str("</select></label>");
    out.push_str(&nav(shown));
    out.push_str("</nav>\n<main>\n");
    for item in shown {
        out.push_str(&section(item));
        out.push('\n');
    }
    out.push_str("<p class=\"empty\" hidden>No case is chosen.</p>\n</main>\n</div>\n<script>\n");
    out.push_str(SCRIPT);
    out.push_str("</script>\n</body>\n</html>\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lines_both_versions_keep_are_found_in_order() {
        let (a, b) = line_diff(&["x", "a", "b", "c"], &["a", "c", "d"]);
        assert_eq!(a, vec![false, true, false, true]);
        assert_eq!(b, vec![true, true, false]);
    }

    #[test]
    fn a_field_names_an_id_whole_by_its_value_or_by_its_kind_and_key() {
        let ids: BTreeSet<String> = ["state:failed", "message:a->b:read rows"]
            .into_iter()
            .map(str::to_string)
            .collect();
        assert_eq!(named("state:failed", &ids).map(|(at, _)| at), Some(0));
        assert_eq!(named("state:failed@before", &ids).map(|(at, _)| at), Some(0));
        assert_eq!(named("to=state:failed", &ids).map(|(at, _)| at), Some(3));
        assert_eq!(
            named("state failed", &ids).map(|(_, id)| id.as_str()),
            Some("state:failed")
        );
        assert_eq!(
            named("subject=message:a->b:read rows", &ids).map(|(_, id)| id.as_str()),
            Some("message:a->b:read rows")
        );
        assert_eq!(named("label=\"Failed\"", &ids), None);
    }
}
