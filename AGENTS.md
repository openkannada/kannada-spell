# Working on kannada-spell

Instructions for anyone changing this repository, human or AI agent.

## What this is

A Kannada spelling dictionary for Hunspell, a morphological analyzer and stemmer, sound-alike keys for search, and the tools that build and measure them. 1 description of Kannada inflection, the paradigms in `crates/kannada-morph`, drives both the Hunspell files and the analyzer, so they accept exactly the same words.

## Commands

```sh
cargo test                                         # fast unit tests, under 5 seconds
cargo fmt --all && cargo clippy --all-targets -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps
scripts/hunspell-smoke.sh                          # the committed dictionary with real Hunspell
uvx reuse lint                                     # every file has a license
scripts/agreement.sh                               # Hunspell and the analyzer accept the same words
scripts/package.sh && scripts/package-check.sh    # the LibreOffice and Firefox packages, into dist/
```

Rebuilding the dictionaries needs `data/raw/alar.yml` and a Kannada Wikipedia dump, and the government add-on a folder of government publications as text; see docs/building.md.

## Architecture

```text
crates/kannada-morph/      the library
  script.rs                Kannada character classes, normalization, word tokens
  sandhi.rs                how a suffix joins: elision, glides, virama
  form.rs                  a generated form and the step that adds 1 suffix
  noun.rs                  declensions, plurals, clitics, fused predicates
  verb.rs                  conjugation, irregular verbs, auxiliaries
  class.rs                 inflection classes and their Hunspell flags
  rules.rs                 affix rules read off the paradigms
  classify.rs              choosing a declension from corpus evidence
  lexicon.rs               stems with classes, lemmas and tags
  analyzer.rs              analysis, guessing and stemming by affix stripping
  hunspell.rs              writing and reading the .aff and .dic files
  joined-words.tsv         1 example of every line of the joined-word tables, for a test
crates/kannada-phonetic/   sound-alike keys at 3 levels, for Kannada script and Latin input
  vectors.tsv              test vectors for ports, rewritten by `kspell phonetic-vectors`
crates/kspell/             the command-line tool
  corpus.rs                Wikipedia dump or a folder of documents to training and held-out counts
  alar.rs                  Alar headwords and parts of speech
  build_lexicon.rs         Alar plus the closed-class list to a lexicon
  induce.rs                stems and words induced from the training counts
  misspell.rs, eval.rs     synthetic misspellings and the coverage measures
  suggest.rs               scoring Hunspell's suggestions
  gold.rs                  scoring the analyzer against gold analyses
  phonetic_eval.rs         measuring the phonetic keys
data/closed-class.tsv      pronouns, numerals and function words, written by hand
data/spelling-variants.tsv pairs of standard spellings that induction keeps both of, written by hand
dict/                      the built dictionaries: kn_IN (Alar, ODbL), kn_IN-wikipedia (Wikipedia words, CC BY) and kn_IN-government (government words, CC BY); the packages carry all 3
packaging/                 templates for the LibreOffice extension and the Firefox add-on
data/gold/                 gold analyses: a development set and a test set
docs/tags.md               the analysis tags
```

## Rules

- Inflection is described once, in `noun.rs` and `verb.rs`. Do not hand-edit affix rules or the `.aff` file; change the paradigm and rebuild.
- Every behavior change gets a test. For each new rule, remove it, confirm a test fails, then restore it. Run each such check under a 5 second timeout.
- Measure on held-out text only. The test splits (every 10th Wikipedia article, every 10th government document) are never used to build or tune the dictionary.
- Tune the analyzer on `data/gold/analyses.tsv` only. `analyses-test.tsv` is for scoring; report its first score for any change you made after looking at it.
- A new gold test set is committed, with its first score, before any change it inspires. Draw new development sets from the training split, not the held-out articles.
- Keep the ODbL notice on the dictionaries and the credit to Alar and V. Krishna.
- Never put Alar entries (ODbL), Wikipedia-derived entries and government-derived entries (CC BY) in the same file in the repository. `kn_IN` is Alar only; `kn_IN-wikipedia` holds only what Wikipedia adds, and `kn_IN-government` only what the government publications add. Never commit the text of the government documents: only words and counts. Only `package.sh` merges the lists, for the Firefox add-on, which takes 1 file per language.
- Both packages carry all 3 word lists. `package-check.sh` fails if a package covers fewer held-out words than the 3 lists together.
- New files get SPDX headers or a `REUSE.toml` entry; `uvx reuse lint` must pass.
- Comments only for what the code cannot say.

## Commits

Sign your commits and sign off on them for the DCO (`git commit -S -s`); see CONTRIBUTING.md. Add no AI attribution lines such as Co-Authored-By trailers.

## Writing

Plain short sentences, American spelling, digits for numbers, no em dashes, no hype.
