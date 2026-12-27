#!/bin/sh
# Downloads the upstream data that tools/gen_data.py reads.
# Run it only when updating the bundled data; builds and tests never touch the network.
#
#   sh tools/fetch_data.sh [DIR]    # default DIR: .cache/upstream
set -eu

dir=${1:-.cache/upstream}
cldr_version=49.1.0
cldr="https://raw.githubusercontent.com/unicode-org/cldr-json/$cldr_version/cldr-json"

mkdir -p "$dir"
curl -fsSL "https://www.iana.org/assignments/language-subtag-registry/language-subtag-registry" -o "$dir/language-subtag-registry"
for f in languages scripts territories variants; do
    curl -fsSL "$cldr/cldr-localenames-full/main/en/$f.json" -o "$dir/$f.json"
done
curl -fsSL "$cldr/cldr-core/supplemental/likelySubtags.json" -o "$dir/likelySubtags.json"
curl -fsSL "https://raw.githubusercontent.com/unicode-org/cldr-json/$cldr_version/LICENSE" -o "$dir/CLDR-LICENSE"
echo "downloaded CLDR $cldr_version and the IANA registry to $dir"
