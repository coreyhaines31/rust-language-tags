//! Everything the library knows about one tag.

use crate::canonical::{canonicalize, Canonical};
use crate::iana;
use crate::likely::{maximize, minimize};
use crate::names::{display_name, language_name, region_name, script_name, variant_name};
use crate::tag::{parse, BadTag, Kind, Tag};
use crate::valid::{check, is_valid, Issue};

/// Everything the library knows about a tag, as [`describe`] reports it.
/// Names and likely subtags are for the canonical form; issues and validity
/// are for the tag as given, so deprecated input such as `iw` is reported.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Info {
    /// The tag as parsed (canonical case, no mappings).
    pub tag: Tag,
    pub canonical: Canonical,
    /// Such as "Serbian (Latin, Serbia)".
    pub display_name: String,
    pub language_name: Option<&'static str>,
    pub script_name: Option<&'static str>,
    pub region_name: Option<&'static str>,
    /// One name per variant, in order; the code when the name is unknown.
    pub variant_names: Vec<String>,
    /// The language's Suppress-Script from the IANA registry, or "".
    pub suppress_script: &'static str,
    pub maximized: Option<Tag>,
    pub minimized: Option<Tag>,
    pub issues: Vec<Issue>,
    pub valid: bool,
}

/// Describes a parsed tag: canonical form, English names, likely subtags and
/// registry issues.
pub fn describe(t: &Tag) -> Info {
    let canonical = canonicalize(t);
    let c = &canonical.tag;
    let has_language = c.kind == Kind::LangTag;
    let name_if = |present: bool, name: fn(&str) -> Option<&'static str>, code: &str| {
        if present {
            name(code)
        } else {
            None
        }
    };
    Info {
        tag: t.clone(),
        display_name: display_name(c),
        language_name: name_if(has_language, language_name, &c.language),
        script_name: name_if(!c.script.is_empty(), script_name, &c.script),
        region_name: name_if(!c.region.is_empty(), region_name, &c.region),
        variant_names: c
            .variants
            .iter()
            .map(|v| variant_name(v).unwrap_or(v).to_string())
            .collect(),
        suppress_script: if has_language {
            iana::find_language(&c.language).map_or("", |r| r.suppress_script)
        } else {
            ""
        },
        maximized: maximize(c),
        minimized: minimize(c),
        issues: check(t),
        valid: is_valid(t),
        canonical,
    }
}

/// Parses `input` and describes it.
pub fn info(input: &str) -> Result<Info, BadTag> {
    Ok(describe(&parse(input)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::valid::IssueKind;

    #[test]
    fn describes_a_tag() {
        let i = info("sr-Latn-RS").unwrap();
        assert_eq!(i.display_name, "Serbian (Latin, Serbia)");
        assert_eq!(i.language_name, Some("Serbian"));
        assert_eq!(i.script_name, Some("Latin"));
        assert_eq!(i.region_name, Some("Serbia"));
        assert_eq!(i.canonical.tag.to_string(), "sr-Latn-RS");
        assert_eq!(
            i.maximized.map(|m| m.to_string()).as_deref(),
            Some("sr-Latn-RS")
        );
        assert_eq!(
            i.minimized.map(|m| m.to_string()).as_deref(),
            Some("sr-Latn")
        );
        assert!(i.valid);
        assert!(i.issues.is_empty());
    }

    #[test]
    fn describes_the_canonical_form_of_a_deprecated_tag() {
        let i = info("iw-IL").unwrap();
        assert_eq!(i.tag.language, "iw");
        assert_eq!(i.canonical.tag.to_string(), "he-IL");
        assert_eq!(i.language_name, Some("Hebrew"));
        assert_eq!(i.suppress_script, "Hebr");
        assert_eq!(
            i.issues,
            [Issue {
                kind: IssueKind::Deprecated,
                subtag: "iw".to_string()
            }]
        );
        assert!(i.valid);
    }

    #[test]
    fn describes_a_grandfathered_tag_without_a_preferred_value() {
        let i = info("cel-gaulish").unwrap();
        assert_eq!(i.display_name, "Gaulish");
        assert_eq!(i.language_name, None);
        assert_eq!(i.variant_names, ["gaulish"]);
        assert_eq!(i.suppress_script, "");
        assert_eq!(i.maximized, None);
        assert_eq!(i.minimized, None);
    }

    #[test]
    fn info_refuses_malformed_tags() {
        assert!(info("en--US").is_err());
    }
}
