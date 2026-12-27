//! Canonical form (RFC 5646 section 4.5) with the bundled IANA registry.

use crate::iana;
use crate::tag::{parse, BadTag, Kind, Tag};

/// One replacement [`canonicalize`] made.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Change {
    /// What was replaced: "grandfathered", "redundant", "extlang", "language",
    /// "script", "region", "variant" or "extension_order".
    pub kind: &'static str,
    pub from: String,
    pub to: String,
}

impl Change {
    fn new(kind: &'static str, from: impl Into<String>, to: impl Into<String>) -> Change {
        Change {
            kind,
            from: from.into(),
            to: to.into(),
        }
    }
}

/// A tag in canonical form and the replacements that produced it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Canonical {
    pub tag: Tag,
    pub changes: Vec<Change>,
}

/// Puts a tag in the canonical form of RFC 5646 section 4.5, using the bundled
/// IANA registry:
///
/// 1. extension sequences are ordered by singleton (their contents are kept);
/// 2. a grandfathered tag, or a redundant tag making up everything before the
///    extensions, is replaced by its Preferred-Value (`zh-hakka` -> `hak`,
///    `sgn-BR` -> `bzs`);
/// 3. an extlang is replaced by its Preferred-Value when the language matches
///    its Prefix (`zh-yue` -> `yue`);
/// 4. deprecated language, script, region and variant subtags with a
///    Preferred-Value are replaced (`iw` -> `he`, `in` -> `id`, `BU` -> `MM`);
/// 5. case follows RFC 5646 section 2.1.1 (already true of any parsed tag).
///
/// Grandfathered tags without a Preferred-Value, such as `i-default`, and
/// private-use tags are returned unchanged. Suppress-Script is not applied:
/// `en-Latn` stays `en-Latn`.
pub fn canonicalize(t: &Tag) -> Canonical {
    let mut changes = Vec::new();
    let mut tag = t.clone();
    if tag.kind == Kind::Grandfathered {
        let preferred = iana::find_legacy(&tag.grandfathered).map_or("", |r| r.preferred);
        let Some(next) = (!preferred.is_empty())
            .then(|| parse(preferred).ok())
            .flatten()
        else {
            return Canonical { tag, changes };
        };
        changes.push(Change::new(
            "grandfathered",
            tag.to_string(),
            next.to_string(),
        ));
        tag = next;
    }
    if tag.kind == Kind::PrivateUse {
        return Canonical { tag, changes };
    }
    let core = core_str(&tag);
    if let Some(r) = iana::find_legacy(&core) {
        if r.kind == "redundant" && !r.preferred.is_empty() {
            if let Ok(p) = parse(r.preferred) {
                changes.push(Change::new("redundant", core, p.to_string()));
                tag = Tag {
                    language: p.language,
                    extlangs: p.extlangs,
                    script: p.script,
                    region: p.region,
                    variants: p.variants,
                    ..tag
                };
            }
        }
    }
    if let Some(e) = tag.extlangs.first().cloned() {
        if let Some(r) = iana::find_extlang(&e) {
            if !r.preferred.is_empty() && r.prefixes.contains(&tag.language.as_str()) {
                changes.push(Change::new(
                    "extlang",
                    format!("{}-{e}", tag.language),
                    r.preferred,
                ));
                tag.language = r.preferred.to_string();
                tag.extlangs.remove(0);
            }
        }
    }
    if let Some(r) = iana::find_language(&tag.language) {
        if !r.preferred.is_empty() {
            changes.push(Change::new("language", &tag.language, r.preferred));
            tag.language = r.preferred.to_string();
        }
    }
    if !tag.script.is_empty() {
        if let Some(r) = iana::find_script(&tag.script) {
            if !r.preferred.is_empty() {
                changes.push(Change::new("script", &tag.script, r.preferred));
                tag.script = r.preferred.to_string();
            }
        }
    }
    if !tag.region.is_empty() {
        if let Some(r) = iana::find_region(&tag.region) {
            if !r.preferred.is_empty() {
                changes.push(Change::new("region", &tag.region, r.preferred));
                tag.region = r.preferred.to_string();
            }
        }
    }
    let mut variants: Vec<String> = Vec::new();
    for v in &tag.variants {
        match iana::find_variant(v) {
            Some(r) if !r.preferred.is_empty() => {
                changes.push(Change::new("variant", v, r.preferred));
                if !variants.iter().any(|x| x == r.preferred) {
                    variants.push(r.preferred.to_string());
                }
            }
            _ => variants.push(v.clone()),
        }
    }
    tag.variants = variants;
    let before = singletons(&tag);
    tag.extensions.sort_by(|a, b| a.singleton.cmp(&b.singleton));
    let after = singletons(&tag);
    if before != after {
        changes.push(Change::new("extension_order", before, after));
    }
    Canonical { tag, changes }
}

/// Parses `input` and returns its canonical form as a string.
pub fn canonical(input: &str) -> Result<String, BadTag> {
    Ok(canonicalize(&parse(input)?).tag.to_string())
}

/// The language, extlangs, script, region and variants of a tag, without
/// extensions or private use, as a string.
fn core_str(t: &Tag) -> String {
    Tag {
        kind: Kind::LangTag,
        extensions: Vec::new(),
        private_use: Vec::new(),
        grandfathered: String::new(),
        ..t.clone()
    }
    .to_string()
}

/// The tag's extension singletons in order, such as "u-a".
fn singletons(t: &Tag) -> String {
    let s: Vec<&str> = t.extensions.iter().map(|e| e.singleton.as_str()).collect();
    s.join("-")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn canon(input: &str) -> String {
        canonical(input).unwrap_or_else(|_| "<malformed>".to_string())
    }

    fn check(cases: &[(&str, &str)]) {
        for (input, want) in cases {
            assert_eq!(canon(input), *want, "{input:?}");
        }
    }

    #[test]
    fn canonical_case() {
        check(&[
            ("EN-latn-us", "en-Latn-US"),
            ("zh-hant-tw", "zh-Hant-TW"),
            ("SR-LATN-RS", "sr-Latn-RS"),
            ("es-419", "es-419"),
            ("DE-ch-1901", "de-CH-1901"),
            ("en-us-X-TWAIN", "en-US-x-twain"),
            ("X-Private", "x-private"),
            ("az-Latn-x-LATN", "az-Latn-x-latn"),
        ]);
    }

    #[test]
    fn replaces_deprecated_language_subtags() {
        check(&[
            ("iw", "he"),
            ("iw-IL", "he-IL"),
            ("in", "id"),
            ("ji", "yi"),
            ("jw", "jv"),
            ("mo", "ro"),
            // no and sh have no Preferred-Value and stay.
            ("no", "no"),
            ("sh", "sh"),
        ]);
    }

    #[test]
    fn replaces_grandfathered_tags() {
        check(&[
            ("zh-hakka", "hak"),
            ("zh-guoyu", "cmn"),
            ("zh-min-nan", "nan"),
            ("i-klingon", "tlh"),
            ("art-lojban", "jbo"),
            ("no-bok", "nb"),
            ("en-GB-oed", "en-GB-oxendict"),
            ("sgn-BE-FR", "sfb"),
        ]);
    }

    #[test]
    fn keeps_grandfathered_tags_without_a_preferred_value() {
        check(&[
            ("i-default", "i-default"),
            ("zh-min", "zh-min"),
            ("I-ENOCHIAN", "i-enochian"),
        ]);
        assert!(canonicalize(&parse("i-default").unwrap())
            .changes
            .is_empty());
    }

    #[test]
    fn replaces_redundant_tags_and_keeps_what_follows() {
        check(&[
            ("sgn-BR", "bzs"),
            ("zh-cmn-Hans", "cmn-Hans"),
            ("sgn-US-u-co-phonebk", "ase-u-co-phonebk"),
            ("sgn-US-x-mine", "ase-x-mine"),
            // zh-Hant is redundant but has no Preferred-Value.
            ("zh-Hant", "zh-Hant"),
        ]);
        let c = canonicalize(&parse("SGN-br").unwrap());
        assert_eq!(c.changes, [Change::new("redundant", "sgn-BR", "bzs")]);
    }

    #[test]
    fn replaces_extlangs_with_their_preferred_language() {
        check(&[
            ("zh-yue", "yue"),
            ("zh-yue-HK", "yue-HK"),
            ("ar-aao", "aao"),
            // An extlang under the wrong prefix is left alone.
            ("en-yue", "en-yue"),
        ]);
        let c = canonicalize(&parse("zh-yue-HK").unwrap());
        assert_eq!(c.changes, [Change::new("extlang", "zh-yue", "yue")]);
    }

    #[test]
    fn replaces_deprecated_regions_and_variants() {
        check(&[
            ("my-BU", "my-MM"),
            ("de-DD", "de-DE"),
            ("pt-TP", "pt-TL"),
            ("fr-FX", "fr-FR"),
            ("sw-ZR", "sw-CD"),
            ("ja-Latn-heploc", "ja-Latn-alalc97"),
            // A replacement that is already present is not repeated.
            ("ja-Latn-alalc97-heploc", "ja-Latn-alalc97"),
        ]);
    }

    #[test]
    fn orders_extensions_by_singleton() {
        check(&[
            ("en-u-ca-gregory-a-foo", "en-a-foo-u-ca-gregory"),
            ("en-z-zz-t-tt-b-bb-x-q-a", "en-b-bb-t-tt-z-zz-x-q-a"),
            // Subtags inside an extension keep their order.
            ("de-u-nu-latn-co-phonebk", "de-u-nu-latn-co-phonebk"),
        ]);
    }

    #[test]
    fn reports_each_change() {
        let c = canonicalize(&parse("iw-u-nu-hebr-a-b1").unwrap());
        assert_eq!(c.tag.to_string(), "he-a-b1-u-nu-hebr");
        assert_eq!(
            c.changes,
            [
                Change::new("language", "iw", "he"),
                Change::new("extension_order", "u-a", "a-u"),
            ]
        );
        let g = canonicalize(&parse("zh-hakka").unwrap());
        assert_eq!(g.changes, [Change::new("grandfathered", "zh-hakka", "hak")]);
        let m = canonicalize(&parse("my-BU-heploc").unwrap());
        assert_eq!(
            m.changes,
            [
                Change::new("region", "BU", "MM"),
                Change::new("variant", "heploc", "alalc97"),
            ]
        );
        assert!(canonicalize(&parse("en-US").unwrap()).changes.is_empty());
    }

    #[test]
    fn canonical_refuses_malformed_tags() {
        check(&[("en--US", "<malformed>"), ("en_US", "<malformed>")]);
    }
}
