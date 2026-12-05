//! The one way text from a file enters the Mermaid.

/// Whether `c` is drawn as nothing, or moves text: a control character, a
/// zero-width or a direction mark. None of it is written.
fn invisible(c: char) -> bool {
    c.is_control()
        || matches!(c,
            '\u{00AD}' | '\u{061C}' | '\u{180E}'
            | '\u{200B}'..='\u{200F}'
            | '\u{2028}'..='\u{202E}'
            | '\u{2060}'..='\u{206F}'
            | '\u{FEFF}'
            | '\u{FFF9}'..='\u{FFFB}')
}

/// `text` as a label: inside a quoted label of a flowchart or a state, or
/// as the text of a message, a participant, a guard or a transition, where
/// it runs to the end of the line. Every character that could end a label,
/// start an entity, a comment, a tag or a statement is written as
/// Mermaid's entity code (`#35;`), which Mermaid draws as the character. A
/// line break is a space, and what is drawn as nothing is left out.
pub(crate) fn text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\n' | '\r' | '\t' => out.push(' '),
            '"' | '#' | ';' | '<' | '>' | '`' | '%' | '&' | '|' | '{' | '}' | '[' | ']' | '\\' => {
                out.push_str(&format!("#{};", c as u32))
            }
            c if invisible(c) => {}
            c => out.push(c),
        }
    }
    out
}

/// `text` as the rest of a `%%` comment: on one line, with nothing drawn
/// as nothing, and no `%%` in it, so that no directive can be read in it,
/// and no backtick, so that it cannot close a Markdown fence around the
/// Mermaid.
pub(crate) fn comment(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\n' | '\r' | '\t' => out.push(' '),
            c if invisible(c) => {}
            c => out.push(c),
        }
    }
    while out.contains("%%") {
        out = out.replace("%%", "% %");
    }
    out.replace('{', "(").replace('}', ")").replace('`', "'")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_character_that_could_end_a_label_is_an_entity() {
        assert_eq!(text(r#"a "b""#), "a #34;b#34;");
        assert_eq!(text("#1; 50%"), "#35;1#59; 50#37;");
        assert_eq!(text("<img src=x>"), "#60;img src=x#62;");
        assert_eq!(text("```"), "#96;#96;#96;");
        assert_eq!(text("a|b & {c} [d] \\"), "a#124;b #38; #123;c#125; #91;d#93; #92;");
        assert_eq!(text("--> end click"), "--#62; end click");
    }

    #[test]
    fn a_break_is_a_space_and_what_is_drawn_as_nothing_is_left_out() {
        assert_eq!(text("a\nb\r\tc"), "a b  c");
        assert_eq!(text("a\u{200B}b\u{202E}c\u{FEFF}d\u{0007}"), "abcd");
    }

    #[test]
    fn a_comment_holds_no_directive() {
        assert_eq!(comment("x %%{init: {}}%% y\nz"), "x % %(init: ())% % y z");
        assert_eq!(comment("%%%"), "% % %");
        assert_eq!(comment("a ``` fence"), "a ''' fence");
    }
}
