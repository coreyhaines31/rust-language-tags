# rust-language-tags

A Rust library and CLI that parses and canonicalizes BCP 47 language tags (RFC 5646), such as `en-US`, `zh-Hant-TW` or `sr-Latn-RS`. It reports the English names of the language, script and region, and adds or removes likely subtags.

This is the Rust version of [blood-language-tags](https://github.com/coreyhaines31/blood-language-tags), with the same behavior, data, CLI commands and output. There is also a Go version, [go-language-tags](https://github.com/coreyhaines31/go-language-tags).

It is a library first: other Rust code depends on the `langtag` crate. The `langtag` CLI is a thin wrapper around it. All data is compiled into the library, so it makes no network calls and reads no files at run time.

## What it does

- **Parse** a tag into language, extlangs, script, region, variants, extensions and private use, following the RFC 5646 grammar. Grandfathered tags such as `i-klingon` are recognized whole. Malformed tags are refused with a problem code, the subtag at fault and its offset: `en--US`, `a`, `en_US`, `en-US-Latn`, duplicate variants or extension singletons, and tags longer than 255 characters.
- **Canonicalize** a tag (RFC 5646 section 4.5) with the IANA Language Subtag Registry: canonical case, extensions sorted by singleton, and registry replacements. The library reports each replacement it makes.
- **Name** languages, scripts, regions and variants in English, using CLDR names and falling back to the IANA description.
- **Check validity**: every subtag is registered (or in a private-use range), an extlang follows its registered prefix, and extension singletons are registered (`t` and `u`). It also gives advice on deprecated subtags and on variants used without their registered prefix.
- **Add and remove likely subtags** with the CLDR likelySubtags data (UTS #35). For example, `zh-TW` becomes `zh-Hant-TW`, `und-RU` becomes `ru-Cyrl-RU`, and `zh-Hant-TW` minimizes to `zh-TW`.

### Registry mappings covered

`canonicalize` applies every mapping in the bundled registry that has a Preferred-Value:

| Kind | Count | Examples |
|---|---|---|
| Grandfathered tags | the 21 of 26 that have a Preferred-Value; `i-default`, `i-enochian`, `i-mingo`, `zh-min` and `cel-gaulish` are kept | `zh-hakka` → `hak`, `i-klingon` → `tlh`, `art-lojban` → `jbo`, `en-GB-oed` → `en-GB-oxendict` |
| Redundant tags | the 25 of 67 that have a Preferred-Value, even when extensions or private use follow; the rest, such as `zh-Hant`, are already canonical | `sgn-BR` → `bzs`, `zh-cmn-Hans` → `cmn-Hans`, `sgn-US-u-co-phonebk` → `ase-u-co-phonebk` |
| Extlangs | all, when the language matches the extlang's Prefix | `zh-yue` → `yue`, `ar-aao` → `aao` |
| Language subtags | all 112 with a Preferred-Value | `iw` → `he`, `in` → `id`, `ji` → `yi`, `jw` → `jv`, `mo` → `ro` |
| Region subtags | all six | `BU` → `MM`, `DD` → `DE`, `FX` → `FR`, `TP` → `TL`, `YD` → `YE`, `ZR` → `CD` |
| Variant subtags | the one there is | `heploc` → `alalc97` |

The registry has no script replacements. Subtags with no Preferred-Value, such as `no`, `sh` and `tl`, are kept.

## Build

You need Rust 1.85 or newer.

```sh
cargo build --release
cargo test
sh tools/smoke.sh ./target/release/langtag
```

The binary is `target/release/langtag`. Copy it anywhere: the data is compiled in.

The crate has no dependencies beyond the Rust standard library. JSON output is written by a small built-in writer.

## Use the library

Add the crate from this repository to your `Cargo.toml`:

```toml
[dependencies]
langtag = { git = "https://github.com/coreyhaines31/rust-language-tags" }
```

```rust
fn main() -> Result<(), langtag::BadTag> {
    let t = langtag::parse("zh-Hant-TW")?;
    assert!(t.language == "zh" && t.script == "Hant" && t.region == "TW");

    assert_eq!(langtag::canonical("EN-latn-us")?, "en-Latn-US");
    assert_eq!(langtag::canonical("iw")?, "he");
    assert_eq!(langtag::canonical("zh-hakka")?, "hak");

    let info = langtag::info("sr-Latn-RS")?;
    assert_eq!(info.display_name, "Serbian (Latin, Serbia)");

    assert_eq!(langtag::language_name("de"), Some("German"));
    assert_eq!(langtag::script_name("Cyrl"), Some("Cyrillic"));

    let max = langtag::maximize(&langtag::parse("zh-TW")?).unwrap_or_default();
    assert_eq!(max.to_string(), "zh-Hant-TW");

    if let Err(e) = langtag::parse("en_US") {
        assert_eq!(e.problem.code(), "bad_character");
    }
    Ok(())
}
```

The main functions:

| Function | Returns |
|---|---|
| `langtag::parse(&str) -> Result<Tag, BadTag>` (also `str::parse::<Tag>()`) | subtags in canonical case, with no mappings applied |
| `langtag::is_well_formed(&str) -> bool` | whether `parse` succeeds |
| `Tag`'s `Display` (`tag.to_string()`) | the tag as a string |
| `langtag::canonicalize(&Tag) -> Canonical` | the canonical tag and a `Vec<Change>` of replacements |
| `langtag::canonical(&str) -> Result<String, BadTag>` | parse, then the canonical tag as a string |
| `langtag::language_name`, `script_name`, `region_name`, `variant_name` | `Option<&'static str>` English name for a subtag (any case) |
| `langtag::display_name(&Tag) -> String` | such as `German (Switzerland, Traditional German orthography)` |
| `langtag::check(&Tag) -> Vec<Issue>`, `langtag::is_valid(&Tag) -> bool` | registry checks |
| `langtag::maximize(&Tag)`, `langtag::minimize(&Tag)` | `Option<Tag>` with likely subtags added or removed |
| `langtag::describe(&Tag) -> Info`, `langtag::info(&str) -> Result<Info, BadTag>` | all of the above at once |
| `langtag::iana::find_language`, `find_extlang`, `find_script`, `find_region`, `find_variant`, `find_legacy` | `Option<langtag::iana::Record>` raw registry entries |

`BadTag` implements `Display` and `std::error::Error`; its message is the same text the CLI prints.

## Use the CLI

```
langtag parse TAG [--json]      split TAG into its subtags
langtag canonical TAG [--json]  canonical form, with IANA registry mappings applied
langtag info TAG [--json]       canonical form, English names, likely subtags, registry checks
langtag validate TAG [--json]   exit 0 when TAG is valid under the IANA registry, else 1
langtag maximize TAG [--json]   add likely subtags (CLDR)
langtag minimize TAG [--json]   remove likely subtags (CLDR)
langtag version [--json]        library and data versions
langtag --help
```

Exit status is **0** for success, **1** for a malformed or invalid tag (or when maximize or minimize has no result), and **2** for a usage error such as an unknown command or option, or a missing or extra tag. With `--json`, every result and error is one JSON object on stdout. Without it, errors go to stderr.

```console
$ langtag parse zh-Hant-TW
tag:             zh-Hant-TW
kind:            langtag
language:        zh
script:          Hant
region:          TW

$ langtag canonical EN-latn-us
en-Latn-US

$ langtag info sr-Latn-RS
tag:             sr-Latn-RS
canonical:       sr-Latn-RS
name:            Serbian (Latin, Serbia)
language:        sr (Serbian)
script:          Latn (Latin)
region:          RS (Serbia)
maximized:       sr-Latn-RS
minimized:       sr-Latn
valid:           yes

$ langtag parse zh-Hant-TW --json
{"ok":true,"input":"zh-Hant-TW","parsed":{"tag":"zh-Hant-TW","kind":"langtag","language":"zh","extlangs":[],"script":"Hant","region":"TW","variants":[],"extensions":[],"private_use":[]}}

$ langtag canonical zh-hakka --json
{"ok":true,"input":"zh-hakka","canonical":"hak","changes":[{"kind":"grandfathered","from":"zh-hakka","to":"hak"}]}

$ langtag parse en_US --json; echo "exit $?"
{"ok":false,"error":"bad_character","message":"'_' at offset 2 is not allowed; separate subtags with '-'","input":"en_US","subtag":"_","index":2}
exit 1
```

## Limits of v1

- Underscores are refused (`en_US`). Convert them to `-` before parsing if your input uses them.
- Tags longer than 255 characters are refused. RFC 5646 sets no limit.
- Extension contents are not validated. The `u` and `t` subtags (such as `u-ca-gregory`) are parsed and lowercased, but their keys and values are not checked against CLDR, and no Unicode locale canonicalization (UTS #35 Annex C) is done. For example, CLDR aliases such as `sh` → `sr-Latn` are not applied, because the IANA registry gives `sh` no Preferred-Value.
- Suppress-Script is reported but not applied: `en-Latn` stays `en-Latn`. The extlang form (RFC 5646 section 4.5, "extlang form") is not offered.
- Names are English only. Compound CLDR names such as "American English" for `en-US` are not used; `display_name` builds "English (United States)".
- `maximize` returns nothing for private-use-only tags, for grandfathered tags with no Preferred-Value, and for languages CLDR has no likely subtags for.
- The CLI takes one tag per call.
- The data is a snapshot. Rerun the generator to update it (see below).

## Data

The data is compiled into the library from the TSV files in [`langtag/data`](langtag/data): six IANA tables (`iana-*.tsv`) and five CLDR tables (`cldr-*.tsv`). Each file is sorted by its first field, with tab-separated fields, and the library binary-searches it. The files total about 330 KB. They hold the same rows, byte for byte, as the tables in `langtag/data/iana.blood` and `cldr.blood` of blood-language-tags, and a test checks each file's row count and hash. Their sources and licenses are recorded in [`langtag/data/NOTICE`](langtag/data/NOTICE) and [`langtag/data/DATA-LICENSE`](langtag/data/DATA-LICENSE). The data keeps its own license and is not covered by this project's MIT license.

| Files | Source | Version | License |
|---|---|---|---|
| `iana-*.tsv` | [IANA Language Subtag Registry](https://www.iana.org/assignments/language-subtag-registry/language-subtag-registry) | File-Date 2026-12-19 | Public domain under CC0 1.0, per the [IANA and IETF joint statement](https://www.iana.org/help/licensing-terms) of 10 November 2021 |
| `cldr-*.tsv` | [Unicode CLDR](https://github.com/unicode-org/cldr-json/tree/49.1.0) English language, script, territory and variant names, and `likelySubtags.json` | CLDR 49.1.0 | [Unicode License v3](https://www.unicode.org/license.txt) (SPDX `Unicode-3.0`) |

No ISO standards text is included. Private-use ranges (`qaa..qtz`, `Qaaa..Qabx`, `QM..QZ`, `XA..XZ`) are encoded as rules in code.

To update the data:

```sh
sh tools/fetch_data.sh       # downloads into .cache/upstream (needs the network)
python3 tools/gen_data.py    # rewrites langtag/data/*.tsv and the versions in src/data.rs
cargo test
```

The generator prints each file's row count and hash; copy them into the data test in `src/data.rs`. Change the CLDR release in both scripts together, and update the versions in `NOTICE` and this README.

## License

MIT. Copyright (c) 2026 Corey Haines. See [LICENSE](LICENSE). The bundled data keeps its own licenses, listed above.

## Other Rust base libraries

- [rust-currency](https://github.com/coreyhaines31/rust-currency): looks up ISO 4217 currencies and their minor units, and rounds and formats an amount for a locale
- [rust-countries](https://github.com/coreyhaines31/rust-countries): normalizes country names and codes to ISO 3166 codes and lists states and provinces
- [rust-units](https://github.com/coreyhaines31/rust-units): converts and formats length, mass, volume, temperature, and data sizes
- [rust-holidays](https://github.com/coreyhaines31/rust-holidays): checks public holidays and business days for a country and adds a number of business days
- [rust-recurrence](https://github.com/coreyhaines31/rust-recurrence): parses an iCalendar RRULE and lists the dates it produces
- [rust-file-types](https://github.com/coreyhaines31/rust-file-types): identifies a file from its leading bytes and extension and returns the MIME type
- [rust-slugs](https://github.com/coreyhaines31/rust-slugs): turns a title into a URL slug, including accents and non-Latin scripts
- [rust-cron](https://github.com/coreyhaines31/rust-cron): parses a cron expression and returns the next run times
- [rust-test-data](https://github.com/coreyhaines31/rust-test-data): generates fake names, emails, addresses, and dates from a seed
