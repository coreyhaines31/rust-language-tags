//! Parsing BCP 47 language tags (RFC 5646).

use std::fmt;
use std::str::FromStr;

/// The longest tag [`parse`] accepts, in bytes. RFC 5646 sets no limit but asks
/// implementations to handle at least 35 characters; 255 leaves room for long
/// extension and private-use sequences.
pub const MAX_TAG_LEN: usize = 255;

/// Which production of the RFC 5646 grammar a tag matched.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Kind {
    /// A normal tag: language, then optional extlangs, script, region, variants,
    /// extensions and private use.
    #[default]
    LangTag,
    /// A tag made only of private-use subtags, such as `x-private`.
    PrivateUse,
    /// One of the 26 grandfathered tags in the IANA registry, such as `i-klingon`.
    Grandfathered,
}

impl Kind {
    /// A stable code for the kind: "langtag", "privateuse" or "grandfathered".
    pub fn code(self) -> &'static str {
        match self {
            Kind::LangTag => "langtag",
            Kind::PrivateUse => "privateuse",
            Kind::Grandfathered => "grandfathered",
        }
    }
}

/// An extension sequence: a singleton such as `u` and the subtags after it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Extension {
    pub singleton: String,
    pub subtags: Vec<String>,
}

/// A parsed language tag. Every subtag is stored in the case RFC 5646 recommends:
/// lowercase language, extlangs and variants, title-case script, uppercase region,
/// and lowercase extensions and private use. Empty strings and empty lists mean
/// the tag has no such subtag.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Tag {
    pub kind: Kind,
    pub language: String,
    pub extlangs: Vec<String>,
    pub script: String,
    pub region: String,
    pub variants: Vec<String>,
    pub extensions: Vec<Extension>,
    /// The subtags after `x`, without the `x`.
    pub private_use: Vec<String>,
    /// For a grandfathered tag, the tag as the IANA registry writes it.
    pub grandfathered: String,
}

/// Why a tag is not well-formed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Problem {
    Empty,
    TooLong,
    BadCharacter,
    EmptySubtag,
    SubtagTooLong,
    BadLanguage,
    UnexpectedSubtag,
    DuplicateVariant,
    DuplicateSingleton,
    EmptyExtension,
    EmptyPrivateUse,
}

impl Problem {
    /// A stable snake_case code for the problem, for JSON output and logs.
    pub fn code(self) -> &'static str {
        match self {
            Problem::Empty => "empty",
            Problem::TooLong => "too_long",
            Problem::BadCharacter => "bad_character",
            Problem::EmptySubtag => "empty_subtag",
            Problem::SubtagTooLong => "subtag_too_long",
            Problem::BadLanguage => "bad_language",
            Problem::UnexpectedSubtag => "unexpected_subtag",
            Problem::DuplicateVariant => "duplicate_variant",
            Problem::DuplicateSingleton => "duplicate_singleton",
            Problem::EmptyExtension => "empty_extension",
            Problem::EmptyPrivateUse => "empty_private_use",
        }
    }
}

/// The error [`parse`] returns for a malformed tag.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct BadTag {
    pub problem: Problem,
    /// The subtag or character at fault, or "" when the whole tag is at fault.
    pub subtag: String,
    /// The byte offset in the input where `subtag` starts.
    pub index: usize,
}

impl BadTag {
    fn new(problem: Problem, subtag: &str, index: usize) -> BadTag {
        BadTag {
            problem,
            subtag: subtag.to_string(),
            index,
        }
    }

    /// A one-line English explanation of the failure (the same text as `Display`).
    pub fn message(&self) -> String {
        self.to_string()
    }
}

impl fmt::Display for BadTag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (s, i) = (&self.subtag, self.index);
        match self.problem {
            Problem::Empty => write!(f, "the tag is empty"),
            Problem::TooLong => write!(f, "the tag is longer than {MAX_TAG_LEN} characters"),
            Problem::BadCharacter if s == "_" => write!(
                f,
                "'_' at offset {i} is not allowed; separate subtags with '-'"
            ),
            Problem::BadCharacter => write!(
                f,
                "character '{s}' at offset {i} is not allowed; use ASCII letters, digits and '-'"
            ),
            Problem::EmptySubtag => write!(
                f,
                "empty subtag at offset {i} (two '-' in a row, or a '-' at either end)"
            ),
            Problem::SubtagTooLong => write!(f, "subtag '{s}' is longer than 8 characters"),
            Problem::BadLanguage => {
                write!(f, "'{s}' is not a language subtag (2 to 8 letters) or 'x'")
            }
            Problem::UnexpectedSubtag => write!(f, "subtag '{s}' at offset {i} is out of place"),
            Problem::DuplicateVariant => write!(f, "variant '{s}' appears twice"),
            Problem::DuplicateSingleton => write!(f, "extension '{s}' appears twice"),
            Problem::EmptyExtension => write!(f, "extension '{s}' has no subtags"),
            Problem::EmptyPrivateUse => write!(f, "'x' has no private-use subtags after it"),
        }
    }
}

impl std::error::Error for BadTag {}

/// Parses a BCP 47 language tag (RFC 5646) into its subtags.
///
/// Matching is case-insensitive and the result is stored in canonical case,
/// but no registry mapping is applied: `parse("iw")` keeps `iw`. Use
/// [`canonicalize`](crate::canonicalize) for that. Separators must be `-`;
/// `en_US` is refused. Duplicate variants or extension singletons are
/// refused, as RFC 5646 section 2.2.9 requires of valid tags.
pub fn parse(input: &str) -> Result<Tag, BadTag> {
    if input.is_empty() {
        return Err(BadTag::new(Problem::Empty, "", 0));
    }
    if input.len() > MAX_TAG_LEN {
        return Err(BadTag::new(Problem::TooLong, "", 0));
    }
    if let Some((i, c)) = input
        .char_indices()
        .find(|&(_, c)| !(c.is_ascii_alphanumeric() || c == '-'))
    {
        return Err(BadTag::new(Problem::BadCharacter, &c.to_string(), i));
    }
    let lower = input.to_ascii_lowercase();
    let mut parts = Vec::new();
    let mut at = 0;
    for p in lower.split('-') {
        if p.is_empty() {
            return Err(BadTag::new(Problem::EmptySubtag, "", at));
        }
        if p.len() > 8 {
            return Err(BadTag::new(Problem::SubtagTooLong, p, at));
        }
        parts.push((p, at));
        at += p.len() + 1;
    }
    if let Some(r) = crate::iana::find_legacy(&lower) {
        if r.kind == "grandfathered" {
            // Regular grandfathered tags such as zh-hakka also fit the langtag
            // grammar; keep their subtags too. Irregular ones such as i-klingon do not.
            let t = parse_parts(&parts).unwrap_or_default();
            return Ok(Tag {
                kind: Kind::Grandfathered,
                grandfathered: r.subtag,
                ..t
            });
        }
    }
    parse_parts(&parts)
}

/// Parses the lowercase, non-empty subtags (with their offsets) of a tag that
/// is not grandfathered.
fn parse_parts(parts: &[(&str, usize)]) -> Result<Tag, BadTag> {
    let n = parts.len();
    let at = |i: usize| parts[i].0;
    let unexpected = |i: usize, problem| Err(BadTag::new(problem, parts[i].0, parts[i].1));
    let first = at(0);
    if first == "x" {
        return Ok(Tag {
            kind: Kind::PrivateUse,
            private_use: private_use_after(parts, 0)?,
            ..Tag::default()
        });
    }
    if !(first.len() >= 2 && is_alpha(first)) {
        return unexpected(0, Problem::BadLanguage);
    }
    let mut t = Tag {
        language: first.to_string(),
        ..Tag::default()
    };
    let mut i = 1;
    if first.len() <= 3 {
        while i < n && t.extlangs.len() < 3 && at(i).len() == 3 && is_alpha(at(i)) {
            t.extlangs.push(at(i).to_string());
            i += 1;
        }
    }
    if i < n && at(i).len() == 4 && is_alpha(at(i)) {
        t.script = crate::title_case(at(i));
        i += 1;
    }
    if i < n && ((at(i).len() == 2 && is_alpha(at(i))) || (at(i).len() == 3 && is_digits(at(i)))) {
        t.region = at(i).to_ascii_uppercase();
        i += 1;
    }
    while i < n && is_variant(at(i)) {
        if t.variants.iter().any(|v| v == at(i)) {
            return unexpected(i, Problem::DuplicateVariant);
        }
        t.variants.push(at(i).to_string());
        i += 1;
    }
    while i < n && at(i).len() == 1 && at(i) != "x" {
        let start = i;
        let singleton = at(i);
        if t.extensions.iter().any(|e| e.singleton == singleton) {
            return unexpected(i, Problem::DuplicateSingleton);
        }
        i += 1;
        let mut subtags = Vec::new();
        while i < n && at(i).len() >= 2 {
            subtags.push(at(i).to_string());
            i += 1;
        }
        if subtags.is_empty() {
            return unexpected(start, Problem::EmptyExtension);
        }
        t.extensions.push(Extension {
            singleton: singleton.to_string(),
            subtags,
        });
    }
    if i < n && at(i) == "x" {
        t.private_use = private_use_after(parts, i)?;
        i = n;
    }
    if i < n {
        return unexpected(i, Problem::UnexpectedSubtag);
    }
    Ok(t)
}

/// The private-use subtags after the `x` at `parts[x]`; there must be at least one.
fn private_use_after(parts: &[(&str, usize)], x: usize) -> Result<Vec<String>, BadTag> {
    if x + 1 >= parts.len() {
        return Err(BadTag::new(Problem::EmptyPrivateUse, "x", parts[x].1));
    }
    Ok(parts[x + 1..].iter().map(|p| p.0.to_string()).collect())
}

impl Tag {
    /// The subtags in order, without applying any registry mapping. A
    /// grandfathered tag is the single tag the registry writes.
    fn subtags(&self) -> Vec<&str> {
        if self.kind == Kind::Grandfathered {
            return vec![self.grandfathered.as_str()];
        }
        let mut parts = Vec::new();
        if !self.language.is_empty() {
            parts.push(self.language.as_str());
        }
        parts.extend(self.extlangs.iter().map(String::as_str));
        if !self.script.is_empty() {
            parts.push(&self.script);
        }
        if !self.region.is_empty() {
            parts.push(&self.region);
        }
        parts.extend(self.variants.iter().map(String::as_str));
        for e in &self.extensions {
            parts.push(&e.singleton);
            parts.extend(e.subtags.iter().map(String::as_str));
        }
        if !self.private_use.is_empty() {
            parts.push("x");
            parts.extend(self.private_use.iter().map(String::as_str));
        }
        parts
    }
}

/// Formats the tag with canonical case, without applying any registry mapping.
impl fmt::Display for Tag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.subtags().join("-"))
    }
}

impl FromStr for Tag {
    type Err = BadTag;

    fn from_str(s: &str) -> Result<Tag, BadTag> {
        parse(s)
    }
}

/// True when `input` is a well-formed BCP 47 tag.
pub fn is_well_formed(input: &str) -> bool {
    parse(input).is_ok()
}

/// `latn` -> `Latn`: the first byte in ASCII uppercase, the rest in ASCII lowercase.
pub fn title_case(s: &str) -> String {
    let mut out = s.to_ascii_lowercase();
    if let Some(first) = out.get_mut(0..1) {
        first.make_ascii_uppercase();
    }
    out
}

fn is_alpha(s: &str) -> bool {
    s.bytes().all(|b| b.is_ascii_alphabetic())
}

fn is_digits(s: &str) -> bool {
    s.bytes().all(|b| b.is_ascii_digit())
}

/// variant = 5*8alphanum / (DIGIT 3alphanum); the caller checked the characters.
fn is_variant(s: &str) -> bool {
    s.len() >= 5 || (s.len() == 4 && s.as_bytes()[0].is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn problem_of(input: &str) -> Option<Problem> {
        parse(input).err().map(|e| e.problem)
    }

    fn strs(v: &[String]) -> Vec<&str> {
        v.iter().map(String::as_str).collect()
    }

    #[test]
    fn parses_language_and_region() {
        let t = parse("en-US").unwrap();
        assert_eq!(t.kind, Kind::LangTag);
        assert_eq!(t.language, "en");
        assert_eq!(t.region, "US");
        assert_eq!(t.script, "");
        assert_eq!(t.to_string(), "en-US");
    }

    #[test]
    fn parses_language_and_script() {
        let t = parse("zh-Hant").unwrap();
        assert_eq!(
            (t.language.as_str(), t.script.as_str(), t.region.as_str()),
            ("zh", "Hant", "")
        );
    }

    #[test]
    fn parses_language_script_and_region() {
        let t = parse("zh-Hant-TW").unwrap();
        assert_eq!(
            (t.language.as_str(), t.script.as_str(), t.region.as_str()),
            ("zh", "Hant", "TW")
        );
        let s = parse("sr-Latn-RS").unwrap();
        assert_eq!(
            (s.language.as_str(), s.script.as_str(), s.region.as_str()),
            ("sr", "Latn", "RS")
        );
    }

    #[test]
    fn parses_a_un_m49_numeric_region() {
        let t = parse("es-419").unwrap();
        assert_eq!(t.language, "es");
        assert_eq!(t.region, "419");
    }

    #[test]
    fn parses_a_variant() {
        let t = parse("de-CH-1901").unwrap();
        assert_eq!(t.region, "CH");
        assert_eq!(strs(&t.variants), ["1901"]);
        assert_eq!(t.to_string(), "de-CH-1901");
    }

    #[test]
    fn parses_private_use_after_a_language() {
        let t = parse("en-US-x-twain").unwrap();
        assert_eq!(t.kind, Kind::LangTag);
        assert_eq!(t.region, "US");
        assert_eq!(strs(&t.private_use), ["twain"]);
        assert_eq!(t.to_string(), "en-US-x-twain");
    }

    #[test]
    fn parses_a_private_use_only_tag() {
        let t = parse("x-private").unwrap();
        assert_eq!(t.kind, Kind::PrivateUse);
        assert_eq!(t.language, "");
        assert_eq!(strs(&t.private_use), ["private"]);
        assert_eq!(t.to_string(), "x-private");
    }

    #[test]
    fn parses_extlangs() {
        let t = parse("zh-yue-HK").unwrap();
        assert_eq!(t.language, "zh");
        assert_eq!(strs(&t.extlangs), ["yue"]);
        assert_eq!(t.region, "HK");
        assert_eq!(
            strs(&parse("zh-yue-cmn-wuu").unwrap().extlangs),
            ["yue", "cmn", "wuu"]
        );
    }

    #[test]
    fn parses_extensions_in_order_of_appearance() {
        let t = parse("de-u-co-phonebk-a-foo-x-a-b").unwrap();
        assert_eq!(t.extensions.len(), 2);
        assert_eq!(t.extensions[0].singleton, "u");
        assert_eq!(strs(&t.extensions[0].subtags), ["co", "phonebk"]);
        assert_eq!(t.extensions[1].singleton, "a");
        assert_eq!(strs(&t.private_use), ["a", "b"]);
    }

    #[test]
    fn parses_every_field_at_once() {
        let t = parse("sl-Latn-IT-rozaj-biske-1994-t-en-u-ca-gregory-x-mine").unwrap();
        assert_eq!(
            (t.language.as_str(), t.script.as_str(), t.region.as_str()),
            ("sl", "Latn", "IT")
        );
        assert_eq!(strs(&t.variants), ["rozaj", "biske", "1994"]);
        assert_eq!(t.extensions.len(), 2);
        assert_eq!(strs(&t.private_use), ["mine"]);
    }

    #[test]
    fn parses_a_long_language_subtag_and_a_digit_led_variant() {
        let t = parse("abcdefgh-0abc").unwrap();
        assert_eq!(t.language, "abcdefgh");
        assert_eq!(strs(&t.variants), ["0abc"]);
        // Only languages of two or three letters take extlangs.
        assert_eq!(problem_of("abcd-efg"), Some(Problem::UnexpectedSubtag));
    }

    #[test]
    fn normalizes_case_while_parsing() {
        assert_eq!(parse("EN-latn-us").unwrap().to_string(), "en-Latn-US");
        assert_eq!(
            parse("SR-cYRL-rs-X-PRIV").unwrap().to_string(),
            "sr-Cyrl-RS-x-priv"
        );
        assert_eq!(
            parse("DE-U-CO-PHONEBK").unwrap().to_string(),
            "de-u-co-phonebk"
        );
        assert_eq!("EN-us".parse::<Tag>().unwrap().to_string(), "en-US");
    }

    #[test]
    fn parses_irregular_grandfathered_tags_whole() {
        let t = parse("I-KLINGON").unwrap();
        assert_eq!(t.kind, Kind::Grandfathered);
        assert_eq!(t.grandfathered, "i-klingon");
        assert_eq!(t.language, "");
        assert_eq!(t.to_string(), "i-klingon");
        let g = parse("en-gb-oed").unwrap();
        assert_eq!(g.kind, Kind::Grandfathered);
        assert_eq!(g.to_string(), "en-GB-oed");
        assert_eq!(parse("sgn-be-fr").unwrap().to_string(), "sgn-BE-FR");
    }

    #[test]
    fn parses_regular_grandfathered_tags_with_their_subtags() {
        let t = parse("zh-hakka").unwrap();
        assert_eq!(t.kind, Kind::Grandfathered);
        assert_eq!(t.language, "zh");
        assert_eq!(strs(&t.variants), ["hakka"]);
    }

    #[test]
    fn does_not_treat_redundant_tags_as_grandfathered() {
        let t = parse("sgn-BR").unwrap();
        assert_eq!(t.kind, Kind::LangTag);
        assert_eq!(t.grandfathered, "");
    }

    #[test]
    fn refuses_malformed_tags() {
        use Problem::*;
        let cases = [
            ("", Empty),
            ("en--US", EmptySubtag),
            ("-en", EmptySubtag),
            ("en-", EmptySubtag),
            ("a", BadLanguage),
            ("1234", BadLanguage),
            ("a-DE", BadLanguage),
            ("en_US", BadCharacter),
            ("en US", BadCharacter),
            ("en-ÜS", BadCharacter),
            ("abcdefghi", SubtagTooLong),
            ("en-US-abcdefghi", SubtagTooLong),
            ("en-a", EmptyExtension),
            ("en-a-x-foo", EmptyExtension),
            ("en-a-b", EmptyExtension),
            ("en-x", EmptyPrivateUse),
            ("x", EmptyPrivateUse),
            ("de-1901-1901", DuplicateVariant),
            ("en-u-ca-gregory-u-nu-latn", DuplicateSingleton),
            ("en-US-Latn", UnexpectedSubtag),
            ("en-US-US", UnexpectedSubtag),
            ("en-abcd-abcd", UnexpectedSubtag),
            ("zh-yue-cmn-wuu-gan", UnexpectedSubtag),
            ("abcd-efg", UnexpectedSubtag),
        ];
        for (input, problem) in cases {
            assert_eq!(problem_of(input), Some(problem), "{input:?}");
        }
    }

    #[test]
    fn refuses_a_tag_that_is_too_long() {
        let s = format!("en-u{}", "-abc".repeat(70));
        assert!(s.len() > MAX_TAG_LEN);
        assert_eq!(problem_of(&s), Some(Problem::TooLong));
        // 255 bytes is still accepted.
        let ok = format!("en-u{}-ab", "-abc".repeat(62));
        assert_eq!(ok.len(), MAX_TAG_LEN);
        assert!(is_well_formed(&ok));
        assert_eq!(problem_of(&format!("{ok}c")), Some(Problem::TooLong));
    }

    #[test]
    fn reports_where_the_problem_is() {
        let e = parse("en-US-Latn").unwrap_err();
        assert_eq!(e.subtag, "latn");
        assert_eq!(e.index, 6);
        assert_eq!(e.problem.code(), "unexpected_subtag");
        assert_eq!(e.message(), "subtag 'latn' at offset 6 is out of place");
        let u = parse("en_US").unwrap_err();
        assert_eq!(u.index, 2);
        assert_eq!(
            u.message(),
            "'_' at offset 2 is not allowed; separate subtags with '-'"
        );
        let w = parse("en-ÜS").unwrap_err();
        assert_eq!((w.subtag.as_str(), w.index), ("Ü", 3));
        assert_eq!(
            w.to_string(),
            "character 'Ü' at offset 3 is not allowed; use ASCII letters, digits and '-'"
        );
        let d = parse("en--US").unwrap_err();
        assert_eq!((d.subtag.as_str(), d.index), ("", 3));
        let x = parse("en-a-x").unwrap_err();
        assert_eq!(
            (x.problem, x.subtag.as_str(), x.index),
            (Problem::EmptyExtension, "a", 3)
        );
        let p = parse("en-US-x").unwrap_err();
        assert_eq!(
            (p.problem, p.subtag.as_str(), p.index),
            (Problem::EmptyPrivateUse, "x", 6)
        );
    }

    #[test]
    fn is_well_formed_answers_without_failing() {
        assert!(is_well_formed("zh-Hant-TW"));
        assert!(!is_well_formed("en--US"));
    }

    #[test]
    fn title_cases() {
        assert_eq!(title_case("latn"), "Latn");
        assert_eq!(title_case("LATN"), "Latn");
        assert_eq!(title_case(""), "");
        assert_eq!(title_case("éA"), "éa");
    }
}
