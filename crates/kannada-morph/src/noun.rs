// SPDX-FileCopyrightText: 2026 The Open Kannada Authors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Noun declension: case endings, plurals, clitics, and the predicates that fuse to a noun.

use std::sync::OnceLock;

use crate::form::{Form, extend};
use crate::sandhi::Junction;
use crate::script::VIRAMA;
use crate::verb::{copula, existential, quotative, regular_forms};

/// How a noun stem takes case endings. Each declension is named after an example.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Declension {
    /// ಮರ: ಮರವನ್ನು, ಮರಕ್ಕೆ, ಮರದ, ಮರದಲ್ಲಿ.
    Tree,
    /// ಹುಡುಗ: ಹುಡುಗನನ್ನು, ಹುಡುಗನಿಗೆ, ಹುಡುಗನ, ಹುಡುಗರು.
    Boy,
    /// ಮನೆ: ಮನೆಯನ್ನು, ಮನೆಗೆ, ಮನೆಯ, ಮನೆಗಳು.
    House,
    /// ಹುಡುಗಿ: like ಮನೆ, with the plural ಹುಡುಗಿಯರು.
    Girl,
    /// ಆಕೆ: like ಮನೆ, for pronouns. No plural, and no fused ಇರು (no ಆಕೆಗಳು, ಆಕೆಯಿದೆ);
    /// "she is not here" is written apart, as ಆಕೆ ಇಲ್ಲ.
    She,
    /// ಕಾಡು: ಕಾಡನ್ನು, ಕಾಡಿಗೆ, ಕಾಡಿನ. The final "ು" is dropped.
    Forest,
    /// ವಸ್ತು: ವಸ್ತುವನ್ನು, ವಸ್ತುವಿಗೆ, ವಸ್ತುವಿನ. The final vowel stays.
    Thing,
    /// ಇದು: ಇದನ್ನು, ಇದಕ್ಕೆ, ಇದರ. Pronouns, numerals and verbal nouns.
    This,
    /// ಮರಗಳು, ಅವರು: ಮರಗಳನ್ನು, ಮರಗಳಿಗೆ, ಮರಗಳ.
    Plural,
    /// A loanword ending in a consonant, ಬ್ಯಾಂಕ್: ಬ್ಯಾಂಕ್‌ನಲ್ಲಿ, ಬ್ಯಾಂಕ್‌ಗಳು, or with "ು" added, ಬ್ಯಾಂಕಿನ, ಬ್ಯಾಂಕುಗಳು.
    Loan,
    /// Like [`Declension::Loan`], doubling the consonant before "ು": ಬಸ್, ಬಸ್ಸಿನಲ್ಲಿ, ಬಸ್ಸುಗಳು.
    LoanDoubled,
}

impl Declension {
    pub(crate) fn junction(self) -> Junction {
        match self {
            Declension::Tree
            | Declension::Boy
            | Declension::House
            | Declension::Girl
            | Declension::She
            | Declension::Thing => Junction::Glide,
            Declension::Forest
            | Declension::This
            | Declension::Plural
            | Declension::Loan
            | Declension::LoanDoubled => Junction::Elide,
        }
    }

    pub(crate) fn plural_suffix(self) -> Option<&'static str> {
        match self {
            Declension::Tree
            | Declension::House
            | Declension::Forest
            | Declension::Thing
            | Declension::Loan
            | Declension::LoanDoubled => Some("ಗಳು"),
            Declension::Boy => Some("ರು"),
            Declension::Girl => Some("ಅರು"),
            Declension::This | Declension::Plural | Declension::She => None,
        }
    }

    /// True when the nominative also takes a formal "ಉ": ಮರವು, ಮನೆಯು, ವಸ್ತುವು.
    fn has_formal_nominative(self) -> bool {
        matches!(
            self,
            Declension::Tree
                | Declension::House
                | Declension::Girl
                | Declension::She
                | Declension::Thing
        )
    }

    /// The loanword with "ು" added, which declines like ಕಾಡು: ಬ್ಯಾಂಕು, ಬಸ್ಸು.
    fn u_extension(self, stem: &str) -> Option<String> {
        let consonant = stem.strip_suffix(VIRAMA)?.chars().last()?;
        match self {
            Declension::Loan => Some(format!("{}ು", &stem[..stem.len() - VIRAMA.len_utf8()])),
            Declension::LoanDoubled => Some(format!("{stem}{consonant}ು")),
            _ => None,
        }
    }
}

const OBLIQUE_ENDINGS: &[(&str, &str)] = &[
    ("ಅ", "+gen"),
    ("ಅಲ್ಲಿ", "+loc"),
    ("ಅಲ್ಲಿನ", "+loc+attr"),
    ("ಇಂದ", "+ins"),
    ("ಇಂದಾಗಿ", "+ins+caus"),
    ("ಇಂದಲೂ", "+ins+also"),
    ("ಇಂದಲೇ", "+ins+emph"),
    ("ಒಳಗೆ", "+in"),
    ("ಒಂದಿಗೆ", "+soc"),
    ("ಅಂತೆ", "+sim"),
    ("ಅಂತಹ", "+like"),
    ("ಅಷ್ಟು", "+extent"),
    ("ಅವರೆಗೆ", "+term"),
];

const DATIVE_ENDINGS: &[(&str, &str)] =
    &[("ಆಗಿ", "+purp"), ("ಇಂತ", "+comp"), ("ಇಂತಲೂ", "+comp+also")];

pub(crate) const CLITICS: &[(&str, &str)] = &[("ಊ", "+also"), ("ಏ", "+emph")];

const NEGATIVE_COPULA: &[(&str, &str)] = &[
    ("ಅಲ್ಲ", "|ಅಲ್ಲ+v+neg"),
    ("ಅಲ್ಲದ", "|ಅಲ್ಲ+v+rel.neg"),
    ("ಅಲ್ಲದೆ", "|ಅಲ್ಲ+v+neg.cp"),
];

/// The case forms of 1 nominal stem, with clitics: no plural and no fused predicates.
pub fn cases(stem: &Form, declension: Declension) -> Vec<Form> {
    let nom = stem.clone();
    // ಹುಡುಗ takes clitics only through ಹುಡುಗನು: ಹುಡುಗನೂ, never ಹುಡುಗವೂ.
    let mut nominatives = if declension == Declension::Boy {
        Vec::new()
    } else {
        vec![nom.clone()]
    };
    let (acc, dat, oblique) = match declension {
        Declension::Tree => (
            nom.then("ಅನ್ನು", "+acc"),
            nom.then("ಕ್ಕೆ", "+dat"),
            nom.then("ದ್", ""),
        ),
        Declension::Boy => {
            nominatives.extend(nom.then("ನು", "+nom"));
            let oblique = nom.then("ನ್", "");
            (
                extend(&oblique, &[("ಅನ್ನು", "+acc")]),
                extend(&oblique, &[("ಇಗೆ", "+dat")]),
                oblique,
            )
        }
        Declension::House | Declension::Girl | Declension::She => (
            nom.then("ಅನ್ನು", "+acc"),
            nom.then("ಗೆ", "+dat"),
            vec![nom.clone()],
        ),
        Declension::Forest | Declension::Thing => (
            nom.then("ಅನ್ನು", "+acc"),
            nom.then("ಇಗೆ", "+dat"),
            nom.then("ಇನ್", ""),
        ),
        Declension::This => (
            nom.then("ಅನ್ನು", "+acc"),
            nom.then("ಅಕ್ಕೆ", "+dat"),
            nom.then("ಅರ್", ""),
        ),
        Declension::Plural => (
            nom.then("ಅನ್ನು", "+acc"),
            nom.then("ಇಗೆ", "+dat"),
            vec![nom.clone()],
        ),
        Declension::Loan | Declension::LoanDoubled => (
            nom.then("ನ್ನು", "+acc"),
            nom.then("ಗೆ", "+dat"),
            nom.then("ನ್", ""),
        ),
    };
    if declension.has_formal_nominative() {
        nominatives.extend(nom.then("ಉ", "+nom"));
    }
    let oblique_cases = extend(&oblique, OBLIQUE_ENDINGS);
    let dative_cases = extend(&dat, DATIVE_ENDINGS);

    let mut takes_clitics = nominatives;
    takes_clitics.extend(acc);
    takes_clitics.extend(dat);
    takes_clitics.extend(
        dative_cases
            .iter()
            .filter(|f| f.tags.ends_with("+purp"))
            .cloned(),
    );
    takes_clitics.extend(
        oblique_cases
            .iter()
            .filter(|f| f.tags.ends_with("+loc"))
            .cloned(),
    );

    let mut forms = extend(&takes_clitics, CLITICS);
    if declension == Declension::Boy {
        forms.push(nom);
    }
    forms.extend(takes_clitics);
    forms.extend(oblique_cases);
    forms.extend(
        dative_cases
            .into_iter()
            .filter(|f| !f.tags.ends_with("+purp")),
    );
    forms
}

fn number_hosts(stem: &str, declension: Declension) -> Vec<(Form, Declension)> {
    let singular = Form::stem(stem, declension.junction());
    let mut hosts = vec![(singular.clone(), declension)];
    if let Some(suffix) = declension.plural_suffix() {
        hosts.extend(
            singular
                .then(suffix, "+pl")
                .into_iter()
                .map(|plural| (plural, Declension::Plural)),
        );
    }
    hosts
}

/// The case forms of a noun stem in the singular and plural, without fused predicates.
pub fn case_forms(stem: &str, declension: Declension) -> Vec<Form> {
    let mut forms: Vec<Form> = number_hosts(stem, declension)
        .iter()
        .flat_map(|(host, d)| cases(host, *d))
        .collect();
    if let Some(extended) = declension.u_extension(stem) {
        forms.extend(case_forms(&extended, Declension::Forest));
    }
    forms
}

/// The forms of a fused predicate that writers join to a nominal: those that Kannada Wikipedia
/// writes with at least 20 different nouns, and their other persons. The rest are written apart.
const FUSED_TAGS: &[&str] = &[
    "+cp",
    "+cp+also",
    "+cp+emph",
    "+rel.past",
    "+rel.npst",
    "+rel.neg",
    "+rel.neg+sim",
    "+past.3sn",
    "+past.3p",
    "+past.3pn",
    "+past.3sm",
    "+past.3sf",
    "+past.neg",
    "+npst.3sn",
    "+npst.3p",
    "+npst.3pn",
    "+npst.3sm",
    "+npst.3sf",
    "+npst.neg",
    "+pres.3sn",
    "+pres.3p",
    "+pres.3pn",
    "+pres.3sm",
    "+pres.3sf",
    "+pres.1s",
    "+pres.1p",
    "+pres.2p",
    "+cond",
    "+cond|ಏನು+pron",
    "+cond.loc",
    "+conc",
    "+when",
    "+after",
    "+sim",
    "+like",
    "+term",
    "+simul",
    "+inf",
    "+neg",
    "+neg.3sn",
    "+neg.cp",
    "+perm",
    "+deb",
    "+hort",
    "+abil",
    "+vn",
    "+vn+acc",
    "+vn+dat",
    "+vn+ins",
    "+vn.past",
    "+vn.past+acc",
    "+vn.past+ins",
    "+ag.3p",
    "+ag.past.3p",
    "+ag.past.3sm",
    "+pres.3sn+q",
    "+pres.3p+q",
    "+pres.3sm+q",
    "+pres.3sf+q",
    "+pres.2p+q",
    "+pres.3sn+emph",
    "+pres.3pn+emph",
    "+pres.3p+emph",
    "+npst.3sn+q",
    "+npst.3sn+emph",
    "+past.3sn|ಎನ್ನು+v+cp",
    "+past.3p|ಎನ್ನು+v+cp",
    "+past.3pn|ಎನ್ನು+v+cp",
    "+past.3sm|ಎನ್ನು+v+cp",
    "+past.3sf|ಎನ್ನು+v+cp",
    "+npst.3sn|ಎನ್ನು+v+cp",
    "+npst.3p|ಎನ್ನು+v+cp",
    "+npst.3pn|ಎನ್ನು+v+cp",
    "+npst.3sm|ಎನ್ನು+v+cp",
    "+npst.3sf|ಎನ್ನು+v+cp",
    "+pres.3sn|ಎನ್ನು+v+cp",
    "+pres.3p|ಎನ್ನು+v+cp",
    "+pres.3pn|ಎನ್ನು+v+cp",
    "+pres.3sm|ಎನ್ನು+v+cp",
    "+pres.3sf|ಎನ್ನು+v+cp",
    "+pres.1s|ಎನ್ನು+v+cp",
    "+pres.1p|ಎನ್ನು+v+cp",
    "+pres.2p|ಎನ್ನು+v+cp",
    "+deb|ಆಗು+v+cond",
    "+deb|ಆಗು+v+rel.past",
    "+deb|ಆಗು+v+past.3sn",
    "+deb|ಆಗು+v+npst.3sn",
    "+deb|ಎನ್ನು+v+cp",
    "+deb|ಎನ್ನು+v+rel.npst",
    "+inf|ಇರು+v+pres.3sn",
    "+inf|ಇರು+v+pres.3p",
    "+inf|ಇರು+v+pres.3pn",
    "+inf|ಇರು+v+rel.npst",
    "+inf|ಇರು+v+cp",
    "+vn+gen",
    "+vn+loc",
    "+vn+soc",
    "+vn+also",
    "+vn+emph",
    "+vn+dat+also",
    "+vn+dat+comp",
    "+vn|ಆಗು+v+cond",
    "+vn|ಉಂಟು+v",
    "+vn|ಎನ್ನು+v+cp",
    "+vn|ಅಲ್ಲ+v+neg.cp",
    "+vn.past+also",
    "+vn.past+emph",
    "+vn.past+gen",
    "+vn.past+dat",
    "+vn.past|ಅಲ್ಲ+v+neg",
    "+vn.past|ಎನ್ನು+v+cp",
    "+vn.past|ಎನ್ನು+v+cond",
    "+vn.past|ಆಗು+v+cp|ಇರು+v+pres.3sn",
    "+perm|ಆಗು+v+rel.past",
    "+perm|ಆಗು+v+conc",
    "+perm|ಆಗು+v+cp|ಇರು+v+pres.3sn",
    "+perm|ಎನ್ನು+v+cp",
    "+perm|ಎನ್ನು+v+rel.npst",
    "+deb|ಆಗು+v+cp|ಇರು+v+past.3sn",
    "+deb|ಇರು+v+past.3sn",
    "+deb|ಎನ್ನು+v+vn",
    "+ag.past.3p+acc",
    "+ag.past.3p+dat",
    "+ag.past.3p+gen",
    "+ag.past.3p+loc",
    "+ag.past.3pn+also",
    "+ag.past.3pn+emph",
    "+ag.past.3pn+acc",
    "+ag.past.3pn+acc+also",
    "+ag.past.3pn+dat",
    "+ag.past.3pn+dat+comp",
    "+ag.past.3pn|ಎನ್ನು+v+cond",
    "+ag.past.3pn+pl",
    "+ag.past.3pn+pl+acc",
    "+ag.past.3pn+pl+dat",
    "+ag.past.3pn+pl+ins",
    "+ag.past.3pn+pl+gen",
    "+ag.past.3pn+pl+loc",
    "+ag.past.3pn+pl|ಎನ್ನು+v+cp",
    "+ag.past.3pn+pl|ಎನ್ನು+v+cond",
    "+ag.past.3pn+pl|ಅಲ್ಲ+v+neg",
    "+ag.past.3pn+pl|ಆಗು+v+cp|ಇರು+v+pres.3pn",
    "+ag.past.3pn+pl|ಆಗು+v+cp|ಇರು+v+cp",
    "+ag.past.3pn+pl|ಆಗು+v+cp|ಇರು+v+past.3pn",
];

/// The forms of ಇರು that writers join to a nominal and a participle: ಮುಖ್ಯವಾಗಿದೆ, ಮುಖ್ಯವಾಗಿರಬಹುದು,
/// ಮುಖ್ಯವಾಗುತ್ತಿದೆ.
const FUSED_EXISTENTIAL_TAGS: &[&str] = &[
    "+cp",
    "+rel.past",
    "+rel.npst",
    "+rel.neg",
    "+past.3sn",
    "+past.3p",
    "+past.3pn",
    "+past.3sm",
    "+past.3sf",
    "+past.neg",
    "+npst.3sn",
    "+npst.3p",
    "+npst.3pn",
    "+npst.3sm",
    "+npst.neg",
    "+pres.3sn",
    "+pres.3p",
    "+pres.3pn",
    "+pres.3sm",
    "+pres.3sf",
    "+pres.1s",
    "+pres.1p",
    "+pres.2p",
    "+cond",
    "+cond.loc",
    "+conc",
    "+when",
    "+sim",
    "+inf",
    "+neg",
    "+neg.cp",
    "+perm",
    "+deb",
    "+hort",
    "+vn",
    "+vn+acc",
    "+vn+ins",
    "+vn+gen",
    "+vn+dat",
    "+vn+also",
    "+vn+emph",
    "+vn|ಆಗು+v+cp",
    "+vn|ಅಲ್ಲ+v+neg.cp",
    "+perm|ಆಗು+v+rel.past",
    "+perm|ಎನ್ನು+v+cp",
    "+vn.past+acc",
    "+vn.past+ins",
    "+vn.past+purp",
    "+ag.past.3p",
    "+pres.3sn+q",
    "+pres.3p+q",
    "+pres.3sm+q",
    "+pres.3sf+q",
    "+pres.2p+q",
    "+pres.3sn+emph",
    "+pres.3pn+emph",
    "+past.3sn|ಎನ್ನು+v+cp",
    "+past.3p|ಎನ್ನು+v+cp",
    "+past.3pn|ಎನ್ನು+v+cp",
    "+past.3sm|ಎನ್ನು+v+cp",
    "+past.3sf|ಎನ್ನು+v+cp",
    "+pres.3sn|ಎನ್ನು+v+cp",
    "+pres.3p|ಎನ್ನು+v+cp",
    "+pres.3pn|ಎನ್ನು+v+cp",
    "+pres.3sm|ಎನ್ನು+v+cp",
    "+pres.3sf|ಎನ್ನು+v+cp",
    "+pres.1s|ಎನ್ನು+v+cp",
    "+pres.1p|ಎನ್ನು+v+cp",
    "+pres.2p|ಎನ್ನು+v+cp",
];

/// The forms of ಎನ್ನು that writers join to a nominal: ಮರವೆಂದು, ಮರವೆಂಬ, ಮರವೆನ್ನಬಹುದು.
const FUSED_QUOTATIVE_TAGS: &[&str] = &[
    "+cp",
    "+cp+also",
    "+cp+emph",
    "+rel.past",
    "+rel.npst",
    "+past.3sn",
    "+past.3p",
    "+past.3sm",
    "+past.3sf",
    "+npst.3sn",
    "+npst.3p",
    "+npst.3pn",
    "+cond",
    "+cond|ಏನು+pron",
    "+conc",
    "+when",
    "+sim",
    "+inf",
    "+neg.cp",
    "+vn",
    "+vn+acc",
    "+perm",
];

fn fuses(tags: &str) -> bool {
    let auxiliary = ["+cp|ಇರು+v", "+simul|ಇರು+v"]
        .iter()
        .find_map(|participle| tags.strip_prefix(participle));
    match auxiliary {
        Some(existential) => FUSED_EXISTENTIAL_TAGS.contains(&existential),
        None => FUSED_TAGS.contains(&tags),
    }
}

/// The forms of `all` that fuse to a nominal, computed once per auxiliary.
fn fused(
    cell: &'static OnceLock<Vec<Form>>,
    all: fn() -> &'static [Form],
    keep: fn(&str) -> bool,
) -> &'static [Form] {
    cell.get_or_init(|| all().iter().filter(|f| keep(&f.tags)).cloned().collect())
}

/// The forms of ಉಂಟುಮಾಡು, "cause", that writers join to an accusative: ಹಾನಿಯನ್ನುಂಟುಮಾಡಿದರೆ.
fn causative() -> &'static [Form] {
    static ALL: OnceLock<Vec<Form>> = OnceLock::new();
    static CAUSATIVE: OnceLock<Vec<Form>> = OnceLock::new();
    fused(
        &CAUSATIVE,
        || ALL.get_or_init(|| regular_forms("ಉಂಟುಮಾಡು")),
        |tags| fuses(tags) && !tags.contains("|ಎನ್ನು"),
    )
}

pub(crate) fn fused_existential() -> &'static [Form] {
    static EXISTENTIAL: OnceLock<Vec<Form>> = OnceLock::new();
    fused(&EXISTENTIAL, existential, fuses)
}

/// The forms of ಇರು that writers join to a bare noun, as [`FUSED_TAGS`] are chosen: ಮರವಿದೆ,
/// ಮರವಿರುವ, ಮರವಿಲ್ಲದೆ. The questions (ಮರವಿದೆಯೇ) are here too, though an encyclopedia asks few.
const BARE_EXISTENTIAL_TAGS: &[&str] = &[
    "+pres.3sn",
    "+pres.3pn",
    "+pres.3p",
    "+pres.3sn+emph",
    "+pres.3pn+emph",
    "+past.3sn",
    "+past.3pn",
    "+past.3p",
    "+past.neg",
    "+npst.3sn",
    "+npst.3pn",
    "+npst.neg",
    "+neg",
    "+neg.cp",
    "+cp",
    "+rel.past",
    "+rel.npst",
    "+rel.neg",
    "+rel.neg+sim",
    "+neg.cp+also",
    "+neg.cp+emph",
    "+neg.cp|ಇರು+v+cond",
    "+neg.cp|ಇರು+v+cond.loc",
    "+neg.cp|ಇರು+v+conc",
    "+neg.cp|ಇರು+v+when",
    "+neg.cp|ಇರು+v+rel.past",
    "+neg.cp|ಇರು+v+rel.npst",
    "+neg.cp|ಇರು+v+perm",
    "+neg.cp|ಇರು+v+vn",
    "+neg.cp|ಇರು+v+vn+ins",
    "+cond",
    "+conc",
    "+when",
    "+sim",
    "+perm",
    "+perm|ಎನ್ನು+v+cp",
    "+deb",
    "+deb|ಆಗು+v+npst.3sn",
    "+deb|ಆಗು+v+past.3sn",
    "+deb|ಎನ್ನು+v+cp",
    "+deb|ಎನ್ನು+v+rel.npst",
    "+vn",
    "+vn+acc",
    "+vn+acc+also",
    "+vn+dat",
    "+vn+gen",
    "+vn+ins",
    "+vn+also",
    "+vn+emph",
    "+vn|ಆಗು+v+cp",
    "+vn|ಉಂಟು+v",
];

/// Words joined to a case form of a noun, each written so with at least 20 different nouns in
/// Kannada Wikipedia, and the other common tenses of the joined verbs.
const AFTER_NOMINATIVE: &[(&str, &str)] = &[
    ("ಉಳ್ಳ", "|ಉಳ್ಳ+adj"),
    ("ಉಂಟು", "|ಉಂಟು+v"),
    ("ಎಲ್ಲ", "|ಎಲ್ಲ+pron"),
    ("ಎಲ್ಲಾ", "|ಎಲ್ಲ+pron"),
    ("ಏನು", "|ಏನು+pron"),
    ("ಏನೂ", "|ಏನು+pron+also"),
    ("ಏನೇ", "|ಏನು+pron+emph"),
    ("ಏನೋ", "|ಏನು+pron+doubt"),
    ("ಏನಾದರೂ", "|ಏನು+pron|ಆಗು+v+conc"),
    ("ಏನಲ್ಲ", "|ಏನು+pron|ಅಲ್ಲ+v+neg"),
    ("ಏನಿಲ್ಲ", "|ಏನು+pron|ಇರು+v+neg"),
    ("ಏನೆಂದರೆ", "|ಏನು+pron|ಎನ್ನು+v+cond"),
    ("ಏನೆಂದು", "|ಏನು+pron|ಎನ್ನು+v+cp"),
    ("ಏನೆಂಬುದು", "|ಏನು+pron|ಎನ್ನು+v+vn"),
    ("ಏನೆಂಬುದನ್ನು", "|ಏನು+pron|ಎನ್ನು+v+vn+acc"),
    ("ಏನನ್ನೂ", "|ಏನು+pron+acc+also"),
    ("ಉಂಟಾಗಿ", "|ಉಂಟಾಗು+v+cp"),
    ("ಉಂಟಾಗಿದೆ", "|ಉಂಟಾಗು+v+cp|ಇರು+v+pres.3sn"),
    ("ಉಂಟಾಗಿವೆ", "|ಉಂಟಾಗು+v+cp|ಇರು+v+pres.3pn"),
    ("ಉಂಟಾಗಿತ್ತು", "|ಉಂಟಾಗು+v+cp|ಇರು+v+past.3sn"),
    ("ಉಂಟಾಗುತ್ತದೆ", "|ಉಂಟಾಗು+v+npst.3sn"),
    ("ಉಂಟಾಗುತ್ತವೆ", "|ಉಂಟಾಗು+v+npst.3pn"),
    ("ಉಂಟಾಗುವ", "|ಉಂಟಾಗು+v+rel.npst"),
    ("ಉಂಟಾಗುವುದು", "|ಉಂಟಾಗು+v+vn"),
    ("ಉಂಟಾಗಬಹುದು", "|ಉಂಟಾಗು+v+perm"),
    ("ಉಂಟಾಗಲು", "|ಉಂಟಾಗು+v+inf"),
    ("ಉಂಟಾಯಿತು", "|ಉಂಟಾಗು+v+past.3sn"),
    ("ಉಂಟಾದ", "|ಉಂಟಾಗು+v+rel.past"),
    ("ಉಂಟಾದವು", "|ಉಂಟಾಗು+v+past.3pn"),
    ("ಉಂಟಾದಾಗ", "|ಉಂಟಾಗು+v+when"),
    ("ಉಂಟಾದರೆ", "|ಉಂಟಾಗು+v+cond"),
    ("ಉಂಟುಮಾಡುವ", "|ಉಂಟುಮಾಡು+v+rel.npst"),
];
const AFTER_SINGULAR: &[(&str, &str)] = &[
    ("ಒಂದು", "|ಒಂದು+num"),
    ("ಒಂದನ್ನು", "|ಒಂದು+num+acc"),
    ("ಒಂದಕ್ಕೆ", "|ಒಂದು+num+dat"),
    ("ಒಂದರ", "|ಒಂದು+num+gen"),
    ("ಒಂದರಲ್ಲಿ", "|ಒಂದು+num+loc"),
    ("ಒಂದೇ", "|ಒಂದು+num+emph"),
    ("ಒಂದನ್ನೂ", "|ಒಂದು+num+acc+also"),
    ("ಒಂದನ್ನೇ", "|ಒಂದು+num+acc+emph"),
    ("ಒಂದರಿಂದ", "|ಒಂದು+num+ins"),
    ("ಒಂದರಿಂದಲೇ", "|ಒಂದು+num+ins+emph"),
    ("ಒಂದರಲ್ಲಿನ", "|ಒಂದು+num+loc+attr"),
    ("ಒಂದರಲ್ಲೇ", "|ಒಂದು+num+loc+emph"),
    ("ಒಂದಿದೆ", "|ಒಂದು+num|ಇರು+v+pres.3sn"),
    ("ಒಂದಿತ್ತು", "|ಒಂದು+num|ಇರು+v+past.3sn"),
    ("ಒಂದಿದ್ದು", "|ಒಂದು+num|ಇರು+v+cp"),
];
const AFTER_ACCUSATIVE: &[(&str, &str)] = &[
    ("ಆಗಿ", "|ಆಗು+v+cp"),
    ("ಉಂಟು", "|ಉಂಟು+v"),
    ("ಎಲ್ಲ", "|ಎಲ್ಲ+pron"),
    ("ಎಲ್ಲಾ", "|ಎಲ್ಲ+pron"),
    ("ಒಳಗೊಂಡ", "|ಒಳಗೊಳ್ಳು+v+rel.past"),
    ("ಒಳಗೊಂಡು", "|ಒಳಗೊಳ್ಳು+v+cp"),
    ("ಒಳಗೊಂಡಂತೆ", "|ಒಳಗೊಳ್ಳು+v+sim"),
    ("ಒಳಗೊಂಡಿದೆ", "|ಒಳಗೊಳ್ಳು+v+cp|ಇರು+v+pres.3sn"),
    ("ಒಳಗೊಂಡಿವೆ", "|ಒಳಗೊಳ್ಳು+v+cp|ಇರು+v+pres.3pn"),
    ("ಒಳಗೊಂಡಿತ್ತು", "|ಒಳಗೊಳ್ಳು+v+cp|ಇರು+v+past.3sn"),
    ("ಒಳಗೊಂಡಿದ್ದ", "|ಒಳಗೊಳ್ಳು+v+cp|ಇರು+v+rel.past"),
    ("ಒಳಗೊಂಡಿದ್ದು", "|ಒಳಗೊಳ್ಳು+v+cp|ಇರು+v+cp"),
    ("ಒಳಗೊಂಡಿರುವ", "|ಒಳಗೊಳ್ಳು+v+cp|ಇರು+v+rel.npst"),
    ("ಒಳಗೊಂಡಿರುತ್ತದೆ", "|ಒಳಗೊಳ್ಳು+v+cp|ಇರು+v+npst.3sn"),
    ("ಏನೂ", "|ಏನು+pron+also"),
];
const AFTER_DATIVE: &[(&str, &str)] = &[
    ("ಎಲ್ಲ", "|ಎಲ್ಲ+pron"),
    ("ಎಲ್ಲಾ", "|ಎಲ್ಲ+pron"),
    ("ಒಳಪಟ್ಟ", "|ಒಳಪಡು+v+rel.past"),
    ("ಒಳಪಟ್ಟು", "|ಒಳಪಡು+v+cp"),
    ("ಒಳಪಟ್ಟಿತು", "|ಒಳಪಡು+v+past.3sn"),
    ("ಒಳಪಟ್ಟಿದೆ", "|ಒಳಪಡು+v+cp|ಇರು+v+pres.3sn"),
    ("ಒಳಪಟ್ಟಿವೆ", "|ಒಳಪಡು+v+cp|ಇರು+v+pres.3pn"),
    ("ಒಳಪಟ್ಟಿತ್ತು", "|ಒಳಪಡು+v+cp|ಇರು+v+past.3sn"),
    ("ಒಳಪಡುವ", "|ಒಳಪಡು+v+rel.npst"),
];
const AFTER_LOCATIVE: &[(&str, &str)] = &[
    ("ಯ", "+attr"),
    ("ಎಲ್ಲ", "|ಎಲ್ಲ+pron"),
    ("ಎಲ್ಲಾ", "|ಎಲ್ಲ+pron"),
    ("ಒಂದು", "|ಒಂದು+num"),
    ("ಒಬ್ಬರು", "|ಒಬ್ಬರು+pron"),
    ("ಒಬ್ಬರಾದ", "|ಒಬ್ಬರು+pron|ಆಗು+v+rel.past"),
    ("ಒಂದರಲ್ಲಿ", "|ಒಂದು+num+loc"),
    ("ಒಂದಾಗಿ", "|ಒಂದು+num|ಆಗು+v+cp"),
    ("ಒಂದಾಗಿದೆ", "|ಒಂದು+num|ಆಗು+v+cp|ಇರು+v+pres.3sn"),
    ("ಒಂದಾಗಿತ್ತು", "|ಒಂದು+num|ಆಗು+v+cp|ಇರು+v+past.3sn"),
    ("ಒಂದಾದ", "|ಒಂದು+num|ಆಗು+v+rel.past"),
    ("ಒಬ್ಬ", "|ಒಬ್ಬ+pron"),
    ("ಒಬ್ಬನಾದ", "|ಒಬ್ಬ+pron|ಆಗು+v+rel.past"),
    ("ಉಂಟಾಗುವ", "|ಉಂಟಾಗು+v+rel.npst"),
];
/// A person counted with ಒಬ್ಬ or ಒಬ್ಬರು: ರಾಜನೊಬ್ಬನಿಗೆ, ಸ್ನೇಹಿತರೊಬ್ಬರಿಂದ.
const AFTER_MAN: &[(&str, &str)] = &[
    ("ಒಬ್ಬ", "|ಒಬ್ಬ+pron"),
    ("ಒಬ್ಬನು", "|ಒಬ್ಬ+pron"),
    ("ಒಬ್ಬನನ್ನು", "|ಒಬ್ಬ+pron+acc"),
    ("ಒಬ್ಬನಿಗೆ", "|ಒಬ್ಬ+pron+dat"),
    ("ಒಬ್ಬನ", "|ಒಬ್ಬ+pron+gen"),
    ("ಒಬ್ಬನಿಂದ", "|ಒಬ್ಬ+pron+ins"),
    ("ಒಬ್ಬನೂ", "|ಒಬ್ಬ+pron+also"),
    ("ಒಬ್ಬನೇ", "|ಒಬ್ಬ+pron+emph"),
];
const AFTER_PEOPLE: &[(&str, &str)] = &[
    ("ಒಬ್ಬರು", "|ಒಬ್ಬರು+pron"),
    ("ಒಬ್ಬರನ್ನು", "|ಒಬ್ಬರು+pron+acc"),
    ("ಒಬ್ಬರಿಗೆ", "|ಒಬ್ಬರು+pron+dat"),
    ("ಒಬ್ಬರ", "|ಒಬ್ಬರು+pron+gen"),
    ("ಒಬ್ಬರಿಂದ", "|ಒಬ್ಬರು+pron+ins"),
    ("ಒಬ್ಬರೂ", "|ಒಬ್ಬರು+pron+also"),
    ("ಒಬ್ಬರೇ", "|ಒಬ್ಬರು+pron+emph"),
];
/// These replace the genitive's tag, as the other endings on the oblique stem do.
const AFTER_GENITIVE: &[(&str, &str)] = &[
    ("ಅಂಥ", "+like"),
    ("ಅತ್ತ", "+toward"),
    ("ಆದ್ಯಂತ", "+through"),
    ("ಒಂದಿಗಿನ", "+soc+attr"),
    ("ಒಂದಿಗೂ", "+soc+also"),
    ("ಒಂದಿಗೇ", "+soc+emph"),
    ("ಒಂದಿಗಿರುವ", "+soc|ಇರು+v+rel.npst"),
    ("ಒಡನೆ", "+soc"),
    ("ಒಳಗಿನ", "+in+attr"),
    ("ವರೆಗಿನ", "+term+attr"),
    ("ವರೆಗೂ", "+term+also"),
];

/// What joins ಅಂತೆ, "like" or "so that", after a noun or a verb: ಹೂವಿನಂತಿರುವ, ಮಾಡುವಂತಿಲ್ಲ,
/// ಮಾಡಿದಂತಾಯಿತು. Each occurs at least 10 times in Kannada Wikipedia and Wikisource.
const AFTER_SIMILE: &[(&str, &str)] = &[
    ("ಆಗಿ", "|ಆಗು+v+cp"),
    ("ಆಗಿದೆ", "|ಆಗು+v+cp|ಇರು+v+pres.3sn"),
    ("ಆಗಿತ್ತು", "|ಆಗು+v+cp|ಇರು+v+past.3sn"),
    ("ಆಗಿವೆ", "|ಆಗು+v+cp|ಇರು+v+pres.3pn"),
    ("ಆಗಲಿ", "|ಆಗು+v+hort"),
    ("ಆಗಲು", "|ಆಗು+v+inf"),
    ("ಆಗಬಹುದು", "|ಆಗು+v+perm"),
    ("ಆಗಬೇಕು", "|ಆಗು+v+deb"),
    ("ಆಗುತ್ತದೆ", "|ಆಗು+v+npst.3sn"),
    ("ಆಗುತ್ತವೆ", "|ಆಗು+v+npst.3pn"),
    ("ಆಗುತ್ತಿತ್ತು", "|ಆಗು+v+simul|ಇರು+v+past.3sn"),
    ("ಆಗುವುದು", "|ಆಗು+v+vn"),
    ("ಆಗುವುದಿಲ್ಲ", "|ಆಗು+v+npst.neg"),
    ("ಆದ", "|ಆಗು+v+rel.past"),
    ("ಆದರು", "|ಆಗು+v+past.3p"),
    ("ಆದರೆ", "|ಆಗು+v+cond"),
    ("ಆದವು", "|ಆಗು+v+past.3pn"),
    ("ಆದಾಗ", "|ಆಗು+v+when"),
    ("ಆಯಿತು", "|ಆಗು+v+past.3sn"),
    ("ಆಗಲಿಲ್ಲ", "|ಆಗು+v+past.neg"),
    ("ಆಗಿದ್ದು", "|ಆಗು+v+cp|ಇರು+v+cp"),
    ("ಆಗಿರುವುದು", "|ಆಗು+v+cp|ಇರು+v+vn"),
    ("ಆಗುವ", "|ಆಗು+v+rel.npst"),
    ("ಆದದ್ದು", "|ಆಗು+v+vn.past"),
    ("ಆದುದು", "|ಆಗು+v+vn.past"),
    ("ಆದುವು", "|ಆಗು+v+past.3pn"),
    ("ಇದೆ", "|ಇರು+v+pres.3sn"),
    ("ಇವೆ", "|ಇರು+v+pres.3pn"),
    ("ಇತ್ತು", "|ಇರು+v+past.3sn"),
    ("ಇದ್ದ", "|ಇರು+v+rel.past"),
    ("ಇದ್ದರೂ", "|ಇರು+v+conc"),
    ("ಇದ್ದರೆ", "|ಇರು+v+cond"),
    ("ಇದ್ದವು", "|ಇರು+v+past.3pn"),
    ("ಇದ್ದು", "|ಇರು+v+cp"),
    ("ಇರಬಹುದು", "|ಇರು+v+perm"),
    ("ಇರಬಾರದು", "|ಇರು+v+proh"),
    ("ಇರಬೇಕು", "|ಇರು+v+deb"),
    ("ಇರಲಿ", "|ಇರು+v+hort"),
    ("ಇರಲಿಲ್ಲ", "|ಇರು+v+past.neg"),
    ("ಇರಲು", "|ಇರು+v+inf"),
    ("ಇರುತ್ತದೆ", "|ಇರು+v+npst.3sn"),
    ("ಇರುತ್ತವೆ", "|ಇರು+v+npst.3pn"),
    ("ಇರುವ", "|ಇರು+v+rel.npst"),
    ("ಇರುವುದರಿಂದ", "|ಇರು+v+vn+ins"),
    ("ಇರುವುದಿಲ್ಲ", "|ಇರು+v+npst.neg"),
    ("ಇರುವುದು", "|ಇರು+v+vn"),
    ("ಇಲ್ಲ", "|ಇರು+v+neg"),
];

/// The words of [`AFTER_SIMILE`] joined to each form of `forms` that ends in ಅಂತೆ.
pub(crate) fn after_similes(forms: &[Form]) -> Vec<Form> {
    let similes: Vec<Form> = forms
        .iter()
        .filter(|f| f.tags.ends_with("+sim"))
        .map(|f| Form {
            next: Junction::Elide,
            ..f.clone()
        })
        .collect();
    extend(&similes, AFTER_SIMILE)
}

/// The words written joined to a noun: ವ್ಯವಸ್ಥೆಯೊಂದು, ಅಂಶವುಳ್ಳ, ನಗರದತ್ತ, ಅವುಗಳಲ್ಲೊಂದು.
fn joined_words(host: &Form, declension: Declension, host_cases: &[Form]) -> Vec<Form> {
    let in_case = |case: &str| -> Vec<Form> {
        host_cases
            .iter()
            .filter(|f| f.tags.strip_prefix(host.tags.as_str()) == Some(case))
            .map(|f| Form {
                next: Junction::Elide,
                ..f.clone()
            })
            .collect()
    };
    let after_case = |case: &str, endings| extend(&in_case(case), endings);
    let mut forms = after_case("+acc", AFTER_ACCUSATIVE);
    for accusative in in_case("+acc") {
        forms.extend(accusative.compose("ಉಂಟುಮಾಡು", causative()));
    }
    forms.extend(after_case("+dat", AFTER_DATIVE));
    forms.extend(after_case("+loc", AFTER_LOCATIVE));
    forms.extend(after_similes(host_cases));
    forms.extend(
        after_case("+gen", AFTER_GENITIVE)
            .into_iter()
            .map(|f| Form {
                tags: f.tags.replacen("+gen", "", 1),
                ..f
            }),
    );
    match declension {
        // A person is counted with ಒಬ್ಬ: ರಾಜನೊಬ್ಬ, ಸ್ನೇಹಿತರೊಬ್ಬರು.
        Declension::Boy => {
            for nominative in host.then("ನು", "") {
                forms.extend(extend(&[nominative], AFTER_MAN));
            }
        }
        // ಬ್ಯಾಂಕ್ takes them through ಬ್ಯಾಂಕು: ಬ್ಯಾಂಕೊಂದು.
        Declension::Loan | Declension::LoanDoubled => {}
        Declension::Plural => {
            forms.extend(extend(std::slice::from_ref(host), AFTER_NOMINATIVE));
            if host.text.ends_with("ರು") {
                forms.extend(extend(std::slice::from_ref(host), AFTER_PEOPLE));
            }
        }
        _ => {
            forms.extend(extend(std::slice::from_ref(host), AFTER_NOMINATIVE));
            forms.extend(extend(std::slice::from_ref(host), AFTER_SINGULAR));
        }
    }
    forms
}

fn bare_existential() -> &'static [Form] {
    static FORMS: OnceLock<Vec<Form>> = OnceLock::new();
    FORMS.get_or_init(|| {
        existential()
            .iter()
            .filter(|f| BARE_EXISTENTIAL_TAGS.contains(&f.tags.as_str()))
            .cloned()
            .collect()
    })
}

/// The predicates written fused to a noun: ಆಗು, ಇರು ("there is"), ಎನ್ನು and ಅಲ್ಲ.
pub fn predicates(host: &Form) -> Vec<Form> {
    let mut forms = copular_predicates(host);
    forms.extend(host.compose("ಇರು", bare_existential()));
    forms
}

/// The predicates written fused to an adjective or a pronoun: ಆಗು, ಎನ್ನು and ಅಲ್ಲ, not ಇರು.
/// ಸುಂದರವಾಗಿದೆ and ನಾನಾಗಿ are words; ಸುಂದರವಿದೆ and ನಾನಿದೆ are not.
pub fn copular_predicates(host: &Form) -> Vec<Form> {
    static COPULA: OnceLock<Vec<Form>> = OnceLock::new();
    static QUOTATIVE: OnceLock<Vec<Form>> = OnceLock::new();
    let mut forms = host.compose("ಆಗು", fused(&COPULA, copula, fuses));
    forms.extend(host.compose(
        "ಎನ್ನು",
        fused(&QUOTATIVE, quotative, |tags| {
            FUSED_QUOTATIVE_TAGS.contains(&tags)
        }),
    ));
    forms.extend(extend(std::slice::from_ref(host), NEGATIVE_COPULA));
    forms
}

/// Every form of a noun stem: cases in the singular and plural, and the predicates
/// that fuse to a noun in writing (ಮರವಾಗಿದೆ, ಮರವೆಂದು, ಮನೆಯಲ್ಲಿದೆ, ಮರವಲ್ಲ).
pub fn noun_forms(stem: &str, declension: Declension) -> Vec<Form> {
    let mut forms = Vec::new();
    if let Some(extended) = declension.u_extension(stem) {
        // Predicates on ಬಸ್ಸು would need their own rules for each doubled consonant.
        forms.extend(match declension {
            Declension::Loan => noun_forms(&extended, Declension::Forest),
            _ => case_forms(&extended, Declension::Forest),
        });
    }
    for (host, host_declension) in number_hosts(stem, declension) {
        let host_cases = cases(&host, host_declension);
        let predicate_hosts: Vec<Form> = match host_declension {
            Declension::Boy => host.then("ನು", ""),
            // ಬ್ಯಾಂಕ್ takes them through ಬ್ಯಾಂಕು: ಬ್ಯಾಂಕಾಗಿದೆ.
            Declension::Loan | Declension::LoanDoubled => Vec::new(),
            _ => vec![host.clone()],
        };
        for predicate_host in &predicate_hosts {
            forms.extend(if declension == Declension::She {
                copular_predicates(predicate_host)
            } else {
                predicates(predicate_host)
            });
        }
        for locative in host_cases.iter().filter(|f| f.tags.ends_with("+loc")) {
            forms.extend(locative.compose("ಇರು", fused_existential()));
        }
        if declension != Declension::She {
            forms.extend(joined_words(&host, host_declension, &host_cases));
        }
        forms.extend(host_cases);
    }
    forms
}

/// Each table of endings and how many lines it has, for the test that reads `joined-words.tsv`.
#[cfg(test)]
pub(crate) const TABLES: &[(&str, usize)] = &[
    ("OBLIQUE_ENDINGS", OBLIQUE_ENDINGS.len()),
    ("DATIVE_ENDINGS", DATIVE_ENDINGS.len()),
    ("CLITICS", CLITICS.len()),
    ("NEGATIVE_COPULA", NEGATIVE_COPULA.len()),
    ("FUSED_TAGS", FUSED_TAGS.len()),
    ("FUSED_EXISTENTIAL_TAGS", FUSED_EXISTENTIAL_TAGS.len()),
    ("FUSED_QUOTATIVE_TAGS", FUSED_QUOTATIVE_TAGS.len()),
    ("BARE_EXISTENTIAL_TAGS", BARE_EXISTENTIAL_TAGS.len()),
    ("AFTER_NOMINATIVE", AFTER_NOMINATIVE.len()),
    ("AFTER_SINGULAR", AFTER_SINGULAR.len()),
    ("AFTER_ACCUSATIVE", AFTER_ACCUSATIVE.len()),
    ("AFTER_DATIVE", AFTER_DATIVE.len()),
    ("AFTER_LOCATIVE", AFTER_LOCATIVE.len()),
    ("AFTER_MAN", AFTER_MAN.len()),
    ("AFTER_PEOPLE", AFTER_PEOPLE.len()),
    ("AFTER_GENITIVE", AFTER_GENITIVE.len()),
    ("AFTER_SIMILE", AFTER_SIMILE.len()),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn has(forms: &[Form], text: &str, tags: &str) -> bool {
        forms.iter().any(|f| f.text == text && f.tags == tags)
    }

    #[test]
    fn tree_declension() {
        let forms = noun_forms("ಮರ", Declension::Tree);
        for (text, tags) in [
            ("ಮರವನ್ನು", "+acc"),
            ("ಮರಕ್ಕೆ", "+dat"),
            ("ಮರದ", "+gen"),
            ("ಮರದಲ್ಲಿ", "+loc"),
            ("ಮರದಿಂದ", "+ins"),
            ("ಮರಕ್ಕಾಗಿ", "+dat+purp"),
            ("ಮರಕ್ಕಿಂತ", "+dat+comp"),
            ("ಮರವು", "+nom"),
            ("ಮರವೂ", "+also"),
            ("ಮರದಲ್ಲೂ", "+loc+also"),
            ("ಮರದಲ್ಲಿಯೂ", "+loc+also"),
            ("ಮರಗಳು", "+pl"),
            ("ಮರಗಳನ್ನು", "+pl+acc"),
            ("ಮರಗಳಿಗೆ", "+pl+dat"),
            ("ಮರಗಳ", "+pl+gen"),
            ("ಮರಗಳಲ್ಲಿ", "+pl+loc"),
        ] {
            assert!(has(&forms, text, tags), "{text} {tags}");
        }
        assert!(
            !forms
                .iter()
                .any(|f| f.text == "ಮರನನ್ನು" || f.text == "ಮರಗಳಿನ")
        );
    }

    #[test]
    fn people_are_addressed_with_a_long_e() {
        let respected = noun_forms("ಮಾನ್ಯ", Declension::Boy);
        assert!(has(&respected, "ಮಾನ್ಯರೇ", "+pl+emph"));
        assert!(!respected.iter().any(|f| f.text == "ಮಾನ್ಯರೆ"));
    }

    #[test]
    fn more_forms_of_the_copula_fuse_to_a_noun() {
        let forms = noun_forms("ಮರ", Declension::Tree);
        for (text, tags) in [
            ("ಮರವಾಗಿರುತ್ತದೆ", "|ಆಗು+v+cp|ಇರು+v+npst.3sn"),
            ("ಮರವಾಗಿರಬಹುದು", "|ಆಗು+v+cp|ಇರು+v+perm"),
            ("ಮರವಾಗಿದ್ದರೂ", "|ಆಗು+v+cp|ಇರು+v+conc"),
            ("ಮರವಾಗಿದ್ದೇನೆ", "|ಆಗು+v+cp|ಇರು+v+pres.1s"),
            ("ಮರವಾಗಿದೆಯೇ", "|ಆಗು+v+cp|ಇರು+v+pres.3sn+emph"),
            ("ಮರವಾಗಿದೆಯೆಂದು", "|ಆಗು+v+cp|ಇರು+v+pres.3sn|ಎನ್ನು+v+cp"),
            ("ಮರವಾಗಿದ್ದೀರೆಂದು", "|ಆಗು+v+cp|ಇರು+v+pres.2p|ಎನ್ನು+v+cp"),
            ("ಮರವಾಗಿದ್ದವೆಂದು", "|ಆಗು+v+cp|ಇರು+v+past.3pn|ಎನ್ನು+v+cp"),
            ("ಮರವಾದರೆಂದು", "|ಆಗು+v+past.3p|ಎನ್ನು+v+cp"),
            ("ಮರವಾದರೇನು", "|ಆಗು+v+cond|ಏನು+pron"),
            ("ಮರವೆಂದರೇನು", "|ಎನ್ನು+v+cond|ಏನು+pron"),
            ("ಮರವಾಗುತ್ತಾರೆಂದು", "|ಆಗು+v+npst.3p|ಎನ್ನು+v+cp"),
            ("ಮರವಾಗಲಿದೆ", "|ಆಗು+v+inf|ಇರು+v+pres.3sn"),
            ("ಮರವಾಗುವುದಿಲ್ಲ", "|ಆಗು+v+npst.neg"),
            ("ಮರವಾದವು", "|ಆಗು+v+past.3pn"),
            ("ಮರವೆನ್ನಬಹುದು", "|ಎನ್ನು+v+perm"),
            ("ಮರದಲ್ಲಿರಬೇಕು", "+loc|ಇರು+v+deb"),
            ("ಮರದಲ್ಲಿದ್ದವು", "+loc|ಇರು+v+past.3pn"),
        ] {
            assert!(has(&forms, text, tags), "{text} {tags}");
        }
        assert!(!has(&forms, "ಮರವಾಗುತ್ತೀರಿ", "|ಆಗು+v+npst.2p"));
    }

    #[test]
    fn participle_nouns_and_modals_fuse_to_a_noun() {
        let forms = noun_forms("ಮರ", Declension::Tree);
        for (text, tags) in [
            ("ಮರವಾಗುವುದರ", "|ಆಗು+v+vn+gen"),
            ("ಮರವಾಗುವುದರಲ್ಲಿ", "|ಆಗು+v+vn+loc"),
            ("ಮರವಾಗುವುದರೊಂದಿಗೆ", "|ಆಗು+v+vn+soc"),
            ("ಮರವಾದವರನ್ನು", "|ಆಗು+v+ag.past.3p+acc"),
            ("ಮರವಾದವರಿಗೆ", "|ಆಗು+v+ag.past.3p+dat"),
            ("ಮರವಾದವರ", "|ಆಗು+v+ag.past.3p+gen"),
            ("ಮರವಾದವರಲ್ಲಿ", "|ಆಗು+v+ag.past.3p+loc"),
            ("ಮರವಾಗಿರುವುದರ", "|ಆಗು+v+cp|ಇರು+v+vn+gen"),
            ("ಮರವಾಗಿರುವುದೇ", "|ಆಗು+v+cp|ಇರು+v+vn+emph"),
        ] {
            assert!(has(&forms, text, tags), "{text} {tags}");
        }
    }

    #[test]
    fn loanwords_take_predicates() {
        let forms = noun_forms("ಇಮೇಲ್", Declension::Loan);
        for (text, tags) in [
            ("ಇಮೇಲ್ನಲ್ಲಿರುವ", "+loc|ಇರು+v+rel.npst"),
            ("ಇಮೇಲ್ಗಳಿವೆ", "+pl|ಇರು+v+pres.3pn"),
            ("ಇಮೇಲಾಗಿದೆ", "|ಆಗು+v+cp|ಇರು+v+pres.3sn"),
        ] {
            assert!(has(&forms, text, tags), "{text} {tags}");
        }
        let doubled = noun_forms("ಬಸ್", Declension::LoanDoubled);
        assert!(has(&doubled, "ಬಸ್ನಲ್ಲಿದೆ", "+loc|ಇರು+v+pres.3sn"));
        assert!(has(&doubled, "ಬಸ್ಸಿನಲ್ಲಿ", "+loc"));
    }

    #[test]
    fn boy_declension_adds_n() {
        let forms = noun_forms("ಹುಡುಗ", Declension::Boy);
        for (text, tags) in [
            ("ಹುಡುಗನು", "+nom"),
            ("ಹುಡುಗನನ್ನು", "+acc"),
            ("ಹುಡುಗನಿಗೆ", "+dat"),
            ("ಹುಡುಗನ", "+gen"),
            ("ಹುಡುಗರು", "+pl"),
            ("ಹುಡುಗರಿಗೆ", "+pl+dat"),
            ("ಹುಡುಗನಾಗಿ", "|ಆಗು+v+cp"),
        ] {
            assert!(has(&forms, text, tags), "{text} {tags}");
        }
        let wrong = ["ಹುಡುಗವನ್ನು", "ಹುಡುಗವಾಗಿ", "ಹುಡುಗವೂ", "ಹುಡುಗವೇ"];
        assert!(!forms.iter().any(|f| wrong.contains(&f.text.as_str())));
        assert!(has(&forms, "ಹುಡುಗನೂ", "+nom+also"));
        assert!(has(&forms, "ಹುಡುಗ", ""));
    }

    #[test]
    fn house_and_girl() {
        let house = noun_forms("ಮನೆ", Declension::House);
        for text in [
            "ಮನೆಯನ್ನು",
            "ಮನೆಗೆ",
            "ಮನೆಯ",
            "ಮನೆಯಲ್ಲಿ",
            "ಮನೆಯಿಂದ",
            "ಮನೆಗಳು",
            "ಮನೆಗೂ",
            "ಮನೆಗಾಗಿ",
        ] {
            assert!(house.iter().any(|f| f.text == text), "{text}");
        }
        let girl = noun_forms("ಹುಡುಗಿ", Declension::Girl);
        assert!(has(&girl, "ಹುಡುಗಿಯರು", "+pl"));
        assert!(has(&girl, "ಹುಡುಗಿಯರನ್ನು", "+pl+acc"));
    }

    #[test]
    fn forest_drops_u_and_thing_keeps_it() {
        let forest = noun_forms("ಕಾಡು", Declension::Forest);
        for text in ["ಕಾಡನ್ನು", "ಕಾಡಿಗೆ", "ಕಾಡಿನ", "ಕಾಡಿನಲ್ಲಿ", "ಕಾಡುಗಳು", "ಕಾಡಾಗಿ"]
        {
            assert!(forest.iter().any(|f| f.text == text), "{text}");
        }
        let thing = noun_forms("ವಸ್ತು", Declension::Thing);
        for text in ["ವಸ್ತುವನ್ನು", "ವಸ್ತುವಿಗೆ", "ವಸ್ತುವಿನ", "ವಸ್ತುಗಳು", "ವಸ್ತುವಾಗಿ"]
        {
            assert!(thing.iter().any(|f| f.text == text), "{text}");
        }
    }

    #[test]
    fn this_declension_has_r_oblique() {
        let forms = noun_forms("ಇದು", Declension::This);
        for (text, tags) in [
            ("ಇದನ್ನು", "+acc"),
            ("ಇದಕ್ಕೆ", "+dat"),
            ("ಇದರ", "+gen"),
            ("ಇದರಿಂದ", "+ins"),
        ] {
            assert!(has(&forms, text, tags), "{text} {tags}");
        }
    }

    #[test]
    fn loanwords_decline_with_and_without_u() {
        let bank = noun_forms("ಬ್ಯಾಂಕ್", Declension::Loan);
        for (text, tags) in [
            ("ಬ್ಯಾಂಕ್ನಲ್ಲಿ", "+loc"),
            ("ಬ್ಯಾಂಕ್ನ", "+gen"),
            ("ಬ್ಯಾಂಕ್ಗೆ", "+dat"),
            ("ಬ್ಯಾಂಕ್ಗಳು", "+pl"),
            ("ಬ್ಯಾಂಕಿನ", "+gen"),
            ("ಬ್ಯಾಂಕುಗಳು", "+pl"),
            ("ಬ್ಯಾಂಕಿಗೆ", "+dat"),
        ] {
            assert!(has(&bank, text, tags), "{text} {tags}");
        }
        let bus = noun_forms("ಬಸ್", Declension::LoanDoubled);
        for text in ["ಬಸ್ಸಿನಲ್ಲಿ", "ಬಸ್ಸುಗಳು", "ಬಸ್ಗಳನ್ನು"]
        {
            assert!(bus.iter().any(|f| f.text == text), "{text}");
        }
        assert!(!bank.iter().any(|f| f.text == "ಬ್ಯಾಂಕ್ಕುಗಳು"));
    }

    #[test]
    fn predicates_fuse_to_the_noun() {
        let forms = noun_forms("ಮರ", Declension::Tree);
        for (text, tags) in [
            ("ಮರವಾಗಿದೆ", "|ಆಗು+v+cp|ಇರು+v+pres.3sn"),
            ("ಮರವೆಂದು", "|ಎನ್ನು+v+cp"),
            ("ಮರವಲ್ಲ", "|ಅಲ್ಲ+v+neg"),
            ("ಮರದಲ್ಲಿದೆ", "+loc|ಇರು+v+pres.3sn"),
            ("ಮರಗಳಾಗಿ", "+pl|ಆಗು+v+cp"),
            ("ಮರವಿದೆ", "|ಇರು+v+pres.3sn"),
            ("ಮರವಾಗಬೇಕಾದರೆ", "|ಆಗು+v+deb|ಆಗು+v+cond"),
            ("ಮರವಾಗಬೇಕಾದ", "|ಆಗು+v+deb|ಆಗು+v+rel.past"),
            ("ಮರವಾಗಬೇಕಾಯಿತು", "|ಆಗು+v+deb|ಆಗು+v+past.3sn"),
            ("ಮರವಾಗಬೇಕಾಗುತ್ತದೆ", "|ಆಗು+v+deb|ಆಗು+v+npst.3sn"),
            ("ಮರವಾಗಬೇಕೆಂದು", "|ಆಗು+v+deb|ಎನ್ನು+v+cp"),
            ("ಮರವಾಗಬೇಕೆಂಬ", "|ಆಗು+v+deb|ಎನ್ನು+v+rel.npst"),
            ("ಮರವಾಗಿದ್ದನು", "|ಆಗು+v+cp|ಇರು+v+past.3sm"),
            ("ಮರದಲ್ಲಿದ್ದ", "+loc|ಇರು+v+rel.past"),
            ("ಮರವಾಗಿದ್ದನ್ನು", "|ಆಗು+v+cp|ಇರು+v+vn.past+acc"),
            ("ಮರವಾಗಿದ್ದರಿಂದ", "|ಆಗು+v+cp|ಇರು+v+vn.past+ins"),
            ("ಮರವಾಗಿದ್ದಕ್ಕಾಗಿ", "|ಆಗು+v+cp|ಇರು+v+vn.past+purp"),
        ] {
            assert!(has(&forms, text, tags), "{text} {tags}");
        }
    }

    #[test]
    fn iru_joins_a_bare_noun() {
        let forms = noun_forms("ಮರ", Declension::Tree);
        for (text, tags) in [
            ("ಮರವಿರುವ", "|ಇರು+v+rel.npst"),
            ("ಮರವಿದ್ದು", "|ಇರು+v+cp"),
            ("ಮರವಿಲ್ಲದೆ", "|ಇರು+v+neg.cp"),
            ("ಮರಗಳಿರುತ್ತವೆ", "+pl|ಇರು+v+npst.3pn"),
            ("ಮರವಿದೆಯೇ", "|ಇರು+v+pres.3sn+emph"),
            ("ಮರಗಳಿವೆ", "+pl|ಇರು+v+pres.3pn"),
            ("ಮರಗಳಿವೆಯೇ", "+pl|ಇರು+v+pres.3pn+emph"),
            ("ಮರಗಳಿದ್ದಾರೆ", "+pl|ಇರು+v+pres.3p"),
            ("ಮರವಿತ್ತು", "|ಇರು+v+past.3sn"),
            ("ಮರಗಳಿದ್ದವು", "+pl|ಇರು+v+past.3pn"),
            ("ಮರಗಳಿದ್ದರು", "+pl|ಇರು+v+past.3p"),
            ("ಮರವಿರಲಿಲ್ಲ", "|ಇರು+v+past.neg"),
            ("ಮರವಿರುತ್ತದೆ", "|ಇರು+v+npst.3sn"),
            ("ಮರವಿರುವುದಿಲ್ಲ", "|ಇರು+v+npst.neg"),
            ("ಮರವಿಲ್ಲ", "|ಇರು+v+neg"),
            ("ಮರವಿದ್ದ", "|ಇರು+v+rel.past"),
            ("ಮರವಿಲ್ಲದ", "|ಇರು+v+rel.neg"),
            ("ಮರವಿಲ್ಲದಂತೆ", "|ಇರು+v+rel.neg+sim"),
            ("ಮರವಿಲ್ಲದಿದ್ದರೆ", "|ಇರು+v+neg.cp|ಇರು+v+cond"),
            ("ಮರವಿದ್ದರೆ", "|ಇರು+v+cond"),
            ("ಮರವಿದ್ದರೂ", "|ಇರು+v+conc"),
            ("ಮರವಿದ್ದಾಗ", "|ಇರು+v+when"),
            ("ಮರವಿರುವಂತೆ", "|ಇರು+v+sim"),
            ("ಮರದಂತಿದೆ", "+sim|ಇರು+v+pres.3sn"),
            ("ಮರಗಳಂತಾಯಿತು", "+pl+sim|ಆಗು+v+past.3sn"),
            ("ಮರವಿರಬಹುದು", "|ಇರು+v+perm"),
            ("ಮರವಿರಬೇಕು", "|ಇರು+v+deb"),
            ("ಮರವಿರುವುದು", "|ಇರು+v+vn"),
            ("ಮರವಿರುವುದರಿಂದ", "|ಇರು+v+vn+ins"),
        ] {
            assert!(has(&forms, text, tags), "{text} {tags}");
        }
        assert!(!forms.iter().any(|f| f.text == "ಮರವಿದ್ದೇನೆ"));
    }

    #[test]
    fn words_joined_to_a_noun() {
        for (stem, declension, text, tags) in [
            ("ಮರ", Declension::Tree, "ಮರವೊಂದು", "|ಒಂದು+num"),
            ("ಮರ", Declension::Tree, "ಮರವೊಂದನ್ನು", "|ಒಂದು+num+acc"),
            ("ಮರ", Declension::Tree, "ಮರವುಳ್ಳ", "|ಉಳ್ಳ+adj"),
            ("ಮರ", Declension::Tree, "ಮರಗಳೆಲ್ಲ", "+pl|ಎಲ್ಲ+pron"),
            ("ಮರ", Declension::Tree, "ಮರಗಳುಂಟು", "+pl|ಉಂಟು+v"),
            ("ಮರ", Declension::Tree, "ಮರವನ್ನಾಗಿ", "+acc|ಆಗು+v+cp"),
            ("ಮರ", Declension::Tree, "ಮರವೊಂದಕ್ಕೆ", "|ಒಂದು+num+dat"),
            ("ಮರ", Declension::Tree, "ಮರವೊಂದರ", "|ಒಂದು+num+gen"),
            ("ಮರ", Declension::Tree, "ಮರಗಳೆಲ್ಲಾ", "+pl|ಎಲ್ಲ+pron"),
            ("ಮರ", Declension::Tree, "ಮರವೇನು", "|ಏನು+pron"),
            ("ಮರ", Declension::Tree, "ಮರವನ್ನುಂಟು", "+acc|ಉಂಟು+v"),
            ("ಮರ", Declension::Tree, "ಮರಗಳನ್ನೆಲ್ಲ", "+pl+acc|ಎಲ್ಲ+pron"),
            ("ಮರ", Declension::Tree, "ಮರಗಳನ್ನೆಲ್ಲಾ", "+pl+acc|ಎಲ್ಲ+pron"),
            (
                "ಮರ",
                Declension::Tree,
                "ಮರವನ್ನೊಳಗೊಂಡ",
                "+acc|ಒಳಗೊಳ್ಳು+v+rel.past",
            ),
            ("ಮರ", Declension::Tree, "ಮರಗಳಿಗೆಲ್ಲಾ", "+pl+dat|ಎಲ್ಲ+pron"),
            ("ಮರ", Declension::Tree, "ಮರದಲ್ಲೆಲ್ಲ", "+loc|ಎಲ್ಲ+pron"),
            ("ಮರ", Declension::Tree, "ಮರದಲ್ಲೆಲ್ಲಾ", "+loc|ಎಲ್ಲ+pron"),
            ("ಮರ", Declension::Tree, "ಮರದಂಥ", "+like"),
            ("ಮರ", Declension::Tree, "ಮರದಾದ್ಯಂತ", "+through"),
            ("ಮರ", Declension::Tree, "ಮರದವರೆಗೂ", "+term+also"),
            ("ಮರ", Declension::Tree, "ಮರಗಳಿಗೆಲ್ಲ", "+pl+dat|ಎಲ್ಲ+pron"),
            ("ಮರ", Declension::Tree, "ಮರಗಳಲ್ಲೊಂದು", "+pl+loc|ಒಂದು+num"),
            ("ಮರ", Declension::Tree, "ಮರದಲ್ಲಿಯ", "+loc+attr"),
            ("ಮರ", Declension::Tree, "ಮರದತ್ತ", "+toward"),
            ("ಮರ", Declension::Tree, "ಮರದೊಡನೆ", "+soc"),
            ("ಮರ", Declension::Tree, "ಮರದವರೆಗಿನ", "+term+attr"),
            ("ಮನೆ", Declension::House, "ಮನೆಯೊಂದರಲ್ಲಿ", "|ಒಂದು+num+loc"),
            ("ಮನೆ", Declension::House, "ಮನೆಯೊಳಗಿನ", "+in+attr"),
            ("ಕಾಡು", Declension::Forest, "ಕಾಡಿನತ್ತ", "+toward"),
            ("ಕಾಡು", Declension::Forest, "ಕಾಡೊಂದು", "|ಒಂದು+num"),
            ("ಹುಡುಗ", Declension::Boy, "ಹುಡುಗನೊಬ್ಬ", "|ಒಬ್ಬ+pron"),
            ("ಹುಡುಗ", Declension::Boy, "ಹುಡುಗರೊಬ್ಬರು", "+pl|ಒಬ್ಬರು+pron"),
            (
                "ಹುಡುಗ",
                Declension::Boy,
                "ಹುಡುಗರಲ್ಲೊಬ್ಬರು",
                "+pl+loc|ಒಬ್ಬರು+pron",
            ),
            ("ಬ್ಯಾಂಕ್", Declension::Loan, "ಬ್ಯಾಂಕೊಂದು", "|ಒಂದು+num"),
            ("ಬ್ಯಾಂಕ್", Declension::Loan, "ಬ್ಯಾಂಕ್ನೊಂದಿಗಿನ", "+soc+attr"),
        ] {
            assert!(
                has(&noun_forms(stem, declension), text, tags),
                "{text} {tags}"
            );
        }
        let wrong = ["ಮರಗಳೊಂದು", "ಮರಗಳೊಬ್ಬರು", "ಮರದಲ್ಲಿಯೊಂದು", "ಹುಡುಗನೊಂದು", "ಹುಡುಗವೊಂದು"];
        for (stem, declension) in [("ಮರ", Declension::Tree), ("ಹುಡುಗ", Declension::Boy)]
        {
            let forms = noun_forms(stem, declension);
            assert!(!forms.iter().any(|f| wrong.contains(&f.text.as_str())));
        }
        assert!(
            !noun_forms("ಆಕೆ", Declension::She)
                .iter()
                .any(|f| f.text == "ಆಕೆಯೊಂದು")
        );
    }

    #[test]
    fn joined_words_take_their_own_endings() {
        for (stem, declension, text, tags) in [
            ("ಮರ", Declension::Tree, "ಮರವೊಂದರಿಂದ", "|ಒಂದು+num+ins"),
            ("ಮರ", Declension::Tree, "ಮರವೊಂದರಲ್ಲಿನ", "|ಒಂದು+num+loc+attr"),
            ("ಮರ", Declension::Tree, "ಮರವೊಂದನ್ನೂ", "|ಒಂದು+num+acc+also"),
            ("ಮರ", Declension::Tree, "ಮರವೊಂದಿದೆ", "|ಒಂದು+num|ಇರು+v+pres.3sn"),
            (
                "ಮರ",
                Declension::Tree,
                "ಮರಗಳಲ್ಲೊಂದಾದ",
                "+pl+loc|ಒಂದು+num|ಆಗು+v+rel.past",
            ),
            ("ಮರ", Declension::Tree, "ಮರದೊಂದಿಗೂ", "+soc+also"),
            (
                "ಮರ",
                Declension::Tree,
                "ಮರಗಳನ್ನೊಳಗೊಂಡಿದೆ",
                "+pl+acc|ಒಳಗೊಳ್ಳು+v+cp|ಇರು+v+pres.3sn",
            ),
            (
                "ಮರ",
                Declension::Tree,
                "ಮರಕ್ಕೊಳಪಟ್ಟಿತ್ತು",
                "+dat|ಒಳಪಡು+v+cp|ಇರು+v+past.3sn",
            ),
            ("ಮರ", Declension::Tree, "ಮರವೇನೂ", "|ಏನು+pron+also"),
            ("ಮರ", Declension::Tree, "ಮರವೇನಲ್ಲ", "|ಏನು+pron|ಅಲ್ಲ+v+neg"),
            ("ಮರ", Declension::Tree, "ಮರವೇನೆಂದರೆ", "|ಏನು+pron|ಎನ್ನು+v+cond"),
            (
                "ಮರ",
                Declension::Tree,
                "ಮರಗಳುಂಟಾದವು",
                "+pl|ಉಂಟಾಗು+v+past.3pn",
            ),
            ("ಮರ", Declension::Tree, "ಮರವುಂಟಾದರೆ", "|ಉಂಟಾಗು+v+cond"),
            (
                "ಮರ",
                Declension::Tree,
                "ಮರವನ್ನುಂಟುಮಾಡುವ",
                "+acc|ಉಂಟುಮಾಡು+v+rel.npst",
            ),
            (
                "ಮರ",
                Declension::Tree,
                "ಮರವಾದುದೆಂದರೆ",
                "|ಆಗು+v+vn.past|ಎನ್ನು+v+cond",
            ),
            (
                "ಮರ",
                Declension::Tree,
                "ಮರವಾದದ್ದಲ್ಲ",
                "|ಆಗು+v+vn.past|ಅಲ್ಲ+v+neg",
            ),
            ("ಮರ", Declension::Tree, "ಮರವಾಗುವುದುಂಟು", "|ಆಗು+v+vn|ಉಂಟು+v"),
            (
                "ಮರ",
                Declension::Tree,
                "ಮರವಾಗಬಹುದಾದ",
                "|ಆಗು+v+perm|ಆಗು+v+rel.past",
            ),
            (
                "ಮರ",
                Declension::Tree,
                "ಮರವಾಗಿರುವುದಕ್ಕೆ",
                "|ಆಗು+v+cp|ಇರು+v+vn+dat",
            ),
            ("ಮರ", Declension::Tree, "ಮರವಿರುವುದನ್ನು", "|ಇರು+v+vn+acc"),
            (
                "ಮರ",
                Declension::Tree,
                "ಮರವನ್ನುಂಟುಮಾಡದೆ",
                "+acc|ಉಂಟುಮಾಡು+v+neg.cp",
            ),
            (
                "ಮರ",
                Declension::Tree,
                "ಮರವನ್ನುಂಟುಮಾಡಿದರೆ",
                "+acc|ಉಂಟುಮಾಡು+v+cond",
            ),
            (
                "ಮರ",
                Declension::Tree,
                "ಮರವನ್ನುಂಟುಮಾಡುತ್ತಿರುವ",
                "+acc|ಉಂಟುಮಾಡು+v+simul|ಇರು+v+rel.npst",
            ),
            ("ಮರ", Declension::Tree, "ಮರವಿಲ್ಲದೆಯೇ", "|ಇರು+v+neg.cp+emph"),
            ("ಮರ", Declension::Tree, "ಮರವಿಲ್ಲದೆಯೂ", "|ಇರು+v+neg.cp+also"),
            (
                "ಮರ",
                Declension::Tree,
                "ಮರವಿಲ್ಲದಿದ್ದರೂ",
                "|ಇರು+v+neg.cp|ಇರು+v+conc",
            ),
            ("ಹುಡುಗ", Declension::Boy, "ಹುಡುಗನೊಬ್ಬನಿಗೆ", "|ಒಬ್ಬ+pron+dat"),
            (
                "ಹುಡುಗ",
                Declension::Boy,
                "ಹುಡುಗರೊಬ್ಬರನ್ನು",
                "+pl|ಒಬ್ಬರು+pron+acc",
            ),
            (
                "ಹುಡುಗ",
                Declension::Boy,
                "ಹುಡುಗರಲ್ಲೊಬ್ಬನಾದ",
                "+pl+loc|ಒಬ್ಬ+pron|ಆಗು+v+rel.past",
            ),
        ] {
            assert!(
                has(&noun_forms(stem, declension), text, tags),
                "{text} {tags}"
            );
        }
        let tree = noun_forms("ಮರ", Declension::Tree);
        assert!(!tree.iter().any(|f| f.text == "ಮರವನ್ನುಂಟುಮಾಡಬಹುದೆಂದು"));
        let forms = noun_forms("ಮರ", Declension::Tree);
        for wrong in ["ಮರವೊಂದುನಿಂದ", "ಮರವೊಂದವನ್ನು", "ಮರಗಳೊಂದರಿಂದ", "ಮರವೇನುಗಳು", "ಮರವೊಬ್ಬನಿಗೆ"]
        {
            assert!(!forms.iter().any(|f| f.text == wrong), "{wrong}");
        }
    }

    #[test]
    fn rare_predicate_forms_are_not_fused() {
        let forms = noun_forms("ಮರ", Declension::Tree);
        assert!(forms.iter().any(|f| f.text == "ಮರವಾಗುತ್ತದೆ"));
        assert!(forms.iter().any(|f| f.text == "ಮರವಾಗುತ್ತಿದೆ"));
        assert!(
            !forms
                .iter()
                .any(|f| f.text == "ಮರವಾಗುತ್ತೀರಿ" || f.text == "ಮರವಾಗಿದ್ದೀಯೆ")
        );
    }
}
