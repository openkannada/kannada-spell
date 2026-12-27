// SPDX-FileCopyrightText: 2026 The Open Kannada Authors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Verb conjugation: forms built on the root, the past stem and the conjunctive participle.

use std::sync::OnceLock;

use crate::form::{Form, extend};
use crate::noun::{CLITICS, Declension, after_similes, cases, fused_existential, predicates};
use crate::sandhi::{Junction, join};
use crate::script::{akshara_count, vowel_sign};

/// Endings on the root, as in ಮಾಡು + ಉತ್ತಾನೆ = ಮಾಡುತ್ತಾನೆ and ಬರೆ + ಅಲು = ಬರೆಯಲು.
const ROOT_ENDINGS: &[(&str, &str)] = &[
    ("ಇರಿ", "+imp.2p"),
    ("ಉತ್ತಾನೆ", "+npst.3sm"),
    ("ಉತ್ತಾಳೆ", "+npst.3sf"),
    ("ಉತ್ತದೆ", "+npst.3sn"),
    ("ಉತ್ತಾರೆ", "+npst.3p"),
    ("ಉತ್ತವೆ", "+npst.3pn"),
    ("ಉತ್ತೇನೆ", "+npst.1s"),
    ("ಉತ್ತೇವೆ", "+npst.1p"),
    ("ಉತ್ತೀಯೆ", "+npst.2s"),
    ("ಉತ್ತೀಯ", "+npst.2s"),
    ("ಉತ್ತೀರಿ", "+npst.2p"),
    ("ಉತ್ತಾ", "+simul"),
    ("ಉತ್ತ", "+simul"),
    ("ಉತ್ತಲೇ", "+simul+emph"),
    // The older future, still common in prose: ಮಾಡುವರು, ಮಾಡುವುವು.
    ("ಉವನು", "+fut.3sm"),
    ("ಉವಳು", "+fut.3sf"),
    ("ಉವರು", "+fut.3p"),
    ("ಉವುವು", "+fut.3pn"),
    ("ಉವೆನು", "+fut.1s"),
    ("ಉವೆ", "+fut.1s"),
    ("ಉವೆವು", "+fut.1p"),
    ("ಉವಿರಿ", "+fut.2p"),
    ("ಉವ", "+rel.npst"),
    ("ಉವಾಗ", "+when"),
    ("ಉವಂತೆ", "+sim"),
    ("ಉವಂತೆಯೇ", "+sim+emph"),
    ("ಉವಂತಹ", "+like"),
    ("ಉವಂಥ", "+like"),
    ("ಉವಷ್ಟು", "+extent"),
    ("ಉವವರೆಗೆ", "+term"),
    ("ಉವುದಿಲ್ಲ", "+npst.neg"),
    ("ಉವಲ್ಲಿ", "+vn+loc"),
    ("ಉವಲ್ಲಿನ", "+vn+loc+attr"),
    ("ಅಲು", "+inf"),
    ("ಅಲೂ", "+inf+also"),
    ("ಅಲೇ", "+inf+emph"),
    ("ಅಲಿ", "+hort"),
    ("ಅಲಿಕ್ಕೆ", "+inf+dat"),
    ("ಅಲಿಲ್ಲ", "+past.neg"),
    ("ಅಬೇಡ", "+proh.2s"),
    ("ಅಬೇಡಿ", "+proh.2p"),
    ("ಅಬಲ್ಲ", "+abil"),
    ("ಅಬಲ್ಲನು", "+abil.3sm"),
    ("ಅಬಲ್ಲಳು", "+abil.3sf"),
    ("ಅಬಲ್ಲರು", "+abil.3p"),
    ("ಅಬಲ್ಲವು", "+abil.3pn"),
    ("ಅಬಲ್ಲೆ", "+abil.1s"),
    ("ಅಬಲ್ಲೆವು", "+abil.1p"),
    ("ಅಬಲ್ಲಿರಿ", "+abil.2p"),
    ("ಅಲಾರ", "+inabil"),
    ("ಅಲಾರನು", "+inabil.3sm"),
    ("ಅಲಾರಳು", "+inabil.3sf"),
    ("ಅಲಾರದು", "+inabil.3sn"),
    ("ಅಲಾರರು", "+inabil.3p"),
    ("ಅಲಾರವು", "+inabil.3pn"),
    ("ಅಲಾರೆ", "+inabil.1s"),
    ("ಅಲಾರೆವು", "+inabil.1p"),
    ("ಅದ", "+rel.neg"),
    ("ಅದಂತೆ", "+rel.neg+sim"),
    ("ಓಣ", "+hort.1p"),
];

/// Modal endings on the root. Each also takes the fused predicates: ಮಾಡಬೇಕಾಗಿದೆ, ಮಾಡಬಹುದೆಂದು.
const MODALS: &[(&str, &str)] = &[
    ("ಅಬೇಕು", "+deb"),
    ("ಅಬಹುದು", "+perm"),
    ("ಅಬಾರದು", "+proh"),
    ("ಅಬಲ್ಲದು", "+abil"),
];

/// How a clitic, ಎಂದು or ಅಂತೆ joins the end of a clause.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Joins {
    No,
    /// ಮಾಡುತ್ತಾರೆ + ಆ = ಮಾಡುತ್ತಾರಾ.
    Elided,
    /// ಮಾಡುತ್ತಾರೆ + ಏ = ಮಾಡುತ್ತಾರೆಯೇ.
    Glided,
    Either,
}

/// What the finite forms with these tags take at the end of a clause: the question ಆ and ಏ,
/// the doubt ಓ, the quotative ಎಂದು, the hearsay ಅಂತೆ, and [`JOINED_WORDS`].
struct ClauseEnd {
    tags: &'static [&'static str],
    question: Joins,
    emphasis: Joins,
    doubt: Joins,
    quote: Joins,
    hearsay: Joins,
    joined_word: Joins,
}

/// The words that Kannada Wikipedia often joins to a verb about someone or something else:
/// ಮಾಡಿದನಾದರೂ, "although he did", ಮಾಡಿತಲ್ಲದೆ, "not only did it", ಮಾಡಿದರೆಂಬುದು, "that they did".
const JOINED_WORDS: &[(&str, &str)] = &[
    ("ಆದರೂ", "|ಆಗು+v+conc"),
    ("ಅಲ್ಲದೆ", "|ಅಲ್ಲ+v+neg.cp"),
    ("ಅಲ್ಲದೇ", "|ಅಲ್ಲ+v+neg.cp"),
    ("ಎಂಬುದು", "|ಎನ್ನು+v+vn"),
    ("ಎಂಬುದಕ್ಕೆ", "|ಎನ್ನು+v+vn+dat"),
    ("ಎಂದರೆ", "|ಎನ್ನು+v+cond"),
    ("ಎನ್ನಬಹುದು", "|ಎನ್ನು+v+perm"),
];

/// Each spelling here occurs in Kannada Wikipedia and Wikisource; a spelling that is rare in
/// both, or that is more often a misspelling of another form (ಮಾಡುತ್ತದೇ, ಮಾಡಿದರೇ), is left out.
const CLAUSE_ENDS: &[ClauseEnd] = &[
    ClauseEnd {
        tags: &[
            "npst.3sm", "npst.3sf", "npst.3p", "pres.3sm", "pres.3sf", "pres.3p",
        ],
        question: Joins::Elided,
        emphasis: Joins::Glided,
        doubt: Joins::Either,
        quote: Joins::Elided,
        hearsay: Joins::Elided,
        joined_word: Joins::Elided,
    },
    ClauseEnd {
        tags: &["npst.1s", "npst.1p", "pres.1s", "pres.1p"],
        question: Joins::No,
        emphasis: Joins::Glided,
        doubt: Joins::Elided,
        quote: Joins::Elided,
        hearsay: Joins::No,
        joined_word: Joins::No,
    },
    ClauseEnd {
        tags: &["npst.3sn", "npst.3pn"],
        question: Joins::Either,
        emphasis: Joins::Glided,
        doubt: Joins::Either,
        quote: Joins::Either,
        hearsay: Joins::Either,
        joined_word: Joins::Either,
    },
    ClauseEnd {
        tags: &["pres.3sn", "pres.3pn", "neg", "npst.neg", "past.neg"],
        question: Joins::Glided,
        emphasis: Joins::Glided,
        doubt: Joins::Glided,
        quote: Joins::Glided,
        hearsay: Joins::Glided,
        joined_word: Joins::Glided,
    },
    ClauseEnd {
        tags: &["npst.2p", "pres.2p", "past.2p", "abil.2p"],
        question: Joins::Elided,
        emphasis: Joins::No,
        doubt: Joins::Elided,
        quote: Joins::Elided,
        hearsay: Joins::No,
        joined_word: Joins::No,
    },
    // ಏ after a modal is one of its clitics, and ಎಂದು one of its predicates.
    ClauseEnd {
        tags: &["deb", "perm", "proh"],
        question: Joins::Elided,
        emphasis: Joins::No,
        doubt: Joins::Elided,
        quote: Joins::No,
        hearsay: Joins::Elided,
        joined_word: Joins::No,
    },
    ClauseEnd {
        tags: &["past.3p", "past.3pn"],
        question: Joins::Elided,
        emphasis: Joins::No,
        doubt: Joins::Elided,
        quote: Joins::Elided,
        hearsay: Joins::Elided,
        joined_word: Joins::Elided,
    },
    ClauseEnd {
        tags: &["past.3sm", "past.3sf"],
        question: Joins::Elided,
        emphasis: Joins::Elided,
        doubt: Joins::Elided,
        quote: Joins::Elided,
        hearsay: Joins::Elided,
        joined_word: Joins::Elided,
    },
    ClauseEnd {
        tags: &["past.3sn"],
        question: Joins::No,
        emphasis: Joins::Elided,
        doubt: Joins::Elided,
        quote: Joins::Elided,
        hearsay: Joins::Elided,
        joined_word: Joins::Elided,
    },
];

/// Endings on the past stem, as in ಮಾಡಿದ + ಅನು = ಮಾಡಿದನು and ಬಂದ + ಆಗ = ಬಂದಾಗ.
const PAST_ENDINGS: &[(&str, &str)] = &[
    ("", "+rel.past"),
    ("ಅನು", "+past.3sm"),
    ("ಅಳು", "+past.3sf"),
    ("ಅರು", "+past.3p"),
    ("ಎನು", "+past.1s"),
    ("ಎ", "+past.1s"),
    ("ಎ", "+past.2s"),
    ("ಎವು", "+past.1p"),
    ("ಇರಿ", "+past.2p"),
    ("ಅವು", "+past.3pn"),
    ("ಉವು", "+past.3pn"),
    ("ಅರೆ", "+cond"),
    ("ಅರೇನು", "+cond|ಏನು+pron"),
    ("ಅರಾಯಿತು", "+cond|ಆಗು+v+past.3sn"),
    ("ಅರೂ", "+conc"),
    ("ಆಗ", "+when"),
    ("ಅಂತೆ", "+sim"),
    ("ಅಂತೆಯೇ", "+sim+emph"),
    ("ಅಂತೆಲ್ಲ", "+sim|ಎಲ್ಲ+pron"),
    ("ಅಂತೆಲ್ಲಾ", "+sim|ಎಲ್ಲ+pron"),
    ("ಅಂತಹ", "+like"),
    ("ಅಂಥ", "+like"),
    ("ಅನಂತರ", "+after"),
    ("ಅಲ್ಲಿ", "+cond.loc"),
    ("ಅಷ್ಟು", "+extent"),
];

/// Participle nouns: "the one who did", "what was done". Each takes case endings.
const ROOT_NOUNS: &[(&str, &str, Declension)] = &[
    ("ಉವುದು", "+vn", Declension::This),
    ("ಉವಿಕೆ", "+vn.act", Declension::House),
    ("ಉವವನು", "+ag.3sm", Declension::Plural),
    ("ಉವವಳು", "+ag.3sf", Declension::Plural),
    ("ಉವವರು", "+ag.3p", Declension::Plural),
];
const PAST_NOUNS: &[(&str, &str, Declension)] = &[
    ("ಉದು", "+vn.past", Declension::This),
    ("ಅದ್ದು", "+vn.past", Declension::This),
    ("ಅವನು", "+ag.past.3sm", Declension::Plural),
    ("ಅವಳು", "+ag.past.3sf", Declension::Plural),
    ("ಅವರು", "+ag.past.3p", Declension::Plural),
    ("ಅವುಗಳು", "+ag.past.3pn+pl", Declension::Plural),
    ("ಉವುಗಳು", "+ag.past.3pn+pl", Declension::Plural),
];

/// "Those that" do or did: ಮಾಡುವವು, ಉಳಿದವಕ್ಕಿಂತ, ಇರುವಂಥವು.
const THOSE: &[(&str, &str)] = &[
    ("ಅವು", ""),
    ("ಅವೂ", "+also"),
    ("ಅವೇ", "+emph"),
    ("ಅವನ್ನು", "+acc"),
    ("ಅವಕ್ಕೆ", "+dat"),
    ("ಅವಕ್ಕಿಂತ", "+dat+comp"),
    ("ಅವನ್ನೂ", "+acc+also"),
    ("ಅವೆಂದರೆ", "|ಎನ್ನು+v+cond"),
    ("ಅವೆಂದು", "|ಎನ್ನು+v+cp"),
    ("ಅವಲ್ಲ", "|ಅಲ್ಲ+v+neg"),
    ("ಅವಾಗಿವೆ", "|ಆಗು+v+cp|ಇರು+v+pres.3pn"),
    ("ಅವಾಗಿದ್ದವು", "|ಆಗು+v+cp|ಇರು+v+past.3pn"),
];
/// The older spelling, after a past only: ಮುಖ್ಯವಾದುವನ್ನು.
const THOSE_OLDER: &[(&str, &str)] = &[
    ("ಉವೂ", "+also"),
    ("ಉವೇ", "+emph"),
    ("ಉವನ್ನು", "+acc"),
    ("ಉವನ್ನೂ", "+acc+also"),
    ("ಉವೆಂದರೆ", "|ಎನ್ನು+v+cond"),
];

/// What a fused auxiliary's modal takes: ಯಶಸ್ವಿಯಾಗಬೇಕಾದರೆ, ಮಾಡಿಕೊಳ್ಳಬೇಕೆಂದು, ಮಾಡಿಕೊಳ್ಳಬಹುದಾದ.
const FUSED_MODAL_PREDICATES: &[(&str, &str)] = &[
    ("ಆಗಿ", "|ಆಗು+v+cp"),
    ("ಆದ", "|ಆಗು+v+rel.past"),
    ("ಆದರೆ", "|ಆಗು+v+cond"),
    ("ಆದರೂ", "|ಆಗು+v+conc"),
    ("ಆಯಿತು", "|ಆಗು+v+past.3sn"),
    ("ಆಗುತ್ತದೆ", "|ಆಗು+v+npst.3sn"),
    ("ಆಗಿದೆ", "|ಆಗು+v+cp|ಇರು+v+pres.3sn"),
    ("ಆಗಿತ್ತು", "|ಆಗು+v+cp|ಇರು+v+past.3sn"),
    ("ಆಗಿಲ್ಲ", "|ಆಗು+v+cp|ಇರು+v+neg"),
    ("ಆಗಿರುತ್ತದೆ", "|ಆಗು+v+cp|ಇರು+v+npst.3sn"),
    ("ಆಗಿದ್ದು", "|ಆಗು+v+cp|ಇರು+v+cp"),
    ("ಆಗಿರುವ", "|ಆಗು+v+cp|ಇರು+v+rel.npst"),
    ("ಆದುದು", "|ಆಗು+v+vn.past"),
    ("ಆದದ್ದು", "|ಆಗು+v+vn.past"),
    ("ಆಗುತ್ತಿತ್ತು", "|ಆಗು+v+simul|ಇರು+v+past.3sn"),
    ("ಇದೆ", "|ಇರು+v+pres.3sn"),
    ("ಇತ್ತು", "|ಇರು+v+past.3sn"),
    ("ಇರುವ", "|ಇರು+v+rel.npst"),
    ("ಎಂದರೆ", "|ಎನ್ನು+v+cond"),
    ("ಎಂದು", "|ಎನ್ನು+v+cp"),
    ("ಎಂದೂ", "|ಎನ್ನು+v+cp+also"),
    ("ಎಂಬ", "|ಎನ್ನು+v+rel.npst"),
    ("ಎಂಬುದು", "|ಎನ್ನು+v+vn"),
    ("ಎಂಬುದನ್ನು", "|ಎನ್ನು+v+vn+acc"),
];

/// What a fused auxiliary's ಉವುದು and ಉದು take: ಮಾಡಿಕೊಳ್ಳುವುದಾಗಿ, ಮಾಡಿರುವುದಲ್ಲದೆ, ಮುಖ್ಯವಾದುದಲ್ಲ.
const FUSED_VN_PREDICATES: &[(&str, &str)] = &[
    ("ಆಗಿ", "|ಆಗು+v+cp"),
    ("ಆಗಿಯೂ", "|ಆಗು+v+cp+also"),
    ("ಆದರೆ", "|ಆಗು+v+cond"),
    ("ಆಗಿದೆ", "|ಆಗು+v+cp|ಇರು+v+pres.3sn"),
    ("ಅಲ್ಲ", "|ಅಲ್ಲ+v+neg"),
    ("ಅಲ್ಲದೆ", "|ಅಲ್ಲ+v+neg.cp"),
    ("ಅಲ್ಲದೇ", "|ಅಲ್ಲ+v+neg.cp"),
    ("ಉಂಟು", "|ಉಂಟು+v"),
    ("ಎಂದರೆ", "|ಎನ್ನು+v+cond"),
    ("ಎಂದು", "|ಎನ್ನು+v+cp"),
    ("ಎಂದೂ", "|ಎನ್ನು+v+cp+also"),
];

/// What "those that did" take in a fused auxiliary: ಪ್ರಮುಖವಾದವುಗಳೆಂದರೆ, ಮುಖ್ಯವಾದವುಗಳಾಗಿವೆ.
const FUSED_THOSE_PREDICATES: &[(&str, &str)] = &[
    ("ಆಗಿವೆ", "|ಆಗು+v+cp|ಇರು+v+pres.3pn"),
    ("ಆಗಿದ್ದು", "|ಆಗು+v+cp|ಇರು+v+cp"),
    ("ಆಗಿದ್ದವು", "|ಆಗು+v+cp|ಇರು+v+past.3pn"),
    ("ಅಲ್ಲ", "|ಅಲ್ಲ+v+neg"),
    ("ಎಂದರೆ", "|ಎನ್ನು+v+cond"),
    ("ಎಂದು", "|ಎನ್ನು+v+cp"),
];

/// The forms of ಆಗು in the passive of ಕೊಳ್ಳು and ಕೊಡು, as in ಮಾಡಿಕೊಳ್ಳಲಾಯಿತು and ಬಿಟ್ಟುಕೊಡಲಾಗಿದೆ.
/// Each occurs at least 8 times in Kannada Wikipedia and Wikisource.
const FUSED_PASSIVE_TAGS: &[&str] = &[
    "+past.3sn",
    "+past.neg",
    "+npst.3sn",
    "+npst.neg",
    "+rel.past",
    "+rel.npst",
    "+rel.neg",
    "+neg.cp",
    "+neg.3sn",
    "+vn",
    "+cp",
    "+cp|ಇರು+v+cp",
    "+cp|ಇರು+v+neg",
    "+cp|ಇರು+v+npst.3sn",
    "+cp|ಇರು+v+past.3sn",
    "+cp|ಇರು+v+pres.3sn",
    "+cp|ಇರು+v+rel.npst",
    "+cp|ಇರು+v+rel.past",
    "+simul|ಇರು+v+past.3sn",
    "+cp|ಇರು+v+pres.3sn|ಎನ್ನು+v+cp",
    "+simul|ಇರು+v+pres.3sn",
    "+simul|ಇರು+v+rel.past",
];

/// A verb whose past stem or participle does not follow the regular pattern.
pub struct IrregularVerb {
    pub root: &'static str,
    pub past: &'static [&'static str],
    pub participle: &'static [&'static str],
    pub past_3sn: &'static [&'static str],
    /// Other forms with their tags, such as ಇದೆ "is" for ಇರು.
    pub extra: &'static [(&'static str, &'static str)],
    /// Irregular participle nouns that take case endings, such as ಎಂಬುದು of ಎನ್ನು.
    pub nouns: &'static [(&'static str, &'static str, Declension)],
}

const fn irregular(
    root: &'static str,
    past: &'static [&'static str],
    participle: &'static [&'static str],
    past_3sn: &'static [&'static str],
) -> IrregularVerb {
    IrregularVerb {
        root,
        past,
        participle,
        past_3sn,
        extra: &[],
        nouns: &[],
    }
}

/// Common verbs with irregular past stems. Every other root follows [`regular_stems`].
pub const IRREGULAR_VERBS: &[IrregularVerb] = &[
    IrregularVerb {
        extra: &[("ಬನ್ನಿ", "+imp.2p")],
        ..irregular("ಬರು", &["ಬಂದ"], &["ಬಂದು"], &["ಬಂತು", "ಬಂದಿತು"])
    },
    IrregularVerb {
        extra: &[("ತನ್ನಿ", "+imp.2p")],
        ..irregular("ತರು", &["ತಂದ"], &["ತಂದು"], &["ತಂತು", "ತಂದಿತು"])
    },
    irregular("ಹೋಗು", &["ಹೋದ"], &["ಹೋಗಿ"], &["ಹೋಯಿತು"]),
    IrregularVerb {
        root: "ಆಗು",
        past: &["ಆದ"],
        participle: &["ಆಗಿ"],
        past_3sn: &["ಆಯಿತು"],
        extra: &[("ಆಗದು", "+neg.3sn"), ("ಆದ್ದರಿಂದ", "+vn.past+ins")],
        nouns: &[],
    },
    IrregularVerb {
        root: "ಇರು",
        past: &["ಇದ್ದ"],
        participle: &["ಇದ್ದು"],
        past_3sn: &["ಇತ್ತು"],
        extra: &[
            ("ಇದ್ದಾನೆ", "+pres.3sm"),
            ("ಇದ್ದಾಳೆ", "+pres.3sf"),
            ("ಇದೆ", "+pres.3sn"),
            ("ಇದ್ದಾರೆ", "+pres.3p"),
            ("ಇವೆ", "+pres.3pn"),
            ("ಇದ್ದೇನೆ", "+pres.1s"),
            ("ಇದ್ದೇವೆ", "+pres.1p"),
            ("ಇದ್ದೀಯೆ", "+pres.2s"),
            ("ಇದ್ದೀರಿ", "+pres.2p"),
            ("ಇಲ್ಲ", "+neg"),
            ("ಇಲ್ಲದ", "+rel.neg"),
            ("ಇಲ್ಲದಂತೆ", "+rel.neg+sim"),
            ("ಇಲ್ಲದೆ", "+neg.cp"),
            ("ಇಲ್ಲದೇ", "+neg.cp"),
            ("ಇಲ್ಲದೆಯೂ", "+neg.cp+also"),
            ("ಇಲ್ಲದೆಯೇ", "+neg.cp+emph"),
            ("ಇಲ್ಲದಿದ್ದರೆ", "+neg.cp|ಇರು+v+cond"),
            ("ಇಲ್ಲದಿದ್ದರೂ", "+neg.cp|ಇರು+v+conc"),
            ("ಇಲ್ಲದಿದ್ದಲ್ಲಿ", "+neg.cp|ಇರು+v+cond.loc"),
            ("ಇಲ್ಲದಿದ್ದಾಗ", "+neg.cp|ಇರು+v+when"),
            ("ಇಲ್ಲದಿದ್ದ", "+neg.cp|ಇರು+v+rel.past"),
            ("ಇಲ್ಲದಿರುವ", "+neg.cp|ಇರು+v+rel.npst"),
            ("ಇಲ್ಲದಿರಬಹುದು", "+neg.cp|ಇರು+v+perm"),
            ("ಇಲ್ಲದಿರುವುದು", "+neg.cp|ಇರು+v+vn"),
            ("ಇಲ್ಲದಿರುವುದರಿಂದ", "+neg.cp|ಇರು+v+vn+ins"),
            // The cases of ಇದ್ದು: ಮಾಡಿದ್ದು is "what they did", ಮಾಡಿದ್ದರಿಂದ "because they did".
            ("ಇದ್ದನ್ನು", "+vn.past+acc"),
            ("ಇದ್ದಕ್ಕೆ", "+vn.past+dat"),
            ("ಇದ್ದಕ್ಕಾಗಿ", "+vn.past+purp"),
            ("ಇದ್ದರಿಂದ", "+vn.past+ins"),
            ("ಇದ್ದರಿಂದಾಗಿ", "+vn.past+ins|ಆಗು+v+cp"),
            ("ಇದ್ದರ", "+vn.past+gen"),
            ("ಇದ್ದೇನು", "+vn.past|ಏನು+pron"),
        ],
        nouns: &[],
    },
    irregular("ಕೊಡು", &["ಕೊಟ್ಟ"], &["ಕೊಟ್ಟು"], &["ಕೊಟ್ಟಿತು"]),
    irregular("ಇಡು", &["ಇಟ್ಟ"], &["ಇಟ್ಟು"], &["ಇಟ್ಟಿತು"]),
    irregular("ಬಿಡು", &["ಬಿಟ್ಟ"], &["ಬಿಟ್ಟು"], &["ಬಿಟ್ಟಿತು"]),
    irregular("ಪಡು", &["ಪಟ್ಟ"], &["ಪಟ್ಟು"], &["ಪಟ್ಟಿತು"]),
    irregular("ಸುಡು", &["ಸುಟ್ಟ"], &["ಸುಟ್ಟು"], &["ಸುಟ್ಟಿತು"]),
    irregular("ನೆಡು", &["ನೆಟ್ಟ"], &["ನೆಟ್ಟು"], &["ನೆಟ್ಟಿತು"]),
    irregular("ತೊಡು", &["ತೊಟ್ಟ"], &["ತೊಟ್ಟು"], &["ತೊಟ್ಟಿತು"]),
    irregular("ಕೆಡು", &["ಕೆಟ್ಟ"], &["ಕೆಟ್ಟು"], &["ಕೆಟ್ಟಿತು"]),
    irregular("ಸಾಯು", &["ಸತ್ತ"], &["ಸತ್ತು"], &["ಸತ್ತಿತು"]),
    irregular("ಅಳು", &["ಅತ್ತ"], &["ಅತ್ತು"], &["ಅತ್ತಿತು"]),
    // ಉಳಿದ is a form of ಉಳಿ, "to remain".
    irregular("ಉಳು", &["ಉತ್ತ"], &["ಉತ್ತು"], &["ಉತ್ತಿತು"]),
    irregular("ಬೀಳು", &["ಬಿದ್ದ"], &["ಬಿದ್ದು"], &["ಬಿದ್ದಿತು"]),
    irregular("ಏಳು", &["ಎದ್ದ"], &["ಎದ್ದು"], &["ಎದ್ದಿತು"]),
    irregular("ಕೀಳು", &["ಕಿತ್ತ"], &["ಕಿತ್ತು"], &["ಕಿತ್ತಿತು"]),
    irregular("ತಿನ್ನು", &["ತಿಂದ"], &["ತಿಂದು"], &["ತಿಂದಿತು"]),
    irregular("ಉಣ್ಣು", &["ಉಂಡ"], &["ಉಂಡು"], &["ಉಂಡಿತು"]),
    irregular("ಕಾಣು", &["ಕಂಡ"], &["ಕಂಡು"], &["ಕಂಡಿತು"]),
    IrregularVerb {
        root: "ಎನ್ನು",
        past: &["ಎಂದ"],
        participle: &["ಎಂದು"],
        past_3sn: &["ಎಂದಿತು"],
        extra: &[("ಎಂಬ", "+rel.npst")],
        nouns: &[
            ("ಎಂಬುದು", "+vn", Declension::This),
            ("ಎಂಬವನು", "+ag.3sm", Declension::Plural),
            ("ಎಂಬವಳು", "+ag.3sf", Declension::Plural),
            ("ಎಂಬವರು", "+ag.3p", Declension::Plural),
        ],
    },
    irregular("ಅನ್ನು", &["ಅಂದ"], &["ಅಂದು"], &["ಅಂದಿತು"]),
    irregular("ಕೊಳ್ಳು", &["ಕೊಂಡ"], &["ಕೊಂಡು"], &["ಕೊಂಡಿತು"]),
    // The older past ನಿಂದ is left out: the ending of ಅವನಿಂದ, written apart, looks the same.
    irregular("ನಿಲ್ಲು", &["ನಿಂತ"], &["ನಿಂತು", "ನಿಂದು"], &["ನಿಂತಿತು"]),
    irregular("ಗೆಲ್ಲು", &["ಗೆದ್ದ"], &["ಗೆದ್ದು"], &["ಗೆದ್ದಿತು"]),
    irregular("ಕೊಲ್ಲು", &["ಕೊಂದ"], &["ಕೊಂದು"], &["ಕೊಂದಿತು"]),
    irregular("ಕೂರು", &["ಕೂತ"], &["ಕೂತು"], &["ಕೂತಿತು"]),
    irregular("ನೋಯು", &["ನೊಂದ"], &["ನೊಂದು"], &["ನೊಂದಿತು"]),
    irregular("ಬೇಯು", &["ಬೆಂದ"], &["ಬೆಂದು"], &["ಬೆಂದಿತು"]),
    irregular("ಸಿಗು", &["ಸಿಕ್ಕ", "ಸಿಕ್ಕಿದ"], &["ಸಿಕ್ಕಿ", "ಸಿಕ್ಕು"], &["ಸಿಕ್ಕಿತು"]),
    irregular("ಕಲಿ", &["ಕಲಿತ"], &["ಕಲಿತು"], &["ಕಲಿಯಿತು"]),
    irregular("ಅರಿ", &["ಅರಿತ"], &["ಅರಿತು"], &["ಅರಿಯಿತು"]),
    irregular("ಮರೆ", &["ಮರೆತ"], &["ಮರೆತು"], &["ಮರೆಯಿತು"]),
    irregular("ನಗು", &["ನಕ್ಕ"], &["ನಕ್ಕು"], &["ನಕ್ಕಿತು"]),
    irregular("ಸೋಲು", &["ಸೋತ"], &["ಸೋತು"], &["ಸೋತಿತು"]),
    irregular("ಹೊರು", &["ಹೊತ್ತ"], &["ಹೊತ್ತು"], &["ಹೊತ್ತಿತು"]),
    irregular("ಕೊಯ್ಯು", &["ಕೊಯ್ದ"], &["ಕೊಯ್ದು"], &["ಕೊಯ್ದಿತು"]),
    irregular("ಒಯ್ಯು", &["ಒಯ್ದ"], &["ಒಯ್ದು"], &["ಒಯ್ದಿತು"]),
    irregular("ಹೊಯ್ಯು", &["ಹೊಯ್ದ"], &["ಹೊಯ್ದು"], &["ಹೊಯ್ದಿತು"]),
    irregular("ತೊಯ್ಯು", &["ತೊಯ್ದ"], &["ತೊಯ್ದು"], &["ತೊಯ್ದಿತು"]),
    irregular("ಕಾಯು", &["ಕಾದ"], &["ಕಾದು"], &["ಕಾಯಿತು"]),
    irregular("ಹಾಯು", &["ಹಾಯ್ದ", "ಹಾದ"], &["ಹಾಯ್ದು", "ಹಾದು"], &["ಹಾಯಿತು"]),
    irregular("ಮೇಯು", &["ಮೇಯ್ದ", "ಮೇದ"], &["ಮೇಯ್ದು", "ಮೇದು"], &["ಮೇಯಿತು"]),
    irregular("ಹೊರಡು", &["ಹೊರಟ"], &["ಹೊರಟು"], &["ಹೊರಟಿತು"]),
    irregular("ಹೆರು", &["ಹೆತ್ತ"], &["ಹೆತ್ತು"], &["ಹೆತ್ತಿತು"]),
    irregular("ಕದಿ", &["ಕದ್ದ"], &["ಕದ್ದು"], &["ಕದಿಯಿತು"]),
    irregular("ಸಲ್ಲು", &["ಸಂದ"], &["ಸಂದು"], &["ಸಂದಿತು"]),
    irregular("ಮೀಯು", &["ಮಿಂದ"], &["ಮಿಂದು"], &["ಮಿಂದಿತು"]),
];

/// The irregular verb with this root, if there is one.
pub fn irregular_verb(root: &str) -> Option<&'static IrregularVerb> {
    IRREGULAR_VERBS.iter().find(|v| v.root == root)
}

/// Endings of compound verbs that conjugate like an irregular verb, and that verb. A compound
/// may voice its first consonant: ಒಳಗೊಳ್ಳು is ಒಳ + ಕೊಳ್ಳು, ಹದಗೆಡು is ಹದ + ಕೆಡು.
const COMPOUND_HEADS: &[(&str, &str)] = &[
    ("ಕೊಳ್ಳು", "ಕೊಳ್ಳು"),
    ("ಗೊಳ್ಳು", "ಕೊಳ್ಳು"),
    ("ಕೊಡು", "ಕೊಡು"),
    ("ಗೊಡು", "ಕೊಡು"),
    ("ಬಿಡು", "ಬಿಡು"),
    ("ಹೋಗು", "ಹೋಗು"),
    ("ಬರು", "ಬರು"),
    ("ತರು", "ತರು"),
    ("ಪಡು", "ಪಡು"),
    ("ನಿಲ್ಲು", "ನಿಲ್ಲು"),
    ("ಬೀಳು", "ಬೀಳು"),
    ("ಕಾಣು", "ಕಾಣು"),
    ("ಗಾಣು", "ಕಾಣು"),
    ("ಕೆಡು", "ಕೆಡು"),
    ("ಗೆಡು", "ಕೆಡು"),
    ("ತೊಡು", "ತೊಡು"),
    ("ತಿನ್ನು", "ತಿನ್ನು"),
    ("ಸೋಲು", "ಸೋಲು"),
    ("ಹೊರು", "ಹೊರು"),
    ("ಕಾಯು", "ಕಾಯು"),
    ("ಹಾಯು", "ಹಾಯು"),
    ("ಹೊರಡು", "ಹೊರಡು"),
    ("ಗಾಯು", "ಕಾಯು"),
    ("ಮರೆ", "ಮರೆ"),
    ("ಕಲಿ", "ಕಲಿ"),
];

/// Compounds of the irregular verbs that begin with a vowel, which joins the word before it:
/// ಹೆಸರಿಡು is ಹೆಸರು + ಇಡು, ಮೇಲೇಳು is ಮೇಲೆ + ಏಳು.
const COMPOUND_VOWEL_HEADS: &[(&str, &str)] = &[
    ("ಿಡು", "ಇಡು"),
    ("ೇಳು", "ಏಳು"),
    ("ೆನ್ನು", "ಎನ್ನು"),
    ("ೊಯ್ಯು", "ಒಯ್ಯು"),
];

/// "Say" and "hear", and their older and voiced spellings, are regular and also end in ೇಳು.
const NOT_COMPOUNDS_OF_RISE: &[&str] = &["ಹೇಳು", "ಕೇಳು", "ಗೇಳು", "ವೇಳು", "ಪೇಳು"];

/// The stems of an irregular verb, or of a compound ending in one, spelled out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stems {
    pub root: String,
    pub past: Vec<String>,
    pub participle: Vec<String>,
    pub past_3sn: Vec<String>,
    pub extra: Vec<(String, &'static str)>,
    pub nouns: Vec<(String, &'static str, Declension)>,
}

/// The irregular stems of `root`: its own, or those of the irregular verb it ends in.
pub fn irregular_stems(root: &str) -> Option<Stems> {
    if let Some(verb) = irregular_verb(root) {
        return Some(spell(verb, "", None));
    }
    let compound = COMPOUND_HEADS.iter().find_map(|&(ending, head)| {
        let prefix = root.strip_suffix(ending).filter(|p| !p.is_empty())?;
        Some(spell(irregular_verb(head)?, prefix, ending.chars().next()))
    });
    compound.or_else(|| {
        if NOT_COMPOUNDS_OF_RISE.iter().any(|v| root.ends_with(v)) {
            return None;
        }
        COMPOUND_VOWEL_HEADS.iter().find_map(|&(ending, head)| {
            let prefix = root
                .strip_suffix(ending)
                .filter(|p| akshara_count(p) >= 2)?;
            Some(spell(irregular_verb(head)?, prefix, None))
        })
    })
}

/// The stems of `verb` after `prefix`: an initial vowel becomes a sign, and an initial
/// consonant becomes `initial`, the one the compound is spelled with.
fn spell(verb: &IrregularVerb, prefix: &str, initial: Option<char>) -> Stems {
    let stem = |s: &str| {
        let Some(first) = s.chars().next().filter(|_| !prefix.is_empty()) else {
            return s.to_string();
        };
        let joined = vowel_sign(first).or(initial).unwrap_or(first);
        format!("{prefix}{joined}{}", &s[first.len_utf8()..])
    };
    let all = |list: &[&str]| list.iter().map(|s| stem(s)).collect();
    Stems {
        root: stem(verb.root),
        past: all(verb.past),
        participle: all(verb.participle),
        past_3sn: all(verb.past_3sn),
        extra: verb.extra.iter().map(|(s, t)| (stem(s), *t)).collect(),
        nouns: verb
            .nouns
            .iter()
            .map(|(s, t, d)| (stem(s), *t, *d))
            .collect(),
    }
}

/// Which auxiliaries a verb's forms take. Auxiliaries are built at a lower depth, so fusion stops.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Depth {
    /// As [`Depth::Base`], and no quotative either: the forms of ಎನ್ನು itself.
    Quoted,
    /// No auxiliaries. The forms of ಇರು and ಬಿಡು when they are fused to another word.
    Base,
    /// Only ಇರು. The fused forms of ಆಗು, ಕೊಳ್ಳು, ಕೊಡು and ಪಡು, such as ಆಗಿದೆ and ಆಗುತ್ತಿದೆ.
    Copula,
    /// Every auxiliary: perfect, progressive, reflexive, completive, passive. The forms of ordinary verbs.
    Full,
}

/// The junction of a verb root before a vowel: "ು" is dropped, "ಿ" and "ೆ" take a glide.
pub fn root_junction(root: &str) -> Junction {
    if root.ends_with('ು') {
        Junction::Elide
    } else {
        Junction::Glide
    }
}

/// The past stem and participle of a regular root: ಮಾಡು gives ಮಾಡಿದ and ಮಾಡಿ, ಬರೆ gives ಬರೆದ and ಬರೆದು.
pub fn regular_stems(root: &str) -> (String, String) {
    if root.ends_with('ು') {
        let first = |suffix| join(root, suffix, Junction::Elide).remove(0);
        (first("ಇದ"), first("ಇ"))
    } else {
        (format!("{root}ದ"), format!("{root}ದು"))
    }
}

fn participle_junction(participle: &str) -> Junction {
    if participle.ends_with('ಿ') {
        Junction::GlideMergeI
    } else {
        Junction::Elide
    }
}

/// `forms`, and after each finite one the endings [`CLAUSE_ENDS`] gives it.
fn with_clause_ends(forms: Vec<Form>, depth: Depth) -> Vec<Form> {
    let mut ends = Vec::new();
    for form in &forms {
        let tag = form.tags.rsplit('+').next().unwrap_or_default();
        let Some(end) = CLAUSE_ENDS.iter().find(|e| e.tags.contains(&tag)) else {
            continue;
        };
        let hosts = |joins| {
            let junctions: &[Junction] = match joins {
                Joins::No => &[],
                Joins::Elided => &[Junction::Elide],
                Joins::Glided => &[Junction::Glide],
                Joins::Either => &[Junction::Elide, Junction::Glide],
            };
            junctions.iter().map(|&next| Form {
                next,
                ..form.clone()
            })
        };
        for (joins, suffix, tags) in [
            (end.question, "ಆ", "+q"),
            (end.emphasis, "ಏ", "+emph"),
            (end.doubt, "ಓ", "+doubt"),
            (end.hearsay, "ಅಂತೆ", "+hearsay"),
        ] {
            ends.extend(hosts(joins).flat_map(|h| h.then(suffix, tags)));
        }
        if depth != Depth::Quoted {
            ends.extend(hosts(end.quote).flat_map(|h| h.compose("ಎನ್ನು", quoting())));
            ends.extend(hosts(end.joined_word).flat_map(|h| extend(&[h], JOINED_WORDS)));
        }
    }
    let mut forms = forms;
    forms.extend(ends);
    forms
}

/// Participle nouns built on `host`, with their cases and, at full depth, the fused predicates.
fn nouns(host: &Form, nouns: &[(&str, &str, Declension)], depth: Depth) -> Vec<Form> {
    let mut forms = Vec::new();
    for (suffix, tags, declension) in nouns {
        for noun in host.then(suffix, tags) {
            let noun = Form {
                next: declension.junction(),
                ..noun
            };
            if depth == Depth::Full {
                forms.extend(predicates(&noun));
                if *declension == Declension::This {
                    forms.extend(noun.then("ಏನು", "|ಏನು+pron"));
                    forms.extend(noun.then("ಅಲ್ಲದೇ", "|ಅಲ್ಲ+v+neg.cp"));
                }
            } else if depth != Depth::Quoted {
                let predicates = match *tags {
                    "+vn" | "+vn.past" => FUSED_VN_PREDICATES,
                    "+ag.past.3pn+pl" => FUSED_THOSE_PREDICATES,
                    _ => &[],
                };
                forms.extend(extend(std::slice::from_ref(&noun), predicates));
            }
            if depth == Depth::Full
                && let Some(suffix) = declension.plural_suffix()
            {
                let plurals = noun.then(suffix, "+pl");
                forms.extend(plurals.iter().flat_map(|p| cases(p, Declension::Plural)));
            }
            forms.extend(cases(&noun, *declension));
        }
    }
    forms
}

/// The forms of [`THOSE`] after a participle and after "such as". Without them, a past participle
/// and ಅವು are "they did" (ಮಾಡಿದವು), a reading [`PAST_ENDINGS`] already gives.
fn those(participle: &[Form], such: &[Form]) -> Vec<Form> {
    let mut forms = extend(participle, THOSE);
    forms.retain(|f| !f.tags.ends_with("+ag.past.3pn"));
    forms.extend(extend(such, THOSE));
    forms
}

fn root_forms(root: &str, depth: Depth) -> Vec<Form> {
    let host = Form::stem(root, root_junction(root));
    let mut forms = vec![host.clone().tagged("+imp.2s")];
    let endings = extend(std::slice::from_ref(&host), ROOT_ENDINGS);
    if matches!(depth, Depth::Copula | Depth::Full) {
        forms.extend(after_similes(&endings));
    }
    forms.extend(with_clause_ends(endings, depth));
    // The short plural imperative is standard only for roots in "ು": ಮಾಡಿ, but ಬರೆಯಿರಿ.
    if root.ends_with('ು') {
        forms.extend(host.then("ಇ", "+imp.2p"));
    }
    for negative in host.then_with("ಅದೆ", "+neg.cp", Junction::Both) {
        if depth == Depth::Full {
            let elided = Form {
                next: Junction::Elide,
                ..negative.clone()
            };
            forms.extend(elided.compose("ಇರು", fused_existential()));
        }
        if depth == Depth::Full {
            let glided = Form {
                next: Junction::Glide,
                ..negative.clone()
            };
            forms.extend(extend(&[glided], CLITICS));
        }
        forms.push(negative);
    }
    forms.extend(nouns(&host, ROOT_NOUNS, depth));
    if depth != Depth::Quoted {
        let such = [("ಉವಂಥ್", "+like+ag.3pn"), ("ಉವಂತಹ್", "+like+ag.3pn")];
        forms.extend(those(
            &host.then("ಉವ್", "+ag.3pn"),
            &extend(std::slice::from_ref(&host), &such),
        ));
    }
    for modal in extend(std::slice::from_ref(&host), MODALS) {
        if depth == Depth::Full {
            forms.extend(predicates(&modal));
        } else if depth != Depth::Quoted && modal.tags != "+abil" {
            forms.extend(extend(std::slice::from_ref(&modal), FUSED_MODAL_PREDICATES));
        }
        forms.extend(extend(std::slice::from_ref(&modal), CLITICS));
        forms.extend(with_clause_ends(vec![modal], depth));
    }
    if matches!(depth, Depth::Copula | Depth::Full) {
        for infinitive in host.then("ಅಲು", "+inf") {
            forms.extend(infinitive.compose("ಇರು", prospective()));
        }
        let progressive_forms = match depth {
            Depth::Full => existential(),
            _ => fused_existential(),
        };
        for progressive in host.then("ಉತ್ತ್", "+simul") {
            forms.extend(progressive.compose("ಇರು", progressive_forms));
        }
    }
    if depth == Depth::Full {
        for infinitive in host.then("ಅಲು", "+inf") {
            forms.extend(infinitive.compose("ಎನ್ನು", quoted_purpose()));
        }
        for infinitive in host.then("ಅಲು", "+pass") {
            forms.extend(infinitive.compose("ಆಗು", copula()));
        }
        for stem in host.then("ಅಲ್", "+pass") {
            forms.extend(stem.compose("ಪಡು", auxiliary_forms("ಪಡು")));
        }
    }
    forms
}

fn past_forms(past: &str, depth: Depth) -> Vec<Form> {
    let host = Form::stem(past, Junction::Elide);
    let endings = extend(std::slice::from_ref(&host), PAST_ENDINGS);
    let mut forms = Vec::new();
    if matches!(depth, Depth::Copula | Depth::Full) {
        forms.extend(after_similes(&endings));
    }
    forms.extend(with_clause_ends(endings, depth));
    // The bare stem also ends a sentence as "he did" (ಅವನು ಮಾಡಿದ), but not in a fused auxiliary.
    if depth == Depth::Full {
        forms.push(host.clone().tagged("+past.3sm"));
    }
    forms.extend(nouns(&host, PAST_NOUNS, depth));
    if depth != Depth::Quoted {
        let participle = host.clone().tagged("+ag.past.3pn");
        let such = [("ಅಂಥ್", "+like+ag.past.3pn"), ("ಅಂತಹ್", "+like+ag.past.3pn")];
        forms.extend(extend(std::slice::from_ref(&participle), THOSE_OLDER));
        forms.extend(those(&[participle], &extend(&[host], &such)));
    }
    forms
}

fn participle_forms(participle: &str, depth: Depth) -> Vec<Form> {
    let host = Form::stem(participle, participle_junction(participle)).tagged("+cp");
    let mut forms = vec![host.clone()];
    forms.extend(extend(std::slice::from_ref(&host), CLITICS));
    if matches!(depth, Depth::Copula | Depth::Full) {
        forms.extend(host.compose("ಇರು", existential()));
    }
    if depth == Depth::Full {
        forms.extend(host.compose("ಕೊಳ್ಳು", auxiliary_forms("ಕೊಳ್ಳು")));
        forms.extend(host.compose("ಬಿಡು", auxiliary_forms("ಬಿಡು")));
        forms.extend(host.compose("ಕೊಡು", auxiliary_forms("ಕೊಡು")));
    }
    forms
}

fn past_3sn_form(text: &str) -> Form {
    Form {
        text: text.to_string(),
        tags: "+past.3sn".to_string(),
        next: Junction::Elide,
    }
}

fn listed_forms(verb: &Stems) -> Vec<Form> {
    let listed = verb.extra.iter().map(|(text, tags)| Form {
        text: text.to_string(),
        tags: tags.to_string(),
        next: crate::sandhi::junction_after(text),
    });
    let finite = verb.past_3sn.iter().map(|t| past_3sn_form(t));
    finite.chain(listed).collect()
}

/// Every form of an irregular verb, built from its spelled-out stems.
fn irregular_forms(verb: &Stems, depth: Depth) -> Vec<Form> {
    let mut forms = root_forms(&verb.root, depth);
    forms.extend(verb.past.iter().flat_map(|p| past_forms(p, depth)));
    forms.extend(
        verb.participle
            .iter()
            .flat_map(|p| participle_forms(p, depth)),
    );
    forms.extend(if depth == Depth::Full {
        irregular_listed_forms(verb)
    } else {
        with_clause_ends(listed_forms(verb), depth)
    });
    for (text, tags, declension) in &verb.nouns {
        forms.extend(cases(
            &Form::stem(text, Junction::Elide).tagged(tags),
            *declension,
        ));
    }
    forms
}

/// Every form of a regular verb root.
pub fn regular_forms(root: &str) -> Vec<Form> {
    let (past, participle) = regular_stems(root);
    let mut forms = root_forms(root, Depth::Full);
    forms.extend(past_forms(&past, Depth::Full));
    forms.extend(participle_forms(&participle, Depth::Full));
    forms.extend(with_clause_ends(
        Form::stem(root, root_junction(root)).then("ಇತು", "+past.3sn"),
        Depth::Full,
    ));
    forms
}

/// Every form of an irregular verb, with all auxiliaries.
pub fn irregular_verb_forms(verb: &Stems) -> Vec<Form> {
    irregular_forms(verb, Depth::Full)
}

/// The forms of an irregular verb that no stem gives, such as ಬಂತು, and their endings: ಬಂತೇ.
/// A compound gets the forms alone, since there are over 1,000 compounds and ಹೆಸರಿಟ್ಟಿತೇ is rare.
pub fn irregular_listed_forms(verb: &Stems) -> Vec<Form> {
    if irregular_verb(&verb.root).is_some() {
        with_clause_ends(listed_forms(verb), Depth::Full)
    } else {
        listed_forms(verb)
    }
}

/// The forms of an irregular root that are built on the root itself.
pub fn irregular_root_forms(root: &str) -> Vec<Form> {
    root_forms(root, Depth::Full)
}

/// The forms built on a past stem such as ಬಂದ.
pub fn past_stem_forms(past: &str) -> Vec<Form> {
    past_forms(past, Depth::Full)
}

/// The forms built on a conjunctive participle such as ಬಂದು.
pub fn participle_stem_forms(participle: &str) -> Vec<Form> {
    participle_forms(participle, Depth::Full)
}

/// The auxiliaries fused to a participle or an infinitive, with the depth each is built to and
/// whether its command forms are left out. ಕೊಳ್ಳು and ಕೊಡು take the perfect themselves
/// (ಹೇಳಿಕೊಂಡಿದ್ದಾನೆ, ಬಿಟ್ಟುಕೊಟ್ಟಿದೆ); the passive ಪಡು has no imperative or hortative (no ಮಾಡಲ್ಪಡು).
const AUXILIARIES: &[(&str, Depth, bool)] = &[
    ("ಕೊಳ್ಳು", Depth::Copula, false),
    ("ಬಿಡು", Depth::Base, false),
    ("ಕೊಡು", Depth::Copula, false),
    ("ಪಡು", Depth::Copula, true),
];

/// Tags of the commands a passive auxiliary does not take: imperatives, hortatives and
/// ಬೇಡ (`+proh.2s`). "Must not" (`+proh`, ಮಾಡಲ್ಪಡಬಾರದು) is not a command.
fn is_command(tags: &str) -> bool {
    ["+imp", "+hort", "+proh."]
        .iter()
        .any(|t| tags.starts_with(t))
}

/// An auxiliary in the passive forms of [`FUSED_PASSIVE_TAGS`], and with ಎಂದು: ಮಾಡಿಕೊಳ್ಳಲೆಂದು.
fn on_infinitive(root: &str) -> Vec<Form> {
    let becoming = selected(copula(), |tags| FUSED_PASSIVE_TAGS.contains(&tags));
    let host = Form::stem(root, root_junction(root));
    let mut forms = Vec::new();
    for infinitive in host.then("ಅಲು", "+pass") {
        forms.extend(infinitive.compose("ಆಗು", &becoming));
    }
    for infinitive in host.then("ಅಲು", "+inf") {
        forms.extend(infinitive.compose("ಎನ್ನು", quoted_purpose()));
    }
    forms
}

fn auxiliary_forms(root: &str) -> &'static [Form] {
    static ALL: OnceLock<Vec<(&'static str, Vec<Form>)>> = OnceLock::new();
    let all = ALL.get_or_init(|| {
        AUXILIARIES
            .iter()
            .map(|&(aux, depth, no_commands)| {
                let mut forms = irregular_forms(
                    &irregular_stems(aux).expect("auxiliary is irregular"),
                    depth,
                );
                if no_commands {
                    forms.retain(|f| !is_command(&f.tags));
                } else if depth == Depth::Copula {
                    forms.extend(on_infinitive(aux));
                }
                (aux, forms)
            })
            .collect()
    });
    all.iter()
        .find(|(aux, _)| *aux == root)
        .map(|(_, forms)| forms.as_slice())
        .expect("an auxiliary")
}

/// The forms of ಆಗು that fuse to a noun or an infinitive: ಆಗಿ, ಆದ, ಆಗಿದೆ.
pub fn copula() -> &'static [Form] {
    static FORMS: OnceLock<Vec<Form>> = OnceLock::new();
    FORMS.get_or_init(|| irregular_forms(&irregular_stems("ಆಗು").expect("ಆಗು"), Depth::Copula))
}

/// The forms of ಇರು that fuse to a participle or a locative: ಇದೆ, ಇದ್ದ, ಇರುವ.
pub fn existential() -> &'static [Form] {
    static FORMS: OnceLock<Vec<Form>> = OnceLock::new();
    FORMS.get_or_init(|| irregular_forms(&irregular_stems("ಇರು").expect("ಇರು"), Depth::Base))
}

/// The forms of ಎನ್ನು that fuse to a quoted word: ಎಂದು, ಎಂಬ, ಎಂದರೆ.
pub fn quotative() -> &'static [Form] {
    static FORMS: OnceLock<Vec<Form>> = OnceLock::new();
    FORMS.get_or_init(|| irregular_forms(&irregular_stems("ಎನ್ನು").expect("ಎನ್ನು"), Depth::Quoted))
}

fn selected(all: &[Form], keep: impl Fn(&str) -> bool) -> Vec<Form> {
    all.iter().filter(|f| keep(&f.tags)).cloned().collect()
}

/// The forms of ಎನ್ನು that quote a whole clause: ಮಾಡುತ್ತಾರೆಂದು, ಮಾಡುತ್ತಾರೆಂಬ, ಮಾಡುತ್ತಾರೆಂಬುದನ್ನು.
fn quoting() -> &'static [Form] {
    static FORMS: OnceLock<Vec<Form>> = OnceLock::new();
    FORMS.get_or_init(|| {
        selected(quotative(), |tags| {
            matches!(tags, "+cp" | "+cp+also" | "+rel.npst" | "+vn+acc")
        })
    })
}

/// ಎಂದು and ಎಂದೇ after an infinitive: ನೋಡಲೆಂದು, "in order to see".
fn quoted_purpose() -> &'static [Form] {
    static FORMS: OnceLock<Vec<Form>> = OnceLock::new();
    FORMS.get_or_init(|| selected(quotative(), |tags| matches!(tags, "+cp" | "+cp+emph")))
}

/// The forms of ಇರು that say what is about to happen: ಮಾಡಲಿದ್ದಾರೆ, ಮಾಡಲಿದೆಯೇ, ಮಾಡಲಿರುವ.
fn prospective() -> &'static [Form] {
    static FORMS: OnceLock<Vec<Form>> = OnceLock::new();
    FORMS.get_or_init(|| {
        selected(existential(), |tags| {
            tags.starts_with("+pres.")
                || tags.starts_with("+past.3")
                || matches!(tags, "+rel.npst" | "+rel.past" | "+cp" | "+vn")
        })
    })
}

#[cfg(test)]
pub(crate) const TABLES: &[(&str, usize)] = &[
    ("ROOT_ENDINGS", ROOT_ENDINGS.len()),
    ("MODALS", MODALS.len()),
    ("JOINED_WORDS", JOINED_WORDS.len()),
    ("PAST_ENDINGS", PAST_ENDINGS.len()),
    ("ROOT_NOUNS", ROOT_NOUNS.len()),
    ("PAST_NOUNS", PAST_NOUNS.len()),
    ("THOSE", THOSE.len()),
    ("THOSE_OLDER", THOSE_OLDER.len()),
    ("FUSED_MODAL_PREDICATES", FUSED_MODAL_PREDICATES.len()),
    ("FUSED_VN_PREDICATES", FUSED_VN_PREDICATES.len()),
    ("FUSED_THOSE_PREDICATES", FUSED_THOSE_PREDICATES.len()),
    ("FUSED_PASSIVE_TAGS", FUSED_PASSIVE_TAGS.len()),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn has(forms: &[Form], text: &str, tags: &str) -> bool {
        forms.iter().any(|f| f.text == text && f.tags == tags)
    }

    #[test]
    fn regular_u_root() {
        let forms = regular_forms("ಮಾಡು");
        for (text, tags) in [
            ("ಮಾಡು", "+imp.2s"),
            ("ಮಾಡುತ್ತಾನೆ", "+npst.3sm"),
            ("ಮಾಡುತ್ತದೆ", "+npst.3sn"),
            ("ಮಾಡಲು", "+inf"),
            ("ಮಾಡಬೇಕು", "+deb"),
            ("ಮಾಡದೆ", "+neg.cp"),
            ("ಮಾಡದೆಯೂ", "+neg.cp+also"),
            ("ಮಾಡದೆಯೇ", "+neg.cp+emph"),
            ("ಮಾಡುವ", "+rel.npst"),
            ("ಮಾಡುವುದನ್ನು", "+vn+acc"),
            ("ಮಾಡುವುದರಿಂದ", "+vn+ins"),
            ("ಮಾಡಿದ", "+rel.past"),
            ("ಮಾಡಿದನು", "+past.3sm"),
            ("ಮಾಡಿದರು", "+past.3p"),
            ("ಮಾಡಿತು", "+past.3sn"),
            ("ಮಾಡಿದರೆ", "+cond"),
            ("ಮಾಡಿದರೇನು", "+cond|ಏನು+pron"),
            ("ಮಾಡಿದರಾಯಿತು", "+cond|ಆಗು+v+past.3sn"),
            ("ಮಾಡಿದವರು", "+ag.past.3p"),
            ("ಮಾಡಿ", "+cp"),
            ("ಮಾಡಿಯೂ", "+cp+also"),
            ("ಮಾಡಿದ್ದಾನೆ", "+cp|ಇರು+v+pres.3sm"),
            ("ಮಾಡಿದೆ", "+cp|ಇರು+v+pres.3sn"),
            ("ಮಾಡಿಕೊಂಡು", "+cp|ಕೊಳ್ಳು+v+cp"),
            ("ಮಾಡುತ್ತಿದ್ದಾರೆ", "+simul|ಇರು+v+pres.3p"),
            ("ಮಾಡಲಾಗಿದೆ", "+pass|ಆಗು+v+cp|ಇರು+v+pres.3sn"),
            ("ಮಾಡಲಾಯಿತು", "+pass|ಆಗು+v+past.3sn"),
            ("ಮಾಡಲಾಗುತ್ತಿದೆ", "+pass|ಆಗು+v+simul|ಇರು+v+pres.3sn"),
            ("ಮಾಡಿಕೊಳ್ಳುತ್ತಿರುವ", "+cp|ಕೊಳ್ಳು+v+simul|ಇರು+v+rel.npst"),
            ("ಮಾಡಬೇಕಾಗಿದೆ", "+deb|ಆಗು+v+cp|ಇರು+v+pres.3sn"),
            ("ಮಾಡಬೇಕಿದೆ", "+deb|ಇರು+v+pres.3sn"),
            ("ಮಾಡಬಹುದೆಂದು", "+perm|ಎನ್ನು+v+cp"),
            ("ಮಾಡುವುದಾಗಿ", "+vn|ಆಗು+v+cp"),
            ("ಮಾಡಿದವರಾಗಿದ್ದರು", "+ag.past.3p|ಆಗು+v+cp|ಇರು+v+past.3p"),
        ] {
            assert!(has(&forms, text, tags), "{text} {tags}");
        }
    }

    #[test]
    fn regular_front_root() {
        let forms = regular_forms("ಬರೆ");
        for (text, tags) in [
            ("ಬರೆಯುತ್ತಾರೆ", "+npst.3p"),
            ("ಬರೆಯಲು", "+inf"),
            ("ಬರೆದ", "+rel.past"),
            ("ಬರೆದರು", "+past.3p"),
            ("ಬರೆದು", "+cp"),
            ("ಬರೆದಿದ್ದಾರೆ", "+cp|ಇರು+v+pres.3p"),
            ("ಬರೆಯಿತು", "+past.3sn"),
            ("ಬರೆಯಲಾಗಿದೆ", "+pass|ಆಗು+v+cp|ಇರು+v+pres.3sn"),
        ] {
            assert!(has(&forms, text, tags), "{text} {tags}");
        }
    }

    #[test]
    fn irregular_past_and_participle_stems() {
        let past = past_stem_forms("ಬಂದ");
        assert!(has(&past, "ಬಂದರು", "+past.3p"));
        assert!(has(&past, "ಬಂದಾಗ", "+when"));
        assert!(has(&past, "ಬಂದದ್ದು", "+vn.past"));
        let participle = participle_stem_forms("ಬಂದು");
        assert!(has(&participle, "ಬಂದಿದ್ದಾರೆ", "+cp|ಇರು+v+pres.3p"));
        let root = irregular_root_forms("ಬರು");
        assert!(has(&root, "ಬರುತ್ತಾರೆ", "+npst.3p"));
        assert!(!root.iter().any(|f| f.text == "ಬರಿದ" || f.text == "ಬರಿತು"));
    }

    #[test]
    fn front_irregular_roots_keep_their_root_forms() {
        let forms = irregular_root_forms("ಕಲಿ");
        for (text, tags) in [
            ("ಕಲಿಯುತ್ತಾರೆ", "+npst.3p"),
            ("ಕಲಿಯಲು", "+inf"),
            ("ಕಲಿಯಿರಿ", "+imp.2p"),
        ] {
            assert!(has(&forms, text, tags), "{text} {tags}");
        }
        assert!(!forms.iter().any(|f| f.text == "ಕಲಿಯಿ"));
    }

    #[test]
    fn newly_listed_irregular_verbs() {
        for (root, past) in [
            ("ನಗು", "ನಕ್ಕರು"),
            ("ಸೋಲು", "ಸೋತರು"),
            ("ಕೊಯ್ಯು", "ಕೊಯ್ದರು"),
            ("ಕಾಯು", "ಕಾದರು"),
            ("ಹಾಯು", "ಹಾಯ್ದರು"),
            ("ಹರಿಹಾಯು", "ಹರಿಹಾಯ್ದರು"),
            ("ಹೊರಡು", "ಹೊರಟರು"),
            ("ಹೊರಹೊರಡು", "ಹೊರಹೊರಟರು"),
            ("ಮೇಯು", "ಮೇಯ್ದರು"),
            ("ಹೆರು", "ಹೆತ್ತರು"),
            ("ಉಳು", "ಉತ್ತರು"),
            ("ಕದಿ", "ಕದ್ದರು"),
        ] {
            let stems = irregular_stems(root).unwrap();
            let forms = past_stem_forms(&stems.past[0]);
            assert!(has(&forms, past, "+past.3p"), "{root}");
            assert!(!regular_forms(root).is_empty());
        }
    }

    #[test]
    fn able_takes_no_fused_copula() {
        let forms = regular_forms("ಮಾಡು");
        assert!(has(&forms, "ಮಾಡಬಲ್ಲ", "+abil"));
        assert!(!forms.iter().any(|f| f.text == "ಮಾಡಬಲ್ಲಾಗಿ"));
        assert!(has(&forms, "ಮಾಡಬಲ್ಲದೆಂದು", "+abil|ಎನ್ನು+v+cp"));
    }

    #[test]
    fn forms_found_missing_by_the_gold_set() {
        let forms = regular_forms("ಮಾಡು");
        for (text, tags) in [
            ("ಮಾಡಿದ", "+past.3sm"),
            ("ಮಾಡುವಲ್ಲಿ", "+vn+loc"),
            ("ಮಾಡದಂತೆ", "+rel.neg+sim"),
            ("ಮಾಡದಿರುವುದು", "+neg.cp|ಇರು+v+vn"),
            ("ಮಾಡಿಕೊಂಡಿದ್ದಾನೆ", "+cp|ಕೊಳ್ಳು+v+cp|ಇರು+v+pres.3sm"),
            ("ಮಾಡಿಕೊಡಿ", "+cp|ಕೊಡು+v+imp.2p"),
            ("ಮಾಡಿಕೊಟ್ಟರು", "+cp|ಕೊಡು+v+past.3p"),
            ("ಮಾಡಿಕೊಟ್ಟಿದೆ", "+cp|ಕೊಡು+v+cp|ಇರು+v+pres.3sn"),
            ("ಮಾಡಲ್ಪಟ್ಟಿತು", "+pass|ಪಡು+v+past.3sn"),
            ("ಮಾಡಲ್ಪಟ್ಟಿದೆ", "+pass|ಪಡು+v+cp|ಇರು+v+pres.3sn"),
            ("ಮಾಡದಿದ್ದರೆ", "+neg.cp|ಇರು+v+cond"),
        ] {
            assert!(has(&forms, text, tags), "{text} {tags}");
        }
        assert!(has(&forms, "ಮಾಡಲ್ಪಡಬಾರದು", "+pass|ಪಡು+v+proh"));
        let wrong = ["ಮಾಡಲ್ಪಡು", "ಮಾಡಲ್ಪಡೋಣ", "ಮಾಡಲ್ಪಡಬೇಡ", "ಮಾಡದೆಯಿದ್ದರೆ", "ಮಾಡದೆಯಿರುವುದು"];
        assert!(!forms.iter().any(|f| wrong.contains(&f.text.as_str())));
        assert!(
            !copula()
                .iter()
                .any(|f| f.tags == "+past.3sm" && f.text == "ಆದ"),
            "no bare 3sm in fused forms"
        );
    }

    #[test]
    fn older_written_forms() {
        let forms = regular_forms("ಮಾಡು");
        for (text, tags) in [
            ("ಮಾಡುವನು", "+fut.3sm"),
            ("ಮಾಡುವಳು", "+fut.3sf"),
            ("ಮಾಡುವರು", "+fut.3p"),
            ("ಮಾಡುವುವು", "+fut.3pn"),
            ("ಮಾಡುವೆ", "+fut.1s"),
            ("ಮಾಡುವೆನು", "+fut.1s"),
            ("ಮಾಡುವೆವು", "+fut.1p"),
            ("ಮಾಡುವಿರಿ", "+fut.2p"),
            ("ಮಾಡಿದುವು", "+past.3pn"),
            ("ಮಾಡುವಂಥ", "+like"),
            ("ಮಾಡಿದಂಥ", "+like"),
            ("ಮಾಡುವಂತೆಯೇ", "+sim+emph"),
            ("ಮಾಡಿದಂತೆಯೇ", "+sim+emph"),
            ("ಮಾಡುವಲ್ಲಿನ", "+vn+loc+attr"),
        ] {
            assert!(has(&forms, text, tags), "{text} {tags}");
        }
    }

    #[test]
    fn those_that_do() {
        let forms = regular_forms("ಮಾಡು");
        for (text, tags) in [
            ("ಮಾಡುವವು", "+ag.3pn"),
            ("ಮಾಡುವವನ್ನು", "+ag.3pn+acc"),
            ("ಮಾಡುವಂಥವು", "+like+ag.3pn"),
            ("ಮಾಡುವಂತಹವು", "+like+ag.3pn"),
            ("ಮಾಡಿದಂಥವು", "+like+ag.past.3pn"),
            ("ಮಾಡಿದಂತಹವು", "+like+ag.past.3pn"),
            ("ಮಾಡಿದವಕ್ಕಿಂತ", "+ag.past.3pn+dat+comp"),
            ("ಮಾಡಿದುವನ್ನು", "+ag.past.3pn+acc"),
            ("ಮಾಡಿದವುಗಳು", "+ag.past.3pn+pl"),
            ("ಮಾಡಿದವುಗಳಲ್ಲಿ", "+ag.past.3pn+pl+loc"),
            ("ಮಾಡಿದವುಗಳೆಂದರೆ", "+ag.past.3pn+pl|ಎನ್ನು+v+cond"),
        ] {
            assert!(has(&forms, text, tags), "{text} {tags}");
        }
        let did: Vec<&str> = forms
            .iter()
            .filter(|f| f.text == "ಮಾಡಿದವು")
            .map(|f| f.tags.as_str())
            .collect();
        assert_eq!(did, ["+past.3pn"]);
    }

    #[test]
    fn although_joins_the_present() {
        let forms = regular_forms("ಮಾಡು");
        for (text, tags) in [
            ("ಮಾಡುತ್ತವೆಯಾದರೂ", "+npst.3pn|ಆಗು+v+conc"),
            ("ಮಾಡುತ್ತವಾದರೂ", "+npst.3pn|ಆಗು+v+conc"),
            ("ಮಾಡಿದೆಯಾದರೂ", "+cp|ಇರು+v+pres.3sn|ಆಗು+v+conc"),
            ("ಮಾಡುವುದಿಲ್ಲವಾದರೂ", "+npst.neg|ಆಗು+v+conc"),
        ] {
            assert!(has(&forms, text, tags), "{text} {tags}");
        }
    }

    #[test]
    fn verbal_nouns_in_ike_and_iddu() {
        let forms = regular_forms("ಮಾಡು");
        for (text, tags) in [
            ("ಮಾಡುವಿಕೆ", "+vn.act"),
            ("ಮಾಡುವಿಕೆಯನ್ನು", "+vn.act+acc"),
            ("ಮಾಡುವಿಕೆಗಳು", "+vn.act+pl"),
            ("ಮಾಡುವಿಕೆಗಳನ್ನು", "+vn.act+pl+acc"),
            ("ಮಾಡಿದ್ದರಿಂದ", "+cp|ಇರು+v+vn.past+ins"),
            ("ಮಾಡಿದ್ದರಿಂದಾಗಿ", "+cp|ಇರು+v+vn.past+ins|ಆಗು+v+cp"),
            ("ಮಾಡಿದ್ದರ", "+cp|ಇರು+v+vn.past+gen"),
            ("ಮಾಡುತ್ತಿದ್ದರಿಂದ", "+simul|ಇರು+v+vn.past+ins"),
            ("ಮಾಡಿದ್ದನ್ನು", "+cp|ಇರು+v+vn.past+acc"),
            ("ಮಾಡಿದ್ದಕ್ಕೆ", "+cp|ಇರು+v+vn.past+dat"),
            ("ಮಾಡಿದ್ದಕ್ಕಾಗಿ", "+cp|ಇರು+v+vn.past+purp"),
        ] {
            assert!(has(&forms, text, tags), "{text} {tags}");
        }
        assert!(has(copula(), "ಆದ್ದರಿಂದ", "+vn.past+ins"));
        assert!(has(copula(), "ಆಗಿದ್ದರಿಂದ", "+cp|ಇರು+v+vn.past+ins"));
    }

    #[test]
    fn without() {
        for (text, tags) in [
            ("ಇಲ್ಲದ", "+rel.neg"),
            ("ಇಲ್ಲದಂತೆ", "+rel.neg+sim"),
            ("ಇಲ್ಲದೆ", "+neg.cp"),
            ("ಇಲ್ಲದೇ", "+neg.cp"),
            ("ಇಲ್ಲದೆಯೂ", "+neg.cp+also"),
            ("ಇಲ್ಲದಿದ್ದಲ್ಲಿ", "+neg.cp|ಇರು+v+cond.loc"),
            ("ಇಲ್ಲದಿರುವುದರಿಂದ", "+neg.cp|ಇರು+v+vn+ins"),
            ("ಇಲ್ಲದಿದ್ದರೆ", "+neg.cp|ಇರು+v+cond"),
            ("ಇಲ್ಲದಿದ್ದರೂ", "+neg.cp|ಇರು+v+conc"),
            ("ಇಲ್ಲದಿದ್ದಾಗ", "+neg.cp|ಇರು+v+when"),
            ("ಇಲ್ಲದಿರುವ", "+neg.cp|ಇರು+v+rel.npst"),
            ("ಇಲ್ಲದಿರುವುದು", "+neg.cp|ಇರು+v+vn"),
        ] {
            assert!(has(existential(), text, tags), "{text} {tags}");
        }
    }

    #[test]
    fn verbal_nouns_take_what_and_the_reporting_endings() {
        let forms = regular_forms("ಮಾಡು");
        for (text, tags) in [
            ("ಮಾಡುವುದೇನು", "+vn|ಏನು+pron"),
            ("ಮಾಡಿದ್ದೇನು", "+cp|ಇರು+v+vn.past|ಏನು+pron"),
            ("ಮಾಡುವುದಲ್ಲದೇ", "+vn|ಅಲ್ಲ+v+neg.cp"),
            ("ಮಾಡಿಕೊಳ್ಳುವುದಾಗಿ", "+cp|ಕೊಳ್ಳು+v+vn|ಆಗು+v+cp"),
            ("ಮಾಡಿರುವುದಾಗಿ", "+cp|ಇರು+v+vn|ಆಗು+v+cp"),
            ("ಮಾಡಿರುವುದಾಗಿಯೂ", "+cp|ಇರು+v+vn|ಆಗು+v+cp+also"),
            ("ಮಾಡಿರುವುದಲ್ಲದೆ", "+cp|ಇರು+v+vn|ಅಲ್ಲ+v+neg.cp"),
            ("ಮಾಡಿರುವುದಲ್ಲದೇ", "+cp|ಇರು+v+vn|ಅಲ್ಲ+v+neg.cp"),
            ("ಮಾಡಿಕೊಳ್ಳಬೇಕಾದರೆ", "+cp|ಕೊಳ್ಳು+v+deb|ಆಗು+v+cond"),
            ("ಮಾಡಿಕೊಳ್ಳಬೇಕಾದ", "+cp|ಕೊಳ್ಳು+v+deb|ಆಗು+v+rel.past"),
            ("ಮಾಡಿಕೊಳ್ಳಬೇಕೆಂದು", "+cp|ಕೊಳ್ಳು+v+deb|ಎನ್ನು+v+cp"),
            ("ಮಾಡಿಕೊಳ್ಳಬಹುದಾದ", "+cp|ಕೊಳ್ಳು+v+perm|ಆಗು+v+rel.past"),
            ("ಮಾಡಿರಬೇಕಾಗಿಲ್ಲ", "+cp|ಇರು+v+deb|ಆಗು+v+cp|ಇರು+v+neg"),
            ("ಮಾಡಿರುವುದೆಂದು", "+cp|ಇರು+v+vn|ಎನ್ನು+v+cp"),
        ] {
            assert!(has(&forms, text, tags), "{text} {tags}");
        }
        assert!(!forms.iter().any(|f| f.text == "ಮಾಡುವಿಕೆಯೇನು"));
        assert!(!quotative().iter().any(|f| f.text == "ಎನ್ನುವುದಾಗಿ"));
    }

    #[test]
    fn to_be_and_to_become_join_so_that() {
        let forms = regular_forms("ಮಾಡು");
        for (text, tags) in [
            ("ಮಾಡುವಂತಿಲ್ಲ", "+sim|ಇರು+v+neg"),
            ("ಮಾಡುವಂತಿದೆ", "+sim|ಇರು+v+pres.3sn"),
            ("ಮಾಡಿದಂತಾಯಿತು", "+sim|ಆಗು+v+past.3sn"),
            ("ಮಾಡದಂತಿರಬೇಕು", "+rel.neg+sim|ಇರು+v+deb"),
            ("ಮಾಡಿಕೊಳ್ಳುವಂತಿಲ್ಲ", "+cp|ಕೊಳ್ಳು+v+sim|ಇರು+v+neg"),
            ("ಮಾಡುವಂತಾದುದು", "+sim|ಆಗು+v+vn.past"),
            ("ಮಾಡುವಂತಾಗಲಿಲ್ಲ", "+sim|ಆಗು+v+past.neg"),
        ] {
            assert!(has(&forms, text, tags), "{text} {tags}");
        }
    }

    #[test]
    fn all_joins_so_that_after_a_past() {
        for (verb, text) in [("ಬರು", "ಬಂದಂತೆಲ್ಲ"), ("ಬರು", "ಬಂದಂತೆಲ್ಲಾ")]
        {
            let forms = irregular_verb_forms(&irregular_stems(verb).unwrap());
            assert!(has(&forms, text, "+sim|ಎಲ್ಲ+pron"), "{text}");
        }
        let forms = regular_forms("ಮಾಡು");
        assert!(has(&forms, "ಮಾಡಿದಂತೆಲ್ಲ", "+sim|ಎಲ್ಲ+pron"));
        assert!(!forms.iter().any(|f| f.text == "ಮಾಡುವಂತೆಲ್ಲ"));
    }

    #[test]
    fn joined_verbs_take_more_of_to_become() {
        let forms = regular_forms("ಮಾಡು");
        for (text, tags) in [
            ("ಮಾಡಿರಬಹುದಾಗಿದ್ದು", "+cp|ಇರು+v+perm|ಆಗು+v+cp|ಇರು+v+cp"),
            ("ಮಾಡಿಕೊಳ್ಳಬೇಕಾಗಿರುವ", "+cp|ಕೊಳ್ಳು+v+deb|ಆಗು+v+cp|ಇರು+v+rel.npst"),
            ("ಮಾಡಿರಬೇಕಾದುದು", "+cp|ಇರು+v+deb|ಆಗು+v+vn.past"),
            ("ಮಾಡಿರಬೇಕಾದದ್ದು", "+cp|ಇರು+v+deb|ಆಗು+v+vn.past"),
            ("ಮಾಡಿರುವುದಾಗಿದೆ", "+cp|ಇರು+v+vn|ಆಗು+v+cp|ಇರು+v+pres.3sn"),
        ] {
            assert!(has(&forms, text, tags), "{text} {tags}");
        }
    }

    #[test]
    fn joined_verbs_take_the_passive_and_a_purpose() {
        let forms = regular_forms("ಮಾಡು");
        for (text, tags) in [
            ("ಮಾಡಿಕೊಳ್ಳಲಾಯಿತು", "+cp|ಕೊಳ್ಳು+v+pass|ಆಗು+v+past.3sn"),
            ("ಮಾಡಿಕೊಳ್ಳಲಾಗಿತ್ತು", "+cp|ಕೊಳ್ಳು+v+pass|ಆಗು+v+cp|ಇರು+v+past.3sn"),
            ("ಮಾಡಿಕೊಡಲಾಗುತ್ತಿದೆ", "+cp|ಕೊಡು+v+pass|ಆಗು+v+simul|ಇರು+v+pres.3sn"),
            ("ಮಾಡಿಕೊಳ್ಳಲೆಂದು", "+cp|ಕೊಳ್ಳು+v+inf|ಎನ್ನು+v+cp"),
            ("ಮಾಡಲೆಂದೇ", "+inf|ಎನ್ನು+v+cp+emph"),
        ] {
            assert!(has(&forms, text, tags), "{text} {tags}");
        }
        assert!(!forms.iter().any(|f| f.text == "ಮಾಡಲ್ಪಡಲಾಯಿತು"));
        for tags in FUSED_PASSIVE_TAGS {
            assert!(copula().iter().any(|f| f.tags == *tags), "{tags}");
        }
    }

    #[test]
    fn to_stand_keeps_its_older_participle() {
        let forms = irregular_verb_forms(&irregular_stems("ನಿಲ್ಲು").unwrap());
        assert!(has(&forms, "ನಿಂತು", "+cp") && has(&forms, "ನಿಂದು", "+cp"));
        assert!(!forms.iter().any(|f| f.text == "ನಿಂದ"));
    }

    #[test]
    fn come_and_bring_have_their_own_plural_command() {
        let forms = |root| irregular_verb_forms(&irregular_stems(root).unwrap());
        assert!(has(&forms("ತರು"), "ತನ್ನಿ", "+imp.2p"));
        assert!(has(&forms("ಹೊರಬರು"), "ಹೊರಬನ್ನಿ", "+imp.2p"));
    }

    #[test]
    fn finite_forms_take_clause_endings() {
        let forms = regular_forms("ಮಾಡು");
        for (text, tags) in [
            ("ಮಾಡುತ್ತಾರಾ", "+npst.3p+q"),
            ("ಮಾಡುತ್ತಾರೆಯೇ", "+npst.3p+emph"),
            ("ಮಾಡುತ್ತಾರೋ", "+npst.3p+doubt"),
            ("ಮಾಡುತ್ತಾರೆಂದು", "+npst.3p|ಎನ್ನು+v+cp"),
            ("ಮಾಡುತ್ತಾರೆಂಬ", "+npst.3p|ಎನ್ನು+v+rel.npst"),
            ("ಮಾಡುತ್ತಾರೆಂಬುದನ್ನು", "+npst.3p|ಎನ್ನು+v+vn+acc"),
            ("ಮಾಡುತ್ತಾರಂತೆ", "+npst.3p+hearsay"),
            ("ಮಾಡುತ್ತೀರಾ", "+npst.2p+q"),
            ("ಮಾಡುತ್ತೇನೆಂದು", "+npst.1s|ಎನ್ನು+v+cp"),
            ("ಮಾಡುತ್ತದೆಯೇ", "+npst.3sn+emph"),
            ("ಮಾಡುವುದಿಲ್ಲವೆಂದು", "+npst.neg|ಎನ್ನು+v+cp"),
            ("ಮಾಡಿದರೆಂದು", "+past.3p|ಎನ್ನು+v+cp"),
            ("ಮಾಡಿದನಂತೆ", "+past.3sm+hearsay"),
            ("ಮಾಡಿತೆಂದು", "+past.3sn|ಎನ್ನು+v+cp"),
            ("ಮಾಡಿದೆಯೇ", "+cp|ಇರು+v+pres.3sn+emph"),
            ("ಮಾಡಿದ್ದೀರಾ", "+cp|ಇರು+v+pres.2p+q"),
            ("ಮಾಡಿದನಾದರೂ", "+past.3sm|ಆಗು+v+conc"),
            ("ಮಾಡಿತಾದರೂ", "+past.3sn|ಆಗು+v+conc"),
            ("ಮಾಡುತ್ತಾರಾದರೂ", "+npst.3p|ಆಗು+v+conc"),
            ("ಮಾಡುತ್ತದಾದರೂ", "+npst.3sn|ಆಗು+v+conc"),
            ("ಮಾಡಿದರಲ್ಲದೆ", "+past.3p|ಅಲ್ಲ+v+neg.cp"),
            ("ಮಾಡಿತಲ್ಲದೇ", "+past.3sn|ಅಲ್ಲ+v+neg.cp"),
            ("ಮಾಡಿದನೆಂಬುದು", "+past.3sm|ಎನ್ನು+v+vn"),
            ("ಮಾಡಿದರೆಂಬುದಕ್ಕೆ", "+past.3p|ಎನ್ನು+v+vn+dat"),
            ("ಮಾಡಿತೆಂದರೆ", "+past.3sn|ಎನ್ನು+v+cond"),
            ("ಮಾಡಿತೆನ್ನಬಹುದು", "+past.3sn|ಎನ್ನು+v+perm"),
            ("ಮಾಡಬೇಕಾ", "+deb+q"),
            ("ಮಾಡಬೇಕೋ", "+deb+doubt"),
        ] {
            assert!(has(&forms, text, tags), "{text} {tags}");
        }
        // Each is more often a misspelling, of ಮಾಡುತ್ತದೆ, ಮಾಡಿದರೆ and ಮಾಡಿತು.
        for wrong in ["ಮಾಡುತ್ತದೇ", "ಮಾಡಿದರೇ", "ಮಾಡಿತಾ"]
        {
            assert!(!forms.iter().any(|f| f.text == wrong), "{wrong}");
        }
        assert!(
            !quotative().iter().any(|f| f.tags.contains("ಎನ್ನು")),
            "a quotative does not quote itself"
        );
    }

    #[test]
    fn infinitives_take_the_prospective_and_the_purpose_quotative() {
        let forms = regular_forms("ಮಾಡು");
        for (text, tags) in [
            ("ಮಾಡಲಿದೆ", "+inf|ಇರು+v+pres.3sn"),
            ("ಮಾಡಲಿದ್ದಾರೆ", "+inf|ಇರು+v+pres.3p"),
            ("ಮಾಡಲಿವೆ", "+inf|ಇರು+v+pres.3pn"),
            ("ಮಾಡಲಿರುವ", "+inf|ಇರು+v+rel.npst"),
            ("ಮಾಡಲೆಂದು", "+inf|ಎನ್ನು+v+cp"),
            ("ಮಾಡಲಾಗದು", "+pass|ಆಗು+v+neg.3sn"),
        ] {
            assert!(has(&forms, text, tags), "{text} {tags}");
        }
        assert!(has(copula(), "ಆಗಲಿದೆ", "+inf|ಇರು+v+pres.3sn"));
        assert!(!forms.iter().any(|f| f.text == "ಮಾಡಲಿರಲಿ"));
    }

    #[test]
    fn able_and_unable_take_persons() {
        let forms = regular_forms("ಮಾಡು");
        for (text, tags) in [
            ("ಮಾಡಬಲ್ಲವು", "+abil.3pn"),
            ("ಮಾಡಬಲ್ಲರು", "+abil.3p"),
            ("ಮಾಡಬಲ್ಲೆ", "+abil.1s"),
            ("ಮಾಡಲಾರದು", "+inabil.3sn"),
            ("ಮಾಡಲಾರರು", "+inabil.3p"),
            ("ಮಾಡಲಾರೆ", "+inabil.1s"),
        ] {
            assert!(has(&forms, text, tags), "{text} {tags}");
        }
    }

    #[test]
    fn compounds_conjugate_like_their_head() {
        let stems = irregular_stems("ಒಳಗೊಳ್ಳು").unwrap();
        assert_eq!(stems.past, ["ಒಳಗೊಂಡ"]);
        assert_eq!(stems.participle, ["ಒಳಗೊಂಡು"]);
        let stems = irregular_stems("ಹೊರಬರು").unwrap();
        assert_eq!(stems.past_3sn, ["ಹೊರಬಂತು", "ಹೊರಬಂದಿತು"]);
        for (root, past) in [
            ("ಹೊರಬೀಳು", "ಹೊರಬಿದ್ದ"),
            ("ಸರಿಕಾಣು", "ಸರಿಕಂಡ"),
            ("ಮನಗಾಣು", "ಮನಗಂಡ"),
            ("ತಲೆಕೆಡು", "ತಲೆಕೆಟ್ಟ"),
            ("ಹದಗೆಡು", "ಹದಗೆಟ್ಟ"),
            ("ಪಣತೊಡು", "ಪಣತೊಟ್ಟ"),
            ("ತಲೆತಿನ್ನು", "ತಲೆತಿಂದ"),
            ("ಮನಸೋಲು", "ಮನಸೋತ"),
            ("ಹೊಣೆಹೊರು", "ಹೊಣೆಹೊತ್ತ"),
            ("ದಾರಿಕಾಯು", "ದಾರಿಕಾದ"),
            ("ಕಡೆಗಾಯು", "ಕಡೆಗಾದ"),
            ("ಮೈಮರೆ", "ಮೈಮರೆತ"),
            ("ಪಾಠಕಲಿ", "ಪಾಠಕಲಿತ"),
            ("ಹೆಸರಿಡು", "ಹೆಸರಿಟ್ಟ"),
            ("ಮೇಲೇಳು", "ಮೇಲೆದ್ದ"),
            ("ಜುಮ್ಮೆನ್ನು", "ಜುಮ್ಮೆಂದ"),
            ("ಕರೆದೊಯ್ಯು", "ಕರೆದೊಯ್ದ"),
            ("ಹೊಯ್ಯು", "ಹೊಯ್ದ"),
            ("ತೊಯ್ಯು", "ತೊಯ್ದ"),
        ] {
            assert_eq!(irregular_stems(root).unwrap().past, [past], "{root}");
        }
        for root in ["ಮಾಡು", "ತಿಳಿಹೇಳು", "ಕಿವಿಗೇಳು", "ಕಿಡು"]
        {
            assert!(irregular_stems(root).is_none(), "{root}");
        }
        assert!(irregular_stems("ಬರು").is_some_and(|s| s.root == "ಬರು"));
        let listed = |root| irregular_listed_forms(&irregular_stems(root).unwrap());
        assert!(has(&listed("ಬರು"), "ಬಂತೇ", "+past.3sn+emph"));
        assert_eq!(listed("ಹೆಸರಿಡು"), [past_3sn_form("ಹೆಸರಿಟ್ಟಿತು")]);
    }

    #[test]
    fn irregular_verb_count_matches_the_readme() {
        assert_eq!(IRREGULAR_VERBS.len(), 50);
    }

    #[test]
    fn auxiliary_tables_are_complete() {
        assert!(has(existential(), "ಇದೆ", "+pres.3sn"));
        assert!(has(existential(), "ಇರುವ", "+rel.npst"));
        assert!(has(copula(), "ಆಗಿದೆ", "+cp|ಇರು+v+pres.3sn"));
        assert!(has(quotative(), "ಎಂಬ", "+rel.npst"));
        assert!(has(quotative(), "ಎಂದರೆ", "+cond"));
        assert!(has(quotative(), "ಎಂಬುದನ್ನು", "+vn+acc"));
        for verb in IRREGULAR_VERBS {
            assert!(
                !verb.past.is_empty() && !verb.participle.is_empty(),
                "{}",
                verb.root
            );
        }
    }
}
