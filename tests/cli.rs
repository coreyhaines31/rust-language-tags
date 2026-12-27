//! Runs the built `langtag` binary and checks stdout, stderr and exit status.

use std::process::Command;

const EXIT_OK: i32 = 0;
const EXIT_BAD_TAG: i32 = 1;
const EXIT_USAGE: i32 = 2;

/// Runs the CLI and returns (exit status, stdout, stderr).
fn cli(args: &[&str]) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_langtag"))
        .args(args)
        .output()
        .expect("run langtag");
    (
        out.status.code().expect("exit status"),
        String::from_utf8(out.stdout).expect("utf-8 stdout"),
        String::from_utf8(out.stderr).expect("utf-8 stderr"),
    )
}

#[test]
fn parse_prints_the_subtags() {
    let (code, out, err) = cli(&["parse", "zh-Hant-TW"]);
    assert_eq!(code, EXIT_OK);
    assert_eq!(
        out,
        "tag:             zh-Hant-TW\nkind:            langtag\nlanguage:        zh\nscript:          Hant\nregion:          TW\n"
    );
    assert_eq!(err, "");
}

#[test]
fn parse_prints_every_kind_of_subtag() {
    let (code, out, _) = cli(&["parse", "sl-Latn-IT-rozaj-biske-t-en-u-ca-gregory-x-mine"]);
    assert_eq!(code, EXIT_OK);
    assert_eq!(
        out,
        "tag:             sl-Latn-IT-rozaj-biske-t-en-u-ca-gregory-x-mine\n\
         kind:            langtag\n\
         language:        sl\n\
         script:          Latn\n\
         region:          IT\n\
         variants:        rozaj biske\n\
         extension:       t-en\n\
         extension:       u-ca-gregory\n\
         private use:     x-mine\n"
    );
    let (_, out, _) = cli(&["parse", "zh-yue-HK"]);
    assert!(out.contains("extlangs:        yue\n"), "{out}");
}

#[test]
fn parse_json_prints_one_object() {
    let (code, out, _) = cli(&["parse", "--json", "en-US-x-twain"]);
    assert_eq!(code, EXIT_OK);
    assert_eq!(
        out,
        r#"{"ok":true,"input":"en-US-x-twain","parsed":{"tag":"en-US-x-twain","kind":"langtag","language":"en","extlangs":[],"script":null,"region":"US","variants":[],"extensions":[],"private_use":["twain"]}}"#
            .to_string()
            + "\n"
    );
    let (_, out, _) = cli(&["parse", "de-u-co-phonebk", "--json"]);
    assert!(
        out.contains(r#""extensions":[{"singleton":"u","subtags":["co","phonebk"]}]"#),
        "{out}"
    );
    let (_, out, _) = cli(&["parse", "i-klingon", "--json"]);
    assert_eq!(
        out,
        r#"{"ok":true,"input":"i-klingon","parsed":{"tag":"i-klingon","kind":"grandfathered","language":null,"extlangs":[],"script":null,"region":null,"variants":[],"extensions":[],"private_use":[]}}"#
            .to_string()
            + "\n"
    );
}

#[test]
fn canonical_prints_the_canonical_tag() {
    assert_eq!(cli(&["canonical", "EN-latn-us"]).1, "en-Latn-US\n");
    assert_eq!(cli(&["canonical", "iw"]).1, "he\n");
    let (code, out, _) = cli(&["canonical", "zh-hakka", "--json"]);
    assert_eq!(code, EXIT_OK);
    assert_eq!(
        out,
        "{\"ok\":true,\"input\":\"zh-hakka\",\"canonical\":\"hak\",\"changes\":[{\"kind\":\"grandfathered\",\"from\":\"zh-hakka\",\"to\":\"hak\"}]}\n"
    );
}

#[test]
fn info_prints_names_and_likely_subtags() {
    let (code, out, _) = cli(&["info", "sr-Latn-RS"]);
    assert_eq!(code, EXIT_OK);
    assert_eq!(
        out,
        "tag:             sr-Latn-RS\n\
         canonical:       sr-Latn-RS\n\
         name:            Serbian (Latin, Serbia)\n\
         language:        sr (Serbian)\n\
         script:          Latn (Latin)\n\
         region:          RS (Serbia)\n\
         maximized:       sr-Latn-RS\n\
         minimized:       sr-Latn\n\
         valid:           yes\n"
    );
    let (_, json, _) = cli(&["info", "sr-Latn-RS", "--json"]);
    assert!(json.starts_with("{\"ok\":true,"));
    assert!(json.contains("\"display_name\":\"Serbian (Latin, Serbia)\""));
    assert!(json.contains("\"maximized\":\"sr-Latn-RS\""));
    assert!(json.contains("\"valid\":true"));
}

#[test]
fn info_reports_replacements_variants_and_advice() {
    let (code, out, _) = cli(&["info", "iw-IL-1901"]);
    assert_eq!(code, EXIT_OK);
    assert_eq!(
        out,
        "tag:             iw-IL-1901\n\
         canonical:       he-IL-1901\n\
         replaced:        language iw -> he\n\
         name:            Hebrew (Israel, Traditional German orthography)\n\
         language:        he (Hebrew)\n\
         region:          IL (Israel)\n\
         variant:         1901 (Traditional German orthography)\n\
         suppress script: Hebr\n\
         maximized:       he-Hebr-IL-1901\n\
         minimized:       he-1901\n\
         valid:           yes\n\
         advice:          deprecated iw\n\
         advice:          variant_prefix 1901\n"
    );
    let (_, json, _) = cli(&["info", "zh-hakka", "--json"]);
    assert_eq!(
        json,
        r#"{"ok":true,"input":"zh-hakka","parsed":{"tag":"zh-hakka","kind":"grandfathered","language":"zh","extlangs":[],"script":null,"region":null,"variants":["hakka"],"extensions":[],"private_use":[]},"canonical":"hak","changes":[{"kind":"grandfathered","from":"zh-hakka","to":"hak"}],"display_name":"Hakka Chinese","language_name":"Hakka Chinese","script_name":null,"region_name":null,"variant_names":[],"suppress_script":null,"maximized":"hak-Hans-CN","minimized":"hak","valid":true,"issues":[{"code":"deprecated","subtag":"zh-hakka","error":false}]}"#
            .to_string()
            + "\n"
    );
}

#[test]
fn maximize_and_minimize() {
    assert_eq!(cli(&["maximize", "zh-TW"]).1, "zh-Hant-TW\n");
    assert_eq!(cli(&["minimize", "zh-Hant-TW"]).1, "zh-TW\n");
    assert_eq!(
        cli(&["minimize", "zh-TW", "--json"]).1,
        "{\"ok\":true,\"input\":\"zh-TW\",\"result\":\"zh-TW\"}\n"
    );
    let (code, out, err) = cli(&["maximize", "x-private"]);
    assert_eq!(code, EXIT_BAD_TAG);
    assert_eq!(out, "");
    assert_eq!(err, "langtag: no likely subtags known for 'x-private'\n");
    let (code, out, _) = cli(&["maximize", "x-private", "--json"]);
    assert_eq!(code, EXIT_BAD_TAG);
    assert_eq!(
        out,
        "{\"ok\":false,\"input\":\"x-private\",\"result\":null}\n"
    );
}

#[test]
fn validate_exits_1_for_invalid_tags() {
    let (code, out, _) = cli(&["validate", "de-CH-1901"]);
    assert_eq!(code, EXIT_OK);
    assert_eq!(out, "valid: de-CH-1901\n");
    let (code, out, _) = cli(&["validate", "zzz-Abcd"]);
    assert_eq!(code, EXIT_BAD_TAG);
    assert_eq!(
        out,
        "invalid: zzz-Abcd\n  error unknown_language: zzz\n  error unknown_script: Abcd\n"
    );
    let (code, out, _) = cli(&["validate", "iw", "--json"]);
    assert_eq!(code, EXIT_OK);
    assert_eq!(
        out,
        "{\"ok\":true,\"input\":\"iw\",\"valid\":true,\"issues\":[{\"code\":\"deprecated\",\"subtag\":\"iw\",\"error\":false}]}\n"
    );
    assert_eq!(cli(&["validate", "zzz", "--json"]).0, EXIT_BAD_TAG);
}

#[test]
fn malformed_tags_exit_1() {
    let (code, out, err) = cli(&["parse", "en--US"]);
    assert_eq!(code, EXIT_BAD_TAG);
    assert_eq!(out, "");
    assert_eq!(
        err,
        "langtag: 'en--US' is not a well-formed language tag: empty subtag at offset 3 (two '-' in a row, or a '-' at either end)\n"
    );
    assert_eq!(cli(&["canonical", "en_US"]).0, EXIT_BAD_TAG);
    assert_eq!(cli(&["info", "a"]).0, EXIT_BAD_TAG);
    assert_eq!(cli(&["validate", ""]).0, EXIT_BAD_TAG);
    let (code, out, err) = cli(&["parse", "en_US", "--json"]);
    assert_eq!(code, EXIT_BAD_TAG);
    assert_eq!(
        out,
        "{\"ok\":false,\"error\":\"bad_character\",\"message\":\"'_' at offset 2 is not allowed; separate subtags with '-'\",\"input\":\"en_US\",\"subtag\":\"_\",\"index\":2}\n"
    );
    assert_eq!(err, "");
    let (_, out, _) = cli(&["parse", "", "--json"]);
    assert_eq!(
        out,
        "{\"ok\":false,\"error\":\"empty\",\"message\":\"the tag is empty\",\"input\":\"\",\"subtag\":null,\"index\":0}\n"
    );
}

#[test]
fn json_escapes_quotes_backslashes_and_control_characters() {
    let (code, out, _) = cli(&["parse", "a\"b\\c\u{1}é", "--json"]);
    assert_eq!(code, EXIT_BAD_TAG);
    assert_eq!(
        out,
        "{\"ok\":false,\"error\":\"bad_character\",\"message\":\"character '\\\"' at offset 1 is not allowed; use ASCII letters, digits and '-'\",\"input\":\"a\\\"b\\\\c\\u0001é\",\"subtag\":\"\\\"\",\"index\":1}\n"
    );
    let (_, out, _) = cli(&["parse", "a\tb", "--json"]);
    assert!(out.contains("\"subtag\":\"\\t\""), "{out}");
}

#[test]
fn usage_errors_exit_2() {
    assert_eq!(cli(&[]).0, EXIT_USAGE);
    assert_eq!(cli(&["frob", "en"]).0, EXIT_USAGE);
    assert_eq!(cli(&["parse"]).0, EXIT_USAGE);
    assert_eq!(cli(&["parse", "en", "fr"]).0, EXIT_USAGE);
    assert_eq!(cli(&["parse", "en", "--bogus"]).0, EXIT_USAGE);
    assert_eq!(cli(&["version", "extra"]).0, EXIT_USAGE);
    let (code, out, err) = cli(&["frob", "en"]);
    assert_eq!(code, EXIT_USAGE);
    assert_eq!(out, "");
    assert_eq!(
        err,
        "langtag: unknown command 'frob'\nRun 'langtag --help' for usage.\n"
    );
    assert_eq!(
        cli(&["parse", "en", "--bogus"]).2,
        "langtag: unknown option '--bogus'\nRun 'langtag --help' for usage.\n"
    );
    assert_eq!(
        cli(&["parse"]).2,
        "langtag: 'parse' needs a TAG\nRun 'langtag --help' for usage.\n"
    );
    let (code, out, _) = cli(&["frob", "--json"]);
    assert_eq!(code, EXIT_USAGE);
    assert_eq!(
        out,
        "{\"ok\":false,\"error\":\"usage\",\"message\":\"'frob' needs a TAG\",\"input\":null,\"subtag\":null,\"index\":null}\n"
    );
    let (_, out, _) = cli(&["parse", "en", "fr", "--json"]);
    assert!(out.contains("\"message\":\"too many arguments\""), "{out}");
}

#[test]
fn no_arguments_print_the_help_to_stderr() {
    let (code, out, err) = cli(&[]);
    assert_eq!(code, EXIT_USAGE);
    assert_eq!(out, "");
    assert!(err.starts_with("langtag - parse and canonicalize BCP 47 language tags\n"));
    assert!(err.ends_with("2 usage error.\n\n"));
}

#[test]
fn help_and_version_exit_0() {
    let (code, out, _) = cli(&["--help"]);
    assert_eq!(code, EXIT_OK);
    assert!(out.starts_with("langtag - parse and canonicalize BCP 47 language tags\n"));
    assert!(out.ends_with("2 usage error.\n"));
    assert_eq!(cli(&["parse", "-h"]).0, EXIT_OK);
    assert_eq!(cli(&["help"]).0, EXIT_OK);
    // --help wins over a usage error.
    assert_eq!(cli(&["parse", "--bogus", "-h"]).0, EXIT_OK);
    let (code, out, _) = cli(&["version"]);
    assert_eq!(code, EXIT_OK);
    assert_eq!(
        out,
        "langtag 0.1.0\nIANA Language Subtag Registry, File-Date 2026-12-19\nUnicode CLDR 49.1.0\n"
    );
    assert_eq!(
        cli(&["version", "--json"]).1,
        "{\"ok\":true,\"version\":\"0.1.0\",\"iana_file_date\":\"2026-12-19\",\"cldr_version\":\"49.1.0\"}\n"
    );
}

#[cfg(unix)]
#[test]
fn reads_arguments_that_are_not_utf8() {
    use std::os::unix::ffi::OsStrExt;
    let out = Command::new(env!("CARGO_BIN_EXE_langtag"))
        .arg("parse")
        .arg(std::ffi::OsStr::from_bytes(b"\xffa"))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(EXIT_BAD_TAG));
    assert_eq!(
        String::from_utf8(out.stderr).unwrap(),
        "langtag: '\u{fffd}a' is not a well-formed language tag: character '\u{fffd}' at offset 0 is not allowed; use ASCII letters, digits and '-'\n"
    );
}
