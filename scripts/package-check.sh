#!/bin/sh
# SPDX-FileCopyrightText: 2026 The Open Kannada Authors
# SPDX-License-Identifier: MIT OR Apache-2.0
# Checks the packages from package.sh: well-formed manifests, all 3 word lists carried unchanged, every
# source credited, packaged coverage no lower than kn_IN with both add-ons, and an .oxt that LibreOffice
# installs. UNOPKG names LibreOffice's unopkg when it is not on the PATH.
set -eu
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
status=0
fail() { echo "$1"; status=1; }

unzip -q "dist/kannada-spell-kn_IN-$version.oxt" -d "$work/oxt"
unzip -q "dist/kannada-spell-kn_IN-$version.xpi" -d "$work/xpi"
for f in META-INF/manifest.xml description.xml dictionaries.xcu; do
  xmllint --noout "$work/oxt/$f" || fail "malformed $f in the .oxt"
done
grep -q "<version value=\"$version\"/>" "$work/oxt/description.xml" || fail "the .oxt version is not $version"
grep -q '%origin%/kn_IN.aff %origin%/kn_IN.dic' "$work/oxt/dictionaries.xcu" || fail "dictionaries.xcu does not register kn_IN"
for add_on in kn_IN-wikipedia kn_IN-government; do
  grep -q "%origin%/$add_on.aff %origin%/$add_on.dic" "$work/oxt/dictionaries.xcu" || fail "dictionaries.xcu does not register $add_on"
  cmp -s dict/kn_IN.aff "$work/oxt/$add_on.aff" || fail "the .oxt $add_on.aff differs from dict/kn_IN.aff"
  cmp -s "dict/$add_on.dic" "$work/oxt/$add_on.dic" || fail "the .oxt $add_on.dic differs from dict/"
done
[ "$(grep -c '<value>kn-IN</value>' "$work/oxt/dictionaries.xcu")" -eq 3 ] || fail "dictionaries.xcu does not give all 3 dictionaries the kn-IN locale"
for f in META-INF/manifest.xml description.xml; do
  ! grep -q '@[A-Z_]*@' "$work/oxt/$f" || fail "unfilled placeholder in $f"
done
cmp -s dict/kn_IN.aff "$work/oxt/kn_IN.aff" || fail "the .oxt kn_IN.aff differs from dict/"
cmp -s dict/kn_IN.dic "$work/oxt/kn_IN.dic" || fail "the .oxt kn_IN.dic differs from dict/"

# The repository keeps each source's word list in its own file; a stem may be in 2 lists with other classes.
entries() { tail -n +2 "$1" | LC_ALL=C sort -u; }
for list in kn_IN kn_IN-wikipedia kn_IN-government; do entries "dict/$list.dic" > "$work/$list-entries"; done
for pair in kn_IN:kn_IN-wikipedia kn_IN:kn_IN-government kn_IN-wikipedia:kn_IN-government; do
  a="${pair%%:*}" b="${pair#*:}"
  [ -z "$(LC_ALL=C comm -12 "$work/$a-entries" "$work/$b-entries")" ] || fail "dict/$a.dic and dict/$b.dic share entries"
done

grep -q '<name xlink:href="https://github.com/openkannada/kannada-spell" lang="en">Open Kannada</name>' "$work/oxt/description.xml" || fail "the .oxt publisher is not Open Kannada"
for f in META-INF/manifest.xml description.xml description-en.txt dictionaries.xcu NOTICE.md; do
  [ -f "$work/oxt/$f" ] || fail "the .oxt has no $f"
done
for text in "Open Database License (ODbL)" "opendatacommons.org/licenses/odbl" "Attribution 4.0 International" "Kannada Wikipedia" "Government of Karnataka" "UNICODE LICENSE V3" "Permission is hereby granted" "Apache License"; do
  grep -q "$text" "$work/oxt/NOTICE.md" || fail "the .oxt NOTICE.md lacks $text"
  grep -q "$text" "$work/xpi/NOTICE.md" || fail "the .xpi NOTICE.md lacks $text"
done

python3 - "$work/xpi/manifest.json" "$version" <<'PY' || fail "bad Firefox manifest"
import json, sys
m = json.load(open(sys.argv[1], encoding="utf-8"))
assert m["version"] == sys.argv[2], m["version"]
assert "@VERSION@" not in json.dumps(m) and "@FIREFOX_ID@" not in json.dumps(m)
assert m["dictionaries"] == {"kn-IN": "dictionaries/kn-IN.dic"}, m["dictionaries"]
gecko = m["browser_specific_settings"]["gecko"]
assert gecko["id"].count("@") == 1 and gecko["id"].split("@")[1], gecko["id"]
assert m["author"] == "Open Kannada", m["author"]
assert gecko["strict_min_version"] == "140.0", gecko["strict_min_version"]
PY
cmp -s dict/kn_IN.aff "$work/xpi/dictionaries/kn-IN.aff" || fail "the .xpi kn-IN.aff differs from dict/"
for dic in dict/kn_IN.dic dict/kn_IN-wikipedia.dic dict/kn_IN-government.dic; do tail -n +2 "$dic"; done | LC_ALL=C sort > "$work/union"
tail -n +2 "$work/xpi/dictionaries/kn-IN.dic" | cmp -s - "$work/union" || fail "the .xpi kn-IN.dic is not exactly the 3 word lists merged"
[ "$(head -n 1 "$work/xpi/dictionaries/kn-IN.dic")" -eq "$(wc -l < "$work/union")" ] || fail "the .xpi kn-IN.dic has a wrong entry count"

# Coverage on the held-out words of data/gold/sample.tsv, weighted by their held-out counts. LibreOffice
# accepts a word that any registered dictionary accepts; Firefox reads the merged file.
sample=data/gold/sample.tsv
grep -v '^#' "$sample" | cut -f1 > "$work/words"
accepted() { awk -F'\t' 'NR == FNR { bad[$1] = 1; next } !/^#/ && !($1 in bad) { n += $2 } END { print n + 0 }' "$1" "$sample"; }
hunspell -d dict/kn_IN,dict/kn_IN-wikipedia,dict/kn_IN-government -l < "$work/words" | sort -u > "$work/rejected-combined"
hunspell -d dict/kn_IN -l < "$work/words" | sort -u > "$work/rejected-alar"
hunspell -d "$work/oxt/kn_IN" -l < "$work/words" | hunspell -d "$work/oxt/kn_IN-wikipedia" -l | hunspell -d "$work/oxt/kn_IN-government" -l | sort -u > "$work/rejected-oxt"
hunspell -d "$work/xpi/dictionaries/kn-IN" -l < "$work/words" | sort -u > "$work/rejected-xpi"
total=$(grep -v '^#' "$sample" | awk -F'\t' '{ n += $2 } END { print n }')
combined=$(accepted "$work/rejected-combined")
for package in oxt xpi; do
  got=$(accepted "$work/rejected-$package")
  echo "the .$package accepts $got of $total held-out sample tokens; kn_IN with both add-ons accepts $combined, kn_IN alone $(accepted "$work/rejected-alar")"
  [ "$got" -ge "$combined" ] || fail "the .$package covers less than kn_IN with both add-ons"
done

unopkg=${UNOPKG:-$(command -v unopkg || true)}
if [ -n "$unopkg" ]; then
  "$unopkg" add -s -f "-env:UserInstallation=file://$work/profile" "dist/kannada-spell-kn_IN-$version.oxt" || fail "LibreOffice does not install the .oxt"
else
  echo "no unopkg: not installed in LibreOffice"
fi

scripts/hunspell-smoke.sh "$work/xpi/dictionaries/kn-IN" government || status=1
scripts/hunspell-smoke.sh "$work/oxt/kn_IN,$work/oxt/kn_IN-wikipedia,$work/oxt/kn_IN-government" government || status=1
[ "$status" -eq 0 ] && echo "package check passed for $version"
exit "$status"
