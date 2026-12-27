//! Raw entries of the bundled IANA Language Subtag Registry.

use crate::data::{self, field};

/// One entry of the IANA Language Subtag Registry, as bundled in
/// `langtag/data/iana-*.tsv`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    /// "language", "extlang", "script", "region", "variant", "grandfathered" or "redundant".
    pub kind: &'static str,
    /// The subtag in canonical case, or the whole tag for grandfathered and redundant entries.
    pub subtag: String,
    /// The registry's first Description.
    pub description: &'static str,
    /// The Preferred-Value, or "" when there is none.
    pub preferred: &'static str,
    pub deprecated: bool,
    /// Languages only: the script that should usually be left out, such as Latn for en.
    pub suppress_script: &'static str,
    /// Languages only: the macrolanguage this language belongs to, such as zh for cmn.
    pub macrolanguage: &'static str,
    /// Extlangs and variants: the prefixes the subtag is registered for.
    pub prefixes: Vec<&'static str>,
    /// True for subtags in the private-use ranges qaa..qtz, Qaaa..Qabx, AA, QM..QZ, XA..XZ and ZZ.
    pub private_use: bool,
}

impl Record {
    fn new(kind: &'static str, subtag: String, description: &'static str) -> Record {
        Record {
            kind,
            subtag,
            description,
            preferred: "",
            deprecated: false,
            suppress_script: "",
            macrolanguage: "",
            prefixes: Vec::new(),
            private_use: false,
        }
    }

    fn private(kind: &'static str, subtag: String) -> Record {
        Record {
            private_use: true,
            ..Record::new(kind, subtag, "Private use")
        }
    }
}

/// The registry's File-Date for the bundled data.
pub fn file_date() -> &'static str {
    data::IANA_FILE_DATE
}

/// Looks up a primary language subtag such as "en" or "iw" (any case).
pub fn find_language(code: &str) -> Option<Record> {
    let c = code.to_ascii_lowercase();
    let b = c.as_bytes();
    if b.len() == 3 && b[0] == b'q' && (b'a'..=b't').contains(&b[1]) && is_lower_alpha(&c) {
        return Some(Record::private("language", c));
    }
    let row = data::IANA_LANGUAGES.find(&c)?;
    Some(Record {
        preferred: field(row, 2),
        suppress_script: field(row, 3),
        macrolanguage: field(row, 4),
        deprecated: field(row, 5) == "d",
        ..Record::new("language", c, field(row, 1))
    })
}

/// Looks up an extended language subtag such as "yue" (any case).
pub fn find_extlang(code: &str) -> Option<Record> {
    let c = code.to_ascii_lowercase();
    let row = data::IANA_EXTLANGS.find(&c)?;
    Some(Record {
        preferred: field(row, 2),
        prefixes: vec![field(row, 3)],
        deprecated: field(row, 4) == "d",
        ..Record::new("extlang", c, field(row, 1))
    })
}

/// Looks up a script subtag such as "Latn" (any case).
pub fn find_script(code: &str) -> Option<Record> {
    let c = crate::title_case(code);
    let b = c.as_bytes();
    if b.len() == 4
        && b[0] == b'Q'
        && b[1] == b'a'
        && is_lower_alpha(&c[1..])
        && (b[2] == b'a' || (b[2] == b'b' && b[3] <= b'x'))
    {
        return Some(Record::private("script", c));
    }
    let row = data::IANA_SCRIPTS.find(&c)?;
    Some(Record {
        preferred: field(row, 2),
        deprecated: field(row, 3) == "d",
        ..Record::new("script", c, field(row, 1))
    })
}

/// Looks up a region subtag such as "US" or "419" (any case).
pub fn find_region(code: &str) -> Option<Record> {
    let c = code.to_ascii_uppercase();
    let b = c.as_bytes();
    if b.len() == 2
        && ((b[0] == b'Q' && (b'M'..=b'Z').contains(&b[1]))
            || (b[0] == b'X' && b[1].is_ascii_uppercase()))
    {
        return Some(Record::private("region", c));
    }
    let row = data::IANA_REGIONS.find(&c)?;
    let private_use = c == "AA" || c == "ZZ";
    Some(Record {
        preferred: field(row, 2),
        deprecated: field(row, 3) == "d",
        private_use,
        ..Record::new("region", c, field(row, 1))
    })
}

/// Looks up a variant subtag such as "1901" or "fonipa" (any case).
pub fn find_variant(code: &str) -> Option<Record> {
    let c = code.to_ascii_lowercase();
    let row = data::IANA_VARIANTS.find(&c)?;
    let prefixes = field(row, 3);
    Some(Record {
        preferred: field(row, 2),
        prefixes: if prefixes.is_empty() {
            Vec::new()
        } else {
            prefixes.split(' ').collect()
        },
        deprecated: field(row, 4) == "d",
        ..Record::new("variant", c, field(row, 1))
    })
}

/// Looks up a whole grandfathered or redundant tag such as "i-klingon" or
/// "zh-Hant" (any case). The record's `subtag` is the tag as the registry
/// writes it.
pub fn find_legacy(tag: &str) -> Option<Record> {
    let row = data::IANA_LEGACY.find(&tag.to_ascii_lowercase())?;
    let kind = if field(row, 2) == "g" {
        "grandfathered"
    } else {
        "redundant"
    };
    Some(Record {
        preferred: field(row, 4),
        deprecated: field(row, 5) == "d",
        ..Record::new(kind, field(row, 1).to_string(), field(row, 3))
    })
}

fn is_lower_alpha(s: &str) -> bool {
    s.bytes().all(|b| b.is_ascii_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn private_use(r: Option<Record>) -> Option<bool> {
        r.map(|r| r.private_use)
    }

    #[test]
    fn finds_languages_with_their_preferred_values() {
        let iw = find_language("IW").unwrap();
        assert_eq!(iw.description, "Hebrew");
        assert_eq!(iw.preferred, "he");
        assert!(iw.deprecated);
        let en = find_language("en").unwrap();
        assert_eq!(en.description, "English");
        assert_eq!(en.suppress_script, "Latn");
        assert!(!en.deprecated);
        let cmn = find_language("cmn").unwrap();
        assert_eq!(cmn.macrolanguage, "zh");
        assert!(find_language("zzz").is_none());
    }

    #[test]
    fn finds_the_first_and_last_rows_of_a_table() {
        assert!(find_language("aa").is_some());
        assert!(find_language("zzj").is_some());
        assert!(find_region("ZW").is_some());
        assert!(find_region("001").is_some());
    }

    #[test]
    fn finds_extlangs_scripts_regions_and_variants() {
        let yue = find_extlang("yue").unwrap();
        assert_eq!(yue.preferred, "yue");
        assert_eq!(yue.prefixes, ["zh"]);
        let hant = find_script("hant").unwrap();
        assert_eq!(hant.subtag, "Hant");
        assert_eq!(hant.description, "Han (Traditional variant)");
        assert_eq!(find_region("bu").unwrap().preferred, "MM");
        assert_eq!(find_variant("1901").unwrap().prefixes, ["de"]);
        assert_eq!(find_variant("rozaj").unwrap().prefixes, ["sl"]);
        assert_eq!(find_variant("biske").unwrap().prefixes, ["sl-rozaj"]);
        assert!(find_script("Abcd").is_none());
    }

    #[test]
    fn recognizes_private_use_ranges() {
        assert_eq!(private_use(find_language("qaa")), Some(true));
        assert_eq!(private_use(find_language("QTZ")), Some(true));
        // qua (Quapaw) sorts after the qaa..qtz range and is a registered language.
        assert_eq!(private_use(find_language("qua")), Some(false));
        assert_eq!(private_use(find_script("Qaaa")), Some(true));
        assert_eq!(private_use(find_script("qabx")), Some(true));
        assert!(find_script("Qaby").is_none());
        assert_eq!(private_use(find_region("QM")), Some(true));
        assert_eq!(private_use(find_region("xz")), Some(true));
        assert_eq!(private_use(find_region("ZZ")), Some(true));
        assert_eq!(private_use(find_region("AA")), Some(true));
        assert_eq!(private_use(find_region("US")), Some(false));
        assert!(find_region("QL").is_none());
    }

    #[test]
    fn finds_grandfathered_and_redundant_tags() {
        let k = find_legacy("I-Klingon").unwrap();
        assert_eq!(k.kind, "grandfathered");
        assert_eq!(k.subtag, "i-klingon");
        assert_eq!(k.preferred, "tlh");
        assert!(k.deprecated);
        assert_eq!(find_legacy("zh-hakka").unwrap().preferred, "hak");
        let r = find_legacy("sgn-br").unwrap();
        assert_eq!(r.kind, "redundant");
        assert_eq!(r.subtag, "sgn-BR");
        assert_eq!(r.preferred, "bzs");
        assert!(find_legacy("en-US").is_none());
    }

    #[test]
    fn reports_the_file_date() {
        assert_eq!(file_date(), "2026-12-19");
    }
}
