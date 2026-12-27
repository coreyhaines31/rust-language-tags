//! Adding and removing likely subtags with CLDR data (UTS #35).

use crate::canonical::canonicalize;
use crate::data::{self, field};
use crate::tag::{parse, Kind, Tag};

/// Adds likely subtags with the CLDR "Add Likely Subtags" algorithm (UTS #35)
/// and the bundled CLDR likelySubtags table: `zh-TW` -> `zh-Hant-TW`,
/// `und-RU` -> `ru-Cyrl-RU`, `sr` -> `sr-Cyrl-RS`. The tag is canonicalized
/// first, `Zzzz` and `ZZ` count as missing, and variants, extensions and
/// private use are kept. `None` for private-use-only and unmapped
/// grandfathered tags, and for languages CLDR has no data for.
pub fn maximize(t: &Tag) -> Option<Tag> {
    let mut c = canonicalize(t).tag;
    if c.kind != Kind::LangTag || !c.extlangs.is_empty() {
        return None;
    }
    if c.script == "Zzzz" {
        c.script.clear();
    }
    if c.region == "ZZ" {
        c.region.clear();
    }
    let (has_script, has_region) = (!c.script.is_empty(), !c.region.is_empty());
    if c.language != "und" && has_script && has_region {
        return Some(c);
    }
    let mut keys = Vec::new();
    if has_script && has_region {
        keys.push(format!("{}-{}-{}", c.language, c.script, c.region));
    }
    if has_script {
        keys.push(format!("{}-{}", c.language, c.script));
    }
    if has_region {
        keys.push(format!("{}-{}", c.language, c.region));
    }
    keys.push(c.language.clone());
    let row = keys
        .iter()
        .find_map(|k| data::CLDR_LIKELY_SUBTAGS.find(k))?;
    let m = parse(field(row, 1)).ok()?;
    if c.language == "und" {
        c.language = m.language;
    }
    if c.script.is_empty() {
        c.script = m.script;
    }
    if c.region.is_empty() {
        c.region = m.region;
    }
    Some(c)
}

/// Removes the subtags [`maximize`] would add back ("Remove Likely Subtags",
/// favoring region, in UTS #35): `zh-Hant-TW` -> `zh-TW`, `en-Latn-US` -> `en`,
/// `sr-Cyrl-RS` -> `sr`. Variants, extensions and private use are kept.
/// `None` when [`maximize`] gives `None`.
pub fn minimize(t: &Tag) -> Option<Tag> {
    let max = maximize(t)?;
    let core = Tag {
        language: max.language.clone(),
        script: max.script.clone(),
        region: max.region.clone(),
        ..Tag::default()
    };
    let language = || Tag {
        language: max.language.clone(),
        ..Tag::default()
    };
    let trials = [
        language(),
        Tag {
            region: max.region.clone(),
            ..language()
        },
        Tag {
            script: max.script.clone(),
            ..language()
        },
    ];
    for trial in trials {
        if maximize(&trial).as_ref() == Some(&core) {
            return Some(Tag {
                language: trial.language,
                script: trial.script,
                region: trial.region,
                ..max
            });
        }
    }
    Some(max)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn max_of(input: &str) -> String {
        maximize(&parse(input).unwrap()).map_or("<none>".to_string(), |m| m.to_string())
    }

    fn min_of(input: &str) -> String {
        minimize(&parse(input).unwrap()).map_or("<none>".to_string(), |m| m.to_string())
    }

    #[test]
    fn adds_likely_subtags() {
        let cases = [
            ("zh-TW", "zh-Hant-TW"),
            ("zh", "zh-Hans-CN"),
            ("zh-Hant", "zh-Hant-TW"),
            ("en", "en-Latn-US"),
            ("sr", "sr-Cyrl-RS"),
            ("sr-ME", "sr-Latn-ME"),
            ("und-RU", "ru-Cyrl-RU"),
            ("und-Arab", "ar-Arab-EG"),
            ("und", "en-Latn-US"),
            ("es-419", "es-Latn-419"),
        ];
        for (input, want) in cases {
            assert_eq!(max_of(input), want, "{input}");
        }
    }

    #[test]
    fn keeps_present_subtags_variants_and_extensions() {
        assert_eq!(max_of("sr-Latn-RS"), "sr-Latn-RS");
        assert_eq!(max_of("de-CH-1901"), "de-Latn-CH-1901");
        assert_eq!(
            max_of("en-u-ca-buddhist-x-foo"),
            "en-Latn-US-u-ca-buddhist-x-foo"
        );
        assert_eq!(max_of("zh-Zzzz-SG"), "zh-Hans-SG");
    }

    #[test]
    fn canonicalizes_before_adding_likely_subtags() {
        assert_eq!(max_of("iw"), "he-Hebr-IL");
        assert_eq!(max_of("zh-hakka"), "hak-Hans-CN");
        assert_eq!(max_of("zh-yue"), "yue-Hant-HK");
    }

    #[test]
    fn has_no_likely_subtags_for_some_tags() {
        for tag in ["x-private", "i-default", "zzz", "en-yue"] {
            assert_eq!(max_of(tag), "<none>", "{tag}");
            assert_eq!(min_of(tag), "<none>", "{tag}");
        }
    }

    #[test]
    fn removes_likely_subtags() {
        let cases = [
            ("zh-Hant-TW", "zh-TW"),
            ("zh-Hans-CN", "zh"),
            ("en-Latn-US", "en"),
            ("sr-Cyrl-RS", "sr"),
            ("sr-Latn-RS", "sr-Latn"),
            ("de-Latn-CH-1901", "de-CH-1901"),
            ("und-TW", "zh-TW"),
        ];
        for (input, want) in cases {
            assert_eq!(min_of(input), want, "{input}");
        }
    }
}
