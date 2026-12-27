# Results

Every figure here except the one for [real misspellings](#real-misspellings) is reproducible with the commands named in each section, after the rebuild in [building.md](building.md). The build uses the Kannada Wikipedia dump of 1 November 2026; a newer dump gives slightly different figures.

## Test set

Every 10th article of the Kannada Wikipedia dump of 1 November 2026 is held out: 2.2 million words (2,201,300 tokens), 331,936 distinct word types. The dictionaries are built from the other articles.

That separation is not perfect, for 2 reasons:

- Some general fixes (suffixes written on numbers, loanwords ending in a virama, month names, compound verbs) were chosen after reading the held-out words rejected most often.
- A few pronouns and irregular plurals (ಮಕ್ಕಳು, ಆತ, ಕೆಲವರು) were added to the closed-class list after the development gold set showed them missing, and that set is drawn from held-out articles.

So the coverage figures may be slightly optimistic.

## Coverage and suggestions

Measured with `kspell eval` and `kspell suggest`; `--dictionary dict/kn_IN,dict/kn_IN-wikipedia,dict/kn_IN-government` gives the packaged column.

| Measure | Packaged, `kn_IN` with both add-ons | `kn_IN` alone |
| --- | --- | --- |
| Held-out tokens accepted | 90.2% | 72.5% |
| Held-out word types seen 5 or more times, accepted | 91.7% | 63.4% |
| Confusion misspellings accepted (ದ for ಧ, ಿ for ೀ, ಳ for ಲ), of 5,000 | 4.0% | 3.9% |
| Typing slips accepted, of 5,000 | 3.5% | 3.3% |
| Confusions: intended word suggested first, in top 5, of 2,000 | 82.5%, 97.3% | 84.0%, 97.6% |
| Typing slips: intended word suggested first, in top 5, of 2,000 | 69.7%, 96.2% | 72.0%, 96.8% |

The LibreOffice and Firefox packages carry all 3 word lists, so the packaged column is what users get. `kn_IN` with `kn_IN-wikipedia` alone gives the same figures to the first decimal.

Hunspell and `kspell analyze` accept exactly the same words: they agree on every one of the 331,936 held-out word types, and CI checks a sample of generated forms and typos on every change (`scripts/agreement.sh`).

Both setups are tested on the same misspellings. They are made from frequent held-out words that `kn_IN` accepts, with 1 edit each, kept only when the edited spelling occurs nowhere in the corpus. A confusion swaps letters that sound alike. A typing slip deletes, doubles or swaps a character, or replaces a vowel sign, and is kept only when the result is well-formed Kannada script. Suggestions are scored on the first 2,000 misspellings that each dictionary rejects. Some edits produce rare real words that Alar lists (ತಿವಿ, ರಜನ), so part of the accepted share is correct behavior.

Hunspell stops looking for suggestions after a time limit, so on a heavily loaded machine the top-5 figures can come out 0.1 to 0.2 points lower.

## Real misspellings

Of 974 spellings that Kannada Wikipedia editors changed to another spelling, the packaged dictionary accepts 391 (40.1%). `kn_IN` alone accepts 201.

The 974 come from the full edit history in the Kannada Wikipedia dump of 1 December 2026. A spelling counts when all of these hold:

- An edit replaced it with another Kannada word, 1 character apart, and changed at most 3 words in a row there.
- That happened on 3 or more articles, and the opposite change on at most 1 article for every 5.
- The new spelling has 3 or more characters, and is at least 5 times as common as the old one in the articles the dictionary is built from.

I checked the 974 old spellings with `hunspell -l` and all 3 word lists.

This set isn't held out: the edits come from all articles, including those the dictionary is built from, and I used it to check changes to the dictionary. Nobody has checked the 974 by hand, so some may be accepted variants, not mistakes. The list isn't in this repository.

## Compared with earlier Kannada dictionaries

The same held-out words and misspellings, checked with Hunspell 1.7.6:

| Dictionary | Tokens accepted | Types seen 5+ times accepted | Confusions accepted | Typing slips accepted |
| --- | --- | --- | --- | --- |
| Packaged, `kn_IN` with both add-ons (this project) | 90.2% | 91.7% | 4.0% | 3.5% |
| `kn_IN` alone (this project) | 72.5% | 63.4% | 3.9% | 3.3% |
| Fedora `hunspell-kn` 1.0.3 (2009) | 65.7% | 40.0% | 0.1% | 0.1% |
| [kn-hunspell](https://github.com/mgharish/kn-hunspell) (2013) | 49.4% | 30.1% | 0.1% | 0.7% |

The earlier dictionaries are mostly plain word lists. They accept almost no misspellings because they accept few inflected forms at all: 6 in 10 frequent words are flagged as errors by the 2009 dictionary.

Most rejected held-out words are rare names and loanwords, and misspellings in Wikipedia itself such as ವಿರುದ್ದ for ವಿರುದ್ಧ and ನಿರ್ಧಿಷ್ಟ for ನಿರ್ದಿಷ್ಟ.

## Government text

The `kn_IN-government` add-on is induced from 774 Kannada publications of the Government of Karnataka: orders, notices, reports and assembly papers from state, district and department websites, most of them converted from legacy-font PDFs. Every 10th document by file name is held out: 77 documents, 283,726 tokens, 25,970 distinct word types. The guards in [building.md](building.md) were chosen on a development split of the training documents (every 10th of them), never on the held-out ones.

Measured with `kspell eval --train data/build/gov-train.tsv --test data/build/gov-test.tsv`:

| Measure | `kn_IN` with `kn_IN-wikipedia` | With `kn_IN-government` too |
| --- | --- | --- |
| Held-out tokens accepted | 75.3% | 75.9% |
| Held-out word types accepted | 38.7% | 39.6% |
| Held-out word types seen 5 or more times, accepted | 62.4% | 64.4% |
| Tokens accepted in the 65 held-out documents with a clean conversion | 88.8% | 90.8% |

A document counts as cleanly converted when `kn_IN` with `kn_IN-wikipedia` accepts 80% or more of its words. 1 long document converted from a legacy font holds 65% of the held-out tokens and has much damage, which is why the overall figures are low; it goes from 71.2% to 71.4%. The add-on holds 28 stems and 239 whole words; ತಹಶೀಲ್ದಾರ್ and ತಹಸೀಲ್ದಾರ್ are in `kn_IN` itself.

Most words still rejected in government text are not Kannada words at all:

- Font conversion damage: words split by a stray space or a lost anusvara (ಮಂ ಜೂರು for ಮಂಜೂರು leaves ಜೂರು), letters lost or swapped (ವಿಷದ್ದೇಶ, ಮೇಲಲ್ಮನವಿ), and repeated letters or syllables (ವಿಷಯಯಯಯ, ಸಸಸಸ).
- Abbreviations written as words, such as ಕ್ರ and ಪ್ರ (from ಕ್ರ.ಸಂ. and ಪ್ರ.), ಇಎಸ್ and ಡಿವಿಎಸ್.
- Misspellings common in government writing, such as ಅಭಿವೃದ್ದಿ for ಅಭಿವೃದ್ಧಿ and ವಿರುದ್ದ for ವಿರುದ್ಧ. The add-on leaves these out on purpose.

The rest are real words the add-on does not hold yet: office titles found in fewer than 3 training documents (ಪಶುವೈದ್ಯಾಧಿಕಾರಿಗಳು), titles with the honorific ರವರು (ಅಧ್ಯಕ್ಷರವರು), and rare place names. The paradigms do not describe the honorific yet. Induction covers some honorific forms with a stem such as ಜಿಲ್ಲಾಧಿಕಾರಿಯವ/Nm, as it does in `kn_IN-wikipedia` (ಸಿಬ್ಬಂದಿಯವ), and such a stem also accepts the singular ಜಿಲ್ಲಾಧಿಕಾರಿಯವನು.

Where both spellings of a word are standard, as with ತಹಶೀಲ್ದಾರ್ and ತಹಸೀಲ್ದಾರ್, `data/spelling-variants.tsv` keeps both, since the counts alone cannot tell a variant from a misspelling.

## Analyzer and stemmer

Scored with `kspell gold` against gold analyses of held-out Wikipedia words. Each set samples word types evenly from 3 frequency bands: the 1,000 most frequent, the next 19,000, and the rest seen 3 or more times. Precision and recall are over readings of word types, not weighted by how often a word occurs.

The gold analyses were machine-annotated from [tags.md](tags.md) alone, without access to the analyzer or the dictionaries. A Kannada reader has not checked them yet.

The sets sample 300 and 200 words. The annotation marks 8 and 4 of them as not words, which leaves the 292 and 196 in the table. Those non-words count against precision when the analyzer accepts them.

| Gold set | Dictionary | Readings precision | Readings recall | Lemma and part of speech, P / R | Stem correct |
| --- | --- | --- | --- | --- | --- |
| Development, 292 words (`data/gold/analyses.tsv`) | packaged | 74.4% | 75.6% | 74.5% / 76.0% | 92.8% |
| Development | `kn_IN` alone | 85.1% | 68.2% | 85.6% / 68.4% | 92.5% |
| Test, 196 words (`data/gold/analyses-test.tsv`), first scoring | packaged | 64.7% | 71.7% | 67.3% / 71.5% | 88.3% |
| Test, current | packaged | 68.7% | 73.6% | 69.5% / 73.9% | 92.3% |
| Test, current | `kn_IN` alone | 75.7% | 64.6% | 76.4% / 64.3% | 90.3% |

The development set was used to find and fix gaps. The test set was not looked at until its first scoring, which is the held-out measure. That first scoring used an earlier version of the scorer, which did not count accepted non-words and cut lemma and part of speech in the wrong place. After it, 3 changes came from the test set: 2 bugs it exposed (Old Kannada words given a loanword declension, adjectives taking every form of the copula) and the ಪಡು passive (ಸ್ವೀಕರಿಸಲ್ಪಟ್ಟಿತು), which appears only in the test set. The current rows reflect those changes, so they are not a clean held-out number.

The stem column uses the guesser for words the dictionary does not know; the other columns do not. `kn_IN` alone gives more precise readings but analyzes fewer words: 140 of the 196 test words, against 184 with both lists. With both lists the analyzer accepts 2 of the 4 test-set non-words (the stray suffix ನಷ್ಟು and ಕಿ from ಕಿ.ಮೀ.), because both occur often enough in Wikipedia to be induced.

Most remaining differences are parts of speech: Alar lists many adjectives as nouns too, and names induced from Wikipedia have no part of speech (`x`) where the gold says noun. The rest are missing names and compounds, and a few constructions the paradigms lack, such as the postposition ಅಡಿ ("under").

## Phonetic keys

Measured with `kspell phonetic-eval`:

| Measure | Narrow | Medium | Broad |
| --- | --- | --- | --- |
| Confusion misspellings that keep the intended word's key, of 5,000 | 56.9% | 94.9% | 95.8% |
| Typing slips that keep the key, of 5,000 | 5.2% | 5.3% | 84.1% |
| Other dictionary stems sharing a stem's key, mean (135,396 stems) | 0.22 | 0.40 | 9.8 |
| Informal Latin spellings with the Kannada word's key, of 60 (`informal.tsv`) | | 96.7% | 98.3% |

- The confusion row is high by design: the confusions are the substitutions the medium key folds. The typing slips are random edits and the fairer test of the broad key.
- `informal.tsv` was written for this project, so it is small and not independent. The ISO 15919 and Baraha spellings of 3,712 dictionary words, made by machine transliteration from the Kannada, all get the Kannada word's key; that shows only that the Latin rules invert standard romanization.
- Some different words share keys. Folding vowel length and doubled consonants merges ಹಾಲು and ಹಲ್ಲು, and ಕಾಲು and ಕಲ್ಲು, even at narrow level; the medium key also merges ಕಟ್ಟು and ಕತ್ತು, and ಹಳ್ಳಿ and ಹಲ್ಲಿ. A search should rank exact matches first, then medium, then broad.
- Informal spellings the keys do not handle: "gyana" for ಜ್ಞಾನ, and "y" for ಐ as in "mysuru". Latin "jn" always reads as ಜ್ಞ, so "rajni" does not find ರಜನಿ.
- Before a sibilant or ಹ, a nasal written ಂ, ನ್ or ಮ್ and typed "n" or "m" gets 1 code at medium and broad level, so "sanskrit" and "samskrutha" both find ಸಂಸ್ಕೃತ.
