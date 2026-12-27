//! Validity checks against the bundled IANA registry (RFC 5646 section 2.2.9).

use crate::iana;
use crate::tag::{Kind, Tag};

/// What [`check`] found wrong with one subtag.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IssueKind {
    UnknownLanguage,
    UnknownExtlang,
    /// The extlang is registered for another language, such as `en-yue`.
    ExtlangPrefix,
    UnknownScript,
    UnknownRegion,
    UnknownVariant,
    /// The extension singleton is not registered (only `t` and `u` are).
    UnknownExtension,
    /// Advice only: the subtag or tag is deprecated in the registry.
    Deprecated,
    /// Advice only: the variant is registered for other prefixes, such as `en-1901`.
    VariantPrefix,
}

impl IssueKind {
    /// A stable snake_case code for the issue.
    pub fn code(self) -> &'static str {
        match self {
            IssueKind::UnknownLanguage => "unknown_language",
            IssueKind::UnknownExtlang => "unknown_extlang",
            IssueKind::ExtlangPrefix => "extlang_prefix",
            IssueKind::UnknownScript => "unknown_script",
            IssueKind::UnknownRegion => "unknown_region",
            IssueKind::UnknownVariant => "unknown_variant",
            IssueKind::UnknownExtension => "unknown_extension",
            IssueKind::Deprecated => "deprecated",
            IssueKind::VariantPrefix => "variant_prefix",
        }
    }

    /// True when the issue makes the tag invalid under RFC 5646 section 2.2.9;
    /// false for advice (deprecated subtags and variant prefixes).
    pub fn is_error(self) -> bool {
        !matches!(self, IssueKind::Deprecated | IssueKind::VariantPrefix)
    }
}

/// One subtag [`check`] flagged.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Issue {
    pub kind: IssueKind,
    pub subtag: String,
}

impl Issue {
    fn new(kind: IssueKind, subtag: &str) -> Issue {
        Issue {
            kind,
            subtag: subtag.to_string(),
        }
    }
}

/// Checks a parsed tag against the bundled IANA registry: every subtag must
/// be registered (or in a private-use range), an extlang must follow its
/// registered prefix, and extension singletons must be `t` or `u`. Also
/// reports deprecated subtags and variants used without a registered prefix,
/// which do not make a tag invalid.
pub fn check(t: &Tag) -> Vec<Issue> {
    use IssueKind::*;
    let mut out = Vec::new();
    match t.kind {
        Kind::PrivateUse => return out,
        Kind::Grandfathered => {
            if iana::find_legacy(&t.grandfathered).is_some_and(|r| r.deprecated) {
                out.push(Issue::new(Deprecated, &t.grandfathered));
            }
            return out;
        }
        Kind::LangTag => {}
    }
    match iana::find_language(&t.language) {
        Some(r) if r.deprecated => out.push(Issue::new(Deprecated, &t.language)),
        Some(_) => {}
        None => out.push(Issue::new(UnknownLanguage, &t.language)),
    }
    for (i, e) in t.extlangs.iter().enumerate() {
        match iana::find_extlang(e) {
            // RFC 5646 allows one extlang, directly after its prefix.
            Some(r) if i > 0 || !r.prefixes.contains(&t.language.as_str()) => {
                out.push(Issue::new(ExtlangPrefix, e));
            }
            Some(_) => {}
            None => out.push(Issue::new(UnknownExtlang, e)),
        }
    }
    if !t.script.is_empty() {
        match iana::find_script(&t.script) {
            Some(r) if r.deprecated => out.push(Issue::new(Deprecated, &t.script)),
            Some(_) => {}
            None => out.push(Issue::new(UnknownScript, &t.script)),
        }
    }
    if !t.region.is_empty() {
        match iana::find_region(&t.region) {
            Some(r) if r.deprecated => out.push(Issue::new(Deprecated, &t.region)),
            Some(_) => {}
            None => out.push(Issue::new(UnknownRegion, &t.region)),
        }
    }
    let mut before: Vec<String> = vec![t.language.clone()];
    before.extend(t.extlangs.iter().cloned());
    if !t.script.is_empty() {
        before.push(t.script.to_ascii_lowercase());
    }
    if !t.region.is_empty() {
        before.push(t.region.to_ascii_lowercase());
    }
    for v in &t.variants {
        match iana::find_variant(v) {
            Some(r) => {
                if r.deprecated {
                    out.push(Issue::new(Deprecated, v));
                }
                if !r.prefixes.is_empty() && !any_prefix_matches(&r.prefixes, &before) {
                    out.push(Issue::new(VariantPrefix, v));
                }
            }
            None => out.push(Issue::new(UnknownVariant, v)),
        }
        before.push(v.clone());
    }
    for e in &t.extensions {
        if e.singleton != "t" && e.singleton != "u" {
            out.push(Issue::new(UnknownExtension, &e.singleton));
        }
    }
    out
}

/// True when the tag is valid: well-formed (any parsed tag is) and [`check`]
/// finds no error.
pub fn is_valid(t: &Tag) -> bool {
    check(t).iter().all(|i| !i.kind.is_error())
}

/// True when every subtag of one of `prefixes` (such as "sl-rozaj") appears
/// among the lowercase subtags before the variant.
fn any_prefix_matches(prefixes: &[&str], before: &[String]) -> bool {
    prefixes.iter().any(|p| {
        p.to_ascii_lowercase()
            .split('-')
            .all(|s| before.iter().any(|b| b == s))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse;

    fn codes(input: &str) -> Vec<String> {
        check(&parse(input).unwrap())
            .iter()
            .map(|i| format!("{}:{}", i.kind.code(), i.subtag))
            .collect()
    }

    fn valid(input: &str) -> bool {
        parse(input).is_ok_and(|t| is_valid(&t))
    }

    #[test]
    fn accepts_registered_tags() {
        for tag in [
            "en-US",
            "zh-Hant-TW",
            "sr-Latn-RS",
            "es-419",
            "de-CH-1901",
            "en-US-x-twain",
            "x-private",
            "sl-rozaj-biske",
            "en-u-ca-gregory-t-ja",
            "qaa-Qaaa-QM",
            "i-default",
        ] {
            assert!(valid(tag), "{tag}");
        }
        assert!(codes("en-US").is_empty());
        assert!(!valid("en--US"));
    }

    #[test]
    fn flags_unregistered_subtags() {
        assert!(!valid("zzz"));
        assert_eq!(
            codes("zzz-Abcd-AB-abcde"),
            [
                "unknown_language:zzz",
                "unknown_script:Abcd",
                "unknown_region:AB",
                "unknown_variant:abcde"
            ]
        );
        assert_eq!(codes("zh-xyz"), ["unknown_extlang:xyz"]);
        assert_eq!(codes("en-a-foo"), ["unknown_extension:a"]);
        assert!(!valid("en-a-foo"));
    }

    #[test]
    fn flags_extlangs_under_the_wrong_prefix() {
        assert_eq!(codes("en-yue"), ["extlang_prefix:yue"]);
        assert_eq!(codes("zh-yue-gan"), ["extlang_prefix:gan"]);
        assert!(valid("zh-yue"));
        assert!(!valid("en-yue"));
    }

    #[test]
    fn advises_on_deprecated_subtags_and_variant_prefixes_without_invalidating() {
        assert_eq!(codes("iw"), ["deprecated:iw"]);
        assert!(valid("iw"));
        assert_eq!(codes("de-DD"), ["deprecated:DD"]);
        assert_eq!(codes("en-1901"), ["variant_prefix:1901"]);
        assert!(valid("en-1901"));
        assert_eq!(codes("sl-biske"), ["variant_prefix:biske"]);
        assert_eq!(codes("i-klingon"), ["deprecated:i-klingon"]);
        assert_eq!(codes("ja-Latn-hepburn-heploc"), ["deprecated:heploc"]);
    }

    #[test]
    fn issue_kinds_split_errors_from_advice() {
        assert!(IssueKind::UnknownLanguage.is_error());
        assert!(IssueKind::ExtlangPrefix.is_error());
        assert!(!IssueKind::Deprecated.is_error());
        assert!(!IssueKind::VariantPrefix.is_error());
    }
}
