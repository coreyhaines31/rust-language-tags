//! The output of each command, as text or as one JSON object.
//!
//! JSON shapes: absent subtags are null; lists are always present.

use std::io::{self, Write};

use langtag::{Change, Issue, Tag};

use crate::json::{self, Object};
use crate::{Request, EXIT_BAD_TAG, EXIT_OK, EXIT_USAGE};

/// Where a command writes, and the request it answers.
pub struct Output<'a> {
    pub out: &'a mut dyn Write,
    pub err: &'a mut dyn Write,
    pub r: &'a Request,
}

fn opt(s: &str) -> Option<&str> {
    (!s.is_empty()).then_some(s)
}

fn json_tag(t: &Tag) -> String {
    let extensions: Vec<String> = t
        .extensions
        .iter()
        .map(|e| {
            Object::new()
                .str("singleton", &e.singleton)
                .strs("subtags", &e.subtags)
                .finish()
        })
        .collect();
    Object::new()
        .str("tag", &t.to_string())
        .str("kind", t.kind.code())
        .opt_str("language", opt(&t.language))
        .strs("extlangs", &t.extlangs)
        .opt_str("script", opt(&t.script))
        .opt_str("region", opt(&t.region))
        .strs("variants", &t.variants)
        .raw("extensions", &json::array(&extensions))
        .strs("private_use", &t.private_use)
        .finish()
}

fn json_changes(changes: &[Change]) -> String {
    let items: Vec<String> = changes
        .iter()
        .map(|c| {
            Object::new()
                .str("kind", c.kind)
                .str("from", &c.from)
                .str("to", &c.to)
                .finish()
        })
        .collect();
    json::array(&items)
}

fn json_issues(issues: &[Issue]) -> String {
    let items: Vec<String> = issues
        .iter()
        .map(|i| {
            Object::new()
                .str("code", i.kind.code())
                .str("subtag", &i.subtag)
                .bool("error", i.kind.is_error())
                .finish()
        })
        .collect();
    json::array(&items)
}

fn level(i: &Issue) -> &'static str {
    if i.kind.is_error() {
        "error"
    } else {
        "advice"
    }
}

/// Appends "label: value" with the values lined up.
fn row(s: &mut String, label: &str, value: &str) {
    s.push_str(&format!("{:<17}{value}\n", format!("{label}:")));
}

impl Output<'_> {
    fn print(&mut self, s: &str) -> io::Result<()> {
        self.out.write_all(s.as_bytes())
    }

    fn print_json(&mut self, o: Object) -> io::Result<()> {
        let mut s = o.finish();
        s.push('\n');
        self.print(&s)
    }

    fn eprintln(&mut self, s: &str) {
        // As with the help text, a failure to write to stderr is not reported.
        let _ = writeln!(self.err, "{s}");
    }

    pub fn usage_error(mut self, message: &str) -> io::Result<u8> {
        if self.r.json {
            self.print_json(
                Object::new()
                    .bool("ok", false)
                    .str("error", "usage")
                    .str("message", message)
                    .raw("input", "null")
                    .raw("subtag", "null")
                    .raw("index", "null"),
            )?;
        } else {
            self.eprintln(&format!(
                "langtag: {message}\nRun 'langtag --help' for usage."
            ));
        }
        Ok(EXIT_USAGE)
    }

    pub fn bad_tag(mut self, e: &langtag::BadTag) -> io::Result<u8> {
        if self.r.json {
            self.print_json(
                Object::new()
                    .bool("ok", false)
                    .str("error", e.problem.code())
                    .str("message", &e.message())
                    .str("input", &self.r.tag)
                    .opt_str("subtag", opt(&e.subtag))
                    .num("index", e.index),
            )?;
        } else {
            self.eprintln(&format!(
                "langtag: '{}' is not a well-formed language tag: {e}",
                self.r.tag
            ));
        }
        Ok(EXIT_BAD_TAG)
    }

    pub fn version(mut self) -> io::Result<u8> {
        if self.r.json {
            self.print_json(
                Object::new()
                    .bool("ok", true)
                    .str("version", langtag::VERSION)
                    .str("iana_file_date", langtag::iana_file_date())
                    .str("cldr_version", langtag::cldr_version()),
            )?;
        } else {
            self.print(&format!(
                "langtag {}\nIANA Language Subtag Registry, File-Date {}\nUnicode CLDR {}\n",
                langtag::VERSION,
                langtag::iana_file_date(),
                langtag::cldr_version()
            ))?;
        }
        Ok(EXIT_OK)
    }

    pub fn parse(mut self, t: &Tag) -> io::Result<u8> {
        if self.r.json {
            self.print_json(
                Object::new()
                    .bool("ok", true)
                    .str("input", &self.r.tag)
                    .raw("parsed", &json_tag(t)),
            )?;
            return Ok(EXIT_OK);
        }
        let mut s = String::new();
        row(&mut s, "tag", &t.to_string());
        row(&mut s, "kind", t.kind.code());
        if !t.language.is_empty() {
            row(&mut s, "language", &t.language);
        }
        if !t.extlangs.is_empty() {
            row(&mut s, "extlangs", &t.extlangs.join(" "));
        }
        if !t.script.is_empty() {
            row(&mut s, "script", &t.script);
        }
        if !t.region.is_empty() {
            row(&mut s, "region", &t.region);
        }
        if !t.variants.is_empty() {
            row(&mut s, "variants", &t.variants.join(" "));
        }
        for e in &t.extensions {
            row(
                &mut s,
                "extension",
                &format!("{}-{}", e.singleton, e.subtags.join("-")),
            );
        }
        if !t.private_use.is_empty() {
            row(
                &mut s,
                "private use",
                &format!("x-{}", t.private_use.join("-")),
            );
        }
        self.print(&s)?;
        Ok(EXIT_OK)
    }

    pub fn canonical(mut self, t: &Tag) -> io::Result<u8> {
        let c = langtag::canonicalize(t);
        if self.r.json {
            self.print_json(
                Object::new()
                    .bool("ok", true)
                    .str("input", &self.r.tag)
                    .str("canonical", &c.tag.to_string())
                    .raw("changes", &json_changes(&c.changes)),
            )?;
        } else {
            self.print(&format!("{}\n", c.tag))?;
        }
        Ok(EXIT_OK)
    }

    pub fn validate(mut self, t: &Tag) -> io::Result<u8> {
        let issues = langtag::check(t);
        let valid = langtag::is_valid(t);
        if self.r.json {
            self.print_json(
                Object::new()
                    .bool("ok", true)
                    .str("input", &self.r.tag)
                    .bool("valid", valid)
                    .raw("issues", &json_issues(&issues)),
            )?;
        } else {
            let mut s = format!("{}: {t}\n", if valid { "valid" } else { "invalid" });
            for i in &issues {
                s.push_str(&format!("  {} {}: {}\n", level(i), i.kind.code(), i.subtag));
            }
            self.print(&s)?;
        }
        Ok(if valid { EXIT_OK } else { EXIT_BAD_TAG })
    }

    /// maximize or minimize.
    pub fn likely(mut self, t: &Tag) -> io::Result<u8> {
        let result = if self.r.command == "maximize" {
            langtag::maximize(t)
        } else {
            langtag::minimize(t)
        }
        .map(|m| m.to_string());
        if self.r.json {
            self.print_json(
                Object::new()
                    .bool("ok", result.is_some())
                    .str("input", &self.r.tag)
                    .opt_str("result", result.as_deref()),
            )?;
        } else if let Some(s) = &result {
            self.print(&format!("{s}\n"))?;
        } else {
            self.eprintln(&format!(
                "langtag: no likely subtags known for '{}'",
                self.r.tag
            ));
        }
        Ok(if result.is_some() {
            EXIT_OK
        } else {
            EXIT_BAD_TAG
        })
    }

    pub fn info(mut self, t: &Tag) -> io::Result<u8> {
        let i = langtag::describe(t);
        let c = &i.canonical.tag;
        let maximized = i.maximized.as_ref().map(Tag::to_string);
        let minimized = i.minimized.as_ref().map(Tag::to_string);
        if self.r.json {
            self.print_json(
                Object::new()
                    .bool("ok", true)
                    .str("input", &self.r.tag)
                    .raw("parsed", &json_tag(&i.tag))
                    .str("canonical", &c.to_string())
                    .raw("changes", &json_changes(&i.canonical.changes))
                    .str("display_name", &i.display_name)
                    .opt_str("language_name", i.language_name)
                    .opt_str("script_name", i.script_name)
                    .opt_str("region_name", i.region_name)
                    .strs("variant_names", &i.variant_names)
                    .opt_str("suppress_script", opt(i.suppress_script))
                    .opt_str("maximized", maximized.as_deref())
                    .opt_str("minimized", minimized.as_deref())
                    .bool("valid", i.valid)
                    .raw("issues", &json_issues(&i.issues)),
            )?;
            return Ok(EXIT_OK);
        }
        let mut s = String::new();
        row(&mut s, "tag", &i.tag.to_string());
        row(&mut s, "canonical", &c.to_string());
        for ch in &i.canonical.changes {
            row(
                &mut s,
                "replaced",
                &format!("{} {} -> {}", ch.kind, ch.from, ch.to),
            );
        }
        row(&mut s, "name", &i.display_name);
        if let Some(n) = i.language_name {
            row(&mut s, "language", &format!("{} ({n})", c.language));
        }
        if let Some(n) = i.script_name {
            row(&mut s, "script", &format!("{} ({n})", c.script));
        }
        if let Some(n) = i.region_name {
            row(&mut s, "region", &format!("{} ({n})", c.region));
        }
        for (v, n) in c.variants.iter().zip(&i.variant_names) {
            row(&mut s, "variant", &format!("{v} ({n})"));
        }
        if !i.suppress_script.is_empty() {
            row(&mut s, "suppress script", i.suppress_script);
        }
        if let Some(m) = &maximized {
            row(&mut s, "maximized", m);
        }
        if let Some(m) = &minimized {
            row(&mut s, "minimized", m);
        }
        row(&mut s, "valid", if i.valid { "yes" } else { "no" });
        for x in &i.issues {
            row(&mut s, level(x), &format!("{} {}", x.kind.code(), x.subtag));
        }
        self.print(&s)?;
        Ok(EXIT_OK)
    }
}
