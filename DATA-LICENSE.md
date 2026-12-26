# Data license

The code in this repository is under the MIT License or the Apache License 2.0, at your option (see `LICENSE-MIT` and `LICENSE-APACHE`). The dictionaries are not. Each dictionary file in the repository has 1 license:

| File | License | Words from |
| --- | --- | --- |
| `dict/kn_IN.dic` | Open Database License 1.0 | Alar, the closed-class list written for this project, and number words from Unicode CLDR |
| `dict/kn_IN-wikipedia.dic` | CC BY 4.0 | Kannada Wikipedia word counts |
| `dict/kn_IN-government.dic` | CC BY 4.0 | Word counts of Government of Karnataka publications |
| `dict/kn_IN.aff` | MIT OR Apache-2.0 | Generated rules; no Alar or Wikipedia text |

The full license texts are in `LICENSES/`. The repository keeps the Alar entries, the Wikipedia words and the government words in separate files, so each list can be used on its own under its own license. The Firefox add-on merges them; see Packages.

## `dict/kn_IN.dic`: the Alar word list

This word list is derived from [Alar](https://github.com/alar-dict/data), the Kannada-English dictionary by V. Krishna, which is published under the [Open Database License 1.0](https://opendatacommons.org/licenses/odbl/1-0/) (ODbL). The ODbL is share-alike for databases: a database derived from Alar must also be offered under the ODbL. `kn_IN.dic` is therefore licensed under the ODbL 1.0.

Built from Alar commit `8651ccf8e92184ca17e234eeb6c947d8d52dd5c4`. The Alar headwords were filtered, normalized and given inflection classes; see `docs/building.md`. Choosing a class uses word counts from Kannada Wikipedia as evidence, but no Wikipedia word is added to this file.

The number words from 21 to 99 and the hundreds are spelled as in [Unicode CLDR](https://cldr.unicode.org) (`common/rbnf/kn.xml`), Copyright 2004-2026 Unicode, Inc., under the Unicode License v3. Its text is in `LICENSES/Unicode-3.0.txt`.

## `dict/kn_IN-wikipedia.dic`: the Wikipedia add-on

Names, loanwords and other words that Alar lacks, induced from word counts of Kannada Wikipedia, whose text is under [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/). Only single words, their counts and the inflection class each one takes are used: no sentences or longer passages, so the file carries none of Wikipedia's text. Single words and frequency counts are facts, so the list carries no share-alike obligation. It is offered under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), with credit to Kannada Wikipedia and its contributors as the source. It holds no Alar entry.

It loads with the affix file of `kn_IN`, as in `hunspell -d dict/kn_IN,dict/kn_IN-wikipedia`. The LibreOffice and Firefox packages carry it with the other 2 lists.

## `dict/kn_IN-government.dic`: the government add-on

Words of Karnataka government writing that the other 2 lists lack: office titles, scheme names, loanwords, abbreviations and place names. They are induced from word counts of 774 Kannada publications of the Government of Karnataka (orders, notices, reports and assembly papers from state, district and department websites), converted to Unicode text. Only single words, their counts and the inflection class each one takes are used; the documents themselves are not stored in the repository. Single words and frequency counts are facts, so the list is offered under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), with credit to the Government of Karnataka publications as the source. It holds no Alar or Wikipedia entry.

It loads with the affix file of `kn_IN`, as in `hunspell -d dict/kn_IN,dict/kn_IN-wikipedia,dict/kn_IN-government`.

## `dict/kn_IN.aff`

The affix file holds the inflection rules generated from the paradigms in `crates/kannada-morph`. Its `TRY` line lists Kannada letters in order of frequency in Kannada Wikipedia. It is under the MIT License or the Apache License 2.0, like the code.

## Attribution

When you use or redistribute `kn_IN.dic`, keep this notice and credit:

> Contains information from Alar by V. Krishna (https://alar.ink), made available under the Open Database License 1.0 (https://opendatacommons.org/licenses/odbl/1-0/).

When you use or redistribute `kn_IN-wikipedia.dic`, credit Kannada Wikipedia as its source:

> Includes words counted in Kannada Wikipedia (https://kn.wikipedia.org), written by its contributors. This word list is licensed under CC BY 4.0 (https://creativecommons.org/licenses/by/4.0/).

When you use or redistribute `kn_IN-government.dic`, credit its source:

> Includes words counted in publications of the Government of Karnataka. This word list is licensed under CC BY 4.0 (https://creativecommons.org/licenses/by/4.0/).

## Other data

| Files | License |
| --- | --- |
| `data/closed-class.tsv` | CC BY 4.0, written for this project; the number words are from Unicode CLDR, under the Unicode License v3 |
| `data/spelling-variants.tsv`, `crates/kannada-phonetic/informal.tsv` | CC BY 4.0, written for this project |
| `data/gold/*.tsv` | CC BY 4.0, with credit to Kannada Wikipedia: word types and counts from Kannada Wikipedia, which are facts, with analyses written by an AI model and not yet checked by a Kannada reader |
| `crates/kannada-phonetic/vectors.tsv` | MIT OR Apache-2.0, generated by the code |

`REUSE.toml` and the SPDX headers give the license of every file.

## Packages

Both packages built by `scripts/package.sh` carry all 3 word lists. Each has a `NOTICE.md` with this file, `dict/README.md`, the ODbL, CC BY 4.0 and Unicode License texts, and the MIT and Apache licenses.

- The LibreOffice extension holds `kn_IN.dic` (ODbL 1.0), `kn_IN-wikipedia.dic` and `kn_IN-government.dic` (CC BY 4.0) unchanged, as 3 separate files side by side, each with a copy of `kn_IN.aff`. Each file keeps its own license.
- The Firefox add-on holds 1 file, `dictionaries/kn-IN.dic`, because Firefox takes 1 dictionary file per language. `package.sh` builds it by merging the entries of the 3 lists. It is derived from Alar, so the merged file as a whole is licensed under the ODbL 1.0, with credit to Alar, Kannada Wikipedia and the Government of Karnataka publications. CC BY 4.0 allows the Wikipedia and government words to be shared this way, as long as the credit is kept.
