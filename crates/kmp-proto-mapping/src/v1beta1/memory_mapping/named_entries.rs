use std::collections::HashMap;

use kmp_proto::v1beta1::MemoryEvidence;

use super::entry_mentions::{EntryMentions, fold_name, is_capitalised, name_words, subject_of};
use super::name_directory::NameDirectory;
use super::name_holders::{NAME_HUB, NameHolders};

/// One entry that holds a name: its place, whether it says the name, and
/// whether it is about it.
type Holder = (u32, bool, bool);

/// The names of the entries an ask read, when no index holds them.
#[derive(Debug, Default)]
pub(super) struct NamedEntries {
    entries: Vec<(String, EntryMentions)>,
    places: HashMap<String, u32>,
    holders: HashMap<String, Vec<Holder>>,
}

impl NamedEntries {
    /// Whether the question may say what some entry is about: the cheap
    /// reading before every name of the about is read.
    pub(super) fn may_answer(question: &str, candidates: &[MemoryEvidence]) -> bool {
        let said = format!(" {} ", fold_name(question));
        name_words(question).any(is_capitalised)
            && own_texts(candidates)
                .filter_map(|item| subject_of(&item.text))
                .any(|subject| said.contains(&format!(" {subject} ")))
    }

    pub(super) fn read(candidates: &[MemoryEvidence]) -> Self {
        let mut read = Self::default();
        for item in own_texts(candidates) {
            let place = read.entries.len() as u32;
            let mentions = EntryMentions::read(&item.text);
            for (name, said, subject) in mentions.held() {
                let holder = (place, said, subject);
                match read.holders.get_mut(name) {
                    Some(holders) => holders.push(holder),
                    None => {
                        read.holders.insert(name.to_string(), vec![holder]);
                    }
                }
            }
            read.places.insert(item.id.clone(), place);
            read.entries.push((item.id.clone(), mentions));
        }
        read
    }

    /// Whether these are the names of exactly these candidates, which one
    /// revision of a store holds with one text each.
    pub(super) fn names(&self, candidates: &[MemoryEvidence]) -> bool {
        let mut entries = self.entries.iter();
        own_texts(candidates).all(|item| entries.next().is_some_and(|(id, _)| *id == item.id))
            && entries.next().is_none()
    }

    /// What holding them costs: each string and each holder, with their
    /// containers' overhead rounded up.
    pub(super) fn retained_bytes(&self) -> usize {
        let entries = self
            .entries
            .iter()
            .map(|(id, mentions)| {
                160 + 2 * id.len()
                    + mentions
                        .held()
                        .map(|(name, _, _)| 24 + name.len())
                        .sum::<usize>()
            })
            .sum::<usize>();
        let holders = self
            .holders
            .iter()
            .map(|(name, holders)| 96 + name.len() + 8 * holders.capacity())
            .sum::<usize>();
        entries + holders
    }
}

/// The candidates that are an entry's own text.
fn own_texts(candidates: &[MemoryEvidence]) -> impl Iterator<Item = &MemoryEvidence> {
    candidates
        .iter()
        .filter(|item| item.id.starts_with("entry:"))
}

impl NameDirectory for NamedEntries {
    fn holders(&self, name: &str) -> Result<NameHolders, String> {
        let held = self.holders.get(name).map(Vec::as_slice).unwrap_or(&[]);
        let mentions = held.iter().filter(|(_, said, _)| *said).count();
        let subjects = held.iter().filter(|(_, _, subject)| *subject).count();
        let mut followed = held
            .iter()
            .filter(|(_, said, subject)| {
                (*subject && subjects <= NAME_HUB) || (*said && mentions <= NAME_HUB)
            })
            .map(|(place, _, _)| self.entries[*place as usize].0.clone())
            .collect::<Vec<_>>();
        followed.sort();
        Ok(NameHolders {
            mentions,
            subjects,
            entries: held.len(),
            followed,
        })
    }

    fn mentions(&self, entry: &str) -> Result<EntryMentions, String> {
        Ok(self
            .places
            .get(entry)
            .map(|place| self.entries[*place as usize].1.clone())
            .unwrap_or_default())
    }
}
