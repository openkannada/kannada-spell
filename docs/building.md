# How the dictionary is built

## Method

1. **Paradigms.** `crates/kannada-morph` describes 10 noun declensions (ಮರ, ಹುಡುಗ, ಮನೆ, ಹುಡುಗಿ, ಕಾಡು, ವಸ್ತು, ಇದು, plurals, and 2 for loanwords ending in a consonant such as ಬ್ಯಾಂಕ್ and ಬಸ್), regular verbs ending in ು, ಿ and ೆ, 50 irregular verbs and the compounds built on them (ಒಳಗೊಳ್ಳು like ಕೊಳ್ಳು, ಹೆಸರಿಡು like ಇಡು), and the forms that fuse onto a word: the copula ಆಗು, ಇರು, the quotative ಎನ್ನು, ಅಲ್ಲ, the auxiliaries ಕೊಳ್ಳು, ಬಿಡು and ಕೊಡು, and the clitics ಊ and ಏ. Sandhi is 1 function: elision, the ಯ and ವ glides, and the virama.
2. **Rules.** Each class's affix rules are read off its paradigm by inflecting a sample stem and comparing each form with it. The analyzer and the Hunspell file use these same rules.
3. **Stems from Alar.** Alar's single-word headwords become stems. Its part of speech gives noun, verb, adjective or particle. Old Kannada letters (ೞ, ಱ), Old Kannada endings not used in modern text, and headwords damaged by font conversion are left out. Both spellings of each pair in `data/spelling-variants.tsv`, such as ತಹಶೀಲ್ದಾರ್ and its variant ತಹಸೀಲ್ದಾರ್, are added as words. Every misspelling 1 confusion from either spelling gets 2 whole-word `REP` rules, to the standard spelling and then to the variant (`REP ^ತಹಸಿಲ್ದಾರ್$ ತಹಶೀಲ್ದಾರ್`). When a `REP` rule gives a word, Hunspell offers only such words, in rule order, so these misspellings get ತಹಶೀಲ್ದಾರ್ first and ತಹಸೀಲ್ದಾರ್ second. The rules are in the affix file for kannada-spell-rs to read as well.
4. **Declension from the corpus.** Alar does not say whether ಕಾಡು declines as ಕಾಡನ್ನು or ಕಾಡುವನ್ನು, or whether ಹುಡುಗ takes ಹುಡುಗನನ್ನು. Each candidate declension is scored by how often its own forms occur in the training split, and the best one wins. The endings of people (ಹುಡುಗನು, ಹುಡುಗರು) need more care, because ನಗರ, "city", is spelled like a form of ನಗ, "jewel". When Alar defines a word as a thing, a form that belongs to a verb or a longer word doesn't count, and the rest must be used 4 or more times or be 1 in 10 of all such forms. The lexicon is built twice for this, since the first build shows which word each form belongs to.
5. **Induced stems** (the `kn_IN-wikipedia` add-on only). A name or loanword that Alar lacks is added when 3 or more distinct training words are its forms in 1 noun class. A noun in ವಾದ, "-ism", is added when Wikipedia also has the word for its believer: ಉಗ್ರವಾದ beside ಉಗ್ರವಾದಿ. A verb that Alar lacks is added on the same evidence when it ends in ಿಸು, ಗೊಳ್ಳು or ಪಡು (ಚಿತ್ರೀಕರಿಸು, ಪ್ರದರ್ಶನಗೊಳ್ಳು). What comes before ಗೊಳಿಸು, ಪಡಿಸು, ಗೊಳ್ಳು or ಪಡು must be a known word, so ಸಕ್ರಿಯಗೊಳಿಸು is learned and ಅಭಿವೃದ್ದಿಗೊಳಿಸು is not, and a verb 1 or 2 confusions away from a known one (ಸಂಬಂದಿಸು and ಸಂಭಂದಿಸು for ಸಂಬಂಧಿಸು), or 1 vowel sign away (ಪ್ರತಿಕ್ರಯಿಸು for ಪ್ರತಿಕ್ರಿಯಿಸು), is left out. Frequent unexplained words are added whole. A word 1 confusion away from an accepted word 3 or more times as frequent is treated as a misspelling and left out, so ಹಾಗು (for ಹಾಗೂ) is not learned from Wikipedia's own errors. A form in ಾ of a known noun in ೆ needs 10 times instead of 3, so ಶಾಖಾ (from ಶಾಖೆ, "branch") is kept although ಶಾಖ, "heat", is more frequent. Forms such as ಸಿನಿಮಾದ can also be read as ಸಿನಿಮು joined to ಆದ, so a stem is left out when the noun in ಾ or ಯಾ is 3 or more times as frequent; its forms are added whole.
6. **Government words** (the `kn_IN-government` add-on only). The same induction runs on word counts of 774 Kannada publications of the Government of Karnataka, converted to Unicode text, with every 10th document by file name held out. Text converted from legacy fonts has damage that Wikipedia lacks, so the counts are guarded:
   - A training document is left out when `kn_IN` with `kn_IN-wikipedia` accepts less than 80% of its words.
   - A word counts only when it stands between spaces or punctuation, is clean Kannada script (every akshara well formed, per [kannadi](https://github.com/openkannada/kannadi)), and occurs in 3 or more training documents.
   - A word that joins its neighbor into a known word, directly or with an anusvara (ವೆ ಕಟಪ್ಪ for ವೆಂಕಟಪ್ಪ), is a piece of a split word and does not count.
   - A word is a likely misspelling when a confusable accepted word is 3 or more times as frequent in the government counts, or when a confusable word is 3 or more times as frequent in the Wikipedia counts and is either accepted or well formed and used in the government text too (ನಿಗಧಿ for ನಿಗದಿ, ಅಪೌಷ್ಠಿಕ for ಅಪೌಷ್ಟಿಕ). Putting back a dropped ು, ಿ or virama counts as a confusion too (ಸಲ್ಲಿಸುವದು, ಮಾಹತಿ). A word is also a likely misspelling when putting back a virama gives a well-formed word found in at least as many training documents, since font conversion can lose a final virama more often than it keeps it (ಪ್ರೊಕ್ಯೂರಮೆಂಟ).
   - `data/spelling-variants.tsv` lists standard spellings with an accepted variant, such as ತಹಶೀಲ್ದಾರ್ and ತಹಸೀಲ್ದಾರ್. Neither is left out as a misspelling of the other. The list is kept by hand.

## Rebuild the dictionaries

```sh
cargo build --release
mkdir -p data/raw
curl -L -o data/raw/knwiki-20261101-pages-articles.xml.bz2 \
  https://dumps.wikimedia.org/knwiki/20261101/knwiki-20261101-pages-articles.xml.bz2
curl -L -o data/raw/alar.yml \
  https://raw.githubusercontent.com/alar-dict/data/8651ccf8e92184ca17e234eeb6c947d8d52dd5c4/alar.yml
bzcat data/raw/knwiki-20261101-pages-articles.xml.bz2 | target/release/kspell corpus
target/release/kspell lexicon --variants data/spelling-variants.tsv
target/release/kspell induce
target/release/kspell hunspell --variants data/spelling-variants.tsv
target/release/kspell hunspell --lexicon data/build/lexicon.tsv --base data/build/lexicon-alar.tsv --out dict/kn_IN-wikipedia
```

The government add-on is built from a folder of the publications as Unicode text, 1 `.txt` file per document. The documents are not in the repository; only the word list built from them is.

```sh
target/release/kspell corpus --documents data/raw/government --name gov --dictionary dict/kn_IN,dict/kn_IN-wikipedia
target/release/kspell induce --lexicon data/build/lexicon.tsv --train data/build/gov-train.tsv \
  --documents data/build/gov-train-docs.tsv --reference data/build/wiki-train.tsv --dropped-signs \
  --variants data/spelling-variants.tsv \
  --source "Government of Karnataka publications" --add-on dict/kn_IN-government.dic --out data/build/lexicon-government.tsv
target/release/kspell hunspell --lexicon data/build/lexicon-government.tsv --base data/build/lexicon.tsv --out dict/kn_IN-government
```

## Measure

```sh
target/release/kspell eval --dictionary dict/kn_IN,dict/kn_IN-wikipedia --reference dict/kn_IN
target/release/kspell suggest --dictionary dict/kn_IN,dict/kn_IN-wikipedia
target/release/kspell suggest --dictionary dict/kn_IN,dict/kn_IN-wikipedia --misspellings data/build/typos.tsv
target/release/kspell gold --dictionary dict/kn_IN,dict/kn_IN-wikipedia --gold data/gold/analyses-test.tsv
target/release/kspell phonetic-eval
```

For held-out government text: `kspell eval --dictionary dict/kn_IN,dict/kn_IN-wikipedia,dict/kn_IN-government --train data/build/gov-train.tsv --test data/build/gov-test.tsv --misspellings data/build/gov-misspellings.tsv`.

`eval` writes the misspellings it tries to `data/build/misspellings.tsv` (confusions) and `data/build/typos.tsv` (typing slips); `suggest` and `phonetic-eval` read them. Keep `--reference dict/kn_IN` fixed so that every dictionary is tested on the same misspellings. Drop `--dictionary` for the `kn_IN` alone column. [results.md](results.md) has the figures.

Other commands: `kspell analyze`, `kspell stem`, `kspell paradigm`, `kspell phonetic`, `kspell phonetic-vectors`, `kspell sample`, `kspell rules`. The tags are described in [tags.md](tags.md).

## Packages

`scripts/package.sh` builds both packages from `dict/kn_IN`, `dict/kn_IN-wikipedia` and `dict/kn_IN-government` into `dist/`, and `scripts/package-check.sh` checks them:

- `kannada-spell-kn_IN-<version>.oxt`, a LibreOffice extension. It registers the 3 word lists for Kannada (India) as 3 dictionaries, and LibreOffice accepts a word that any of them accepts. Tested with LibreOffice 26.8.
- `kannada-spell-kn_IN-<version>.xpi`, a Firefox dictionary add-on for Firefox 140 and later. Firefox takes 1 dictionary file per language, so `package.sh` merges the 3 word lists into its `kn-IN.dic`. That file is derived from Alar, so it is licensed under the ODbL 1.0 as a whole, with credit to Alar, Kannada Wikipedia and the government publications.

Each package's `NOTICE.md` credits every source and holds both license texts. `package-check.sh` fails if a package covers fewer held-out words than `kn_IN` with both add-ons: it compares them on the words of `data/gold/sample.tsv`, weighted by their held-out counts. When it finds LibreOffice's `unopkg`, or `UNOPKG` names it, it also installs the `.oxt` in a temporary profile. On a Mac that is `/Applications/LibreOffice.app/Contents/MacOS/unopkg`.
