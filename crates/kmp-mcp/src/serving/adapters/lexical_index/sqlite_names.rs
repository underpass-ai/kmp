use kmp_proto_mapping::v1beta1::{EntryMentions, NAME_HUB, NameHolders};
use rusqlite::{OptionalExtension, params};

use super::sqlite_lexical_sidecar::SqliteLexicalSidecar;
use super::storage;

/// The names the sidecar holds (`lex_name`, `lex_name_df`), as the name walk
/// reads them.
impl SqliteLexicalSidecar {
    /// Who holds a folded name, and the entries worth following from it.
    pub(super) fn name_holders(&self, about: &str, name: &str) -> Result<NameHolders, String> {
        self.with(|connection| {
            let (entries, mentions, subjects) = connection
                .prepare_cached(
                    "SELECT entries, said, subjects FROM lex_name_df \
                     WHERE about = ?1 AND name = ?2",
                )
                .map_err(storage)?
                .query_row(params![about, name], |row| {
                    Ok((
                        row.get::<_, i64>(0)? as usize,
                        row.get::<_, i64>(1)? as usize,
                        row.get::<_, i64>(2)? as usize,
                    ))
                })
                .optional()
                .map_err(storage)?
                .unwrap_or_default();
            let follows = [mentions, subjects].map(|holders| (1..=NAME_HUB).contains(&holders));
            let followed = if follows.contains(&true) {
                connection
                    .prepare_cached(
                        "SELECT doc FROM lex_name WHERE about = ?1 AND name = ?2 \
                         AND ((said = 1 AND ?3) OR (subject = 1 AND ?4)) ORDER BY doc",
                    )
                    .map_err(storage)?
                    .query_map(params![about, name, follows[0], follows[1]], |row| {
                        row.get::<_, String>(0)
                    })
                    .map_err(storage)?
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(storage)?
            } else {
                Vec::new()
            };
            Ok(NameHolders {
                mentions,
                subjects,
                entries,
                followed,
            })
        })
    }

    /// The names one candidate holds.
    pub(super) fn entry_mentions(&self, about: &str, doc: &str) -> Result<EntryMentions, String> {
        self.with(|connection| {
            let held = connection
                .prepare_cached(
                    // Named: ordered by name, the planner reads the primary
                    // key's whole about instead.
                    "SELECT name, said, subject FROM lex_name INDEXED BY lex_name_by_doc \
                     WHERE about = ?1 AND doc = ?2 ORDER BY name",
                )
                .map_err(storage)?
                .query_map(params![about, doc], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, bool>(1)?,
                        row.get::<_, bool>(2)?,
                    ))
                })
                .map_err(storage)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(storage)?;
            Ok(EntryMentions::from_held(held))
        })
    }
}
