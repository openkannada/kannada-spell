// SPDX-FileCopyrightText: 2026 The Open Kannada Authors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Headwords and parts of speech from Alar, V. Krishna's Kannada-English dictionary (ODbL 1.0).

use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use anyhow::{Context, Result};
use serde::Deserialize;

/// The Alar commit this project is built from.
pub const ALAR_COMMIT: &str = "8651ccf8e92184ca17e234eeb6c947d8d52dd5c4";

#[derive(Deserialize)]
pub struct AlarEntry {
    pub entry: String,
    #[serde(default)]
    pub defs: Vec<AlarDef>,
}

#[derive(Deserialize)]
pub struct AlarDef {
    #[serde(rename = "type", default)]
    pub kind: String,
    #[serde(rename = "entry", default)]
    pub text: String,
}

/// The nouns Alar opens a definition of a person with: "a man of...", "(masc.) an elder".
const PERSON_WORDS: &[&str] = &[
    "man",
    "men",
    "woman",
    "women",
    "person",
    "persons",
    "people",
    "he",
    "elder",
    "native",
    "inhabitant",
    "member",
    "caste",
    "tribe",
    "god",
    "gods",
    "deity",
    "king",
    "follower",
    "devotee",
    "father",
    "mother",
    "son",
    "brother",
    "servant",
    "boy",
    "friend",
];

impl AlarDef {
    /// True when the definition is of a person or a god, such as "a man of black complexion".
    /// Only the words before the first preposition count, so "the skin of a man" is a thing.
    fn is_person(&self) -> bool {
        let mut text = self.text.trim_start();
        while let Some((_, rest)) = text.strip_prefix('(').and_then(|t| t.split_once(')')) {
            text = rest.trim_start();
        }
        let text = text.to_lowercase();
        let text = text.strip_prefix("one of the ").unwrap_or(&text);
        text.starts_with("one who ")
            || text
                .split(|c: char| !c.is_alphabetic())
                .filter(|w| !w.is_empty())
                .take(6)
                .take_while(|w| !["of", "for", "by", "to", "in", "on", "with"].contains(w))
                .any(|w| PERSON_WORDS.contains(&w))
    }
}

impl AlarEntry {
    /// True when any definition has this part of speech, as Alar writes it ("noun", "verb").
    pub fn is(&self, kind: &str) -> bool {
        self.defs.iter().any(|d| d.kind == kind)
    }

    /// True when any definition is of a person.
    pub fn is_person(&self) -> bool {
        self.defs.iter().any(AlarDef::is_person)
    }
}

pub fn load(path: &Path) -> Result<Vec<AlarEntry>> {
    let file = File::open(path).with_context(|| format!("opening {}", path.display()))?;
    serde_yaml_ng::from_reader(BufReader::new(file)).context("parsing Alar YAML")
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
        ] {
            assert!(is_person(text), "{text}");
        }
        for text in [
            "",
            "a snake or serpent.",
            "the skin of a man.",
            "one of the four equal parts of something.",
            "a large, flat, round wooden seat, which a man uses.",
        ] {
            assert!(!is_person(text), "{text}");
        }
    }
}
