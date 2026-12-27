//! The bundled IANA and CLDR tables.
//!
//! Each table is one TSV file under `langtag/data/`, compiled into the
//! library with `include_str!`: one row per line, fields separated by tabs,
//! rows sorted by their first field in byte order. Lookups binary-search the
//! rows, which are split once on first use.

use std::sync::OnceLock;

/// The File-Date of the bundled IANA Language Subtag Registry.
pub(crate) const IANA_FILE_DATE: &str = "2026-12-19";

/// The Unicode CLDR release the bundled names and likely subtags come from.
pub(crate) const CLDR_VERSION: &str = "49.1.0";

/// A sorted, tab-separated table.
pub(crate) struct Table {
    text: &'static str,
    rows: OnceLock<Vec<&'static str>>,
}

impl Table {
    const fn new(text: &'static str) -> Table {
        Table {
            text,
            rows: OnceLock::new(),
        }
    }

    /// The rows of the table, in order.
    pub(crate) fn rows(&self) -> &[&'static str] {
        self.rows.get_or_init(|| self.text.lines().collect())
    }

    /// The row whose first field is `key`.
    pub(crate) fn find(&self, key: &str) -> Option<&'static str> {
        let rows = self.rows();
        rows.binary_search_by(|row| key_of(row).cmp(key))
            .ok()
            .map(|i| rows[i])
    }
}

/// The first field of a row.
pub(crate) fn key_of(row: &str) -> &str {
    row.split('\t').next().unwrap_or("")
}

/// The `i`th tab-separated field of `row`, or "" when the row has fewer fields.
pub(crate) fn field(row: &'static str, i: usize) -> &'static str {
    row.split('\t').nth(i).unwrap_or("")
}

macro_rules! table {
    ($name:ident, $file:literal, $doc:literal) => {
        #[doc = $doc]
        pub(crate) static $name: Table =
            Table::new(include_str!(concat!("../langtag/data/", $file)));
    };
}

table!(
    IANA_LANGUAGES,
    "iana-languages.tsv",
    "Language subtags: subtag, description, preferred value, suppress-script, macrolanguage, flags (d = deprecated)."
);
table!(
    IANA_EXTLANGS,
    "iana-extlangs.tsv",
    "Extlang subtags: subtag, description, preferred value, prefix, flags."
);
table!(
    IANA_SCRIPTS,
    "iana-scripts.tsv",
    "Script subtags: subtag, description, preferred value, flags."
);
table!(
    IANA_REGIONS,
    "iana-regions.tsv",
    "Region subtags: subtag, description, preferred value, flags."
);
table!(
    IANA_VARIANTS,
    "iana-variants.tsv",
    "Variant subtags: subtag, description, preferred value, space-separated prefixes, flags."
);
table!(
    IANA_LEGACY,
    "iana-legacy.tsv",
    "Grandfathered and redundant tags: lowercase tag, registered tag, kind (g or r), description, preferred value, flags."
);
table!(
    CLDR_LANGUAGE_NAMES,
    "cldr-language-names.tsv",
    "English language names: code, name."
);
table!(
    CLDR_SCRIPT_NAMES,
    "cldr-script-names.tsv",
    "English script names: code, name."
);
table!(
    CLDR_REGION_NAMES,
    "cldr-region-names.tsv",
    "English region names: code, name."
);
table!(
    CLDR_VARIANT_NAMES,
    "cldr-variant-names.tsv",
    "English variant names: lowercase code, name."
);
table!(
    CLDR_LIKELY_SUBTAGS,
    "cldr-likely-subtags.tsv",
    "Likely subtags: source tag, maximized tag (BCP 47 syntax, canonical case)."
);

#[cfg(test)]
mod tests {
    use super::*;

    /// Every table, its file, its row count and the 64-bit FNV-1a hash of the
    /// file, all taken from the tables in langtag/data/iana.blood and
    /// cldr.blood of blood-language-tags at commit 892c0e8.
    fn tables() -> [(&'static Table, &'static str, usize, u64); 11] {
        [
            (
                &IANA_LANGUAGES,
                "iana-languages.tsv",
                8277,
                0x2d1c257e74a3678b,
            ),
            (&IANA_EXTLANGS, "iana-extlangs.tsv", 259, 0x39336720471fc2dc),
            (&IANA_SCRIPTS, "iana-scripts.tsv", 224, 0xd5ee2b814c825b04),
            (&IANA_REGIONS, "iana-regions.tsv", 303, 0xd5e422b66843a6cb),
            (&IANA_VARIANTS, "iana-variants.tsv", 142, 0x1d224c59dc7a1756),
            (&IANA_LEGACY, "iana-legacy.tsv", 93, 0x05a8e6373b8563ae),
            (
                &CLDR_LANGUAGE_NAMES,
                "cldr-language-names.tsv",
                645,
                0xb47b775052a12ac6,
            ),
            (
                &CLDR_SCRIPT_NAMES,
                "cldr-script-names.tsv",
                215,
                0x70ee071d402ec250,
            ),
            (
                &CLDR_REGION_NAMES,
                "cldr-region-names.tsv",
                295,
                0x99092c82d45154cd,
            ),
            (
                &CLDR_VARIANT_NAMES,
                "cldr-variant-names.tsv",
                55,
                0x04187bcb05379d3a,
            ),
            (
                &CLDR_LIKELY_SUBTAGS,
                "cldr-likely-subtags.tsv",
                7868,
                0x96657bea0a621835,
            ),
        ]
    }

    fn fnv1a(bytes: &[u8]) -> u64 {
        bytes.iter().fold(0xcbf29ce484222325, |h, &b| {
            (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
        })
    }

    #[test]
    fn embedded_tables_match_the_data_files_and_the_blood_data() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/langtag/data/");
        for (table, file, rows, hash) in tables() {
            let on_disk = std::fs::read(format!("{dir}{file}")).unwrap();
            assert_eq!(
                table.text.as_bytes(),
                on_disk,
                "{file} differs from the embedded copy"
            );
            assert_eq!(
                fnv1a(table.text.as_bytes()),
                hash,
                "{file} is not the Blood data"
            );
            assert_eq!(table.rows().len(), rows, "{file} row count");
        }
    }

    #[test]
    fn tables_are_sorted_with_unique_keys() {
        for (table, file, _, _) in tables() {
            for pair in table.rows().windows(2) {
                assert!(
                    key_of(pair[0]) < key_of(pair[1]),
                    "{file}: {:?} is not before {:?}",
                    key_of(pair[0]),
                    key_of(pair[1])
                );
            }
        }
    }

    #[test]
    fn finds_the_first_and_last_rows() {
        for (table, file, _, _) in tables() {
            let rows = table.rows();
            for row in [rows[0], rows[rows.len() - 1]] {
                assert_eq!(table.find(key_of(row)), Some(row), "{file}");
            }
        }
        assert_eq!(IANA_LANGUAGES.find(""), None);
        assert_eq!(IANA_LANGUAGES.find("zzzz"), None);
    }

    #[test]
    fn reads_fields() {
        let row = IANA_LANGUAGES.find("iw").unwrap();
        assert_eq!(field(row, 0), "iw");
        assert_eq!(field(row, 1), "Hebrew");
        assert_eq!(field(row, 2), "he");
        assert_eq!(field(row, 3), "Hebr");
        assert_eq!(field(row, 5), "d");
        assert_eq!(field(row, 9), "");
    }
}
