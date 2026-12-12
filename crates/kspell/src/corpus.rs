// SPDX-FileCopyrightText: 2026 The Open Kannada Authors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Kannada words from a Wikipedia XML dump or a folder of text documents, split by
//! document into training and test counts.

use std::collections::HashSet;
use std::fs;
use std::io::BufRead;
use std::path::Path;

use anyhow::{Context, Result};
use kannada_morph::script::{Token, normalize, tokens};

use crate::counts::Counts;

/// 1 document in this many goes to the test counts.
pub const TEST_EVERY: usize = 10;

#[derive(Default)]
pub struct Split {
    pub train: Counts,
    pub test: Counts,
    /// For each training word, the number of training documents it occurs in.
    pub train_documents: Counts,
    pub documents: usize,
    /// Training documents left out as unreadable.
    pub unreadable: usize,
}

/// True for the document at 0-based `index` when it is held out for testing.
fn held_out(index: usize) -> bool {
    (index + 1).is_multiple_of(TEST_EVERY)
}

/// True when `accepts` accepts at least `min_share` of the tokens.
pub fn readable(tokens: &[Token], accepts: impl Fn(&str) -> bool, min_share: f64) -> bool {
    let accepted = tokens.iter().filter(|t| accepts(&t.word)).count();
    accepted as f64 >= min_share * tokens.len() as f64
}

impl Split {
    /// Adds the next document to `test` when it is held out, else to `train`.
    fn add(&mut self, tokens: impl IntoIterator<Item = Token>) {
        let test = held_out(self.documents);
        self.documents += 1;
        if test {
            for t in tokens {
                self.test.add(t.word, 1);
            }
            return;
        }
        let mut seen = HashSet::new();
        for t in tokens {
            if seen.insert(t.word.clone()) {
                self.train_documents.add(t.word.clone(), 1);
            }
            self.train.add(t.word, 1);
        }
    }
}

/// A word and its neighbor make a known word when joined if the joined word occurs this
/// many times.
const MIN_JOINED: u64 = 3;

/// Reads every `.txt` file in `dir` as 1 document, in file name order. The test counts take
/// every word of every test document, as a spell checker sees them. The training counts
/// take only documents that `readable` accepts, and only their words that are evidence of
/// themselves: clean (see [`Token::clean`]) and not a piece of a longer word.
pub fn split_documents(dir: &Path, readable: impl Fn(&[Token]) -> bool) -> Result<Split> {
    let mut paths: Vec<_> = fs::read_dir(dir)
        .with_context(|| format!("reading {}", dir.display()))?
        .map(|e| e.map(|e| e.path()))
        .collect::<Result<_, _>>()?;
    paths.retain(|p| p.extension().is_some_and(|e| e == "txt"));
    paths.sort();
    let mut docs = Vec::with_capacity(paths.len());
    for path in paths {
        let text =
            fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
        let tokens: Vec<Token> = tokens(&text).collect();
        docs.push((text, tokens));
    }
    let learn: Vec<bool> = (docs.iter().enumerate())
        .map(|(i, (_, tokens))| !held_out(i) && readable(tokens))
        .collect();
    let mut clean = Counts::default();
    for (_, tokens) in docs.iter().zip(&learn).filter_map(|(d, &l)| l.then_some(d)) {
        for t in tokens.iter().filter(|t| t.clean) {
            clean.add(t.word.clone(), 1);
        }
    }
    let mut split = Split::default();
    for (i, ((text, tokens), learn)) in docs.into_iter().zip(learn).enumerate() {
        if held_out(i) {
            split.add(tokens);
        } else if learn {
            split.add(evidence(&text, &tokens, &clean));
        } else {
            split.documents += 1;
            split.unreadable += 1;
        }
    }
    Ok(split)
}

/// The clean tokens of `text` that are not pieces of a longer word. A token is a piece when,
/// joined to the token before or after it across nothing but spaces, directly or with an
/// anusvara between them, it makes a word of `known`: converted documents split words at a
/// stray space, or where an anusvara was lost (ವೆ ಕಟಪ್ಪ for ವೆಂಕಟಪ್ಪ).
fn evidence(text: &str, tokens: &[Token], known: &Counts) -> Vec<Token> {
    let joins = |a: &Token, b: &Token| {
        text[a.span.end..b.span.start]
            .chars()
            .all(char::is_whitespace)
            && ["", "\u{0C82}"].iter().any(|glue| {
                known.get(&normalize(&format!("{}{glue}{}", a.word, b.word))) >= MIN_JOINED
            })
    };
    (tokens.iter().enumerate())
        .filter(|&(i, t)| {
            t.clean
                && !(i > 0 && joins(&tokens[i - 1], t))
                && !tokens.get(i + 1).is_some_and(|next| joins(t, next))
        })
        .map(|(_, t)| t.clone())
        .collect()
}

/// Reads a MediaWiki XML dump. Only articles (namespace 0) count; redirects are skipped.
/// Every [`TEST_EVERY`]th article goes to `test`, the others to `train`.
pub fn split_dump(reader: impl BufRead) -> Result<Split> {
    let mut split = Split::default();
    let mut page: Vec<Token> = Vec::new();
    let (mut article, mut redirect, mut in_text) = (false, false, false);
    for line in reader.lines() {
        let line = line?;
        let trimmed = line.trim_start();
        if trimmed.starts_with("<page>") {
            page.clear();
            (article, redirect, in_text) = (false, false, false);
        } else if trimmed.starts_with("<ns>") {
            article = trimmed.starts_with("<ns>0</ns>");
        } else if trimmed.starts_with("<redirect") {
            redirect = true;
        } else if trimmed.starts_with("</page>") {
            if article && !redirect {
                split.add(page.drain(..));
            }
            continue;
        }
        let mut text = line.as_str();
        if let Some(start) = text.find("<text") {
            in_text = true;
            text = text[start..].split_once('>').map_or("", |(_, rest)| rest);
        }
        if !in_text {
            continue;
        }
        if let Some(end) = text.find("</text>") {
            text = &text[..end];
            in_text = false;
        }
        page.extend(tokens(text));
    }
    Ok(split)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dump(pages: &[(&str, bool, &str)]) -> String {
        let mut out = String::from("<mediawiki>\n");
        for (ns, redirect, text) in pages {
            out.push_str(&format!("  <page>\n    <ns>{ns}</ns>\n"));
            if *redirect {
                out.push_str("    <redirect title=\"x\" />\n");
            }
            out.push_str(&format!(
                "    <text bytes=\"1\" xml:space=\"preserve\">{text}</text>\n  </page>\n"
            ));
        }
        out
    }

    #[test]
    fn counts_articles_only_and_holds_out_every_tenth() {
        let mut pages = vec![("0", false, "ಮರ {{ಮನೆ}}"); 9];
        pages.push(("0", false, "ಕಾಡು\nಕಾಡು"));
        pages.push(("1", false, "ಚರ್ಚೆ"));
        pages.push(("0", true, "ಮರುನಿರ್ದೇಶನ"));
        let split = split_dump(dump(&pages).as_bytes()).unwrap();
        assert_eq!(split.documents, 10);
        assert_eq!((split.train.get("ಮರ"), split.train.get("ಮನೆ")), (9, 9));
        assert_eq!(split.test.get("ಕಾಡು"), 2);
        assert_eq!(split.train.get("ಚರ್ಚೆ") + split.test.get("ಮರುನಿರ್ದೇಶನ"), 0);
    }

    #[test]
    fn holds_out_every_tenth_document_by_name_and_counts_documents() {
        let dir = std::env::temp_dir().join(format!("kspell-documents-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        for i in 1..=20 {
            let text = if i % 10 == 0 {
                "ಕಾಡು ಹಣ್ಣುA"
            } else {
                "ಮರ ಮರ\x0cಮನೆ ಹಣ್ಣುA"
            };
            fs::write(dir.join(format!("{i:02}.txt")), text).unwrap();
        }
        fs::write(dir.join("meta.json"), "ಹೂ").unwrap();
        let split = split_documents(&dir, |_| true).unwrap();
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(split.documents, 20);
        assert_eq!((split.train.get("ಮರ"), split.train.get("ಮನೆ")), (36, 18));
        assert_eq!(split.train_documents.get("ಮರ"), 18);
        assert_eq!((split.test.get("ಕಾಡು"), split.train.get("ಕಾಡು")), (2, 0));
        assert_eq!((split.test.get("ಹಣ್ಣು"), split.train.get("ಹಣ್ಣು")), (2, 0));
        assert_eq!(split.train.get("ಹೂ") + split.test.get("ಹೂ"), 0);
    }

    #[test]
    fn leaves_out_unreadable_training_documents_but_never_test_ones() {
        let dir = std::env::temp_dir().join(format!("kspell-unreadable-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        for i in 1..=10 {
            let text = if i % 2 == 0 { "ಕಾಡು" } else { "ಮರ" };
            fs::write(dir.join(format!("{i:02}.txt")), text).unwrap();
        }
        let split = split_documents(&dir, |t| t.iter().all(|t| t.word == "ಮರ")).unwrap();
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!((split.documents, split.unreadable), (10, 4));
        assert_eq!((split.train.get("ಮರ"), split.train.get("ಕಾಡು")), (5, 0));
        assert_eq!(split.test.get("ಕಾಡು"), 1);
    }

    #[test]
    fn leaves_pieces_of_split_words_out_of_the_evidence() {
        let mut known = Counts::default();
        for word in ["ವೆಂಕಟಪ್ಪ", "ಪ್ರಕಟಣೆಯನ್ನು", "ಮರಕಟಪ್ಪ"]
        {
            known.add(word.to_string(), MIN_JOINED);
        }
        let text = "ವೆ ಕಟಪ್ಪ ಬಂದರು. ಪ್ರಕಟಣೆಯನ್\nನು ಮರ, ಕಟಪ್ಪ";
        let tokens: Vec<Token> = tokens(text).collect();
        let kept: Vec<String> = evidence(text, &tokens, &known)
            .into_iter()
            .map(|t| t.word)
            .collect();
        assert_eq!(kept, ["ಬಂದರು", "ಮರ", "ಕಟಪ್ಪ"]);
    }

    #[test]
    fn a_document_is_readable_when_enough_of_its_words_are_accepted() {
        let tokens: Vec<Token> = tokens("ಮರ ಮನೆ ಕಾಡು ಹೂ ಎಲೆ").collect();
        let accepts = |w: &str| w != "ಹೂ";
        assert!(readable(&tokens, accepts, 0.8));
        assert!(!readable(&tokens, accepts, 0.81));
    }
}
