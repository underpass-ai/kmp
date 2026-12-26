use kmp_proto_mapping::v1beta1::{LexicalRow, MAX_STRETCH};
use rusqlite::{Connection, params};

use super::sqlite_lexical_sidecar::SqliteLexicalSidecar;
use super::storage;

/// The labels the sidecar's kept relations declare, as the stretches they
/// make of an about's entries.
impl SqliteLexicalSidecar {
    /// The stretch an entry stands in: the narrowest label holding it that
    /// is one, in the order the label holds.
    pub(super) fn stretch(&self, about: &str, entry: &str) -> Result<Option<Vec<String>>, String> {
        self.with(|connection| {
            let labels = texts(
                connection,
                "SELECT source FROM lex_relation INDEXED BY lex_relation_by_type \
                 WHERE about = ?1 AND type = 'contains_entry' AND target = ?2 ORDER BY source",
                params![about, entry],
            )?;
            let mut narrowest: Option<Vec<String>> = None;
            for label in labels {
                let held = held_by(connection, about, &label)?;
                if (2..=MAX_STRETCH).contains(&held.len())
                    && held.contains(&entry.to_string())
                    && narrowest
                        .as_ref()
                        .is_none_or(|narrowest| held.len() < narrowest.len())
                {
                    narrowest = Some(held);
                }
            }
            let Some(stretch) = narrowest else {
                return Ok(None);
            };
            // One that holds every entry of the about says nothing.
            let entries = connection
                .prepare_cached(
                    "SELECT COUNT(*) FROM (SELECT DISTINCT target FROM lex_relation \
                     INDEXED BY lex_relation_by_type \
                     WHERE about = ?1 AND type = 'contains_entry' LIMIT ?2)",
                )
                .map_err(storage)?
                .query_row(params![about, stretch.len() as i64 + 1], |row| {
                    row.get::<_, i64>(0)
                })
                .map_err(storage)?;
            Ok((entries as usize > stretch.len()).then_some(stretch))
        })
    }

    /// A candidate's row.
    pub(super) fn row(&self, about: &str, doc: &str) -> Result<Option<LexicalRow>, String> {
        self.with(|connection| {
            connection
                .prepare_cached("SELECT row FROM lex_fwd WHERE about = ?1 AND doc = ?2")
                .map_err(storage)?
                .query_map(params![about, doc], |row| row.get::<_, Vec<u8>>(0))
                .map_err(storage)?
                .next()
                .transpose()
                .map_err(storage)?
                .map(|row| LexicalRow::decode(&row))
                .transpose()
        })
    }
}

/// The entries a label holds in its order, up to one past the most a stretch
/// may hold.
fn held_by(connection: &Connection, about: &str, label: &str) -> Result<Vec<String>, String> {
    let mut held = connection
        .prepare_cached(
            "SELECT c.sequence, r.target FROM lex_relation r \
             JOIN lex_clock c ON c.about = r.about AND c.source = r.source \
             AND c.target = r.target AND c.type = r.type \
             WHERE r.about = ?1 AND r.source = ?2 AND r.type = 'contains_entry' \
             AND c.sequence IS NOT NULL LIMIT ?3",
        )
        .map_err(storage)?
        .query_map(params![about, label, MAX_STRETCH as i64 + 1], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(storage)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(storage)?;
    held.sort();
    Ok(held.into_iter().map(|(_, entry)| entry).collect())
}

fn texts(
    connection: &Connection,
    sql: &str,
    values: impl rusqlite::Params,
) -> Result<Vec<String>, String> {
    connection
        .prepare_cached(sql)
        .map_err(storage)?
        .query_map(values, |row| row.get::<_, String>(0))
        .map_err(storage)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(storage)
}
