use kmp_domain::language::is_word_character;

/// The most names one entry is read to mention: a long document is not a hub
/// of everything it lists.
const MAX_NAMES: usize = 64;

/// The longest first line, in characters, that reads as a title.
const TITLE_LENGTH: usize = 90;

/// The words a name may hold between two capitalised ones (`Bank of
/// England`, `Juana de Arco`), at most two in a row.
const CONNECTIVES: &[&str] = &[
    "of", "the", "de", "la", "las", "los", "el", "von", "van", "di", "du", "del", "al",
];
const MAX_CONNECTIVES: usize = 2;

/// Words capitalised because they open a sentence, never because they name:
/// function words, auxiliaries and greetings. Ones people are called too
/// (`Will`, `May`) are left out. Ascending.
const SENTENCE_OPENERS: &[&str] = &[
    "a",
    "about",
    "above",
    "además",
    "after",
    "again",
    "ahora",
    "al",
    "algo",
    "alguien",
    "alguna",
    "alguno",
    "all",
    "also",
    "although",
    "always",
    "ambos",
    "an",
    "and",
    "antes",
    "any",
    "anyway",
    "aquel",
    "aquella",
    "aquí",
    "are",
    "as",
    "así",
    "at",
    "aunque",
    "ayer",
    "aún",
    "because",
    "been",
    "before",
    "being",
    "below",
    "between",
    "bien",
    "both",
    "but",
    "by",
    "cada",
    "can",
    "casi",
    "como",
    "con",
    "could",
    "cual",
    "cualquier",
    "cuando",
    "cuál",
    "cuándo",
    "cómo",
    "de",
    "dear",
    "del",
    "desde",
    "después",
    "did",
    "do",
    "does",
    "donde",
    "durante",
    "during",
    "dónde",
    "e",
    "each",
    "either",
    "el",
    "ella",
    "ellas",
    "ellos",
    "else",
    "en",
    "entonces",
    "entre",
    "era",
    "eran",
    "eres",
    "es",
    "esa",
    "esas",
    "ese",
    "eso",
    "esos",
    "esta",
    "estaba",
    "estamos",
    "estas",
    "este",
    "estos",
    "estoy",
    "está",
    "están",
    "even",
    "ever",
    "every",
    "few",
    "finally",
    "first",
    "for",
    "from",
    "fue",
    "fueron",
    "further",
    "gracias",
    "great",
    "ha",
    "había",
    "hace",
    "hacia",
    "had",
    "han",
    "has",
    "hasta",
    "have",
    "having",
    "hay",
    "he",
    "hello",
    "hemos",
    "her",
    "here",
    "hey",
    "hi",
    "his",
    "hmm",
    "hola",
    "how",
    "however",
    "hoy",
    "i",
    "if",
    "igual",
    "im",
    "in",
    "incluso",
    "into",
    "is",
    "it",
    "its",
    "just",
    "la",
    "las",
    "last",
    "later",
    "le",
    "least",
    "les",
    "less",
    "let",
    "lets",
    "lo",
    "los",
    "luego",
    "many",
    "maybe",
    "me",
    "mi",
    "mientras",
    "mis",
    "more",
    "moreover",
    "most",
    "much",
    "mucho",
    "muchos",
    "must",
    "muy",
    "my",
    "más",
    "nada",
    "nadie",
    "neither",
    "never",
    "next",
    "ni",
    "ninguna",
    "ninguno",
    "no",
    "nobody",
    "none",
    "nor",
    "nos",
    "nosotros",
    "not",
    "nothing",
    "now",
    "nuestra",
    "nuestro",
    "nunca",
    "o",
    "of",
    "off",
    "ok",
    "okay",
    "on",
    "once",
    "one",
    "only",
    "or",
    "other",
    "others",
    "otherwise",
    "otra",
    "otras",
    "otro",
    "otros",
    "our",
    "out",
    "over",
    "overall",
    "own",
    "para",
    "perhaps",
    "pero",
    "please",
    "poco",
    "por",
    "porque",
    "primero",
    "pues",
    "que",
    "quien",
    "quién",
    "qué",
    "rather",
    "really",
    "same",
    "say",
    "sea",
    "second",
    "see",
    "segundo",
    "según",
    "ser",
    "several",
    "shall",
    "she",
    "should",
    "si",
    "sido",
    "siempre",
    "sin",
    "since",
    "so",
    "sobre",
    "solo",
    "some",
    "something",
    "sometimes",
    "son",
    "soon",
    "still",
    "su",
    "such",
    "sure",
    "sus",
    "sí",
    "sólo",
    "también",
    "tampoco",
    "te",
    "tenemos",
    "tengo",
    "than",
    "thank",
    "thanks",
    "that",
    "the",
    "their",
    "then",
    "there",
    "therefore",
    "these",
    "they",
    "this",
    "those",
    "though",
    "through",
    "thus",
    "tiene",
    "tienen",
    "to",
    "toda",
    "todas",
    "todavía",
    "todo",
    "todos",
    "together",
    "too",
    "tras",
    "tu",
    "tus",
    "tú",
    "u",
    "un",
    "una",
    "unas",
    "under",
    "unos",
    "until",
    "up",
    "upon",
    "us",
    "usted",
    "vale",
    "vamos",
    "varias",
    "varios",
    "very",
    "via",
    "was",
    "we",
    "well",
    "were",
    "what",
    "whatever",
    "when",
    "whenever",
    "where",
    "whether",
    "which",
    "while",
    "who",
    "whose",
    "why",
    "with",
    "within",
    "without",
    "would",
    "y",
    "ya",
    "yeah",
    "yes",
    "yet",
    "yo",
    "you",
    "your",
    "yours",
];

/// The names an entry's text says, and the one it is about.
///
/// A name is a run of capitalised words or numbers, read without a model or
/// a list of known names, folded to lowercase words. The entry's subject is
/// its title (a short first line over more text) or the name its text opens
/// with.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EntryMentions {
    /// Ascending, each once.
    names: Vec<String>,
    subject: Option<String>,
}

impl EntryMentions {
    pub fn read(text: &str) -> Self {
        let text = text.trim_start();
        let mut names = Vec::new();
        let mut opening = None;
        for (at, name) in NameRuns::new(text) {
            if at == 0 {
                opening = Some(name.clone());
            }
            if !names.contains(&name) {
                names.push(name);
                if names.len() == MAX_NAMES {
                    break;
                }
            }
        }
        names.sort();
        Self {
            subject: title_of(text).or(opening),
            names,
        }
    }

    /// Rebuilds the mentions an index holds, from [`Self::held`]'s triples in
    /// ascending order of name.
    pub fn from_held(held: impl IntoIterator<Item = (String, bool, bool)>) -> Self {
        let mut mentions = Self::default();
        for (name, said, subject) in held {
            if subject {
                mentions.subject = Some(name.clone());
            }
            if said {
                mentions.names.push(name);
            }
        }
        mentions
    }

    /// Rebuilds mentions a row held.
    pub(super) fn from_parts(names: Vec<String>, subject: Option<String>) -> Self {
        Self { names, subject }
    }

    pub fn names(&self) -> &[String] {
        &self.names
    }

    pub fn subject(&self) -> Option<&str> {
        self.subject.as_deref()
    }

    /// Every name the entry holds, each once: whether it says it, and
    /// whether it is its subject.
    pub fn held(&self) -> impl Iterator<Item = (&str, bool, bool)> {
        let subject = self.subject();
        self.names
            .iter()
            .map(move |name| (name.as_str(), true, subject == Some(name)))
            .chain(
                subject
                    .filter(|subject| {
                        self.names
                            .binary_search_by(|name| name.as_str().cmp(subject))
                            .is_err()
                    })
                    .map(|subject| (subject, false, true)),
            )
    }
}

/// What an entry is about: its title, or the name its text opens with.
pub(super) fn subject_of(text: &str) -> Option<String> {
    let text = text.trim_start();
    title_of(text).or_else(|| {
        NameRuns::new(text)
            .next()
            .filter(|(at, _)| *at == 0)
            .map(|(_, name)| name)
    })
}

/// The subject a title line names, its parenthetical left out.
fn title_of(text: &str) -> Option<String> {
    let (title, rest) = text.split_once('\n')?;
    if rest.trim().is_empty() || title.chars().count() >= TITLE_LENGTH {
        return None;
    }
    let mut depth = 0usize;
    let title = title
        .chars()
        .filter(|character| match character {
            '(' => {
                depth += 1;
                false
            }
            ')' => {
                depth = depth.saturating_sub(1);
                false
            }
            _ => depth == 0,
        })
        .collect::<String>();
    Some(fold_name(&title)).filter(|name| !name.is_empty())
}

/// A name as it is compared: possessives off, lowercase, its words alone.
pub(super) fn fold_name(name: &str) -> String {
    name_words(name)
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join(" ")
}

/// The words of a text as names are compared, a possessive's `s` left out.
pub(super) fn name_words(text: &str) -> impl Iterator<Item = &str> {
    let mut start = 0;
    let mut possessive = false;
    text.char_indices()
        .filter(|(_, character)| !is_word_character(*character))
        .map(|(at, character)| (at, character.len_utf8(), matches!(character, '\'' | '’')))
        .chain(std::iter::once((text.len(), 0, false)))
        .filter_map(move |(at, length, apostrophe)| {
            let word = &text[start..at];
            let owned = std::mem::replace(&mut possessive, apostrophe);
            let follows = start > 0;
            start = at + length;
            (!word.is_empty() && !(owned && follows && word == "s")).then_some(word)
        })
}

pub(super) fn is_capitalised(word: &str) -> bool {
    word.chars()
        .next()
        .is_some_and(|first| first.is_uppercase() || first.is_numeric())
}

/// The runs of capitalised words of a text, in order, with where each began.
struct NameRuns<'t> {
    text: &'t str,
    words: std::iter::Peekable<Box<dyn Iterator<Item = (usize, &'t str)> + 't>>,
}

impl<'t> NameRuns<'t> {
    fn new(text: &'t str) -> Self {
        Self {
            text,
            words: (Box::new(written_words(text)) as Box<dyn Iterator<Item = (usize, &'t str)>>)
                .peekable(),
        }
    }

    /// Whether only spaces stand between two words.
    fn adjoins(&self, end: usize, next: usize) -> bool {
        self.text[end..next].chars().all(char::is_whitespace)
    }
}

impl Iterator for NameRuns<'_> {
    type Item = (usize, String);

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            let (start, first) = self.words.find(|(_, word)| is_capitalised(word))?;
            let mut run = vec![first];
            let mut end = start + first.len();
            let mut between = Vec::new();
            while !ends_a_sentence(run[run.len() - 1]) || !between.is_empty() {
                let Some(&(at, word)) = self.words.peek() else {
                    break;
                };
                if !self.adjoins(end, at) {
                    break;
                }
                if is_capitalised(word) {
                    run.append(&mut between);
                    run.push(word);
                } else if CONNECTIVES.contains(&word) && between.len() < MAX_CONNECTIVES {
                    between.push(word);
                } else {
                    break;
                }
                end = at + word.len();
                self.words.next();
            }
            let opener = |word: &&&str| {
                SENTENCE_OPENERS
                    .binary_search(&word.trim_end_matches(['.', '-']).to_lowercase().as_str())
                    .is_ok()
            };
            let openers = run.iter().take_while(opener).count();
            let name = fold_name(&run[openers..].join(" "));
            let length = name.chars().count();
            let number = name.chars().all(char::is_numeric);
            if length >= if number { 4 } else { 3 } {
                // A run that lost an opener does not open the text with a name.
                let at = if openers == 0 { start } else { start + 1 };
                return Some((at, name));
            }
        }
    }
}

/// A word that closes its sentence: `Rome.`, but neither `St.` nor `U.S.`.
fn ends_a_sentence(word: &str) -> bool {
    word.strip_suffix('.')
        .is_some_and(|stem| stem.chars().count() > 3 && !stem.contains('.'))
}

/// The words of a text as written, with the marks a name may hold inside.
fn written_words(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let held = |character: char| {
        is_word_character(character) || matches!(character, '_' | '\'' | '’' | '&' | '.' | '-')
    };
    let mut rest = 0;
    std::iter::from_fn(move || {
        let start = rest + text[rest..].find(char::is_alphanumeric)?;
        let length = text[start..]
            .find(|character| !held(character))
            .unwrap_or(text.len() - start);
        rest = start + length;
        Some((start, &text[start..rest]))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(text: &str) -> Vec<String> {
        EntryMentions::read(text).names
    }

    #[test]
    fn the_openers_are_searched_in_order() {
        assert!(SENTENCE_OPENERS.is_sorted());
    }

    #[test]
    fn a_name_is_a_run_of_capitalised_words() {
        assert_eq!(
            names("The Bank of England hired Juana de Arco in 1998, near St. John's Wood."),
            ["1998", "bank of england", "juana de arco", "st john wood"]
        );
    }

    #[test]
    fn a_sentence_ends_a_name_and_its_opener_is_not_one() {
        assert_eq!(names("He lived in Rome. Later Paris."), ["paris", "rome"]);
        assert_eq!(names("When it rains, they wait."), Vec::<String>::new());
        assert_eq!(names("Can you help? También vino Ana."), ["ana"]);
    }

    #[test]
    fn the_subject_is_the_title_or_the_opening_name() {
        let titled = EntryMentions::read("Boudica (film)\nA 2003 film by Bill Anderson.");
        assert_eq!(titled.subject(), Some("boudica"));
        let opening = EntryMentions::read("Bill Anderson directed Boudica.");
        assert_eq!(opening.subject(), Some("bill anderson"));
        assert_eq!(EntryMentions::read("We met Bill Anderson.").subject(), None);
        assert_eq!(EntryMentions::read("The Rhine is long.").subject(), None);
    }

    #[test]
    fn each_name_is_held_once_with_its_roles() {
        let read = EntryMentions::read("late notes\nBill met Ana.");
        assert_eq!(
            read.held().collect::<Vec<_>>(),
            [
                ("ana", true, false),
                ("bill", true, false),
                ("late notes", false, true)
            ]
        );
    }

    #[test]
    fn text_in_any_script_is_read_without_failing() {
        for text in ["", "’s", "é", "东京 Tokyo", "'s 's", "A\n", "«Ángel»’s"] {
            let _ = EntryMentions::read(text);
        }
        assert_eq!(names("Vino Ángela Ruiz."), ["vino ángela ruiz"]);
    }
}
