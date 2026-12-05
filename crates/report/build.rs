//! Embeds Mermaid, which the page draws each case's Mermaid with, from the
//! file `DIAGRAM_REPORT_MERMAID` names: the flake and its shell name the
//! release the repository pins. Without it the page is still made, and
//! shows each case's Mermaid as text.

use std::path::Path;

fn main() {
    println!("cargo:rerun-if-env-changed=DIAGRAM_REPORT_MERMAID");
    let out = Path::new(&std::env::var("OUT_DIR").unwrap()).join("mermaid.js");
    let script = match std::env::var("DIAGRAM_REPORT_MERMAID") {
        Ok(path) if !path.is_empty() => {
            println!("cargo:rerun-if-changed={path}");
            let script = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{path}: {error}"));
            // The page holds it inline: nothing in it may end the script.
            assert!(
                !script.to_ascii_lowercase().contains("</script"),
                "{path}: it holds </script, which would end the page's script"
            );
            script
        }
        _ => String::new(),
    };
    std::fs::write(&out, script).unwrap();
}
