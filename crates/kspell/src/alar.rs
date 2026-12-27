// SPDX-FileCopyrightText: 2026 The Open Kannada Authors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Headwords and parts of speech from Alar, V. Krishna's Kannada-English dictionary (ODbL 1.0).

use std::collections::HashMap;
use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use anyhow::{Context, Result};
use serde::Deserialize;

/// The Alar commit this project is built from.
pub const ALAR_COMMIT: &str = "8651ccf8e92184ca17e234eeb6c947d8d52dd5c4";

#[derive(Default, Deserialize)]
pub struct AlarEntry {
    pub entry: String,
    #[serde(default)]
    pub defs: Vec<AlarDef>,
    /// Set by [`follow_references`].
    #[serde(skip)]
    pub refers_to_person: bool,
    /// Set by [`follow_references`].
    #[serde(skip)]
    pub refers_to_verb: bool,
}

#[derive(Deserialize)]
pub struct AlarDef {
    #[serde(rename = "type", default)]
    pub kind: String,
    #[serde(rename = "entry", default)]
    pub text: String,
}

/// The nouns Alar opens a definition of a person with: "a man of...", "(masc.) an elder; an elderly man".
const PERSON_WORDS: &[&str] = &[
    "actor",
    "ascetic",
    "boy",
    "brother",
    "caste",
    "dancer",
    "deity",
    "demon",
    "devotee",
    "disciple",
    "enemy",
    "father",
    "follower",
    "friend",
    "god",
    "gods",
    "he",
    "hermit",
    "hero",
    "husband",
    "inhabitant",
    "king",
    "kinsman",
    "leader",
    "man",
    "member",
    "men",
    "merchant",
    "monk",
    "mother",
    "native",
    "people",
    "performer",
    "person",
    "persons",
    "poet",
    "priest",
    "prince",
    "relative",
    "sage",
    "saint",
    "scholar",
    "servant",
    "singer",
    "sister",
    "soldier",
    "son",
    "student",
    "teacher",
    "tribe",
    "warrior",
    "woman",
    "women",
];

/// Words that end the first phrase of a definition: a person named after one is not what the word
/// means, as in "the skin of a man" and "a seat which a man uses".
const PHRASE_ENDS: &[&str] = &[
    "among", "another", "before", "between", "by", "for", "in", "of", "on", "that", "to", "where",
    "which", "with",
];

/// How many words of a definition can come before the person: "an old, elderly or respectable,
/// honourable man".
const PERSON_WITHIN: usize = 8;

/// How many references in a row are followed.
const MAX_REFERENCES: usize = 4;

/// Another word whose meaning Alar gives instead of a definition: "= ನೆಂಟ - 1." is the 1st meaning
/// of ನೆಂಟ, and "= ದಸ2." the 2nd entry for ದಸ.
#[derive(Debug, PartialEq, Eq)]
struct Reference {
    word: String,
    entry: Option<usize>,
    meanings: Vec<usize>,
}

impl AlarDef {
    /// True when the definition is of a person or a god, such as "a man of black complexion".
    fn is_person(&self) -> bool {
        let mut text = self.text.trim_start();
        while let Some((_, rest)) = text.strip_prefix('(').and_then(|t| t.split_once(')')) {
            text = rest.trim_start();
        }
        let text = text.to_lowercase();
        let text = ["one of the ", "name of ", "that "]
            .iter()
            .find_map(|start| text.strip_prefix(start))
            .unwrap_or(&text);
        ["one who ", "one whose "]
            .iter()
            .any(|s| text.starts_with(s))
            || text
                .split(|c: char| !c.is_alphabetic())
                .filter(|w| !w.is_empty())
                .take(PERSON_WITHIN)
                .take_while(|w| !PHRASE_ENDS.contains(w))
                .any(|w| PERSON_WORDS.contains(&w))
    }

    fn reference(&self) -> Option<Reference> {
        let text = self.text.trim_start().strip_prefix('=')?.trim_start();
        let text = text
            .strip_prefix("(correctly)")
            .unwrap_or(text)
            .trim_start();
        let is_word = |c: char| matches!(c, '\u{c80}'..='\u{cff}' | '\u{200c}' | '\u{200d}');
        let (word, rest) = text.split_at(text.find(|c| !is_word(c)).unwrap_or(text.len()));
        let (entry, rest) = rest.split_at(rest.find(|c| digit(c).is_none()).unwrap_or(rest.len()));
        if word.is_empty() || rest.contains(char::is_alphabetic) {
            return None;
        }
        Some(Reference {
            word: word.to_string(),
            entry: number(entry),
            meanings: rest
                .split(|c| digit(c).is_none())
                .filter_map(number)
                .collect(),
        })
    }
}

/// The value of 0 to 9, or of the raised digits Alar numbers some entries with: "= ಅಗುೞ್².".
fn digit(c: char) -> Option<usize> {
    "0123456789"
        .find(c)
        .or_else(|| "⁰¹²³⁴⁵⁶⁷⁸⁹".chars().position(|raised| raised == c))
}

fn number(digits: &str) -> Option<usize> {
    let add = |sum: Option<usize>, c| Some(sum.unwrap_or(0) * 10 + digit(c)?);
    digits.chars().fold(None, add)
}

impl AlarEntry {
    /// True when any definition has this part of speech, as Alar writes it ("noun", "verb"), or
    /// refers to a verb: Alar marks ಉದುರು, "= ಉದಿರ್.", as a noun, and ಉದಿರ್, "fall", as a verb.
    pub fn is(&self, kind: &str) -> bool {
        self.defs.iter().any(|d| d.kind == kind) || (kind == "verb" && self.refers_to_verb)
    }

    /// True when any definition is of a person, or refers to one that is.
    pub fn is_person(&self) -> bool {
        self.refers_to_person || self.defs.iter().any(AlarDef::is_person)
    }
}

/// Marks the entries that Alar defines by pointing at a word for a person, or at a verb.
pub fn follow_references(entries: &mut [AlarEntry]) {
    let mut by_word: HashMap<&str, Vec<&AlarEntry>> = HashMap::new();
    for entry in entries.iter() {
        by_word.entry(&entry.entry).or_default().push(entry);
    }
    let people: Vec<bool> = entries
        .iter()
        .map(|e| {
            e.defs
                .iter()
                .any(|d| leads_to_person(d, &by_word, MAX_REFERENCES))
        })
        .collect();
    let verbs: Vec<bool> = entries
        .iter()
        .map(|e| {
            let words = e.defs.iter().filter_map(AlarDef::reference);
            words
                .filter_map(|r| by_word.get(r.word.as_str()))
                .any(|named| named.iter().flat_map(|e| &e.defs).all(|d| d.kind == "verb"))
        })
        .collect();
    for ((entry, person), verb) in entries.iter_mut().zip(people).zip(verbs) {
        entry.refers_to_person = person;
        entry.refers_to_verb = verb;
    }
}

fn leads_to_person(def: &AlarDef, by_word: &HashMap<&str, Vec<&AlarEntry>>, steps: usize) -> bool {
    if def.is_person() {
        return true;
    }
    let Some(reference) = def.reference().filter(|_| steps > 0) else {
        return false;
    };
    let entries = by_word.get(reference.word.as_str()).into_iter().flatten();
    let named = |chosen: &[usize], i: usize| chosen.is_empty() || chosen.contains(&(i + 1));
    entries
        .enumerate()
        .filter(|(i, _)| named(reference.entry.as_slice(), *i))
        .flat_map(|(_, e)| e.defs.iter().enumerate())
        .any(|(i, d)| named(&reference.meanings, i) && leads_to_person(d, by_word, steps - 1))
}

pub fn load(path: &Path) -> Result<Vec<AlarEntry>> {
    let file = File::open(path).with_context(|| format!("opening {}", path.display()))?;
    let mut entries: Vec<AlarEntry> =
        serde_yaml_ng::from_reader(BufReader::new(file)).context("parsing Alar YAML")?;
    follow_references(&mut entries);
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_a_definition_of_a_person_from_one_of_a_thing() {
        let is_person = |text: &str| {
            AlarDef {
                kind: "noun".to_string(),
                text: text.to_string(),
            }
            .is_person()
        };
        for text in [
            "a man of black complexion.",
            "(masc.) an elder; an elderly man.",
            "(in Hindu mythology) a king.",
            "one who gives massages.",
            "one of the Hindu gods.",
            "He who protects.",
            "(masc.) one whose work is giving massages; masseur.",
            "an old, elderly or respectable, honourable man.",
            "an elder sister.",
            "a very old, tall, thin and quiet man.",
            "the performer of a religious sacrifice.",
            "a religious ascetic.",
            "a dance-teacher.",
            "name of a sage, who is one of the sons of Brahma.",
            "(pointing to someone) that man.",
        ] {
            assert!(is_person(text), "{text}");
        }
        for text in [
            "",
            "a snake or serpent.",
            "the skin of a man.",
            "one of the four equal parts of something.",
            "a wooden seat, which a man uses.",
            "a short, hollow, round, dry stem of bamboo with a man.",
            "dealings among people.",
            "dealings between men.",
            "a taking another person into arms.",
            "a lamp, lit before a deity.",
            "a crown for a king.",
            "a thing made by a man.",
            "trust in a god.",
            "a load on a man.",
            "a gift to a friend.",
            "a talk with a man.",
            "a tool that a man uses.",
            "the counter where the merchant sits in his shop.",
            "that which a man likes.",
            "name of a river.",
            "a very old, tall, thin, quiet and kind man.",
        ] {
            assert!(!is_person(text), "{text}");
        }
    }

    #[test]
    fn reads_what_a_reference_points_at() {
        let read = |text: &str| {
            let def = AlarDef {
                kind: "noun".to_string(),
                text: text.to_string(),
            };
            def.reference().map(|r| (r.word, r.entry, r.meanings))
        };
        let to = |word: &str, entry, meanings: &[usize]| {
            Some((word.to_string(), entry, meanings.to_vec()))
        };
        assert_eq!(read("= ನಟುವ."), to("ನಟುವ", None, &[]));
        assert_eq!(read("= ನೆಂಟ - 1."), to("ನೆಂಟ", None, &[1]));
        assert_eq!(read("= ದಸ2."), to("ದಸ", Some(2), &[]));
        assert_eq!(read("= ಅಗುೞ್²."), to("ಅಗುೞ್", Some(2), &[]));
        assert_eq!(read("= ಪಲ್ಲವ2 - 15"), to("ಪಲ್ಲವ", Some(2), &[15]));
        assert_eq!(read("= ಅಂಗಿ2 - 1 & 2."), to("ಅಂಗಿ", Some(2), &[1, 2]));
        assert_eq!(read("=(correctly) ಅಗ್ಗಾಯಿಲೆ."), to("ಅಗ್ಗಾಯಿಲೆ", None, &[]));
        assert_eq!(read("= ಅಂತರಿಕ್ಷ ಸಮೀಕ್ಷೆ."), None);
        assert_eq!(read("a man."), None);
    }

    #[test]
    fn a_reference_to_a_verb_is_a_verb() {
        let entry = |word: &str, defs: &[(&str, &str)]| AlarEntry {
            entry: word.to_string(),
            defs: defs
                .iter()
                .map(|(kind, text)| AlarDef {
                    kind: kind.to_string(),
                    text: text.to_string(),
                })
                .collect(),
            ..AlarEntry::default()
        };
        let mut entries = [
            entry("ಉದಿರ್", &[("verb", "to fall.")]),
            entry("ಉದುರು", &[("noun", "= ಉದಿರ್.")]),
            entry("ಒಡೆ", &[("verb", "to break."), ("noun", "a crack.")]),
            entry("ಒಡಕು", &[("noun", "= ಒಡೆ.")]),
        ];
        follow_references(&mut entries);
        let verbs: Vec<&str> = entries
            .iter()
            .filter(|e| e.is("verb"))
            .map(|e| e.entry.as_str())
            .collect();
        assert_eq!(verbs, ["ಉದಿರ್", "ಉದುರು", "ಒಡೆ"]);
    }

    #[test]
    fn a_reference_to_a_person_is_a_person() {
        let entry = |word: &str, texts: &[&str]| AlarEntry {
            entry: word.to_string(),
            defs: texts
                .iter()
                .map(|text| AlarDef {
                    kind: "noun".to_string(),
                    text: text.to_string(),
                })
                .collect(),
            ..AlarEntry::default()
        };
        let mut entries = [
            entry("ನೆಂಟ", &["a man connected by blood.", "a bond."]),
            entry("ನೆಂಟಸ್ತ", &["= ನೆಂಟ - 1."]),
            entry("ಬಂಧ", &["= ನೆಂಟ - 2."]),
            entry("ದಸ", &["a sound."]),
            entry("ದಸ", &["a servant."]),
            entry("ದಹ", &["= ದಸ1."]),
            entry("ದಾಸ", &["= ದಸ2."]),
            entry("ನಂಟ", &["= ನೆಂಟಸ್ತ."]),
            entry("ಅ", &["= ಆ."]),
            entry("ಆ", &["= ಅ."]),
            entry("ಇ", &["= ಈ."]),
        ];
        follow_references(&mut entries);
        let people: Vec<&str> = entries
            .iter()
            .filter(|e| e.is_person())
            .map(|e| e.entry.as_str())
            .collect();
        assert_eq!(people, ["ನೆಂಟ", "ನೆಂಟಸ್ತ", "ದಸ", "ದಾಸ", "ನಂಟ"]);
    }
}
