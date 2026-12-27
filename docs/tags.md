# Analysis tags

The analyzer writes each reading of a word as `lemma+pos+tags`:

```text
ಮರಗಳಲ್ಲಿ      ಮರ+n+pl+loc
ಬಂದರು         ಬರು+v+past.3p
ಮಾಡಲಾಗಿದೆ     ಮಾಡು+v+pass|ಆಗು+v+cp|ಇರು+v+pres.3sn
ಮುಖ್ಯವಾಗಿದೆ    ಮುಖ್ಯ+adj|ಆಗು+v+cp|ಇರು+v+pres.3sn
```

The lemma is the dictionary form: the nominative singular for nouns, the root (the 2nd person imperative) for verbs, as Alar lists them. Kannada writes auxiliaries and the copula joined to the word before them. Each joined verb starts a new group after `|`, with its own lemma and tags. A word can have several readings; ಮಾಡಿದೆ is `ಮಾಡು+v+past.1s`, `ಮಾಡು+v+past.2s` and `ಮಾಡು+v+cp|ಇರು+v+pres.3sn`.

## Parts of speech

| Tag | Meaning |
| --- | --- |
| `n` | noun |
| `v` | verb |
| `adj` | adjective |
| `adv` | adverb |
| `pron` | pronoun |
| `num` | numeral |
| `det` | determiner (ಈ, ಆ, ಯಾವ) |
| `postp` | postposition (ಬಗ್ಗೆ, ಮೂಲಕ) |
| `conj` | conjunction |
| `intj` | interjection |
| `abbr` | a Latin letter name used as an initial (ಎಸ್, ಕೆ) |
| `x` | other, or a word added from the corpus without a known part of speech |

## Nouns

| Tag | Meaning | Example |
| --- | --- | --- |
| (none) | nominative singular | ಮರ |
| `nom` | nominative with the formal ending ಉ or ನು | ಮರವು, ಹುಡುಗನು |
| `pl` | plural | ಮರಗಳು, ಹುಡುಗರು |
| `acc` | accusative | ಮರವನ್ನು |
| `dat` | dative | ಮರಕ್ಕೆ, ಮನೆಗೆ |
| `gen` | genitive | ಮರದ |
| `loc` | locative | ಮರದಲ್ಲಿ |
| `ins` | instrumental and ablative | ಮರದಿಂದ |
| `loc+attr` | locative used as a modifier | ಮರದಲ್ಲಿನ |
| `ins+caus` | "because of" | ಮರದಿಂದಾಗಿ |
| `dat+purp` | "for" | ಮರಕ್ಕಾಗಿ |
| `dat+comp` | "than" | ಮರಕ್ಕಿಂತ |
| `in` | "inside" | ಮರದೊಳಗೆ |
| `soc` | "with" | ಮರದೊಂದಿಗೆ |
| `sim` | "like", "as" | ಮರದಂತೆ |
| `like` | "such as" | ಮರದಂತಹ |
| `extent` | "as much as" | ಮರದಷ್ಟು |
| `day` | "on the day of" | ದಸರಾದಂದು |
| `term` | "up to" | ಮರದವರೆಗೆ |
| `toward` | "toward" | ಮರದತ್ತ |
| `through` | "throughout" | ದೇಶದಾದ್ಯಂತ |
| `also` | clitic ಊ, "also", "even" | ಮರವೂ |
| `emph` | clitic ಏ, "itself", "only" | ಮರವೇ |

## Verbs

Person, number and gender are written after a dot: `1s`, `1p`, `2s`, `2p`, `3sm` (he), `3sf` (she), `3sn` (it), `3p` (they, people), `3pn` (they, things).

| Tag | Meaning | Example |
| --- | --- | --- |
| `imp.2s`, `imp.2p` | imperative | ಮಾಡು, ಮಾಡಿ |
| `npst.*` | non-past (present and future) | ಮಾಡುತ್ತಾನೆ |
| `npst.neg` | non-past negative | ಮಾಡುವುದಿಲ್ಲ |
| `fut.*` | older future | ಮಾಡುವರು |
| `past.*` | past | ಮಾಡಿದನು, ಮಾಡಿತು |
| `past.neg` | past negative | ಮಾಡಲಿಲ್ಲ |
| `pres.*` | present of ಇರು, "is" | ಇದ್ದಾನೆ, ಇದೆ |
| `neg` | negative of ಇರು and ಅಲ್ಲ | ಇಲ್ಲ, ಅಲ್ಲ |
| `cp` | conjunctive participle, "having done" | ಮಾಡಿ, ಬಂದು |
| `simul` | simultaneous participle, "while doing" | ಮಾಡುತ್ತಾ |
| `neg.cp` | "without doing" | ಮಾಡದೆ |
| `rel.past`, `rel.npst`, `rel.neg` | relative participles, "that did", "that does", "that does not" | ಮಾಡಿದ, ಮಾಡುವ, ಮಾಡದ |
| `inf` | infinitive | ಮಾಡಲು |
| `hort`, `hort.1p` | "let him", "let us" | ಮಾಡಲಿ, ಮಾಡೋಣ |
| `deb` | "must" | ಮಾಡಬೇಕು |
| `perm` | "may" | ಮಾಡಬಹುದು |
| `proh`, `proh.2s`, `proh.2p` | "must not", "do not" | ಮಾಡಬಾರದು, ಮಾಡಬೇಡ |
| `abil`, `abil.*` | "can" | ಮಾಡಬಲ್ಲ, ಮಾಡಬಲ್ಲರು |
| `inabil`, `inabil.*` | "cannot" | ಮಾಡಲಾರ, ಮಾಡಲಾರದು |
| `neg.3sn` | "will not", "cannot" of ಆಗು | ಆಗದು, ಮಾಡಲಾಗದು |
| `cond` | "if" | ಮಾಡಿದರೆ |
| `cond.loc` | "if", "in case" | ಮಾಡಿದಲ್ಲಿ |
| `conc` | "even if" | ಮಾಡಿದರೂ |
| `when` | "when" | ಮಾಡುವಾಗ, ಮಾಡಿದಾಗ |
| `after` | "after" | ಮಾಡಿದನಂತರ |
| `vn`, `vn.past` | verbal noun, "doing", "having done" | ಮಾಡುವುದು, ಮಾಡಿದ್ದು |
| `vn+loc` | "in doing" | ಮಾಡುವಲ್ಲಿ |
| `vn.act` | the act of doing, a noun with cases | ಮಾಡುವಿಕೆ |
| `rel.neg+sim` | "so as not to" | ಮಾಡದಂತೆ |
| `ag.*`, `ag.past.*` | participle noun, "the one who does", "the one who did" | ಮಾಡುವವನು, ಮಾಡಿದವರು |
| `ag.3pn`, `ag.past.3pn` | participle noun, "those that do", "those that did" | ಮಾಡುವವು, ಮಾಡಿದವುಗಳು |
| `pass` | infinitive before the passive ಆಗು or ಪಡು | ಮಾಡಲಾಯಿತು, ಮಾಡಲ್ಪಟ್ಟಿತು |

A verb that ends a clause can take 1 more ending:

| Tag | Meaning | Example |
| --- | --- | --- |
| `q` | question ಆ | ಮಾಡುತ್ತೀರಾ, ಮಾಡಬೇಕಾ |
| `emph` | question or emphasis ಏ | ಮಾಡುತ್ತಾರೆಯೇ, ಮಾಡಿದೆಯೇ |
| `doubt` | "whether", "perhaps" ಓ | ಮಾಡುತ್ತಾರೋ, ಮಾಡಬೇಕೋ |
| `hearsay` | "it is said" ಅಂತೆ | ಮಾಡಿದರಂತೆ |

Verbal and participle nouns take the noun tags after them: `ಮಾಡು+v+vn+acc` is ಮಾಡುವುದನ್ನು.

## Joined verbs

| Group | Meaning | Example |
| --- | --- | --- |
| `|ಇರು+v+…` after `cp` | perfect | ಮಾಡಿದ್ದಾನೆ, ಮಾಡಿದೆ |
| `|ಇರು+v+…` after `simul` | progressive | ಮಾಡುತ್ತಿದ್ದಾರೆ |
| `|ಇರು+v+…` after `inf` | "is about to", "will" | ಮಾಡಲಿದೆ, ಮಾಡಲಿದ್ದಾರೆ |
| `|ಇರು+v+…` after a locative | "is in", "was in" | ಮನೆಯಲ್ಲಿದೆ, ಮನೆಯಲ್ಲಿದ್ದ |
| `|ಇರು+v+…` after a question or pointing word | "is how", "is where" | ಹೇಗಿದ್ದೀರಿ, ಎಲ್ಲಿದ್ದಾರೆ |
| `|ಇರು+v+…` after a bare noun | "there is", "there was", "that has", "without" | ಮರವಿದೆ, ಮರವಿರುವ, ಮರವಿಲ್ಲದೆ |
| `|ಆಗು+v+…` | copula "become", "be", and the passive; it takes the perfect and the progressive itself | ಮುಖ್ಯವಾದ, ಮಾಡಲಾಗಿದೆ, ಮಾಡಲಾಗುತ್ತಿದೆ |
| `|ಎನ್ನು+v+…` | quotative "called", "that" | ಮರವೆಂದು, ಮರವೆಂಬ |
| `|ಎನ್ನು+v+…` after a finite verb or `inf` | quotative "that", "in order to" | ಮಾಡುತ್ತಾರೆಂದು, ಮಾಡಲೆಂದು |
| `|ಅಲ್ಲ+v+…` | "is not" | ಮರವಲ್ಲ |
| `|ಒಂದು+num…`, `|ಒಬ್ಬ+pron`, `|ಒಬ್ಬರು+pron` after a noun | "a", "one of" | ಮರವೊಂದು, ಮರವೊಂದನ್ನು, ಮರಗಳಲ್ಲೊಂದು, ಹುಡುಗನೊಬ್ಬನಿಗೆ |
| `|ಉಳ್ಳ+adj` after a noun | "having" | ಮರಗಳುಳ್ಳ |
| `|ಎಲ್ಲ+pron` after a noun | "all" | ಮರಗಳೆಲ್ಲ, ಮರಗಳನ್ನೆಲ್ಲ |
| `|ಏನು+pron…` after a noun or a verbal noun | "what is", "what someone did" | ಉದ್ದೇಶವೇನು, ವ್ಯತ್ಯಾಸವೇನೂ, ಮಾಡಿದ್ದೇನು |
| `|ಉಂಟು+v` after a noun or a verbal noun | "there is" | ಮರಗಳುಂಟು, ಮರವಾಗುವುದುಂಟು |
| `|ಉಂಟಾಗು+v+…`, `|ಉಂಟುಮಾಡು+v+…` after a noun | "arises", "causes" | ತೊಂದರೆಯುಂಟಾಯಿತು, ಹಾನಿಯನ್ನುಂಟುಮಾಡುವ |
| `|ಒಳಗೊಳ್ಳು+v+…`, `|ಒಳಪಡು+v+…` after a noun | "including", "under" | ಮರಗಳನ್ನೊಳಗೊಂಡಿದೆ, ಆಡಳಿತಕ್ಕೊಳಪಟ್ಟ |
| `|ಕೊಳ್ಳು+v+…` | reflexive, "for oneself"; it takes the perfect and the progressive itself | ಮಾಡಿಕೊಂಡರು, ಮಾಡಿಕೊಂಡಿದ್ದಾನೆ, ಮಾಡಿಕೊಳ್ಳುತ್ತಿದ್ದಾರೆ |
| `|ಪಡು+v+…` after `pass` | formal passive | ಮಾಡಲ್ಪಟ್ಟಿದೆ |
| `|ಬಿಡು+v+…` | completive | ಮಾಡಿಬಿಟ್ಟ |
| `|ಕೊಡು+v+…` | "for someone" | ಮಾಡಿಕೊಡಿ, ಮಾಡಿಕೊಟ್ಟರು |

`kspell rules` prints the number of rules per class, and every rule in `dict/kn_IN.aff` carries its tags in its `is:` field.
