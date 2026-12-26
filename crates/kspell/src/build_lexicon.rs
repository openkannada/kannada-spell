// SPDX-FileCopyrightText: 2026 The Open Kannada Authors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Builds the lexicon from Alar headwords, the closed-class list and corpus evidence.

use std::collections::HashSet;

use kannada_morph::Analyzer;
use kannada_morph::class::Class;
use kannada_morph::classify::{self, choose, choose_attested};
use kannada_morph::lexicon::{Entry, Lexicon};
use kannada_morph::noun::Declension;
use kannada_morph::script::{ANUSVARA, VIRAMA, akshara_count, is_kannada_word, normalize};
use kannada_morph::verb::{IRREGULAR_VERBS, Stems, irregular_listed_forms, irregular_stems};

use crate::alar::AlarEntry;
use crate::counts::Counts;

/// An Old Kannada spelling (final virama or anusvara) is kept only when the corpus uses it this often.
const MIN_OLD_FORM: u64 = 3;

/// Why a headword was left out, for the build summary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Skip {
    Phrase,
    OldLetters,
    Damaged,
    OldForm,
    NoClass,
}

/// The headword as a dictionary stem, or why it cannot be one.
pub fn headword(raw: &str) -> Result<String, Skip> {
    let word = normalize(raw.trim());
    if word.contains(' ') || !is_kannada_word(&word) {
        return Err(Skip::Phrase);
    }
    if word.contains(['ೞ', 'ಱ']) {
        return Err(Skip::OldLetters);
    }
    // Font conversion damage in Alar puts the virama of an arkavattu on the wrong side.
    if word.contains("್ರ್") {
        return Err(Skip::Damaged);
    }
    Ok(word)
}

/// A word of 1 akshara ending in a consonant or a short vowel: a letter or prefix, not ಹೂ or ಕೈ.
fn is_fragment(word: &str) -> bool {
    akshara_count(word) == 1 && !word.ends_with(['ಾ', 'ೀ', 'ೂ', 'ೇ', 'ೈ', 'ೋ', 'ೌ'])
}

fn is_old_form(word: &str) -> bool {
    word.ends_with([VIRAMA, ANUSVARA])
}

pub fn irregular_entries(verb: &Stems) -> Vec<Entry> {
    let with_lemma = |stem: &str, class: Class, tags: &str| Entry {
        lemma: verb.root.clone(),
        pos: "v".to_string(),
        tags: tags.to_string(),
        ..Entry::new(stem, class)
    };
    let mut entries = vec![Entry::new(&verb.root, Class::VerbRoot)];
    entries.extend(verb.past.iter().map(|p| with_lemma(p, Class::VerbPast, "")));
    entries.extend(
        verb.participle
            .iter()
            .map(|p| with_lemma(p, Class::VerbParticiple, "")),
    );
    entries.extend(
        irregular_listed_forms(verb)
            .iter()
            .map(|f| with_lemma(&f.text, Class::Fixed, &f.tags)),
    );
    entries.extend(
        verb.nouns
            .iter()
            .map(|(form, tags, d)| with_lemma(form, Class::Noun(*d), tags)),
    );
    entries
}

/// What a headword's class is decided from: corpus counts, and the words the dictionary lists.
pub struct Evidence<'a> {
    pub counts: &'a Counts,
    /// Every Alar headword and closed-class stem.
    pub known: &'a HashSet<String>,
    /// The lexicon built without this field, to tell when a form belongs to another word.
    pub draft: Option<&'a Analyzer>,
}

/// A noun that Alar defines as a thing is a person with this many uses of its own...
const MIN_PERSON: u64 = 4;
/// ...or when 1 in this many uses of a person's forms are its own.
const PERSON_SHARE: u64 = 10;

/// Things whose person's forms in the corpus are endings written apart (ಗಾಂಧಿ ಯವರು) or misspellings.
const NOT_PEOPLE: &[&str] = &["ಯವ", "ಯಾದ", "ಗಿದ್ದ", "ಗಾತ", "ಚಕ್ಕ"];

/// True when `form`, spelled like a person's form of `stem`, belongs to a verb or to a longer
/// word: ಕೊಟ್ಟರು is "they gave" and ನಗರ "city", not forms of ಕೊಟ್ಟ and ನಗ, "jewel".
fn belongs_to_another_word(stem: &str, form: &str, draft: &Analyzer) -> bool {
    draft.analyze(form).iter().any(|a| {
        let rest = a.lemma.strip_prefix(stem);
        a.pos == "v" || rest.is_some_and(|rest| rest.starts_with(['ನ', 'ರ']))
    })
}

/// How often `stem` takes each form. When Alar defines it as a thing, a person's forms (ಹುಡುಗನು,
/// ಹುಡುಗರು) count only when they are its own and there are enough of them.
fn uses<'a>(
    alar: &AlarEntry,
    stem: &'a str,
    evidence: &'a Evidence,
) -> Box<dyn Fn(&str) -> u64 + 'a> {
    let counts = evidence.counts;
    let all = |form: &str| counts.get(form);
    let draft = match evidence.draft {
        Some(draft) if !alar.is_person() => draft,
        _ => return Box::new(all),
    };
    let is_persons = move |form: &str| {
        let ending = form.strip_prefix(stem).unwrap_or("");
        ending.starts_with(['ನ', 'ರ'])
    };
    let own = move |form: &str| {
        let n = counts.get(form);
        if n > 0 && is_persons(form) && belongs_to_another_word(stem, form, draft) {
            0
        } else {
            n
        }
    };
    let as_a_person = |count: &dyn Fn(&str) -> u64| -> u64 {
        let scored = classify::evidence(stem, count).into_iter();
        scored.filter(|s| s.0 == Declension::Boy).map(|s| s.1).sum()
    };
    let n = as_a_person(&own);
    let enough = n >= MIN_PERSON || n * PERSON_SHARE >= as_a_person(&all);
    if enough && !NOT_PEOPLE.contains(&stem) {
        return Box::new(own);
    }
    Box::new(move |form| {
        if is_persons(form) {
            0
        } else {
            counts.get(form)
        }
    })
}

/// Endings a loanword takes straight after its virama in modern writing: ಅಪೀಲ್‌ಗೆ, ಬ್ಯಾಂಕ್‌ನಲ್ಲಿ.
const LOAN_ENDINGS: &[&str] = &["ನ", "ನಲ್ಲಿ", "ನಿಂದ", "ಗೆ", "ಗಳು", "ಗಳ", "ನ್ನು"];

/// True when a headword ending in a virama declines as a modern loanword (ಉಡಾನ್, ಈದ್). It is
/// an Old Kannada form only when Alar also lists it with a final ು (ಮಕ್ಕಳ್ beside ಮಕ್ಕಳು) and
/// the corpus never writes it with a loanword ending.
fn is_modern_loan(stem: &str, evidence: &Evidence) -> bool {
    let Some(body) = stem.strip_suffix(VIRAMA) else {
        return false;
    };
    let attested: u64 = LOAN_ENDINGS
        .iter()
        .map(|e| evidence.counts.get(&format!("{stem}{e}")))
        .sum();
    attested > 0 || !evidence.known.contains(&format!("{body}ು"))
}

/// The entries for 1 Alar headword.
pub fn entries_for(alar: &AlarEntry, evidence: &Evidence) -> Result<Vec<Entry>, Skip> {
    let counts = evidence.counts;
    let stem = headword(&alar.entry)?;
    let count = |w: &str| counts.get(w);
    if is_old_form(&stem) {
        if counts.get(&stem) < MIN_OLD_FORM {
            return Err(Skip::OldForm);
        }
        if alar.is("noun") && is_modern_loan(&stem, evidence) {
            return Ok(choose(&stem, &count)
                .into_iter()
                .map(|d| Entry::new(&stem, Class::Noun(d)))
                .collect());
        }
        return Ok(vec![Entry {
            pos: pos_of(alar).to_string(),
            ..Entry::new(&stem, Class::Fixed)
        }]);
    }
    // Alar lists letters and prefixes as nouns ("ಮ: the 25th consonant", ಕು, ಬೆ); they take no endings.
    if is_fragment(&stem) {
        return Ok(vec![Entry {
            pos: pos_of(alar).to_string(),
            ..Entry::new(&stem, Class::Fixed)
        }]);
    }
    let count = uses(alar, &stem, evidence);
    let mut entries = Vec::new();
    if alar.is("noun") {
        entries.extend(
            choose(&stem, &count)
                .into_iter()
                .map(|d| Entry::new(&stem, Class::Noun(d))),
        );
    }
    if alar.is("adjective") {
        if Class::Adjective.accepts(&stem) {
            entries.push(Entry::new(&stem, Class::Adjective));
        }
        entries.extend(
            choose_attested(&stem, &count)
                .into_iter()
                .map(|d| Entry::new(&stem, Class::Noun(d))),
        );
    }
    if alar.is("verb") {
        if let Some(verb) = irregular_stems(&stem) {
            entries.extend(irregular_entries(&verb));
        } else if Class::Verb.accepts(&stem) {
            entries.push(Entry::new(&stem, Class::Verb));
        }
    }
    for (kind, pos) in [
        ("adverb", "adv"),
        ("interjection", "intj"),
        ("conjunction", "conj"),
        ("preposition", "postp"),
    ] {
        if alar.is(kind) {
            let class = if Class::Particle.accepts(&stem) {
                Class::Particle
            } else {
                Class::Fixed
            };
            entries.push(Entry {
                pos: pos.to_string(),
                ..Entry::new(&stem, class)
            });
        }
    }
    if entries.is_empty() {
        let class = if Class::Particle.accepts(&stem) {
            Class::Particle
        } else {
            Class::Fixed
        };
        if alar.defs.is_empty() || alar.is("pronoun") {
            return Err(Skip::NoClass);
        }
        entries.push(Entry {
            pos: pos_of(alar).to_string(),
            ..Entry::new(&stem, class)
        });
    }
    Ok(entries)
}

fn pos_of(alar: &AlarEntry) -> &'static str {
    [
        ("noun", "n"),
        ("verb", "v"),
        ("adjective", "adj"),
        ("adverb", "adv"),
    ]
    .iter()
    .find(|(kind, _)| alar.is(kind))
    .map_or("x", |&(_, pos)| pos)
}

pub struct Built {
    pub lexicon: Lexicon,
    pub headwords: usize,
    pub skipped: Vec<(Skip, usize)>,
}

/// Adds each spelling of the standard-spelling pairs that the lexicon lacks, as a noun that
/// takes no suffix, so that neither is flagged even without the add-on word lists.
pub fn add_spellings(lexicon: &mut Lexicon, pairs: &[(String, String)]) {
    for word in pairs.iter().flat_map(|(a, b)| [a, b]) {
        if !lexicon.contains_stem(word) {
            lexicon.insert(Entry {
                pos: "n".to_string(),
                ..Entry::new(word, Class::Fixed)
            });
        }
    }
}

/// The lexicon: Alar headwords with corpus-chosen classes, the irregular verbs and the closed-class
/// list. It is built twice, since only a whole lexicon shows which word a form belongs to.
pub fn build(alar: &[AlarEntry], closed: Lexicon, counts: &Counts) -> Built {
    let same = Lexicon::from_entries(closed.entries().into_iter().cloned());
    let draft = Analyzer::new(build_with(alar, same, counts, None).lexicon);
    build_with(alar, closed, counts, Some(&draft))
}

fn build_with(
    alar: &[AlarEntry],
    closed: Lexicon,
    counts: &Counts,
    draft: Option<&Analyzer>,
) -> Built {
    let closed_stems: HashSet<String> = closed.entries().iter().map(|e| e.stem.clone()).collect();
    let mut known: HashSet<String> = alar
        .iter()
        .filter_map(|a| headword(&a.entry).ok())
        .collect();
    known.extend(closed_stems.iter().cloned());
    let evidence = Evidence {
        counts,
        known: &known,
        draft,
    };
    let mut lexicon = closed;
    let mut skipped = std::collections::BTreeMap::new();
    let mut headwords = HashSet::new();
    for entry in alar {
        match entries_for(entry, &evidence) {
            Ok(entries) => {
                // The closed-class list is written for this project and wins over Alar's part of speech.
                for e in entries
                    .into_iter()
                    .filter(|e| !closed_stems.contains(&e.stem))
                {
                    headwords.insert(e.stem.clone());
                    lexicon.insert(e);
                }
            }
            Err(skip) => *skipped.entry(skip).or_insert(0) += 1,
        }
    }
    for verb in IRREGULAR_VERBS
        .iter()
        .filter_map(|v| irregular_stems(v.root))
    {
        for e in irregular_entries(&verb) {
            lexicon.insert(e);
        }
    }
    Built {
        lexicon,
        headwords: headwords.len(),
        skipped: skipped.into_iter().collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alar::{AlarDef, follow_references};

    fn alar(word: &str, kinds: &[&str]) -> AlarEntry {
        AlarEntry {
            entry: word.to_string(),
            defs: kinds
                .iter()
                .map(|k| AlarDef {
                    kind: k.to_string(),
                    text: String::new(),
                })
                .collect(),
            ..AlarEntry::default()
        }
    }

    fn classes(word: &str, kinds: &[&str], counts: &Counts) -> Vec<Class> {
        entries_for(
            &alar(word, kinds),
            &Evidence {
                counts,
                known: &HashSet::new(),
                draft: None,
            },
        )
        .unwrap()
        .into_iter()
        .map(|e| e.class)
        .collect()
    }

    #[test]
    fn rejects_phrases_old_letters_and_damage() {
        assert_eq!(headword("ಮರ ಕಡಿ"), Err(Skip::Phrase));
        assert_eq!(headword("ಪೊೞ್ತು"), Err(Skip::OldLetters));
        assert_eq!(headword("ಕ್ರ್ಮ"), Err(Skip::Damaged));
        assert_eq!(headword(" ಮರ "), Ok("ಮರ".to_string()));
    }

    #[test]
    fn keeps_old_forms_only_when_used() {
        let mut counts = Counts::default();
        let none = HashSet::new();
        let evidence = |counts| Evidence {
            counts,
            known: &none,
            draft: None,
        };
        assert_eq!(
            entries_for(&alar("ಆಯ್", &["verb"]), &evidence(&counts)),
            Err(Skip::OldForm)
        );
        counts.add("ಆಯ್".to_string(), 5);
        assert_eq!(classes("ಆಯ್", &["verb"], &counts), [Class::Fixed]);
        counts.add("ಉಡಾನ್".to_string(), 5);
        assert_eq!(
            classes("ಉಡಾನ್", &["noun"], &counts),
            [Class::Noun(Declension::Loan)]
        );
        counts.add("ಮಕ್ಕಳ್".to_string(), 5);
        counts.add("ಮಕ್ಕಳಿನ".to_string(), 50);
        counts.add("ಬ್ಯಾಂಕ್".to_string(), 5);
        counts.add("ಬ್ಯಾಂಕ್ಗೆ".to_string(), 5);
        let known: HashSet<String> = ["ಮಕ್ಕಳು".to_string(), "ಬ್ಯಾಂಕು".to_string()].into();
        let class_of = |word: &str| {
            let evidence = Evidence {
                counts: &counts,
                known: &known,
                draft: None,
            };
            entries_for(&alar(word, &["noun"]), &evidence).unwrap()[0].class
        };
        assert_eq!(class_of("ಮಕ್ಕಳ್"), Class::Fixed, "Alar also lists ಮಕ್ಕಳು");
        assert_eq!(
            class_of("ಬ್ಯಾಂಕ್"),
            Class::Noun(Declension::Loan),
            "written with a loanword ending"
        );
    }

    #[test]
    fn lexicon_entries_of_an_irregular_verb_accept_all_its_forms() {
        use kannada_morph::verb::irregular_verb_forms;
        for root in ["ಬರು", "ಇರು", "ಎನ್ನು", "ಒಳಗೊಳ್ಳು", "ಕಲಿ"]
        {
            let stems = irregular_stems(root).unwrap();
            let analyzer = Analyzer::new(Lexicon::from_entries(irregular_entries(&stems)));
            let missing: Vec<String> = irregular_verb_forms(&stems)
                .into_iter()
                .map(|f| f.text)
                .filter(|t| !analyzer.accepts(t))
                .collect();
            assert!(
                missing.is_empty(),
                "{root}: {:?}",
                &missing[..missing.len().min(10)]
            );
        }
    }

    #[test]
    fn adds_both_spellings_of_a_standard_pair_once() {
        let mut lexicon = Lexicon::from_entries([Entry::new("ತಹಸೀಲ್ದಾರ್", Class::Fixed)]);
        let pairs = [("ತಹಶೀಲ್ದಾರ್".to_string(), "ತಹಸೀಲ್ದಾರ್".to_string())];
        add_spellings(&mut lexicon, &pairs);
        let stems: Vec<&str> = lexicon.entries().iter().map(|e| e.stem.as_str()).collect();
        assert_eq!(stems.len(), 2);
        assert!(stems.contains(&"ತಹಶೀಲ್ದಾರ್"));
        let analyzer = Analyzer::new(lexicon);
        assert!(analyzer.accepts("ತಹಶೀಲ್ದಾರ್") && analyzer.accepts("ತಹಸೀಲ್ದಾರ್"));
    }

    #[test]
    fn the_closed_class_list_replaces_alar_entries() {
        let closed = Lexicon::from_entries([Entry {
            pos: "pron".into(),
            ..Entry::new("ಅವನು", Class::Noun(Declension::Plural))
        }]);
        let built = build(
            &[alar("ಅವನು", &["noun"]), alar("ಮರ", &["noun"])],
            closed,
            &Counts::default(),
        );
        let classes: Vec<(String, String)> = built
            .lexicon
            .entries()
            .iter()
            .filter(|e| ["ಅವನು", "ಮರ"].contains(&e.stem.as_str()))
            .map(|e| (e.stem.clone(), e.pos.clone()))
            .collect();
        assert_eq!(
            classes,
            [
                ("ಅವನು".to_string(), "pron".to_string()),
                ("ಮರ".to_string(), "n".to_string())
            ]
        );
    }

    fn closed_class() -> Analyzer {
        let text = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../data/closed-class.tsv"
        ))
        .unwrap();
        Analyzer::new(Lexicon::parse(&text).unwrap())
    }

    #[test]
    fn listed_verbs_and_names_take_their_endings() {
        let analyzer = closed_class();
        for form in [
            "ಮಾತನಾಡುತ್ತಾರೆ",
            "ಮಾತನಾಡಿದರು",
            "ಮಾತನಾಡಲು",
            "ಚೆಲ್ಸಿಯಲ್ಲಿ",
            "ತಮ್ಮನಿಗೂ",
            "ಅಣ್ಣಂದಿರ",
            "ಪ್ರತಿಯ",
            "ಪ್ರತಿಯೊಂದೂ",
            "ಒಂದೊಂದೂ",
            "ಬೇಕಿದೆ",
            "ಬಹಳಷ್ಟಿದೆ",
            "ಕೈಗೆತ್ತಿಕೊಂಡಿದೆ",
            "ಹೊರಗುಳಿದಿದೆ",
            "ನಾನಿಲ್ಲ",
            "ನೀನಿಲ್ಲದೆ",
            "ನಾನಿನ್ನು",
            "ನೀನಿನ್ನೂ",
            "ಹೇಗಿರಬೇಕೆಂಬುದನ್ನು",
            "ವಡೋದರಾದಲ್ಲಿ",
            "ವಡೋದರಾದಿಂದ",
            "ದೊರೆಯುವಂತಾದುದರಿಂದ",
            "ಹೆತ್ತವರೊಂದಿಗಿನ",
            "ಜೀವನು",
            "ಜೀವಗಳು",
            "ಇತರೆಲ್ಲ",
            "ಇತರೇ",
        ] {
            assert!(analyzer.accepts(form), "{form}");
        }
        for (form, base) in [
            ("ದೇವರಲ್ಲಿ", "ದೇವರು"),
            ("ದೇವರುಗಳು", "ದೇವರು"),
            ("ಇಬ್ಬರ", "ಇಬ್ಬರು"),
            ("ಮೂವರಿಗೆ", "ಮೂವರು"),
            ("ನಾಲ್ವರಲ್ಲಿ", "ನಾಲ್ವರು"),
            ("ಐವರನ್ನು", "ಐವರು"),
            ("ಹೆಸರಲ್ಲಿ", "ಹೆಸರು"),
            ("ಹೆಸರಿನಲ್ಲಿ", "ಹೆಸರು"),
            ("ಯವರಲ್ಲಿ", "ಅವರು"),
            ("ಪ್ರಕಾಶರು", "ಪ್ರಕಾಶ"),
            ("ಪ್ರಕಾಶವನ್ನು", "ಪ್ರಕಾಶ"),
            ("ತ್ರಿಣಯನೇ", "ತ್ರಿಣಯ"),
            ("ದಸರಾದ", "ದಸರಾ"),
            ("ದಸರಾದಲ್ಲಿ", "ದಸರಾ"),
            ("ದಸರಾದಿಂದ", "ದಸರಾ"),
            ("ದಸರಾಕ್ಕೆ", "ದಸರಾ"),
            ("ದಸರಾದಂದು", "ದಸರಾ"),
            ("ದಸರಾದಂತಹ", "ದಸರಾ"),
            ("ದಸರಾದಂಥ", "ದಸರಾ"),
            ("ದಸರಾದಂತೆ", "ದಸರಾ"),
            ("ದಸರಾದೊಂದಿಗೆ", "ದಸರಾ"),
            ("ದಸರಾಕ್ಕಾಗಿ", "ದಸರಾ"),
            ("ಪ್ರದೀಪನು", "ಪ್ರದೀಪ"),
            ("ಪ್ರದೀಪನಾಗಿ", "ಪ್ರದೀಪ"),
            ("ಪ್ರದೀಪವನ್ನು", "ಪ್ರದೀಪ"),
            ("ಉತ್ತರಾ", "ಉತ್ತರಾ"),
            ("ಅಂದರೇನು", "ಅನ್ನು"),
        ] {
            assert!(analyzer.accepts(form), "{form}");
            assert_eq!(analyzer.stem(form), base, "{form}");
        }
        assert!(!analyzer.accepts("ಅಣ್ಣಂದಿರಿನ"));
        for near in ["ಹತ್ತಿರದ", "ಹತ್ತಿರದಲ್ಲಿ", "ಹತ್ತಿರದಲ್ಲಿಯೇ", "ಹತ್ತಿರಕ್ಕೆ"]
        {
            assert!(analyzer.accepts(near), "{near}");
            assert_eq!(analyzer.stem(near), "ಹತ್ತಿರ");
        }
    }

    /// "Has come", ಬಂದಿದ್ದಾರೆ, also fits a noun ಬಂದು or ಬಂದ್ joined to "they are".
    #[test]
    fn past_forms_of_irregular_verbs_win_over_nouns_spelled_like_them() {
        let noun = |stem: String, declension| Entry::new(&stem, Class::Noun(declension));
        let without_vowel = |past: &str| past[..past.len() - 'ು'.len_utf8()].to_string();
        let mut entries = Vec::new();
        for verb in IRREGULAR_VERBS {
            let stems = irregular_stems(verb.root).unwrap();
            entries.extend(irregular_entries(&stems));
            for past in &stems.participle {
                entries.push(noun(past.clone(), Declension::Forest));
                entries.push(noun(
                    format!("{}{VIRAMA}", without_vowel(past)),
                    Declension::Loan,
                ));
            }
            entries.extend(
                stems
                    .past
                    .iter()
                    .map(|past| noun(format!("{past}ವ"), Declension::Boy)),
            );
        }
        let analyzer = Analyzer::new(Lexicon::from_entries(entries));
        for verb in IRREGULAR_VERBS {
            for past in verb.participle {
                for are in ["ಿದ್ದಾರೆ", "ಿದ್ದರು"] {
                    let word = without_vowel(past) + are;
                    let found = analyzer.analyze(&word);
                    assert!(found.iter().any(|a| a.lemma == verb.root), "{word}");
                    assert!(found.iter().all(|a| a.pos == "v"), "{word}: {found:?}");
                }
            }
            let has_come = verb.participle.iter().map(|p| without_vowel(p) + "ಿದೆ");
            let who_came = verb.past.iter().map(|past| format!("{past}ವರು"));
            for word in has_come.chain(who_came) {
                let stem = analyzer.stem(&word);
                assert!(
                    IRREGULAR_VERBS.iter().any(|v| v.root == stem),
                    "{word}: {stem}"
                );
            }
        }
    }

    #[test]
    fn number_words_to_99_and_their_ordinals_are_closed_class() {
        const TENS: &[&str] = &[
            "ಇಪ್ಪತ್ತ",
            "ಮೂವತ್ತ",
            "ನಲವತ್ತ",
            "ಐವತ್ತ",
            "ಅರವತ್ತ",
            "ಎಪ್ಪತ್ತ",
            "ಎಂಬತ್ತ",
            "ತೊಂಬತ್ತ",
        ];
        const UNITS: &[&str] = &[
            "ೊಂದು",
            "ೆರಡು",
            "ಮೂರು",
            "ನಾಲ್ಕು",
            "ೈದು",
            "ಾರು",
            "ೇಳು",
            "ೆಂಟು",
            "ೊಂಬತ್ತು",
        ];
        let analyzer = closed_class();
        for word in TENS
            .iter()
            .flat_map(|t| UNITS.iter().map(move |u| format!("{t}{u}")))
        {
            let stem = word.strip_suffix('ು').unwrap();
            for form in [
                word.clone(),
                format!("{stem}ರಲ್ಲಿ"),
                format!("{stem}ನೇ"),
                format!("{stem}ನೆಯ"),
            ] {
                assert!(analyzer.accepts(&form), "{form}");
            }
        }
        for form in ["ಒಂಬೈನೂರು", "ಒಂಬೈನೂರ", "ಏಳನೇ", "ನೂರನೇ", "ಐದನೆ", "ಇಪ್ಪತ್ತನೆ"]
        {
            assert!(analyzer.accepts(form), "{form}");
        }
    }

    #[test]
    fn closed_class_pronouns_take_only_their_own_forms() {
        let analyzer = closed_class();
        for good in [
            "ನಾನಾಗಿ",
            "ತಾನಾಗಿಯೇ",
            "ಆತನಿಗೆ",
            "ಆತನ",
            "ಆಕೆಗೆ",
            "ಆಕೆಯ",
            "ಅವರಿಗೆ",
            "ಮಕ್ಕಳಿಗೆ",
        ] {
            assert!(analyzer.accepts(good), "{good}");
        }
        for good in ["ಆಕೆಗಾಗಿ", "ಆಕೆಯಂತೆ", "ಆಕೆಯೊಂದಿಗೆ", "ಆಕೆಯಾಗಿದ್ದಳು", "ಈಕೆಯನ್ನು"]
        {
            assert!(analyzer.accepts(good), "{good}");
        }
        for bad in ["ನಾನಿದೆ", "ನಾನಿತ್ತು", "ಆತರು", "ಆಕೆಗಳು", "ಆಕೆಯಿದೆ"]
        {
            assert!(!analyzer.accepts(bad), "{bad}");
        }
    }

    #[test]
    fn single_letters_take_no_endings() {
        assert_eq!(classes("ಮ", &["noun"], &Counts::default()), [Class::Fixed]);
        assert_eq!(classes("ಕು", &["noun"], &Counts::default()), [Class::Fixed]);
        assert_eq!(classes("ಬೆ", &["noun"], &Counts::default()), [Class::Fixed]);
        assert_eq!(
            classes("ಹೂ", &["noun"], &Counts::default()),
            [Class::Noun(Declension::Thing)]
        );
    }

    #[test]
    fn gives_each_part_of_speech_its_class() {
        let counts = Counts::default();
        assert_eq!(
            classes("ಮರ", &["noun"], &counts),
            [Class::Noun(Declension::Tree)]
        );
        assert_eq!(classes("ಮಾಡು", &["verb"], &counts), [Class::Verb]);
        assert_eq!(
            classes("ಸುಂದರ", &["adjective"], &counts),
            [Class::Adjective]
        );
        assert_eq!(classes("ಬೇಗ", &["adverb"], &counts), [Class::Particle]);
        let bar: Vec<Class> = classes("ಬರು", &["verb"], &counts);
        assert!(
            bar.contains(&Class::VerbRoot)
                && bar.contains(&Class::VerbPast)
                && !bar.contains(&Class::Verb)
        );
    }

    /// The declensions of `word`, a noun Alar defines as `meaning`, built with the words that `counts`
    /// may belong to.
    fn declensions(word: &str, meaning: &str, counts: &[(&str, u64)]) -> Vec<Declension> {
        let mut noun = alar(word, &["noun"]);
        noun.defs[0].text = meaning.to_string();
        let mut entries = vec![noun, alar("ಕೊಡು", &["verb"]), alar("ಬಿಡು", &["verb"])];
        entries.extend(["ನಗರ", "ಅನಂತರ", "ಸುಂದರ"].map(|w| alar(w, &["noun"])));
        let mut all = Counts::default();
        for (form, n) in counts {
            all.add(form.to_string(), *n);
        }
        let built = build(&entries, Lexicon::from_entries([]), &all).lexicon;
        let classes = built.entries().into_iter().filter(|e| e.stem == word);
        classes
            .filter_map(|e| match e.class {
                Class::Noun(d) => Some(d),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn the_forms_of_another_word_do_not_make_a_thing_a_person() {
        use Declension::{Boy, Tree};
        let jewel = "an accessory used to beautify the appearance of a person.";
        assert_eq!(declensions("ನಗ", jewel, &[("ನಗರ", 900)]), [Tree]);
        assert_eq!(declensions("ನಗ", "a man.", &[("ನಗರ", 900)]), [Boy]);
        let bamboo = "a short, hollow bamboo.";
        assert_eq!(declensions("ಕೊಟ್ಟ", bamboo, &[("ಕೊಟ್ಟರು", 500)]), [Tree]);
        let without_end = "having no end.";
        let with_own = |n| declensions("ಅನಂತ", without_end, &[("ಅನಂತರ", 900), ("ಅನಂತನು", n)]);
        assert_eq!(with_own(4), [Boy]);
        assert_eq!(with_own(3), [Tree]);
        let monarch = "a male monarch.";
        assert_eq!(declensions("ನೃಪ", monarch, &[("ನೃಪರು", 1)]), [Boy]);
        let with_other = |n| declensions("ಅನಂತ", without_end, &[("ಅನಂತರ", n), ("ಅನಂತನು", 1)]);
        assert_eq!(with_other(9), [Boy]);
        assert_eq!(with_other(10), [Tree]);
    }

    #[test]
    fn people_keep_their_endings_when_another_word_has_them_too() {
        let old = "an old, elderly or respectable, honourable man.";
        for (word, meaning, form) in [
            ("ಹೆಮ್ಮ", old, "ಹೆಮ್ಮನು"),
            (
                "ಅಂಗಮರ್ದ",
                "(masc.) one whose work is giving massages.",
                "ಅಂಗಮರ್ದನು",
            ),
            ("ನೆಂಟಸ್ತ", "= ನೆಂಟ - 1.", "ನೆಂಟಸ್ತರು"),
        ] {
            let built = |meaning: &str| {
                let mut entries = [
                    alar("ನೆಂಟ", &["noun"]),
                    alar(word, &["noun"]),
                    alar(form, &["noun"]),
                ];
                entries[0].defs[0].text = "a man connected by blood.".to_string();
                entries[1].defs[0].text = meaning.to_string();
                follow_references(&mut entries);
                let mut counts = Counts::default();
                counts.add(form.to_string(), 3);
                build(&entries, Lexicon::from_entries([]), &counts).lexicon
            };
            let is_boy = |lexicon: Lexicon| {
                let person = Class::Noun(Declension::Boy);
                lexicon.get(word).iter().any(|e| e.class == person)
            };
            assert!(is_boy(built(meaning)), "{word}");
            assert!(!is_boy(built("a stone.")), "{word}");
        }
    }

    #[test]
    fn a_things_own_forms_count_even_when_a_verb_has_them_too() {
        let counts = [("ಬಿಡದ", 50), ("ಬಿಡನ", 2)];
        let found = declensions("ಬಿಡ", "a pause.", &counts);
        assert_eq!(found, [Declension::Tree]);
    }

    #[test]
    fn endings_written_apart_do_not_make_barley_a_person() {
        for stem in ["ಯವ", "ಯಾದ", "ಗಿದ್ದ", "ಗಾತ", "ಚಕ್ಕ"] {
            let form = format!("{stem}ರು");
            let found = declensions(stem, "barley.", &[(&form, 970)]);
            assert_eq!(found, [Declension::Tree], "{stem}");
        }
        assert_eq!(
            declensions("ಗವ", "barley.", &[("ಗವರು", 970)]),
            [Declension::Boy]
        );
    }

    #[test]
    fn adjectives_used_as_nouns_also_decline() {
        let mut counts = Counts::default();
        counts.add("ಪ್ರಸಿದ್ಧರು".to_string(), 30);
        let found = classes("ಪ್ರಸಿದ್ಧ", &["adjective"], &counts);
        assert_eq!(found, [Class::Adjective, Class::Noun(Declension::Boy)]);
    }
}
