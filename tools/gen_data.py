#!/usr/bin/env python3
"""Regenerates langtag/data/*.tsv from upstream data.

    sh tools/fetch_data.sh            # downloads into .cache/upstream
    python3 tools/gen_data.py         # writes langtag/data/iana-*.tsv and cldr-*.tsv

Each table is one TSV file: lines sorted by their first field (byte order), fields
separated by tabs. src/data.rs compiles them in and binary-searches them at run time.
The script also updates the File-Date and CLDR version in src/data.rs and prints the
row count and FNV-1a hash of each file for the data check in src/data.rs.
"""
import json
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SRC = sys.argv[1] if len(sys.argv) > 1 else os.path.join(ROOT, ".cache", "upstream")
OUT = os.path.join(ROOT, "langtag", "data")
CLDR_RELEASE = "49.1.0"  # keep in step with tools/fetch_data.sh


def read_registry(path):
    """Returns (file_date, records); each record maps a field name to a list of values."""
    with open(path, encoding="utf-8") as f:
        text = f.read()
    chunks = text.split("\n%%\n")
    file_date = chunks[0].strip().split(":", 1)[1].strip()
    records = []
    for chunk in chunks[1:]:
        rec = {}
        last = None
        for line in chunk.split("\n"):
            if not line.strip():
                continue
            if line.startswith(" ") and last:
                rec[last][-1] += " " + line.strip()
                continue
            name, value = line.split(":", 1)
            last = name.strip()
            rec.setdefault(last, []).append(value.strip())
        records.append(rec)
    return file_date, records


def first(rec, name):
    return rec.get(name, [""])[0]


def clean(s):
    if "\t" in s or "\n" in s or "\r" in s:
        raise ValueError("unexpected character in %r" % s)
    return s


def table(rows):
    rows = sorted(rows, key=lambda r: r[0].encode("utf-8"))
    keys = [r[0] for r in rows]
    if len(keys) != len(set(keys)):
        dupes = sorted(k for k in set(keys) if keys.count(k) > 1)
        raise ValueError("duplicate keys: %s" % dupes[:10])
    return "\n".join("\t".join(clean(c) for c in r) for r in rows)


def write_table(name, rows):
    text = table(rows) + "\n"
    write(name, text)
    h = 0xCBF29CE484222325
    for b in text.encode("utf-8"):
        h = ((h ^ b) * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    print("  %-24s %5d rows  0x%016x" % (name, len(rows), h))


def flags(rec):
    return "d" if "Deprecated" in rec else ""


def gen_iana():
    file_date, records = read_registry(os.path.join(SRC, "language-subtag-registry"))
    lang, ext, script, region, variant, legacy = [], [], [], [], [], []
    for rec in records:
        kind = first(rec, "Type")
        desc = first(rec, "Description")
        pref = first(rec, "Preferred-Value")
        sub = first(rec, "Subtag")
        if ".." in sub:
            continue  # private-use ranges are rules in src/iana.rs
        if kind == "language":
            lang.append([sub.lower(), desc, pref, first(rec, "Suppress-Script"), first(rec, "Macrolanguage"), flags(rec)])
        elif kind == "extlang":
            ext.append([sub.lower(), desc, pref, first(rec, "Prefix"), flags(rec)])
        elif kind == "script":
            script.append([sub[0].upper() + sub[1:].lower(), desc, pref, flags(rec)])
        elif kind == "region":
            region.append([sub.upper(), desc, pref, flags(rec)])
        elif kind == "variant":
            variant.append([sub.lower(), desc, pref, " ".join(rec.get("Prefix", [])), flags(rec)])
        elif kind in ("grandfathered", "redundant"):
            tag = first(rec, "Tag")
            legacy.append([tag.lower(), tag, kind[0], desc, pref, flags(rec)])
    write_table("iana-languages.tsv", lang)
    write_table("iana-extlangs.tsv", ext)
    write_table("iana-scripts.tsv", script)
    write_table("iana-regions.tsv", region)
    write_table("iana-variants.tsv", variant)
    write_table("iana-legacy.tsv", legacy)
    set_const("IANA_FILE_DATE", file_date)
    return file_date, {k: len(v) for k, v in [("languages", lang), ("extlangs", ext), ("scripts", script), ("regions", region), ("variants", variant), ("legacy", legacy)]}


def names(file, section):
    with open(os.path.join(SRC, file), encoding="utf-8") as f:
        data = json.load(f)["main"]["en"]["localeDisplayNames"][section]
    return data


def gen_cldr():
    langs = names("languages.json", "languages")
    lang_rows = [[k, v] for k, v in langs.items() if "-alt-" not in k and "-" not in k]
    script_rows = [[k, v] for k, v in names("scripts.json", "scripts").items() if "-alt-" not in k]
    region_rows = [[k, v] for k, v in names("territories.json", "territories").items() if "-alt-" not in k]
    variant_rows = [[k.lower(), v] for k, v in names("variants.json", "variants").items() if "-alt-" not in k]
    with open(os.path.join(SRC, "likelySubtags.json"), encoding="utf-8") as f:
        likely_json = json.load(f)["supplemental"]
    version = CLDR_RELEASE
    if not version.startswith(likely_json["version"]["_cldrVersion"] + "."):
        raise ValueError("downloaded CLDR %s, expected %s" % (likely_json["version"]["_cldrVersion"], version))
    likely_rows = [[k, v] for k, v in likely_json["likelySubtags"].items()]
    write_table("cldr-language-names.tsv", lang_rows)
    write_table("cldr-script-names.tsv", script_rows)
    write_table("cldr-region-names.tsv", region_rows)
    write_table("cldr-variant-names.tsv", variant_rows)
    write_table("cldr-likely-subtags.tsv", likely_rows)
    set_const("CLDR_VERSION", version)
    return version, {k: len(v) for k, v in [("languages", lang_rows), ("scripts", script_rows), ("regions", region_rows), ("variants", variant_rows), ("likely", likely_rows)]}


def set_const(name, value):
    """Sets `const NAME: &str = "..."` in src/data.rs."""
    path = os.path.join(ROOT, "src", "data.rs")
    with open(path, encoding="utf-8") as f:
        code = f.read()
    code, n = re.subn(r'(const %s: &str = ")[^"]*(")' % name, r"\g<1>%s\g<2>" % value, code)
    if n != 1:
        raise ValueError("%s not found in src/data.rs" % name)
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        f.write(code)


def write(name, text):
    with open(os.path.join(OUT, name), "w", encoding="utf-8", newline="\n") as f:
        f.write(text)


if __name__ == "__main__":
    os.makedirs(OUT, exist_ok=True)
    print("IANA", *gen_iana())
    print("CLDR", *gen_cldr())
