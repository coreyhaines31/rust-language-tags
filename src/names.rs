//! English names for subtags and tags.

use crate::data::{self, field, Table};
use crate::iana;
use crate::tag::{title_case, Kind, Tag};

fn cldr_name(table: &Table, code: &str) -> Option<&'static str> {
    table.find(code).map(|row| field(row, 1))
}

/// The English name of a language subtag such as "en" or "yue" (any case).
/// Uses the CLDR name when CLDR has one, else the IANA registry's first
/// Description. `None` when neither knows the subtag.
pub fn language_name(code: &str) -> Option<&'static str> {
    let c = code.to_ascii_lowercase();
    cldr_name(&data::CLDR_LANGUAGE_NAMES, &c)
        .or_else(|| iana::find_language(&c).map(|r| r.description))
}

/// The English name of a script subtag such as "Hant" (any case).
pub fn script_name(code: &str) -> Option<&'static str> {
    let c = title_case(code);
    cldr_name(&data::CLDR_SCRIPT_NAMES, &c).or_else(|| iana::find_script(&c).map(|r| r.description))
}

/// The English name of a region subtag such as "TW" or "419" (any case).
pub fn region_name(code: &str) -> Option<&'static str> {
    let c = code.to_ascii_uppercase();
    cldr_name(&data::CLDR_REGION_NAMES, &c).or_else(|| iana::find_region(&c).map(|r| r.description))
}

/// The English name of a variant subtag such as "1901" (any case).
pub fn variant_name(code: &str) -> Option<&'static str> {
    let c = code.to_ascii_lowercase();
    cldr_name(&data::CLDR_VARIANT_NAMES, &c)
        .or_else(|| iana::find_variant(&c).map(|r| r.description))
}

/// An English description of the whole tag in the CLDR style
/// "Language (Script, Region, Variant)", such as "Serbian (Latin, Serbia)".
/// Unknown subtags appear as their code. Grandfathered tags use their IANA
/// description; private-use-only tags are "Private use".
pub fn display_name(t: &Tag) -> String {
    match t.kind {
        Kind::PrivateUse => return "Private use".to_string(),
        Kind::Grandfathered => {
            return iana::find_legacy(&t.grandfathered)
                .map_or_else(|| t.grandfathered.clone(), |r| r.description.to_string());
        }
        Kind::LangTag => {}
    }
    let mut out = language_name(&t.language)
        .unwrap_or(&t.language)
        .to_string();
    let mut details: Vec<&str> = Vec::new();
    if !t.script.is_empty() {
        details.push(script_name(&t.script).unwrap_or(&t.script));
    }
    if !t.region.is_empty() {
        details.push(region_name(&t.region).unwrap_or(&t.region));
    }
    for v in &t.variants {
        details.push(variant_name(v).unwrap_or(v));
    }
    if !details.is_empty() {
        out.push_str(" (");
        out.push_str(&details.join(", "));
        out.push(')');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse;

    #[test]
    fn names_common_languages() {
        let cases = [
            ("en", "English"),
            ("FR", "French"),
            ("de", "German"),
            ("es", "Spanish"),
            ("zh", "Chinese"),
            ("ja", "Japanese"),
            ("ar", "Arabic"),
            ("hi", "Hindi"),
            ("sr", "Serbian"),
            ("he", "Hebrew"),
            ("yue", "Cantonese"),
        ];
        for (code, name) in cases {
            assert_eq!(language_name(code), Some(name), "{code}");
        }
    }

    #[test]
    fn falls_back_to_the_iana_description() {
        // CLDR has no English name for aaa; the IANA registry calls it Ghotuo.
        assert_eq!(language_name("aaa"), Some("Ghotuo"));
        assert_eq!(language_name("qaa"), Some("Private use"));
        assert_eq!(language_name("zzz"), None);
    }

    #[test]
    fn names_common_scripts() {
        let cases = [
            ("Latn", Some("Latin")),
            ("cyrl", Some("Cyrillic")),
            ("Arab", Some("Arabic")),
            ("Hans", Some("Simplified")),
            ("Hant", Some("Traditional")),
            ("Deva", Some("Devanagari")),
            ("Zzzz", Some("Unknown Script")),
            ("Abcd", None),
        ];
        for (code, name) in cases {
            assert_eq!(script_name(code), name, "{code}");
        }
    }

    #[test]
    fn names_regions_and_variants() {
        assert_eq!(region_name("us"), Some("United States"));
        assert_eq!(region_name("TW"), Some("Taiwan"));
        assert_eq!(region_name("RS"), Some("Serbia"));
        assert_eq!(region_name("419"), Some("Latin America"));
        assert_eq!(region_name("001"), Some("world"));
        assert_eq!(variant_name("1901"), Some("Traditional German orthography"));
        assert_eq!(region_name("QQ"), Some("Private use"));
        assert_eq!(region_name("AB"), None);
        assert_eq!(variant_name("abcde"), None);
    }

    #[test]
    fn builds_display_names() {
        let cases = [
            ("sr-Latn-RS", "Serbian (Latin, Serbia)"),
            ("zh-Hant-TW", "Chinese (Traditional, Taiwan)"),
            (
                "de-CH-1901",
                "German (Switzerland, Traditional German orthography)",
            ),
            ("en", "English"),
            ("x-private", "Private use"),
            ("i-klingon", "Klingon"),
            ("zzz-ZZ", "zzz (Unknown Region)"),
            ("zzz-Abcd-AB-abcde", "zzz (Abcd, AB, abcde)"),
        ];
        for (input, name) in cases {
            assert_eq!(display_name(&parse(input).unwrap()), name, "{input}");
        }
    }
}
