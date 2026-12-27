#!/bin/sh
# Smoke-tests a built langtag binary: output and exit status of each command.
#   sh tools/smoke.sh ./target/release/langtag
set -u

bin=${1:-./target/release/langtag}
failures=0

# expect STATUS EXPECTED_STDOUT ARGS...
expect() {
    want_status=$1
    want_out=$2
    shift 2
    got_out=$("$bin" "$@" 2>/dev/null)
    got_status=$?
    if [ "$got_status" -ne "$want_status" ] || [ "$got_out" != "$want_out" ]; then
        echo "FAIL: langtag $*" >&2
        echo "  want status $want_status, stdout: $want_out" >&2
        echo "  got  status $got_status, stdout: $got_out" >&2
        failures=$((failures + 1))
    else
        echo "ok: langtag $*"
    fi
}

expect 0 'en-Latn-US' canonical EN-latn-us
expect 0 'he' canonical iw
expect 0 'hak' canonical zh-hakka
expect 0 'zh-Hant-TW' maximize zh-TW
expect 0 'zh-TW' minimize zh-Hant-TW
expect 0 'valid: de-CH-1901' validate de-CH-1901
expect 0 '{"ok":true,"input":"EN-latn-us","canonical":"en-Latn-US","changes":[]}' canonical EN-latn-us --json
expect 1 '' parse en--US
expect 1 '' canonical en_US
expect 1 '' info a
expect 2 '' frob en
expect 2 '' parse

out=$("$bin" parse zh-Hant-TW)
case "$out" in
    *"script:          Hant"*) echo "ok: langtag parse zh-Hant-TW" ;;
    *) echo "FAIL: langtag parse zh-Hant-TW printed: $out" >&2; failures=$((failures + 1)) ;;
esac
out=$("$bin" info sr-Latn-RS --json)
case "$out" in
    *'"display_name":"Serbian (Latin, Serbia)"'*) echo "ok: langtag info sr-Latn-RS --json" ;;
    *) echo "FAIL: langtag info sr-Latn-RS --json printed: $out" >&2; failures=$((failures + 1)) ;;
esac
"$bin" --help >/dev/null || { echo "FAIL: langtag --help" >&2; failures=$((failures + 1)); }

if [ "$failures" -ne 0 ]; then
    echo "$failures smoke check(s) failed" >&2
    exit 1
fi
echo "all smoke checks passed"
