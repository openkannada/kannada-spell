// SPDX-FileCopyrightText: 2026 The Open Kannada Authors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Stems induced from a corpus: names and loanwords that Alar does not list.
//!
//! A stem is induced when at least [`MIN_FORMS`] distinct words in the training
//! counts are its inflected forms in 1 noun class, as ಬೆಂಗಳೂರು, ಬೆಂಗಳೂರಿನ and
//! ಬೆಂಗಳೂರಿನಲ್ಲಿ are for ಬೆಂಗಳೂರು. Candidates are taken greedily, the best
//! supported first, and each word supports only 1 stem. Verbs that end in ಿಸು
//! or in a verb that makes compounds are taken before nouns: ಚಿತ್ರೀಕರಿಸು,
//! ಪ್ರದರ್ಶನಗೊಳ್ಳು, ಮರೆತುಹೋಗು. Frequent words that are still unexplained are added
//! whole. A word 1 confusion away from a much more frequent accepted word is
//! treated as a misspelling and left out: ಹಾಗು for ಹಾಗೂ. So is a word that is not
//! clean Kannada script, and, when the corpus is a set of documents, a word seen
//! in fewer than [`MIN_DOCUMENTS`] of them, which keeps out the damage of 1 badly
//! converted document.

use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::sync::OnceLock;

use kannada_morph::Analyzer;
use kannada_morph::class::Class;
use kannada_morph::lexicon::Entry;
use kannada_morph::noun::Declension;
use kannada_morph::rules::Rule;
use kannada_morph::script::{VIRAMA, akshara_count, is_consonant, is_vowel_sign, normalize};
use kannada_morph::verb::irregular_stems;

use crate::build_lexicon::irregular_entries;
use crate::counts::Counts;
use crate::misspell::confusions;

const NUKTA: char = '\u{0CBC}';

/// Words seen fewer times than this are not used as evidence.
pub const MIN_COUNT: u64 = 3;
/// A stem needs this many distinct attested forms.
pub const MIN_FORMS: usize = 3;
/// An unexplained word seen this often is added as it is.
pub const MIN_WHOLE_WORD: u64 = 20;
/// A word is a likely misspelling when a confusable accepted word is this many times more frequent.
pub const MISSPELLING_RATIO: u64 = 3;
/// ಶಾಖಾ is a form of ಶಾಖೆ, "branch", so ಶಾಖ, "heat", must be this many times more frequent before
/// ಶಾಖಾ is a misspelling of it.
pub const LONG_A_MISSPELLING_RATIO: u64 = 10;
/// A stem is a known word with a stray sign when that word is this many times more frequent:
/// ಎಂಬ್ for ಎಂಬ and ಯಾವು for ಯಾವ, but not ಗೋವಿಂದ್ beside ಗೋವಿಂದ.
pub const STRAY_SIGN_RATIO: u64 = 100;
/// A word must occur in this many training documents, when document counts are given.
pub const MIN_DOCUMENTS: u64 = 3;

/// The training text a lexicon is induced from.
pub struct Evidence<'a> {
    /// Word counts of the training text.
    pub train: &'a Counts,
    /// For each word, the number of training documents it occurs in, if known.
    pub documents: Option<&'a Counts>,
    /// Counts of another corpus. A word is also judged a likely misspelling when a
    /// confusable word is far more frequent there: an accepted word, or a well-formed word
    /// the training text also uses, so that an error common in the training text, such as
    /// ನಿಗಧಿ for ನಿಗದಿ in government documents, is caught even when the lexicon lacks ನಿಗದಿ.
    pub reference: Option<&'a Counts>,
    /// Pairs of spellings that are both standard: a word is never judged a likely
    /// misspelling because of its variant, so ತಹಶೀಲ್ದಾರ್ stays beside ತಹಸೀಲ್ದಾರ್.
    pub variants: Option<&'a Variants>,
    /// Also judge a word a likely misspelling when putting back a sign writers drop, or
    /// that conversion from a legacy font lost, makes a far more frequent word, or, with
    /// document counts, when putting back a virama makes a clean word in at least as many
    /// documents: conversion damage such as ಪ್ರೊಕ್ಯೂರಮೆಂಟ can outnumber its repair inside the
    /// documents both occur in. Only a virama, since ಅಧಿಕಾರಿಗಳ is in fewer documents than
    /// ಅಧಿಕಾರಿಗಳು and is still a word. Wikipedia's
    /// induction leaves this off: there it would drop oblique forms such as ಊರ and ಕಣ್ಣ.
    pub dropped_signs: bool,
}

impl Evidence<'_> {
    /// Training counts alone, as for Wikipedia.
    pub fn of(train: &Counts) -> Evidence<'_> {
        Evidence {
            train,
            documents: None,
            reference: None,
            variants: None,
            dropped_signs: false,
        }
    }

    /// True when `word` is 1 confusion (or, with `dropped_signs`, 1 dropped sign) away from
    /// an accepted word that is far more frequent in the training counts, or from an
    /// accepted word or a clean word of the training text far more frequent in the reference
    /// counts, or 1 dropped virama away from a clean word in at least as many training
    /// documents. Counts are compared within 1 corpus only, since corpora differ in size.
    fn looks_misspelled(&self, word: &str, analyzer: &Analyzer) -> bool {
        let listed = |other: &String| {
            self.variants
                .is_some_and(|variants| variants.contains(&(word.to_string(), other.clone())))
        };
        let mut others = confusions(word);
        if self.dropped_signs {
            others.extend(with_a_dropped_sign(word, DROPPED_SIGNS));
        }
        others.retain(|other| !listed(other));
        let short = short_beside_a_long_a_form(word, analyzer);
        let more_frequent = |counts: &Counts, real: &dyn Fn(&str) -> bool| {
            let n = counts.get(word).max(1);
            others.iter().any(|other| {
                let ratio = if short == Some(other) {
                    LONG_A_MISSPELLING_RATIO
                } else {
                    MISSPELLING_RATIO
                };
                counts.get(other) >= n * ratio && real(other)
            })
        };
        more_frequent(self.train, &|w| analyzer.accepts(w))
            || self.reference.is_some_and(|reference| {
                more_frequent(reference, &|w| {
                    analyzer.accepts(w) || (is_clean(w) && self.train.get(w) > 0)
                })
            })
            || (self.dropped_signs
                && self.documents.is_some_and(|docs| {
                    with_a_dropped_sign(word, &[VIRAMA]).iter().any(|other| {
                        !listed(other)
                            && is_clean(other)
                            && docs.get(other) >= docs.get(word).max(MIN_DOCUMENTS)
                    })
                }))
    }

    fn in_enough_documents(&self, word: &str) -> bool {
        self.documents
            .is_none_or(|docs| docs.get(word) >= MIN_DOCUMENTS)
    }
}

/// Pairs of spellings that are both standard, each pair in both orders.
pub type Variants = std::collections::HashSet<(String, String)>;

/// Reads `standard<TAB>variant<TAB>reason` lines as (standard, variant) pairs; `#` starts a
/// comment line.
pub fn parse_standard_spellings(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|line| {
            let mut columns = line.split('\t');
            Some((
                normalize(columns.next()?.trim()),
                normalize(columns.next()?.trim()),
            ))
        })
        .collect()
}

/// The pairs of [`parse_standard_spellings`], each in both orders.
pub fn parse_variants(text: &str) -> Variants {
    parse_standard_spellings(text)
        .into_iter()
        .flat_map(|(a, b)| [(a.clone(), b.clone()), (b, a)])
        .collect()
}

/// The misspellings 1 confusion from a standard spelling or its variant that `accepts`
/// rejects: the ones for which a speller should suggest the standard spelling first.
pub fn near_misses(standard: &str, variant: &str, accepts: &dyn Fn(&str) -> bool) -> Vec<String> {
    let mut out: Vec<String> = confusions(standard)
        .into_iter()
        .chain(confusions(variant))
        .filter(|m| !accepts(m))
        .collect();
    out.sort();
    out.dedup();
    out
}

/// True when `word` is Kannada script with every akshara well formed: no stray sign, no
/// Latin letter, digit or replacement character, and no Old Kannada letter, which in
/// modern text means a conversion error.
pub fn is_clean(word: &str) -> bool {
    !word.is_empty()
        && !kannadi::has_old_kannada(word)
        && kannadi::aksharas(word).all(|a| a.is_syllable() && a.is_well_formed())
}

const INDUCIBLE: &[Class] = &[
    Class::Noun(Declension::Tree),
    Class::Noun(Declension::Boy),
    Class::Noun(Declension::House),
    Class::Noun(Declension::Girl),
    Class::Noun(Declension::Forest),
    Class::Noun(Declension::Thing),
    Class::Noun(Declension::Loan),
    Class::Noun(Declension::LoanDoubled),
];

pub struct Induced {
    pub stems: Vec<Entry>,
    pub whole_words: Vec<Entry>,
    pub likely_misspellings: usize,
}

/// Signs that writers leave out of a word: ಸಲ್ಲಿಸುವದು for ಸಲ್ಲಿಸುವುದು, ಮಾಹತಿ for ಮಾಹಿತಿ,
/// ವಿರುದಧ for ವಿರುದ್ಧ.
const DROPPED_SIGNS: &[char] = &['ು', 'ಿ', VIRAMA];

const VOWEL_SIGNS: &[char] = &['ಾ', 'ಿ', 'ೀ', 'ು', 'ೂ', 'ೃ', 'ೆ', 'ೇ', 'ೈ', 'ೊ', 'ೋ', 'ೌ'];

/// Every spelling of `word` with 1 of `signs` put back after a bare consonant.
fn with_a_dropped_sign(word: &str, signs: &[char]) -> Vec<String> {
    let chars: Vec<char> = word.chars().collect();
    let bare = |i: usize| {
        is_consonant(chars[i])
            && chars
                .get(i + 1)
                .is_none_or(|&c| !is_vowel_sign(c) && c != VIRAMA && c != NUKTA)
    };
    let mut out = Vec::new();
    for i in (0..chars.len()).filter(|&i| bare(i)) {
        for &sign in signs {
            let mut edited = chars.clone();
            edited.insert(i + 1, sign);
            out.push(edited.into_iter().collect());
        }
    }
    out
}

/// A consonant-final loan stem must itself occur in the corpus, and must not be a known
/// word with its "ು" dropped: otherwise ಎಂದು and ನಟರು yield the false stems ಎಂದ್ and ನಟರ್.
fn plausible_loan(stem: &str, class: Class, analyzer: &Analyzer, train: &Counts) -> bool {
    if !matches!(
        class,
        Class::Noun(Declension::Loan | Declension::LoanDoubled)
    ) {
        return true;
    }
    let with_u = format!("{}ು", stem.trim_end_matches(VIRAMA));
    train.get(stem) >= MIN_COUNT && !analyzer.accepts(&with_u)
}

/// Pieces of words that 3 or more forms happen to support: ನಿಂದ್ of ನಿಂದ, ಹೆಸ of ಹೆಸರು. No
/// ratio tells them from names such as ಗೋವಿಂದ್ beside ಗೋವಿಂದ. Listed without a final ್ or ು.
const PIECES: &[&str] = &[
    "ಇತ",
    "ಗೊಳಿಸಿದ",
    "ನಂತ",
    "ನಲ್ಲಿದ್ದ",
    "ನಾಗಿದ್ದ",
    "ನಿಂದ",
    "ಯರ",
    "ಯವ",
    "ಯಾಗಿದ್ದ",
    "ಯಾದ",
    "ರಷ್ಟಿದ್ದ",
    "ರಾಗಿದ್ದ",
    "ರಾದ",
    "ರಾದರ",
    "ರಿಂದ",
    "ವಡೋದ",
    "ವುಂಟ",
    "ಹೆಸ",
    "ಹೆಸರ",
];

fn is_piece(stem: &str) -> bool {
    PIECES.contains(&stem.trim_end_matches([VIRAMA, 'ು']))
}

/// The known word that `stem` is with a virama or "ು" added, when `stem` is hardly ever written.
fn known_word_with_a_stray_sign(stem: &str, analyzer: &Analyzer, train: &Counts) -> Option<String> {
    let word = stem.strip_suffix([VIRAMA, 'ು'])?;
    (train.get(word) >= STRAY_SIGN_RATIO * train.get(stem).max(1) && analyzer.accepts(word))
        .then(|| word.to_string())
}

/// False for a word that also joins adverbs and pieces of verbs: ಹಾಗಿದ್ದ, ಹಾಗೊಂದು and ಹೊರಬಿದ್ದ
/// do not show the nouns ಹಾಗು and ಹೊರಬು. The copula and ಎಂದು join nouns far more often.
fn shows_a_noun(rule: &Rule) -> bool {
    match rule.tags.strip_prefix('|') {
        Some(joined) => ["ಆಗು", "ಎನ್ನು", "ಅಲ್ಲ"].iter().any(|w| joined.starts_with(w)),
        None => true,
    }
}

/// Verbs that Kannada joins to a word to make a new verb: ಸಕ್ರಿಯಗೊಳಿಸು, ಸ್ಪಷ್ಟಪಡಿಸು, ರದ್ದುಮಾಡು,
/// ಪ್ರದರ್ಶನಗೊಳ್ಳು, ಮರೆತುಹೋಗು, ಮುಚ್ಚಿಡು, ಕರೆದೊಯ್ಯು.
const REGULAR_MAKERS: &[&str] = &["ಗೊಳಿಸು", "ಪಡಿಸು", "ಮಾಡು", "ಹಾಕು", "ಹಿಡಿ", "ನೀಡು"];
const IRREGULAR_MAKERS: &[&str] = &["ಗೊಳ್ಳು", "ಪಡು", "ಹೋಗು", "ಕೊಡು", "ಬರು", "ಬೀಳು", "ಿಡು", "ೊಯ್ಯು"];

/// The stems of each irregular maker, as they end a compound, with the maker.
fn irregular_maker_stems() -> &'static [(Class, String, &'static str)] {
    static STEMS: OnceLock<Vec<(Class, String, &'static str)>> = OnceLock::new();
    STEMS.get_or_init(|| {
        const WORD: &str = "ಪದ";
        IRREGULAR_MAKERS
            .iter()
            .flat_map(|&maker| {
                let stems = irregular_stems(&format!("{WORD}{maker}")).expect("irregular");
                let ending = move |class| {
                    move |stem: String| (class, stem.trim_start_matches(WORD).to_string(), maker)
                };
                let root = std::iter::once(stems.root).map(ending(Class::VerbRoot));
                let past = stems.past.into_iter().map(ending(Class::VerbPast));
                let participle = stems.participle.into_iter();
                root.chain(past)
                    .chain(participle.map(ending(Class::VerbParticiple)))
            })
            .collect()
    })
}

/// The root of the verb `stem` belongs to, for the endings that new verbs take: ಿಸು and the
/// makers.
fn verb_root(stem: &str, class: Class) -> Option<String> {
    if class == Class::Verb {
        let new = stem.ends_with("ಿಸು") || REGULAR_MAKERS.iter().any(|m| stem.ends_with(m));
        return new.then(|| stem.to_string());
    }
    irregular_maker_stems()
        .iter()
        .filter(|(c, _, _)| *c == class)
        .find_map(|(_, ending, maker)| {
            Some(format!("{}{maker}", stem.strip_suffix(ending.as_str())?))
        })
}

/// The part of `root` before the maker it ends in, with that maker.
fn split_maker(root: &str) -> Option<(&str, &'static str)> {
    let mut makers = REGULAR_MAKERS.iter().chain(IRREGULAR_MAKERS);
    makers.find_map(|&maker| Some((root.strip_suffix(maker)?, maker)))
}

/// A verb made with a maker needs a known word before it, so that a misspelled noun
/// (ಅಭಿವೃದ್ದಿಗೊಳಿಸು) does not become a verb. Alar has the short verbs in ಿಸು, so a short new
/// one is a piece of a word, such as ವೆನಿಸು.
fn plausible_verb(root: &str, analyzer: &Analyzer) -> bool {
    let known = |word: &str| akshara_count(word) >= 2 && analyzer.accepts(word);
    match split_maker(root) {
        // ಗಮನದಲ್ಲಿಡು is ಗಮನದಲ್ಲಿ + ಇಡು, ತೆರೆದಿಡು is ತೆರೆದು + ಇಡು, ದೂರವಿಡು is ದೂರವು + ಇಡು.
        Some((word, maker)) if maker.starts_with(is_vowel_sign) => {
            known(&format!("{word}ಿ")) || known(&format!("{word}ು"))
        }
        Some((word, _)) => known(word),
        None => akshara_count(root) >= 4,
    }
}

/// Every spelling of `word` with 1 vowel sign left out or put after a bare consonant.
fn vowel_sign_slips(word: &str) -> Vec<String> {
    let chars: Vec<char> = word.chars().collect();
    let mut out = Vec::new();
    for i in 0..chars.len() {
        if is_vowel_sign(chars[i]) {
            let mut edited = chars.clone();
            edited.remove(i);
            out.push(edited.into_iter().collect());
        }
    }
    out.extend(with_a_dropped_sign(word, VOWEL_SIGNS));
    out
}

/// True when a word that `known` accepts is at most `steps` confusions from `word`.
fn is_near(word: &str, steps: usize, known: &dyn Fn(&str) -> bool) -> bool {
    steps > 0
        && confusions(word)
            .iter()
            .any(|other| known(other) || is_near(other, steps - 1, known))
}

fn verb_entries(root: &str) -> Vec<Entry> {
    match irregular_stems(root) {
        Some(stems) => irregular_entries(&stems),
        None => vec![Entry::new(root, Class::Verb)],
    }
}

/// The words of `unknown`, by position, that each key could explain: those with a split whose
/// stem and rule `key` accepts. Keys with fewer than [`MIN_FORMS`] words are left out, and
/// those with the most words come first.
fn by_support<K: Clone + Ord + Hash>(
    unknown: &[(&str, u64)],
    analyzer: &Analyzer,
    key: impl Fn(&str, &Rule) -> Option<K>,
) -> Vec<(K, Vec<u32>)> {
    let mut support: HashMap<K, Vec<u32>> = HashMap::new();
    for (id, &(word, _)) in unknown.iter().enumerate() {
        for (stem, rule) in analyzer.splits(word) {
            let Some(key) = key(&stem, rule) else {
                continue;
            };
            let ids = support.entry(key).or_default();
            if ids.last() != Some(&(id as u32)) {
                ids.push(id as u32);
            }
        }
    }
    let mut candidates: Vec<(K, Vec<u32>)> = support
        .into_iter()
        .filter(|(_, ids)| ids.len() >= MIN_FORMS)
        .collect();
    let weight = |ids: &[u32]| ids.iter().map(|&i| unknown[i as usize].1).sum::<u64>();
    candidates.sort_by(|a, b| {
        (b.1.len(), weight(&b.1))
            .cmp(&(a.1.len(), weight(&a.1)))
            .then_with(|| a.0.cmp(&b.0))
    });
    candidates
}

/// ಶಾಖ for ಶಾಖಾ, the form of the noun ಶಾಖೆ in ಶಾಖಾ ಕಚೇರಿ, "branch office".
fn short_beside_a_long_a_form<'a>(word: &'a str, analyzer: &Analyzer) -> Option<&'a str> {
    word.strip_suffix('ಾ').filter(|short| {
        let noun = format!("{short}ೆ");
        let readings = analyzer.analyze(&noun);
        readings.iter().any(|a| a.lemma == noun && a.pos == "n")
    })
}

/// The noun in ಆ whose forms were read as `stem` joined to ಆದ or ಆಗಿ: ಸಿನಿಮಾ for ಸಿನಿಮು
/// (ಸಿನಿಮಾದ), ಇಂಡಿಯಾ for ಇಂಡಿ (ಇಂಡಿಯಾದ).
fn hidden_noun_in_long_a(stem: &str, train: &Counts) -> Option<String> {
    let noun = match stem.strip_suffix(['ು', VIRAMA]) {
        Some(bare) => format!("{bare}ಾ"),
        None if stem.ends_with('ಿ') => format!("{stem}ಯಾ"),
        None => return None,
    };
    (train.get(&noun) >= train.get(stem).max(1) * MISSPELLING_RATIO).then_some(noun)
}

/// The nouns in ವಾದ, "-ism", that have a word for a believer: ಉಗ್ರವಾದ beside ಉಗ್ರವಾದಿ. Their
/// forms cannot show it, since ಉಗ್ರವಾದವನ್ನು is also "those that are fierce".
fn isms(analyzer: &Analyzer, train: &Counts) -> Vec<Entry> {
    train
        .sorted()
        .into_iter()
        .filter(|&(word, n)| n >= MIN_COUNT && word.ends_with("ವಾದ") && is_clean(word))
        .filter(|&(word, _)| train.get(&format!("{word}ಿ")) >= MIN_COUNT)
        .filter(|&(word, _)| {
            !analyzer
                .analyze(word)
                .iter()
                .any(|a| a.pos == "n" && a.stem == word)
        })
        .map(|(word, _)| Entry::new(word, Class::Noun(Declension::Tree)))
        .collect()
}

pub fn induce(analyzer: &Analyzer, evidence: &Evidence) -> Induced {
    let train = evidence.train;
    let mut likely_misspellings = 0;
    let unknown: Vec<(&str, u64)> = train
        .sorted()
        .into_iter()
        .filter(|&(w, n)| {
            n >= MIN_COUNT && is_clean(w) && evidence.in_enough_documents(w) && !analyzer.accepts(w)
        })
        .filter(|&(w, _)| {
            let misspelled = evidence.looks_misspelled(w, analyzer);
            likely_misspellings += usize::from(misspelled);
            !misspelled
        })
        .collect();

    let mut explained = vec![false; unknown.len()];
    let mut inflected = vec![false; unknown.len()];
    let mut induced = Induced {
        stems: Vec::new(),
        whole_words: Vec::new(),
        likely_misspellings,
    };
    let mut verbs: HashSet<String> = HashSet::new();
    let known = |w: &str, verbs: &HashSet<String>| analyzer.accepts(w) || verbs.contains(w);
    for (root, ids) in by_support(&unknown, analyzer, |stem, rule| verb_root(stem, rule.class)) {
        if known(&root, &verbs) || !plausible_verb(&root, analyzer) {
            continue;
        }
        let near = is_near(&root, 2, &|w| known(w, &verbs))
            // ಮಿತಗೊಳಿಸು and ಮಿತಿಗೊಳಿಸು are 2 verbs, made of ಮಿತ and ಮಿತಿ.
            || (split_maker(&root).is_none()
                && vowel_sign_slips(&root).iter().any(|w| known(w, &verbs)));
        if near {
            induced.likely_misspellings += 1;
            continue;
        }
        for i in ids {
            explained[i as usize] = true;
        }
        induced.stems.extend(verb_entries(&root));
        verbs.insert(root);
    }
    for ism in isms(analyzer, train) {
        for (i, &(word, _)) in unknown.iter().enumerate() {
            explained[i] |= word.starts_with(ism.stem.as_str())
                && analyzer
                    .splits(word)
                    .any(|(stem, rule)| stem == ism.stem && rule.class == ism.class);
        }
        induced.stems.push(ism);
    }
    let nouns = by_support(&unknown, analyzer, |stem, rule| {
        (INDUCIBLE.contains(&rule.class)
            && akshara_count(stem) >= 2
            && is_clean(stem)
            && shows_a_noun(rule))
        .then(|| (stem.to_string(), rule.class))
    });
    for ((stem, class), ids) in nouns {
        let fresh: Vec<u32> = ids
            .into_iter()
            .filter(|&i| !explained[i as usize])
            .collect();
        if fresh.len() < MIN_FORMS
            || is_piece(&stem)
            || !plausible_loan(&stem, class, analyzer, train)
        {
            continue;
        }
        // A stem that is already a word, such as the verb form ಮುಖ್ಯವಾದುದು, is not a new noun,
        // but the noun forms it is written in are words: ಮುಖ್ಯವಾದುದೆಂದರೆ.
        let known = if analyzer.accepts(&stem) {
            Some(String::new())
        } else {
            hidden_noun_in_long_a(&stem, train)
                .or_else(|| known_word_with_a_stray_sign(&stem, analyzer, train))
        };
        if let Some(known) = known {
            for i in fresh {
                // ನಟ್ನ starts with ನಟ but is not a form of it.
                let rest = unknown[i as usize].0.strip_prefix(known.as_str());
                inflected[i as usize] |= rest.is_some_and(|r| !r.starts_with(VIRAMA));
            }
            continue;
        }
        if evidence.looks_misspelled(&stem, analyzer) {
            induced.likely_misspellings += 1;
            continue;
        }
        for i in fresh {
            explained[i as usize] = true;
        }
        induced.stems.push(Entry::new(&stem, class));
    }
    for (i, &(word, n)) in unknown.iter().enumerate() {
        if explained[i] || (n < MIN_WHOLE_WORD && !inflected[i]) {
            continue;
        }
        induced.whole_words.push(Entry {
            pos: "x".to_string(),
            ..Entry::new(word, Class::Fixed)
        });
    }
    induced
}

#[cfg(test)]
mod tests {
    use super::*;
    use kannada_morph::Lexicon;

    fn counts(words: &[(&str, u64)]) -> Counts {
        let mut c = Counts::default();
        for &(w, n) in words {
            c.add(w.to_string(), n);
        }
        c
    }

    #[test]
    fn loan_stems_must_occur_and_not_hide_a_known_word() {
        let analyzer = Analyzer::new(Lexicon::from_entries(
            ["ನಟ", "ಗೋವಿಂದ"].map(|name| Entry::new(name, Class::Noun(Declension::Boy))),
        ));
        let train = counts(&[
            ("ನಟ", 900),
            ("ನಟ್", 9),
            ("ನಟ್ನ", 9),
            ("ನಟ್ನಲ್ಲಿ", 9),
            ("ನಟ್ಗೆ", 9),
            ("ನಟಿನ", 9),
            ("ನಟಿನಲ್ಲಿ", 9),
            ("ನಟಿನಿಂದ", 9),
            ("ನಟರ್", 9),
            ("ನಟರ್ನ", 9),
            ("ನಟರ್ನಲ್ಲಿ", 9),
            ("ನಟರ್ಗೆ", 9),
            ("ಗಿಗ್ನ", 9),
            ("ಗಿಗ್ನಲ್ಲಿ", 9),
            ("ಗಿಗ್ಗೆ", 9),
            ("ಗೋವಿಂದ", 90),
            ("ಗೋವಿಂದ್", 9),
            ("ಗೋವಿಂದ್ನ", 9),
            ("ಗೋವಿಂದ್ನಲ್ಲಿ", 9),
            ("ಗೋವಿಂದ್ಗೆ", 9),
            ("ಬ್ಯಾಂಕ್", 9),
            ("ಬ್ಯಾಂಕ್ನ", 9),
            ("ಬ್ಯಾಂಕ್ನಲ್ಲಿ", 9),
        ]);
        let induced = induce(&analyzer, &Evidence::of(&train));
        let kept: Vec<&str> = induced
            .whole_words
            .iter()
            .map(|e| e.stem.as_str())
            .collect();
        assert!(
            kept.contains(&"ನಟಿನಿಂದ") && !kept.contains(&"ನಟ್ನ"),
            "{kept:?}"
        );
        let stems: Vec<String> = induced.stems.into_iter().map(|e| e.stem).collect();
        for name in ["ಬ್ಯಾಂಕ್", "ಗೋವಿಂದ್"] {
            assert!(stems.contains(&name.to_string()), "{name}: {stems:?}");
        }
        assert!(!stems.contains(&"ನಟರ್".to_string()), "hides ನಟರು: {stems:?}");
        for stray in ["ನಟ್", "ನಟು"] {
            assert!(!stems.contains(&stray.to_string()), "{stray}: {stems:?}");
        }
        assert!(
            !stems.contains(&"ಗಿಗ್".to_string()),
            "never written alone: {stems:?}"
        );
    }

    #[test]
    fn an_ism_with_a_word_for_its_believer_is_a_noun() {
        let analyzer = Analyzer::new(Lexicon::from_entries(
            ["ಉಗ್ರ", "ನಿಜ"].map(|word| Entry::new(word, Class::Noun(Declension::Tree))),
        ));
        let train = counts(&[
            ("ಉಗ್ರವಾದ", 9),
            ("ಉಗ್ರವಾದಿ", 9),
            ("ಉಗ್ರವಾದದ", 30),
            ("ನಿಜವಾದ", 9),
            ("ನಿಜವಾದದ", 9),
        ]);
        let induced = induce(&analyzer, &Evidence::of(&train));
        let stems: Vec<&str> = induced.stems.iter().map(|e| &*e.stem).collect();
        assert_eq!(stems, ["ಉಗ್ರವಾದ"]);
        assert!(induced.whole_words.is_empty());
    }

    #[test]
    fn does_not_induce_a_stem_from_the_forms_of_a_noun_in_long_a() {
        let analyzer = Analyzer::new(Lexicon::from_entries(std::iter::empty()));
        let stems = |noun: &str, uses: u64, stem: &str| {
            let base = stem.trim_end_matches(['ು', VIRAMA]);
            let glide = if base.ends_with('ಿ') { "ಯ" } else { "" };
            let mut train = counts(&[(noun, uses), (stem, 3)]);
            for end in ["ಾದ", "ಾಗಿ", "ಾಗಿದೆ", "ಾದರೆ"] {
                train.add(format!("{base}{glide}{end}"), 9);
            }
            induce(&analyzer, &Evidence::of(&train))
                .stems
                .into_iter()
                .any(|e| e.stem == stem)
        };
        for (noun, stem) in [("ಸಿನಿಮಾ", "ಸಿನಿಮು"), ("ಇಂಡಿಯಾ", "ಇಂಡಿ")]
        {
            assert!(!stems(noun, 9, stem), "{stem} hides {noun}");
            assert!(stems(noun, 8, stem), "{stem} beside a rare {noun}");
        }
    }

    #[test]
    fn keeps_the_noun_forms_of_a_word_that_is_not_a_new_noun() {
        let words = |lexicon: &[(&str, Class)], train: &[(&str, u64)]| {
            let mut kept = whole_words(&Evidence::of(&counts(train)), lexicon);
            kept.sort();
            kept
        };
        let known = [("ಅನೇಕ", Class::Fixed), ("ಅನೇಕರು", Class::Fixed)];
        let forms = [("ಅನೇಕರಿಗೆ", 9), ("ಅನೇಕರನ್ನು", 9), ("ಅನೇಕರಲ್ಲಿ", 9), ("ಅಪರೂಪ", 9)];
        assert_eq!(words(&known, &forms), ["ಅನೇಕರನ್ನು", "ಅನೇಕರಲ್ಲಿ", "ಅನೇಕರಿಗೆ"]);
        assert!(words(&known, &forms[..2]).is_empty(), "too few forms");
        let film = [
            ("ಸಿನಿಮಾ", 90),
            ("ಸಿನಿಮು", 3),
            ("ಸಿನಿಮಾದ", 9),
            ("ಸಿನಿಮಾಗಿದೆ", 9),
            ("ಸಿನಿಮಾದರೆ", 9),
        ];
        assert_eq!(words(&[], &film), ["ಸಿನಿಮಾ", "ಸಿನಿಮಾಗಿದೆ", "ಸಿನಿಮಾದ", "ಸಿನಿಮಾದರೆ"]);
    }

    #[test]
    fn does_not_induce_a_stem_that_is_already_a_word() {
        let analyzer = Analyzer::new(Lexicon::from_entries([Entry::new("ಮಾಡು", Class::Verb)]));
        let train = counts(&[("ಮಾಡಬಹುದನ್ನು", 9), ("ಮಾಡಬಹುದಿಗೆ", 9), ("ಮಾಡಬಹುದಿನ", 9)]);
        let induced = induce(&analyzer, &Evidence::of(&train));
        assert!(
            induced.stems.iter().all(|e| e.stem != "ಮಾಡಬಹುದು"),
            "{:?}",
            induced.stems
        );
    }

    #[test]
    fn a_malformed_stem_is_not_learned() {
        let analyzer = Analyzer::new(Lexicon::from_entries([]));
        let forms = ["", "ದ", "ದೆ"].map(|end| format!("ಸಾಧ್ಯತೆಯಿಲ್ಲ{end}"));
        let train = counts(&forms.each_ref().map(|form| (form.as_str(), 9)));
        let stems = induce(&analyzer, &Evidence::of(&train)).stems;
        assert!(stems.iter().all(|e| is_clean(&e.stem)), "{stems:?}");
    }

    #[test]
    fn listed_pieces_of_words_are_not_stems() {
        let analyzer = Analyzer::new(Lexicon::from_entries([]));
        for (piece, name) in [
            ("ಇತ", "ಗಿತ"),
            ("ಗೊಳಿಸಿದ", "ಗಾಳಿಸಿದ"),
            ("ನಂತ್", "ಗಂತ್"),
            ("ನಲ್ಲಿದ್ದ", "ಗಲ್ಲಿದ್ದ"),
            ("ನಾಗಿದ್ದ", "ಗಾಗಿದ್ದ"),
            ("ನಿಂದ್", "ಗಿಂದ್"),
            ("ಯರ್", "ಗರ್"),
            ("ಯವ", "ಗವ"),
            ("ಯಾಗಿದ್ದ", "ಗಾಗಿದ್ದ"),
            ("ಯಾದ", "ಗಾದ"),
            ("ರಷ್ಟಿದ್ದ", "ಗಷ್ಟಿದ್ದ"),
            ("ರಾಗಿದ್ದ", "ಗಾಗಿದ್ದ"),
            ("ರಾದ", "ಗಾದ"),
            ("ರಾದರ್", "ಗಾದರ್"),
            ("ರಿಂದ್", "ಗಿಂದ್"),
            ("ವಡೋದ", "ಗಡೋದ"),
            ("ವುಂಟ್", "ಗುಂಟ್"),
            ("ಹೆಸ", "ಗೆಸ"),
            ("ಹೆಸರ", "ಗೆಸರ"),
        ] {
            let learned = |stem: &str| {
                let forms = ["", "ನ", "ನಲ್ಲಿ", "ನಿಂದ"].map(|end| format!("{stem}{end}"));
                let train = counts(&forms.each_ref().map(|form| (form.as_str(), 9)));
                let stems = induce(&analyzer, &Evidence::of(&train)).stems;
                stems.iter().any(|e| e.stem == stem)
            };
            assert!(learned(name), "{name}");
            assert!(!learned(piece), "{piece}");
        }
        assert!(is_piece("ನಿಂದು") && !is_piece("ಗೋವಿಂದ್"));
    }

    #[test]
    fn induces_a_stem_from_its_forms_and_skips_misspellings() {
        let analyzer = Analyzer::new(Lexicon::from_entries([Entry::new("ಹಾಗೂ", Class::Fixed)]));
        let train = counts(&[
            ("ಬೆಂಗಳೂರು", 50),
            ("ಬೆಂಗಳೂರಿನ", 40),
            ("ಬೆಂಗಳೂರಿನಲ್ಲಿ", 30),
            ("ಹಾಗೂ", 1000),
            ("ಹಾಗು", 100),
            ("ಯುನೈಟೆಡ್", 25),
            ("ಅಪರೂಪ", 3),
        ]);
        let induced = induce(&analyzer, &Evidence::of(&train));
        let stems: Vec<(&str, Class)> = induced
            .stems
            .iter()
            .map(|e| (e.stem.as_str(), e.class))
            .collect();
        assert_eq!(stems, [("ಬೆಂಗಳೂರು", Class::Noun(Declension::Forest))]);
        let whole: Vec<&str> = induced
            .whole_words
            .iter()
            .map(|e| e.stem.as_str())
            .collect();
        assert_eq!(whole, ["ಯುನೈಟೆಡ್"]);
        assert_eq!(induced.likely_misspellings, 1);
    }

    #[test]
    fn learns_verbs_made_from_known_words() {
        let analyzer = Analyzer::new(Lexicon::from_entries([
            Entry::new("ಸಕ್ರಿಯ", Class::Adjective),
            Entry::new("ಪ್ರದರ್ಶನ", Class::Noun(Declension::Tree)),
            Entry::new("ಸಂಬಂಧಿಸು", Class::Verb),
            Entry::new("ಪ್ರತಿಕ್ರಿಯಿಸು", Class::Verb),
            Entry::new("ನೆರವೇರಿಸು", Class::Verb),
            Entry::new("ಮಿತಿಗೊಳಿಸು", Class::Verb),
            Entry::new("ಮಿತ", Class::Adjective),
        ]));
        let train = counts(&[
            ("ಸಕ್ರಿಯಗೊಳಿಸಿ", 9),
            ("ಸಕ್ರಿಯಗೊಳಿಸುವ", 9),
            ("ಸಕ್ರಿಯಗೊಳಿಸಲು", 9),
            ("ಪ್ರದರ್ಶನಗೊಂಡ", 9),
            ("ಪ್ರದರ್ಶನಗೊಂಡಿದೆ", 9),
            ("ಪ್ರದರ್ಶನಗೊಳ್ಳುವ", 9),
            ("ಚಿತ್ರೀಕರಿಸಿದ", 9),
            ("ಚಿತ್ರೀಕರಿಸುವ", 9),
            ("ಚಿತ್ರೀಕರಿಸಲು", 9),
            ("ಅಭಿವೃದ್ದಿಗೊಳಿಸಿ", 9),
            ("ಅಭಿವೃದ್ದಿಗೊಳಿಸುವ", 9),
            ("ಅಭಿವೃದ್ದಿಗೊಳಿಸಲು", 9),
            ("ಸಂಬಂದಿಸಿದ", 9),
            ("ಸಂಬಂದಿಸುವ", 9),
            ("ಸಂಬಂದಿಸಲು", 9),
            ("ಸಂಭಂದಿಸಿದ", 9),
            ("ಸಂಭಂದಿಸುವ", 9),
            ("ಸಂಭಂದಿಸಲು", 9),
            ("ಪ್ರತಿಕ್ರಯಿಸಿದ", 9),
            ("ಪ್ರತಿಕ್ರಯಿಸುವ", 9),
            ("ಪ್ರತಿಕ್ರಯಿಸಲು", 9),
            ("ನೆರೆವೇರಿಸಿದ", 9),
            ("ನೆರೆವೇರಿಸುವ", 9),
            ("ನೆರೆವೇರಿಸಲು", 9),
            ("ಮಿತಗೊಳಿಸಿದ", 9),
            ("ಮಿತಗೊಳಿಸುವ", 9),
            ("ಮಿತಗೊಳಿಸಲು", 9),
            ("ವೆನಿಸಿದ", 9),
            ("ವೆನಿಸುವ", 9),
            ("ವೆನಿಸಲು", 9),
        ]);
        let induced = induce(&analyzer, &Evidence::of(&train));
        let verbs: Vec<&str> = induced
            .stems
            .iter()
            .filter(|e| matches!(e.class, Class::Verb | Class::VerbRoot))
            .map(|e| e.stem.as_str())
            .collect();
        assert_eq!(verbs, ["ಚಿತ್ರೀಕರಿಸು", "ಪ್ರದರ್ಶನಗೊಳ್ಳು", "ಮಿತಗೊಳಿಸು", "ಸಕ್ರಿಯಗೊಳಿಸು"]);
        let learned = Analyzer::new(Lexicon::from_entries(induced.stems));
        for form in ["ಸಕ್ರಿಯಗೊಳಿಸಲಾಗಿದೆ", "ಪ್ರದರ್ಶನಗೊಳ್ಳುತ್ತಿದೆ", "ಪ್ರದರ್ಶನಗೊಂಡಿತ್ತು", "ಚಿತ್ರೀಕರಿಸಿದರು"]
        {
            assert!(learned.accepts(form), "{form}");
        }
    }

    #[test]
    fn learns_verbs_that_end_in_a_known_verb() {
        let known = [
            ("ರದ್ದು", Class::Noun(Declension::Forest)),
            ("ದೂರ", Class::Noun(Declension::Tree)),
            ("ಮುಚ್ಚು", Class::Verb),
            ("ಅಳಿಸು", Class::Verb),
            ("ಕಂಡು", Class::VerbParticiple),
            ("ಮರೆತು", Class::VerbParticiple),
            ("ತೆರೆದು", Class::VerbParticiple),
        ];
        let analyzer = Analyzer::new(Lexicon::from_entries(
            known
                .into_iter()
                .map(|(word, class)| Entry::new(word, class)),
        ));
        let learned = |forms: [&str; 3]| -> Vec<String> {
            let train = counts(&forms.map(|form| (form, 9)));
            let stems = induce(&analyzer, &Evidence::of(&train)).stems;
            let verb = |e: &Entry| matches!(e.class, Class::Verb | Class::VerbRoot);
            stems.into_iter().filter(verb).map(|e| e.stem).collect()
        };
        for (root, forms) in [
            ("ರದ್ದುಮಾಡು", ["ರದ್ದುಮಾಡಿ", "ರದ್ದುಮಾಡಿದ", "ರದ್ದುಮಾಡಲು"]),
            ("ಅಳಿಸಿಹಾಕು", ["ಅಳಿಸಿಹಾಕಿ", "ಅಳಿಸಿಹಾಕಿದ", "ಅಳಿಸಿಹಾಕಲು"]),
            ("ಕಂಡುಹಿಡಿ", ["ಕಂಡುಹಿಡಿದು", "ಕಂಡುಹಿಡಿದ", "ಕಂಡುಹಿಡಿಯಲು"]),
            ("ಮರೆತುಹೋಗು", ["ಮರೆತುಹೋಗಿದೆ", "ಮರೆತುಹೋದ", "ಮರೆತುಹೋಗುವ"]),
            ("ರದ್ದುಕೊಡು", ["ರದ್ದುಕೊಟ್ಟು", "ರದ್ದುಕೊಟ್ಟ", "ರದ್ದುಕೊಡುವ"]),
            ("ಮರೆತುಬರು", ["ಮರೆತುಬಂದು", "ಮರೆತುಬಂದ", "ಮರೆತುಬರುವ"]),
            ("ಮರೆತುಬೀಳು", ["ಮರೆತುಬಿದ್ದು", "ಮರೆತುಬಿದ್ದ", "ಮರೆತುಬೀಳುವ"]),
            ("ಮುಚ್ಚಿಡು", ["ಮುಚ್ಚಿಟ್ಟು", "ಮುಚ್ಚಿಟ್ಟ", "ಮುಚ್ಚಿಡುವ"]),
            ("ತೆರೆದಿಡು", ["ತೆರೆದಿಟ್ಟು", "ತೆರೆದಿಟ್ಟ", "ತೆರೆದಿಡುವ"]),
            ("ದೂರವಿಡು", ["ದೂರವಿಟ್ಟು", "ದೂರವಿಟ್ಟ", "ದೂರವಿಡುವ"]),
            ("ದೂರದಲ್ಲಿಡು", ["ದೂರದಲ್ಲಿಟ್ಟು", "ದೂರದಲ್ಲಿಟ್ಟ", "ದೂರದಲ್ಲಿಡುವ"]),
            ("ಮರೆತೊಯ್ಯು", ["ಮರೆತೊಯ್ದು", "ಮರೆತೊಯ್ದ", "ಮರೆತೊಯ್ಯುವ"]),
            ("ದೂರನೀಡು", ["ದೂರನೀಡಿ", "ದೂರನೀಡಿದ", "ದೂರನೀಡಲು"]),
        ] {
            assert_eq!(learned(forms), [root]);
        }
        for forms in [
            ["ಕಂಪಮಾಡಿ", "ಕಂಪಮಾಡಿದ", "ಕಂಪಮಾಡಲು"],
            ["ಕಂಪವಿಟ್ಟು", "ಕಂಪವಿಟ್ಟ", "ಕಂಪವಿಡುವ"],
        ] {
            assert!(learned(forms).is_empty(), "{forms:?}");
        }
    }

    #[test]
    fn a_noun_needs_more_than_words_joined_to_it() {
        let analyzer = Analyzer::new(Lexicon::from_entries([Entry::new("ಮಾಡು", Class::Verb)]));
        let train = counts(&[("ಹಾಗಿದ್ದ", 9), ("ಹಾಗಿರುವ", 9), ("ಹಾಗಿದ್ದರೆ", 9), ("ಹಾಗೊಂದು", 9)]);
        let stems = induce(&analyzer, &Evidence::of(&train)).stems;
        assert!(stems.is_empty(), "{stems:?}");
    }

    fn whole_words(evidence: &Evidence, lexicon: &[(&str, Class)]) -> Vec<String> {
        let analyzer = Analyzer::new(Lexicon::from_entries(
            lexicon.iter().map(|&(w, c)| Entry::new(w, c)),
        ));
        induce(&analyzer, evidence)
            .whole_words
            .into_iter()
            .map(|e| e.stem)
            .collect()
    }

    #[test]
    fn leaves_out_words_that_are_not_clean_script() {
        assert!(is_clean("ಬ್ಯಾಂಕ್") && is_clean("ಆ್ಯಸಿಡ್") && is_clean("ದುಃಖ"));
        for bad in [
            "ಕಾರ್\u{0CCD}\u{0CCD}ಡ",
            "ತಮಿೞ್ನಾಡು",
            "ಗೆಜೆ\u{0CBC}ಟಿಯರ್",
            "ಮರA",
            "ಮ\u{FFFD}ರ",
            "\u{0CA9}ರ",
            "ಕಾೀಡು",
            "",
        ] {
            assert!(!is_clean(bad), "{bad}");
        }
        let train = counts(&[("ಕಾರ್\u{0CCD}\u{0CCD}ಡ", 50), ("ತಮಿೞ್ನಾಡು", 50), ("ಯುನೈಟೆಡ್", 25)]);
        assert_eq!(whole_words(&Evidence::of(&train), &[]), ["ಯುನೈಟೆಡ್"]);
    }

    #[test]
    fn with_document_counts_a_word_needs_3_documents() {
        let train = counts(&[("ತಾಮಣಿ", 300), ("ಮಂಜೂರಾತಿ", 30)]);
        let documents = counts(&[("ತಾಮಣಿ", 2), ("ಮಂಜೂರಾತಿ", 3)]);
        let evidence = Evidence {
            documents: Some(&documents),
            ..Evidence::of(&train)
        };
        assert_eq!(whole_words(&evidence, &[]), ["ಮಂಜೂರಾತಿ"]);
    }

    #[test]
    fn judges_misspellings_by_each_corpus_on_its_own() {
        let lexicon = [("ಪೌಷ್ಟಿಕ", Class::Fixed)];
        let train = counts(&[("ಪೌಷ್ಠಿಕ", 160), ("ಪೌಷ್ಟಿಕ", 30)]);
        let wikipedia = counts(&[("ಪೌಷ್ಠಿಕ", 20), ("ಪೌಷ್ಟಿಕ", 200)]);
        assert_eq!(whole_words(&Evidence::of(&train), &lexicon), ["ಪೌಷ್ಠಿಕ"]);
        let evidence = Evidence {
            reference: Some(&wikipedia),
            ..Evidence::of(&train)
        };
        assert!(whole_words(&evidence, &lexicon).is_empty());
    }

    #[test]
    fn a_long_a_form_of_a_noun_is_not_a_misspelling() {
        let lexicon = [
            ("ಶಾಖ", Class::Fixed),
            ("ಶಾಖೆ", Class::Noun(Declension::House)),
            ("ಮಾತ್ರ", Class::Fixed),
            ("ಮಾತ್ರೆ", Class::Noun(Declension::House)),
            ("ಮರ", Class::Fixed),
        ];
        let train = counts(&[
            ("ಶಾಖ", 600),
            ("ಶಾಖಾ", 150),
            ("ಮಾತ್ರ", 14000),
            ("ಮಾತ್ರಾ", 200),
            ("ಮರ", 600),
            ("ಮರಾ", 150),
        ]);
        assert_eq!(whole_words(&Evidence::of(&train), &lexicon), ["ಶಾಖಾ"]);
    }

    #[test]
    fn can_put_back_a_dropped_sign_to_find_a_misspelling() {
        let lexicon = [
            ("ಸಲ್ಲಿಸುವುದು", Class::Fixed),
            ("ಮಾಹಿತಿ", Class::Fixed),
            ("ವಿರುದ್ಧ", Class::Fixed),
        ];
        let train = counts(&[
            ("ಸಲ್ಲಿಸುವುದು", 400),
            ("ಸಲ್ಲಿಸುವದು", 60),
            ("ಮಾಹಿತಿ", 900),
            ("ಮಾಹತಿ", 60),
            ("ವಿರುದ್ಧ", 300),
            ("ವಿರುದಧ", 30),
        ]);
        assert_eq!(
            whole_words(&Evidence::of(&train), &lexicon),
            ["ಮಾಹತಿ", "ಸಲ್ಲಿಸುವದು", "ವಿರುದಧ"]
        );
        let evidence = Evidence {
            dropped_signs: true,
            ..Evidence::of(&train)
        };
        assert!(whole_words(&evidence, &lexicon).is_empty());
    }

    #[test]
    fn the_reference_spelling_need_not_be_in_the_lexicon() {
        let train = counts(&[
            ("ನಿಗಧಿ", 30),
            ("ನಿಗದಿ", 100),
            ("ರುಚಿಕರ", 30),
            ("ೃಚಿಕರ", 1),
            ("ತಹಶೀಲ್ದಾರ್", 30),
        ]);
        let mut kept = whole_words(&Evidence::of(&train), &[]);
        kept.sort();
        assert_eq!(kept, ["ತಹಶೀಲ್ದಾರ್", "ನಿಗದಿ", "ನಿಗಧಿ", "ರುಚಿಕರ"]);
        let wikipedia = counts(&[("ನಿಗದಿ", 9), ("ೃಚಿಕರ", 300), ("ತಹಸೀಲ್ದಾರ್", 300)]);
        let evidence = Evidence {
            reference: Some(&wikipedia),
            ..Evidence::of(&train)
        };
        let mut kept = whole_words(&evidence, &[]);
        kept.sort();
        assert_eq!(kept, ["ತಹಶೀಲ್ದಾರ್", "ನಿಗದಿ", "ರುಚಿಕರ"]);
    }

    #[test]
    fn an_accepted_reference_spelling_need_not_occur_in_the_training_text() {
        let lexicon = [("ಮಾಹಿ", Class::Fixed)];
        let train = counts(&[("ಮಾಹ", 30)]);
        assert_eq!(whole_words(&Evidence::of(&train), &lexicon), ["ಮಾಹ"]);
        let wikipedia = counts(&[("ಮಾಹಿ", 200)]);
        let evidence = Evidence {
            reference: Some(&wikipedia),
            dropped_signs: true,
            ..Evidence::of(&train)
        };
        assert!(whole_words(&evidence, &lexicon).is_empty());
    }

    #[test]
    fn a_repair_in_as_many_documents_marks_conversion_damage() {
        let train = counts(&[
            ("ಪ್ರೊಕ್ಯೂರಮೆಂಟ", 34),
            ("ಪ್ರೊಕ್ಯೂರಮೆಂಟ್", 20),
            ("ಬೆಂಚ", 30),
            ("ಅಧಿಕಾರಿಗಳ", 30),
        ]);
        let documents = counts(&[
            ("ಪ್ರೊಕ್ಯೂರಮೆಂಟ", 3),
            ("ಪ್ರೊಕ್ಯೂರಮೆಂಟ್", 3),
            ("ಬೆಂಚ", 5),
            ("ಬೆಂಚ್", 4),
            ("ಅಧಿಕಾರಿಗಳ", 5),
            ("ಅಧಿಕಾರಿಗಳು", 9),
        ]);
        let evidence = Evidence {
            documents: Some(&documents),
            ..Evidence::of(&train)
        };
        let mut kept = whole_words(&evidence, &[]);
        kept.sort();
        assert_eq!(kept, ["ಅಧಿಕಾರಿಗಳ", "ಪ್ರೊಕ್ಯೂರಮೆಂಟ", "ಪ್ರೊಕ್ಯೂರಮೆಂಟ್", "ಬೆಂಚ"]);
        let evidence = Evidence {
            dropped_signs: true,
            ..evidence
        };
        let mut kept = whole_words(&evidence, &[]);
        kept.sort();
        assert_eq!(kept, ["ಅಧಿಕಾರಿಗಳ", "ಪ್ರೊಕ್ಯೂರಮೆಂಟ್", "ಬೆಂಚ"]);
        let analyzer = Analyzer::new(Lexicon::from_entries(std::iter::empty()));
        let rare = counts(&[("ಬಸ್", 1)]);
        let evidence = Evidence {
            documents: Some(&rare),
            ..evidence
        };
        assert!(!evidence.looks_misspelled("ಬಸ", &analyzer));
    }

    #[test]
    fn puts_no_sign_between_a_consonant_and_its_nukta() {
        let spellings = with_a_dropped_sign("ಫ\u{0CBC}ಮ", DROPPED_SIGNS);
        assert!(spellings.contains(&"ಫ\u{0CBC}ಮು".to_string()));
        assert!(spellings.iter().all(|s| s.starts_with("ಫ\u{0CBC}")));
    }

    #[test]
    fn keeps_both_spellings_of_a_listed_variant() {
        let train = counts(&[("ತಹಶೀಲ್ದಾರ್", 160), ("ತಹಸೀಲ್ದಾರ್", 68)]);
        let wikipedia = counts(&[("ತಹಶೀಲ್ದಾರ್", 6), ("ತಹಸೀಲ್ದಾರ್", 18)]);
        let evidence = Evidence {
            reference: Some(&wikipedia),
            ..Evidence::of(&train)
        };
        assert_eq!(whole_words(&evidence, &[]), ["ತಹಸೀಲ್ದಾರ್"]);
        let variants = parse_variants("# comment\nತಹಶೀಲ್ದಾರ್\tತಹಸೀಲ್ದಾರ್\n");
        let evidence = Evidence {
            variants: Some(&variants),
            ..evidence
        };
        let mut kept = whole_words(&evidence, &[]);
        kept.sort();
        assert_eq!(kept, ["ತಹಶೀಲ್ದಾರ್", "ತಹಸೀಲ್ದಾರ್"]);
    }

    #[test]
    fn near_misses_of_both_spellings_that_are_not_words() {
        let accepts = |w: &str| ["ತಹಶೀಲ್ದಾರ್", "ತಹಸೀಲ್ದಾರ್"].contains(&w);
        let misses = near_misses("ತಹಶೀಲ್ದಾರ್", "ತಹಸೀಲ್ದಾರ್", &accepts);
        assert!(misses.contains(&"ತಹಶಿಲ್ದಾರ್".to_string()));
        assert!(misses.contains(&"ತಹಸಿಲ್ದಾರ್".to_string()));
        assert!(misses.iter().all(|m| !accepts(m)));
        assert!(misses.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn the_committed_variants_are_clean_pairs() {
        let text = include_str!("../../../data/spelling-variants.tsv");
        let lines: Vec<&str> = text.lines().filter(|l| !l.starts_with('#')).collect();
        assert!(
            lines
                .iter()
                .all(|l| l.split('\t').nth(2).is_some_and(|r| !r.is_empty()))
        );
        let pairs = lines.len();
        assert_eq!(parse_variants(text).len(), 2 * pairs);
        assert_eq!(
            parse_standard_spellings(text)[0],
            ("ತಹಶೀಲ್ದಾರ್".to_string(), "ತಹಸೀಲ್ದಾರ್".to_string())
        );
        assert!(
            parse_variants(text)
                .iter()
                .all(|(a, b)| is_clean(a) && is_clean(b))
        );
    }
}
