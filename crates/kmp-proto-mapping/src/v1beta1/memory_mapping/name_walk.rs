use std::collections::BTreeMap;

use super::entry_mentions::{is_capitalised, name_words};
use super::name_directory::NameDirectory;
use super::name_holders::NameHolders;

/// The longest name a question is searched for, in words.
const MAX_NAME_WORDS: usize = 8;
/// How much more an entry holds the name it is about than one it says.
const SUBJECT_WEIGHT: f64 = 3.0;
/// The heat that starts on the best matched entries; the names the question
/// says start with [`NAMED_HEAT`] each, shared among their holders.
const MATCHED_HEAT: f64 = 0.3;
const NAMED_HEAT: f64 = 2.0;
/// The heat kernel `Σ tᵏ/k! · Pᵏ`: how far heat spreads, and the steps that
/// carry all but a few hundredths of it.
const SPREAD: f64 = 4.0;
const STEPS: u32 = 8;

/// Follows names from what a question says to the entries that hold the rest
/// of its answer.
///
/// Asked "when did the director of Boudica die?", the words reach the entry
/// about Boudica; it says who directed it, and that name is the subject of
/// another entry the question shares no word with. The walk spreads heat
/// over entries and the names they hold, starting from the names the
/// question says and the entries its words matched, and ranks the entries by
/// the heat that reaches them (the heat kernel of the graph).
///
/// It walks only when the question says the name of an entry, and only
/// through names few entries hold, so it reads a neighbourhood and never the
/// about. Nothing is learned and nothing is drawn: equal names give equal
/// heat, to the bit.
pub(super) struct NameWalk<'d> {
    directory: &'d dyn NameDirectory,
    holders: BTreeMap<String, NameHolders>,
}

/// One entry of the neighbourhood: the names it holds that link, by index,
/// each with its weight.
#[derive(Default)]
struct Place {
    names: Vec<(usize, f64)>,
    held: f64,
}

impl<'d> NameWalk<'d> {
    pub(super) fn new(directory: &'d dyn NameDirectory) -> Self {
        Self {
            directory,
            holders: BTreeMap::new(),
        }
    }

    /// The entries the names lead to, warmest first, each with the name that
    /// carried most heat to it; none when the question names no entry.
    /// `matched` is the entries the question's words matched, best first.
    pub(super) fn entries(
        mut self,
        question: &str,
        matched: &[String],
    ) -> Result<Vec<(String, String)>, String> {
        let named = self.named_in(question)?;
        let mut leads = false;
        for name in &named {
            leads |= self.holders_of(name)?.is_a_subject();
        }
        if !leads {
            return Ok(Vec::new());
        }
        // One hop: the entries of the names said, then those of every name
        // the entries at hand hold.
        let mut scope = Vec::new();
        let mut index = BTreeMap::new();
        let mut join = |scope: &mut Vec<String>, entry: &String| {
            index.entry(entry.clone()).or_insert_with(|| {
                scope.push(entry.clone());
                scope.len() - 1
            });
        };
        for entry in matched {
            join(&mut scope, entry);
        }
        for name in &named {
            for entry in self.holders_of(name)?.followed.clone() {
                join(&mut scope, &entry);
            }
        }
        for at in 0..scope.len() {
            let mentions = self.directory.mentions(&scope[at])?;
            for (name, _, _) in mentions.held() {
                let holders = self.holders_of(name)?;
                if holders.links() {
                    for entry in holders.followed.clone() {
                        join(&mut scope, &entry);
                    }
                }
            }
        }
        let (places, names) = self.places(&scope)?;
        let index_of = |name: &String| names.iter().position(|(held, _)| held == name);

        let mut entry_heat = vec![0.0; scope.len()];
        let ranks = (1..=matched.len()).map(|rank| 1.0 / rank as f64);
        let total = ranks.clone().sum::<f64>();
        for (entry, rank) in matched.iter().zip(ranks) {
            entry_heat[index[entry]] += MATCHED_HEAT * rank / total;
        }
        let mut name_heat = vec![0.0; names.len()];
        for name in &named {
            if let Some(at) = index_of(name) {
                name_heat[at] += NAMED_HEAT / self.holders_of(name)?.entries.max(1) as f64;
            }
        }
        let mut heat = entry_heat.clone();
        // The most heat one name brought each entry, and which name.
        let mut carried = vec![(0.0, None); scope.len()];
        let mut share = 1.0;
        for step in 1..=STEPS {
            share *= SPREAD / f64::from(step);
            let mut next_names = vec![0.0; names.len()];
            let mut next_entries = vec![0.0; scope.len()];
            for (at, place) in places.iter().enumerate() {
                for &(name, weight) in &place.names {
                    next_names[name] += entry_heat[at] * weight / place.held;
                    let brought = name_heat[name] * weight / names[name].1;
                    next_entries[at] += brought;
                    if share * brought > carried[at].0 {
                        carried[at] = (share * brought, Some(name));
                    }
                }
            }
            for (total, step) in heat.iter_mut().zip(&next_entries) {
                *total += share * step;
            }
            (entry_heat, name_heat) = (next_entries, next_names);
        }
        let mut warmest = (0..scope.len())
            .filter_map(|at| Some((heat[at], at, carried[at].1?)))
            .collect::<Vec<_>>();
        warmest.sort_by(|left, right| {
            right
                .0
                .total_cmp(&left.0)
                .then_with(|| scope[left.1].cmp(&scope[right.1]))
        });
        Ok(warmest
            .into_iter()
            .map(|(_, at, name)| (scope[at].clone(), names[name].0.clone()))
            .collect())
    }

    /// The names every entry of the scope holds, and every such name with
    /// the weight all its holders give it in the whole about.
    #[allow(clippy::type_complexity)]
    fn places(&mut self, scope: &[String]) -> Result<(Vec<Place>, Vec<(String, f64)>), String> {
        let mut names = Vec::new();
        let mut index = BTreeMap::new();
        let mut places = Vec::with_capacity(scope.len());
        for entry in scope {
            let mut place = Place::default();
            for (name, said, subject) in self.directory.mentions(entry)?.held() {
                let holders = self.holders_of(name)?;
                if !holders.links() {
                    continue;
                }
                let all = holders.mentions as f64 + SUBJECT_WEIGHT * holders.subjects as f64;
                let at = *index.entry(name.to_string()).or_insert_with(|| {
                    names.push((name.to_string(), all));
                    names.len() - 1
                });
                let weight =
                    f64::from(u8::from(said)) + SUBJECT_WEIGHT * f64::from(u8::from(subject));
                place.held += weight;
                place.names.push((at, weight));
            }
            places.push(place);
        }
        Ok((places, names))
    }

    fn holders_of(&mut self, name: &str) -> Result<&NameHolders, String> {
        if !self.holders.contains_key(name) {
            let holders = self.directory.holders(name)?;
            self.holders.insert(name.to_string(), holders);
        }
        Ok(&self.holders[name])
    }

    /// The names of the about the question says, the longest at each word.
    /// One of its words must be capitalised or a number, and a lone first
    /// word is only how a sentence begins.
    fn named_in(&mut self, question: &str) -> Result<Vec<String>, String> {
        let words = name_words(question).collect::<Vec<_>>();
        let mut named = Vec::new();
        let mut at = 0;
        while at < words.len() {
            let mut found = None;
            for length in (1..=MAX_NAME_WORDS.min(words.len() - at)).rev() {
                let said = &words[at..at + length];
                if (length == 1 && at == 0) || !said.iter().any(|word| is_capitalised(word)) {
                    continue;
                }
                let name = said
                    .iter()
                    .map(|word| word.to_lowercase())
                    .collect::<Vec<_>>()
                    .join(" ");
                if self.holders_of(&name)?.links() {
                    found = Some((name, length));
                    break;
                }
            }
            match found {
                Some((name, length)) => {
                    if !named.contains(&name) {
                        named.push(name);
                    }
                    at += length;
                }
                None => at += 1,
            }
        }
        Ok(named)
    }
}

#[cfg(test)]
mod tests {
    use kmp_proto::v1beta1::MemoryEvidence;

    use super::super::named_entries::NamedEntries;
    use super::*;

    fn walk(entries: &[(&str, &str)], question: &str, matched: &[&str]) -> Vec<(String, String)> {
        let items = entries
            .iter()
            .map(|(id, text)| MemoryEvidence {
                id: format!("entry:{id}"),
                text: (*text).to_string(),
                ..MemoryEvidence::default()
            })
            .collect::<Vec<_>>();
        let matched = matched
            .iter()
            .map(|id| format!("entry:{id}"))
            .collect::<Vec<_>>();
        NameWalk::new(&NamedEntries::read(&items))
            .entries(question, &matched)
            .expect("in memory")
    }

    const FILMS: &[(&str, &str)] = &[
        ("film", "Boudica\nA 2003 film directed by Bill Anderson."),
        ("director", "Bill Anderson\nBorn in Leeds, he died in 2017."),
        ("city", "Leeds\nA city in Yorkshire."),
        ("other", "We drank tea with Marta Ruiz."),
    ];

    #[test]
    fn a_name_leads_to_an_entry_the_question_shares_no_word_with() {
        let reached = walk(FILMS, "When did the director of Boudica die?", &["film"]);
        let ids = reached
            .iter()
            .map(|(id, _)| id.as_str())
            .collect::<Vec<_>>();
        assert_eq!(&ids[..2], ["entry:film", "entry:director"]);
        assert_eq!(reached[1].1, "bill anderson");
        assert!(!ids.contains(&"entry:other"));
    }

    #[test]
    fn a_question_that_names_no_entry_walks_nowhere() {
        assert!(walk(FILMS, "when did the director die?", &["film"]).is_empty());
        assert!(walk(FILMS, "Who met Marta Ruiz?", &["other"]).is_empty());
    }

    #[test]
    fn a_name_many_entries_are_about_leads_nowhere() {
        let ids = (0..9).map(|at| format!("e{at}")).collect::<Vec<_>>();
        let entries = ids
            .iter()
            .map(|id| (id.as_str(), "Nova\nAnother note."))
            .collect::<Vec<_>>();
        assert!(walk(&entries, "What is Nova?", &["e0"]).is_empty());
        assert!(!walk(&entries[..8], "What is Nova?", &["e0"]).is_empty());
    }

    #[test]
    fn the_order_of_the_entries_read_changes_nothing() {
        let mut turned = FILMS.to_vec();
        turned.reverse();
        let question = "When did the director of Boudica die?";
        assert_eq!(
            walk(FILMS, question, &["film", "city"]),
            walk(&turned, question, &["film", "city"])
        );
    }
}
