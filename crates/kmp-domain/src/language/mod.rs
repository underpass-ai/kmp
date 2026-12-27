//! What the kernel knows about the languages a memory is written in.
//!
//! Nothing here translates or rewrites anything. It reads which language a
//! body of text is in from the words a writer does not choose, and folds a
//! word into the one form two writers would agree on. The retrieval layer
//! stems on top of this; the write path lints on top of it. Both need the
//! same reading, which is why it lives below either of them.

mod compound_identifiers;
mod date_tokens;
mod entities;
mod grouped_thousands;
mod identifiers;
mod language_vocabulary;
mod search_tokens;

#[cfg(test)]
mod date_fidelity_tests;

#[cfg(test)]
mod decimal_separator_fidelity_tests;

#[cfg(test)]
mod emphasis_fidelity_tests;

#[cfg(test)]
mod loose_notation_fidelity_tests;

#[cfg(test)]
mod partial_date_fidelity_tests;

#[cfg(test)]
mod possessive_fidelity_tests;

#[cfg(test)]
mod unit_adjective_fidelity_tests;

pub use compound_identifiers::{compound_identifiers, identifier_terms};
pub use entities::proper_names;
pub(crate) use identifiers::{dropped_identifiers, required_identifiers};
pub use identifiers::{identifiers, surface_tokens};
pub use language_vocabulary::{KERNEL_LANGUAGE, LanguageVocabulary};
pub use search_tokens::{fold_search_term, informative_tokens, is_word_character};
