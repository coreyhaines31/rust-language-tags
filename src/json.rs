//! A small JSON object writer for the CLI's one-line output. Keys are written
//! in the order they are added.

use std::fmt::Write;

/// A JSON object under construction.
pub struct Object(String);

impl Object {
    pub fn new() -> Object {
        Object(String::from("{"))
    }

    fn key(&mut self, k: &str) -> &mut String {
        if self.0.len() > 1 {
            self.0.push(',');
        }
        push_str(&mut self.0, k);
        self.0.push(':');
        &mut self.0
    }

    /// Adds a value that is already JSON.
    pub fn raw(mut self, k: &str, json: &str) -> Object {
        self.key(k).push_str(json);
        self
    }

    pub fn str(mut self, k: &str, v: &str) -> Object {
        push_str(self.key(k), v);
        self
    }

    /// A string, or null for `None`.
    pub fn opt_str(self, k: &str, v: Option<&str>) -> Object {
        match v {
            Some(s) => self.str(k, s),
            None => self.raw(k, "null"),
        }
    }

    pub fn bool(self, k: &str, v: bool) -> Object {
        self.raw(k, if v { "true" } else { "false" })
    }

    pub fn num(self, k: &str, v: usize) -> Object {
        self.raw(k, &v.to_string())
    }

    /// An array of strings.
    pub fn strs<S: AsRef<str>>(self, k: &str, v: &[S]) -> Object {
        let items: Vec<String> = v.iter().map(|s| string(s.as_ref())).collect();
        self.raw(k, &array(&items))
    }

    pub fn finish(mut self) -> String {
        self.0.push('}');
        self.0
    }
}

/// A JSON array of values that are already JSON.
pub fn array(items: &[String]) -> String {
    format!("[{}]", items.join(","))
}

/// A JSON string.
pub fn string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    push_str(&mut out, s);
    out
}

/// Appends `s` as a JSON string: quotes, backslashes and control characters
/// are escaped; everything else, including non-ASCII, is written as is.
fn push_str(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if c < ' ' => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}
