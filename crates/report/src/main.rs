//! `diagram-report`: every case as one page, to look at while developing.

use std::path::PathBuf;
use std::process::ExitCode;

const HELP: &str = "\
diagram-report: every case of the diagrams as one self-contained page

usage: diagram-report [-o <file>] [--cases <dir>] [<selector>...]

  <selector>       a group of cases, such as `diff` or `sequence`, or one
                   case, such as `diff/a-crate-is-added`; none chooses every
                   case
  -o <file>        where to write the page (default: target/report.html of
                   the repository this command was built in)
  --cases <dir>    the cases' directory (default: crates/pipeline/cases of
                   the repository this command was built in; needed when
                   that repository is not where it was)

Each case is drawn; each pair of versions is drawn still and animated; and
what every stage holds of it is written as its probe does, with any id
followed through every stage. The same cases give the same page, byte for
byte, and the page loads nothing.
";

fn main() -> ExitCode {
    let mut out = diagram_report::repository().join("target/report.html");
    let mut dir = diagram_report::default_cases_dir();
    let mut dir_given = false;
    let mut selectors = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                print!("{HELP}");
                return ExitCode::SUCCESS;
            }
            "-o" | "--out" | "--cases" => {
                let Some(value) = args.next() else {
                    eprintln!("diagram-report: {arg} needs a value\n\n{HELP}");
                    return ExitCode::FAILURE;
                };
                if arg == "--cases" {
                    dir = PathBuf::from(value);
                    dir_given = true;
                } else {
                    out = PathBuf::from(value);
                }
            }
            flag if flag.starts_with('-') => {
                eprintln!("diagram-report: {flag} is not an option\n\n{HELP}");
                return ExitCode::FAILURE;
            }
            _ => selectors.push(arg),
        }
    }
    if !dir_given && !dir.is_dir() {
        eprintln!(
            "diagram-report: {}: the repository this command was built in is not there: say where the cases are with --cases",
            dir.display()
        );
        return ExitCode::FAILURE;
    }
    let chosen = match diagram_report::cases(&dir).and_then(|cases| diagram_report::select(&cases, &selectors)) {
        Ok(chosen) => chosen,
        Err(error) => {
            eprintln!("diagram-report: {error}");
            return ExitCode::FAILURE;
        }
    };
    let page = diagram_report::report(&chosen);
    if let Some(parent) = out.parent().filter(|parent| !parent.as_os_str().is_empty())
        && let Err(error) = std::fs::create_dir_all(parent)
    {
        eprintln!("diagram-report: {}: {error}", parent.display());
        return ExitCode::FAILURE;
    }
    if let Err(error) = std::fs::write(&out, page) {
        eprintln!("diagram-report: {}: {error}", out.display());
        return ExitCode::FAILURE;
    }
    println!("{}: {} cases", out.display(), chosen.len());
    ExitCode::SUCCESS
}
