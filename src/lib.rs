//! Parses and canonicalizes BCP 47 language tags (RFC 5646), such as `en-US`,
//! `zh-Hant-TW` or `sr-Latn-RS`. Reports the English names of the language,
//! script and region, checks tags against the IANA Language Subtag Registry,
//! and adds or removes likely subtags with Unicode CLDR data.
//!
//! All data is compiled into the library: it makes no network calls and reads
//! no files at run time.
//!
//! ```
//! let t = langtag::parse("zh-Hant-TW").unwrap();
//! assert_eq!((t.language.as_str(), t.script.as_str(), t.region.as_str()), ("zh", "Hant", "TW"));
//!
//! assert_eq!(langtag::canonical("EN-latn-us").unwrap(), "en-Latn-US");
//! assert_eq!(langtag::canonical("iw").unwrap(), "he");
//! assert_eq!(langtag::canonical("zh-hakka").unwrap(), "hak");
//!
//! let info = langtag::info("sr-Latn-RS").unwrap();
//! assert_eq!(info.display_name, "Serbian (Latin, Serbia)");
//!
//! assert_eq!(langtag::language_name("de"), Some("German"));
//! assert_eq!(langtag::script_name("Cyrl"), Some("Cyrillic"));
//!
//! let max = langtag::maximize(&langtag::parse("zh-TW").unwrap()).unwrap();
//! assert_eq!(max.to_string(), "zh-Hant-TW");
//!
//! let bad = langtag::parse("en_US").unwrap_err();
//! assert_eq!(bad.problem.code(), "bad_character");
//! ```

mod canonical;
mod data;
pub mod iana;
mod info;
mod likely;
mod names;
mod tag;
mod valid;

pub use canonical::{canonical, canonicalize, Canonical, Change};
pub use info::{describe, info, Info};
pub use likely::{maximize, minimize};
pub use names::{display_name, language_name, region_name, script_name, variant_name};
pub use tag::{
    is_well_formed, parse, title_case, BadTag, Extension, Kind, Problem, Tag, MAX_TAG_LEN,
};
pub use valid::{check, is_valid, Issue, IssueKind};

/// The library version.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The File-Date of the bundled IANA Language Subtag Registry.
pub fn iana_file_date() -> &'static str {
    data::IANA_FILE_DATE
}

/// The Unicode CLDR release the bundled names and likely subtags come from.
pub fn cldr_version() -> &'static str {
    data::CLDR_VERSION
}

#[cfg(test)]
mod tests {
    #[test]
    fn reports_versions() {
        assert_eq!(super::VERSION, "0.1.0");
        assert_eq!(super::iana_file_date(), "2026-12-19");
        assert_eq!(super::cldr_version(), "49.1.0");
    }
}
