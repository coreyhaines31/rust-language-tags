//! The `langtag` command-line tool: a thin wrapper around the `langtag` library.

mod commands;
mod json;

use std::io::{self, Write};
use std::process::ExitCode;

/// Exit status for success.
const EXIT_OK: u8 = 0;
/// Exit status for a malformed or invalid tag, or a tag with no result.
const EXIT_BAD_TAG: u8 = 1;
/// Exit status for a usage error: unknown command or flag, missing or extra tag.
const EXIT_USAGE: u8 = 2;

const USAGE: &str = "\
langtag - parse and canonicalize BCP 47 language tags

Usage:
  langtag parse TAG [--json]      split TAG into its subtags
  langtag canonical TAG [--json]  canonical form, with IANA registry mappings applied
  langtag info TAG [--json]       canonical form, English names, likely subtags, registry checks
  langtag validate TAG [--json]   exit 0 when TAG is valid under the IANA registry, else 1
  langtag maximize TAG [--json]   add likely subtags (CLDR), such as zh-TW -> zh-Hant-TW
  langtag minimize TAG [--json]   remove likely subtags (CLDR), such as zh-Hant-TW -> zh-TW
  langtag version [--json]        library and data versions
  langtag --help                  this help

Options:
  --json      print one JSON object on stdout (errors too)
  -h, --help  print this help

Exit status: 0 success, 1 malformed or invalid tag (or no result), 2 usage error.
";

/// The commands that take a TAG.
const TAG_COMMANDS: [&str; 6] = [
    "parse",
    "canonical",
    "info",
    "validate",
    "maximize",
    "minimize",
];

/// What the command line asked for.
#[derive(Default)]
struct Request {
    command: String,
    tag: String,
    json: bool,
    help: bool,
    /// A usage error message, or "" when the arguments are fine.
    problem: String,
}

fn parse_args(args: &[String]) -> Request {
    let mut r = Request::default();
    let mut operands: Vec<&String> = Vec::new();
    for a in args {
        if a == "--json" {
            r.json = true;
        } else if a == "--help" || a == "-h" {
            r.help = true;
        } else if a.starts_with("--") {
            if r.problem.is_empty() {
                r.problem = format!("unknown option '{a}'");
            }
        } else {
            operands.push(a);
        }
    }
    let Some(command) = operands.first() else {
        return r;
    };
    r.command = command.to_string();
    let wants_tag = r.command != "version" && r.command != "help";
    if wants_tag && operands.len() == 1 && !r.help && r.problem.is_empty() {
        r.problem = format!("'{}' needs a TAG", r.command);
    }
    if (operands.len() > 2 || (!wants_tag && operands.len() > 1)) && r.problem.is_empty() {
        r.problem = "too many arguments".to_string();
    }
    if let Some(tag) = operands.get(1) {
        r.tag = tag.to_string();
    }
    r
}

/// Runs the CLI on `args` (without the program name), writing results to
/// `out` and text-mode errors to `err`, and returns the exit status. A failed
/// write to `out` gives exit status 1.
fn run(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    dispatch(args, out, err).unwrap_or(EXIT_BAD_TAG)
}

fn dispatch(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> io::Result<u8> {
    let r = parse_args(args);
    if r.help || r.command == "help" || (r.command.is_empty() && r.problem.is_empty()) {
        if r.command.is_empty() && !r.help {
            // No command at all is a usage error, but still show the help.
            let _ = writeln!(err, "{USAGE}");
            return Ok(EXIT_USAGE);
        }
        out.write_all(USAGE.as_bytes())?;
        return Ok(EXIT_OK);
    }
    let cmd = commands::Output { out, err, r: &r };
    if !r.problem.is_empty() {
        return cmd.usage_error(&r.problem);
    }
    if r.command == "version" {
        return cmd.version();
    }
    if !TAG_COMMANDS.contains(&r.command.as_str()) {
        return cmd.usage_error(&format!("unknown command '{}'", r.command));
    }
    let tag = match langtag::parse(&r.tag) {
        Ok(t) => t,
        Err(e) => return cmd.bad_tag(&e),
    };
    match r.command.as_str() {
        "parse" => cmd.parse(&tag),
        "canonical" => cmd.canonical(&tag),
        "info" => cmd.info(&tag),
        "validate" => cmd.validate(&tag),
        _ => cmd.likely(&tag),
    }
}

fn main() -> ExitCode {
    // Arguments that are not valid UTF-8 are read with U+FFFD in place of the
    // bad bytes, so they are reported as bad characters instead of panicking.
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let code = run(&args, &mut io::stdout().lock(), &mut io::stderr().lock());
    ExitCode::from(code)
}
