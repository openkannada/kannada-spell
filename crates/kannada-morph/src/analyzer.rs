// SPDX-FileCopyrightText: 2026 The Open Kannada Authors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Morphological analysis by affix stripping: every way a word splits into a known stem and a rule.

use std::collections::HashMap;
use std::fmt;

use crate::class::Class;
use crate::lexicon::{Entry, Lexicon};
use crate::rules::{Rule, all_rules};
use crate::script::{akshara_count, normalize};

/// 1 reading of a word, written `lemma+pos+tags`, as in ಮರ+n+pl+loc.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Analysis {
    pub lemma: String,
    pub pos: String,
    pub tags: String,
    /// The dictionary stem the word was built on.
    pub stem: String,
    pub class: Class,
    /// True when the stem is not in the lexicon and was guessed from the ending alone.
    pub guessed: bool,
}

impl fmt::Display for Analysis {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}+{}{}", self.lemma, self.pos, self.tags)
    }
}

impl Analysis {
    /// The tags of ಇರು joined straight to a noun: "+pres.3sn" in ಮರವಿದೆ, "there is a tree".
    fn noun_is(&self) -> Option<&str> {
        (self.pos == "n")
            .then(|| self.tags.strip_prefix("|ಇರು+v"))
            .flatten()
    }

    /// The tags of ಇರು joined to a verb: "+pres.3p" in ಬಂದಿದ್ದಾರೆ, "they have come", ಬರಲಿದ್ದಾರೆ,
    /// "they will come", and "+past.3p" in ಕಾಣದಿದ್ದರು, "they did not see".
    fn verb_has(&self) -> Option<&str> {
        let (form, has) = self.tags.split_once("|ಇರು+v")?;
        (self.pos == "v" && matches!(form, "+cp" | "+inf" | "+neg.cp")).then_some(has)
    }
}

/// Drops "they are a strike" from ಬಂದಿದ್ದಾರೆ, "they have come": ಇದ್ದಾರೆ and ಇದ್ದರು are said of people,
/// and the verb is meant wherever it fits.
fn drop_nouns_as_people(found: &mut Vec<Analysis>) {
    let people = |a: &Analysis| matches!(a.noun_is(), Some("+pres.3p" | "+past.3p"));
    if found
        .iter()
        .any(|a| matches!(a.verb_has(), Some("+pres.3p" | "+past.3p")))
    {
        found.retain(|a| !people(a));
    }
}

/// Drops "sugar" as people addressed: ರೆ also ends ಸಕ್ಕರೆ, "sugar", and ಅಂದರೆ, "that is", and any
/// other reading is the likelier one.
fn drop_unlikely_address(found: &mut Vec<Analysis>) {
    let address = |a: &Analysis| a.tags.ends_with("+voc");
    if !found.iter().all(address) {
        found.retain(|a| !address(a));
    }
}

/// Classes the guesser may assign to an unknown stem: open noun classes. Unknown words are
/// mostly names and loanwords; guessing verbs turned names such as ಕಜ್ವಿನಿ into participles.
const GUESSABLE: &[Class] = &[
    Class::Noun(crate::noun::Declension::Tree),
    Class::Noun(crate::noun::Declension::House),
    Class::Noun(crate::noun::Declension::Forest),
    Class::Noun(crate::noun::Declension::Thing),
];

pub struct Analyzer {
    lexicon: Lexicon,
    rules: Vec<Rule>,
    by_add: HashMap<String, Vec<usize>>,
}

impl Analyzer {
    pub fn new(lexicon: Lexicon) -> Self {
        let rules = all_rules();
        let mut by_add: HashMap<String, Vec<usize>> = HashMap::new();
        for (i, rule) in rules.iter().enumerate() {
            by_add.entry(rule.add.clone()).or_default().push(i);
        }
        Self {
            lexicon,
            rules,
            by_add,
        }
    }

    pub fn lexicon(&self) -> &Lexicon {
        &self.lexicon
    }

    /// Every form of every stem whose lemma is `lemma`, with the analysis `analyze` gives it,
    /// sorted. Readings that differ only in the stem or class they came from are kept once.
    pub fn paradigm(&self, lemma: &str) -> Vec<(String, Analysis)> {
        let lemma = normalize(lemma);
        let mut forms: Vec<(String, Analysis)> = self
            .lexicon
            .entries()
            .into_iter()
            .filter(|e| e.lemma == lemma)
            .flat_map(|e| {
                e.class
                    .forms(&e.stem)
                    .into_iter()
                    .map(move |f| (f.text, analysis(e, &f.tags, false)))
            })
            .collect();
        forms.sort_by_cached_key(|(word, a)| (word.clone(), a.to_string()));
        forms.dedup_by(|a, b| a.0 == b.0 && a.1.to_string() == b.1.to_string());
        forms
    }

    /// Every analysis of `word` from known stems, sorted. Empty for an unknown word.
    pub fn analyze(&self, word: &str) -> Vec<Analysis> {
        let word = normalize(word);
        let mut found: Vec<Analysis> = self
            .lexicon
            .get(&word)
            .iter()
            .filter(|e| e.class == Class::Fixed)
            .map(|e| analysis(e, "", false))
            .collect();
        for (stem, rule) in self.splits(&word) {
            for entry in self
                .lexicon
                .get(&stem)
                .iter()
                .filter(|e| e.class == rule.class)
            {
                found.push(analysis(entry, &rule.tags, false));
            }
        }
        drop_nouns_as_people(&mut found);
        drop_unlikely_address(&mut found);
        found.sort();
        found.dedup();
        found
    }

    /// True when the word has at least 1 analysis: the spelling check.
    pub fn accepts(&self, word: &str) -> bool {
        !self.analyze(word).is_empty()
    }

    /// Analyses of an unknown word from its ending alone: stems of 2 or more
    /// aksharas in an open class, with the longest matching ending.
    pub fn guess(&self, word: &str) -> Vec<Analysis> {
        let word = normalize(word);
        let mut best: Vec<Analysis> = Vec::new();
        let mut best_len = 0;
        for (stem, rule) in self.splits(&word) {
            if rule.add.is_empty() || !GUESSABLE.contains(&rule.class) || akshara_count(&stem) < 2 {
                continue;
            }
            let len = rule.add.chars().count();
            if len < best_len {
                continue;
            }
            if len > best_len {
                best.clear();
                best_len = len;
            }
            best.push(analysis(&Entry::new(&stem, rule.class), &rule.tags, true));
        }
        best.sort();
        best.dedup();
        best
    }

    /// The lemma of `word`: from the analysis with the longest stem, or a guess, or the word itself.
    /// "Those who came" wins over a longer noun ಬಂದವ, and "they gave" over ಕೊಟ್ಟ, "bamboo", for
    /// ಕೊಟ್ಟವು. On a tie, "has come" wins over "is a strike" for ಬಂದಿದೆ, and "their" over "younger
    /// brother" for ತಮ್ಮ.
    pub fn stem(&self, word: &str) -> String {
        let mut analyses = self.analyze(word);
        if analyses.is_empty() {
            analyses = self.guess(word);
        }
        analyses
            .into_iter()
            .max_by_key(|a| {
                (
                    a.pos == "v" && (a.tags.starts_with("+ag") || a.tags == "+past.3pn"),
                    a.stem.chars().count(),
                    a.noun_is().is_none(),
                    a.pos == "pron",
                    std::cmp::Reverse(a.tags.len()),
                )
            })
            .map_or_else(|| normalize(word), |a| a.lemma)
    }

    /// Every (stem, rule) whose rule's ending matches the end of `word` and whose stem has an allowed final.
    /// The stem need not be in the lexicon.
    pub fn splits<'a>(&'a self, word: &'a str) -> impl Iterator<Item = (String, &'a Rule)> + 'a {
        word.char_indices()
            .skip(1)
            .map(|(i, _)| i)
            .chain([word.len()])
            .flat_map(move |i| {
                let (head, add) = word.split_at(i);
                self.by_add
                    .get(add)
                    .into_iter()
                    .flatten()
                    .filter_map(move |&r| {
                        let rule = &self.rules[r];
                        let stem = format!("{head}{}", rule.strip);
                        rule.finals
                            .iter()
                            .any(|f| f.matches(&stem))
                            .then_some((stem, rule))
                    })
            })
    }
}

fn analysis(entry: &Entry, rule_tags: &str, guessed: bool) -> Analysis {
    Analysis {
        lemma: entry.lemma.clone(),
        pos: entry.pos.clone(),
        tags: format!("{}{rule_tags}", entry.tags),
        stem: entry.stem.clone(),
        class: entry.class,
        guessed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::noun::Declension;

    fn analyzer() -> Analyzer {
        Analyzer::new(Lexicon::from_entries([
            Entry::new("ಮರ", Class::Noun(Declension::Tree)),
            Entry::new("ಮನೆ", Class::Noun(Declension::House)),
            Entry::new("ಮಾಡು", Class::Verb),
            Entry {
                lemma: "ಬರು".into(),
                ..Entry::new("ಬಂದ", Class::VerbPast)
            },
            Entry {
                lemma: "ಬರು".into(),
                pos: "v".into(),
                tags: "+past.3sn".into(),
                ..Entry::new("ಬಂತು", Class::Fixed)
            },
        ]))
    }

    fn readings(analyzer: &Analyzer, word: &str) -> Vec<String> {
        analyzer
            .analyze(word)
            .iter()
            .map(ToString::to_string)
            .collect()
    }

    #[test]
    fn paradigm_lists_forms_of_every_stem_of_a_lemma() {
        let a = analyzer();
        let forms = a.paradigm("ಬರು");
        let has = |word: &str, reading: &str| {
            forms
                .iter()
                .any(|(w, r)| w == word && r.to_string() == reading)
        };
        assert!(has("ಬಂತು", "ಬರು+v+past.3sn"));
        assert!(has("ಬಂದನು", "ಬರು+v+past.3sm"));
        assert!(
            a.paradigm("ಮರ")
                .iter()
                .any(|(w, r)| w == "ಮರಕ್ಕೆ" && r.to_string() == "ಮರ+n+dat")
        );
    }

    #[test]
    fn paradigm_prints_each_reading_once_and_normalizes_the_lemma() {
        let a = Analyzer::new(Lexicon::from_entries([
            Entry::new("ಹೋಗು", Class::Verb),
            Entry::new("ಮನೆ", Class::Noun(Declension::House)),
            Entry {
                class: Class::Noun(Declension::Thing),
                ..Entry::new("ಮನೆ", Class::Noun(Declension::House))
            },
        ]));
        let printed: Vec<String> = a
            .paradigm("ಮನೆ")
            .iter()
            .map(|(w, r)| format!("{w}\t{r}"))
            .collect();
        let mut unique = printed.clone();
        unique.dedup();
        assert_eq!(printed, unique);
        assert!(printed.windows(2).all(|p| p[0] <= p[1]));
        let decomposed = "\u{0CB9}\u{0CCA}\u{0CD5}\u{0C97}\u{0CC1}";
        assert!(!a.paradigm("ಹೋಗು").is_empty());
        assert_eq!(a.paradigm(decomposed), a.paradigm("ಹೋಗು"));
        assert!(a.paradigm("ಝಝಝ").is_empty());
    }

    #[test]
    fn every_paradigm_form_analyzes_back_to_its_reading() {
        let a = analyzer();
        for lemma in ["ಮರ", "ಮನೆ", "ಮಾಡು", "ಬರು"] {
            for (word, reading) in a.paradigm(lemma) {
                assert!(a.analyze(&word).contains(&reading), "{word} {reading}");
            }
        }
    }

    #[test]
    fn analyzes_noun_and_verb_forms() {
        let a = analyzer();
        assert_eq!(readings(&a, "ಮರಗಳಲ್ಲಿ"), ["ಮರ+n+pl+loc"]);
        assert_eq!(readings(&a, "ಮನೆಯಲ್ಲಿದೆ"), ["ಮನೆ+n+loc|ಇರು+v+pres.3sn"]);
        assert_eq!(
            readings(&a, "ಮಾಡಿದೆ"),
            [
                "ಮಾಡು+v+cp|ಇರು+v+pres.3sn",
                "ಮಾಡು+v+past.1s",
                "ಮಾಡು+v+past.2s"
            ]
        );
        assert_eq!(readings(&a, "ಬಂದರು"), ["ಬರು+v+past.3p"]);
        assert_eq!(readings(&a, "ಬಂತು"), ["ಬರು+v+past.3sn"]);
        assert_eq!(readings(&a, "ಮರ"), ["ಮರ+n"]);
    }

    #[test]
    fn a_verb_joined_to_to_be_wins_over_a_noun() {
        let come = |stem, class| Entry {
            lemma: "ಬರು".into(),
            ..Entry::new(stem, class)
        };
        let a = Analyzer::new(Lexicon::from_entries([
            Entry::new("ಬಂದ್", Class::Noun(Declension::Loan)),
            Entry::new("ಡಾಕ್ಟರ್", Class::Noun(Declension::Loan)),
            come("ಬಂದು", Class::VerbParticiple),
            Entry::new("ಕಾಣು", Class::Verb),
            Entry::new("ಕಾಣಲು", Class::Noun(Declension::Forest)),
            Entry::new("ಕಾಣದು", Class::Noun(Declension::Forest)),
        ]));
        assert_eq!(readings(&a, "ಬಂದಿದ್ದಾರೆ"), ["ಬರು+v+cp|ಇರು+v+pres.3p"]);
        assert_eq!(readings(&a, "ಬಂದಿದ್ದರು"), ["ಬರು+v+cp|ಇರು+v+past.3p"]);
        assert_eq!(readings(&a, "ಕಾಣಲಿದ್ದಾರೆ"), ["ಕಾಣು+v+inf|ಇರು+v+pres.3p"]);
        assert_eq!(readings(&a, "ಕಾಣದಿದ್ದರು"), ["ಕಾಣು+v+neg.cp|ಇರು+v+past.3p"]);
        assert_eq!(
            readings(&a, "ಬಂದಿದೆ"),
            ["ಬಂದ್+n|ಇರು+v+pres.3sn", "ಬರು+v+cp|ಇರು+v+pres.3sn"]
        );
        assert_eq!(readings(&a, "ಡಾಕ್ಟರಿದ್ದಾರೆ"), ["ಡಾಕ್ಟರ್+n|ಇರು+v+pres.3p"]);
        assert_eq!(a.stem("ಬಂದಿದ್ದಾರೆ"), "ಬರು");
        assert_eq!(a.stem("ಬಂದಿದೆ"), "ಬರು");
    }

    #[test]
    fn addressing_people_is_the_last_reading() {
        let a = Analyzer::new(Lexicon::from_entries([
            Entry::new("ಸಕ್ಕ", Class::Noun(Declension::Boy)),
            Entry::new("ಸಕ್ಕರೆ", Class::Noun(Declension::House)),
            Entry::new("ತಾಳು", Class::Verb),
            Entry::new("ತಾಳಿದ", Class::Noun(Declension::Boy)),
            Entry::new("ಮಾನ್ಯ", Class::Noun(Declension::Boy)),
        ]));
        assert_eq!(readings(&a, "ಸಕ್ಕರೆ"), ["ಸಕ್ಕರೆ+n"]);
        assert_eq!(readings(&a, "ತಾಳಿದರೆ"), ["ತಾಳು+v+cond"]);
        assert_eq!(a.stem("ತಾಳಿದರೆ"), "ತಾಳು");
        assert_eq!(readings(&a, "ಮಾನ್ಯರೆ"), ["ಮಾನ್ಯ+n+pl+voc"]);
    }

    #[test]
    fn stem_prefers_the_common_reading() {
        let form = |stem, lemma: &str, class, pos: &str, tags: &str| Entry {
            lemma: lemma.into(),
            pos: pos.into(),
            tags: tags.into(),
            ..Entry::new(stem, class)
        };
        let brother = Class::Noun(Declension::Boy);
        let a = Analyzer::new(Lexicon::from_entries([
            Entry::new("ತಮ್ಮ", brother),
            form("ತಮ್ಮ", "ತಾವು", Class::Fixed, "pron", "+gen"),
            Entry::new("ಬಂದವ", brother),
            form("ಬಂದ", "ಬರು", Class::VerbPast, "v", ""),
            form("ಕಲಿತ", "ಕಲಿ", Class::VerbPast, "v", ""),
            Entry::new("ಕಲಿತ", Class::Noun(Declension::Tree)),
            Entry::new("ಕತ್ತು", Class::Verb),
            Entry::new("ಕತ್ತಲು", Class::Noun(Declension::Forest)),
        ]));
        assert_eq!(a.stem("ಕತ್ತಲಾದರೇನು"), "ಕತ್ತಲು");
        assert_eq!(a.stem("ಕಲಿತವು"), "ಕಲಿ");
        assert_eq!(a.stem("ಕಲಿತವನ್ನು"), "ಕಲಿತ");
        assert_eq!(a.stem("ತಮ್ಮ"), "ತಾವು");
        assert_eq!(a.stem("ತಮ್ಮನಿಗೆ"), "ತಮ್ಮ");
        assert_eq!(a.stem("ಬಂದವರು"), "ಬರು");
    }

    #[test]
    fn rejects_unknown_and_misspelled_words() {
        let a = analyzer();
        assert!(!a.accepts("ಮರನನ್ನು"));
        assert!(!a.accepts("ಮನೆವನ್ನು"));
        assert!(!a.accepts("ಕಲ್ಲು"));
    }

    #[test]
    fn guesses_and_stems_unknown_words() {
        let a = analyzer();
        let guesses: Vec<String> = a
            .guess("ಕಲ್ಲುಗಳಲ್ಲಿ")
            .iter()
            .map(ToString::to_string)
            .collect();
        assert!(
            guesses.contains(&"ಕಲ್ಲು+n+pl+loc".to_string()),
            "{guesses:?}"
        );
        assert_eq!(a.stem("ಮರಗಳಿಗೆ"), "ಮರ");
        assert_eq!(a.stem("ಬಂದರು"), "ಬರು");
        assert_eq!(a.stem("ಕಲ್ಲುಗಳಲ್ಲಿ"), "ಕಲ್ಲು");
        assert!(
            a.guess("ಕವನ್ನು").iter().all(|g| g.stem != "ಕ"),
            "1 akshara stems are not guessed"
        );
        assert!(
            a.guess("ಕಜ್ವಿನಿ").iter().all(|g| g.pos != "v"),
            "verbs are not guessed"
        );
    }
}
