//! Notícias que viram cartão na tela.

use rusqlite::{Connection, OptionalExtension, params};

use super::StorageError;
use super::stories::{ListedStory, NEW_FOR};
use crate::notify::{MAX_CARDS_PER_HOUR, MIN_CARD_SCORE};
use crate::pipeline::MIN_COUNTED_SCORE;

const HOUR: i64 = 60 * 60;

/// Uma notícia, como aparece no cartão.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardStory {
    pub story: ListedStory,
    /// O tema ligado de maior peso, se ela tiver algum.
    pub topic: Option<String>,
}

/// Escolhe a próxima notícia para mostrar no cartão, se couber mais um nesta hora.
///
/// Entra a que ninguém abriu, das últimas 24 horas, que ainda não virou cartão e que não
/// veio na primeira busca da fonte. Precisa de nota alta, a não ser que a fonte avise tudo.
/// Fonte marcada para nunca avisar não conta.
pub fn next_card(connection: &Connection, now: i64) -> Result<Option<CardStory>, StorageError> {
    let shown: i64 = connection
        .prepare_cached("SELECT count(*) FROM notification WHERE shown_at > ?1")?
        .query_row([now - HOUR], |row| row.get(0))?;
    if shown >= MAX_CARDS_PER_HOUR {
        return Ok(None);
    }

    let mut statement = connection.prepare_cached(
        "WITH chosen AS (
             SELECT story.id, story.title, score, count(DISTINCT source_id) AS sources,
                    max(coalesce(published_at, first_seen_at)) AS date
             FROM story
             JOIN article ON story_id = story.id
             JOIN source ON source.id = source_id
             WHERE state = 'nova'
               AND NOT EXISTS (SELECT 1 FROM notification WHERE story_id = story.id)
             GROUP BY story.id
             HAVING date > ?1
                AND max(first_seen_at > first_fetch_at
                        AND (notify_level = 'tudo'
                             OR notify_level = 'importante' AND score >= ?2))
             ORDER BY score DESC, date DESC, story.id DESC
             LIMIT 1
         )
         SELECT chosen.title, canonical_url, source.name, sources, date, score >= ?3,
                (SELECT topic.name FROM story_topic JOIN topic ON topic.id = topic_id
                 WHERE story_id = chosen.id AND topic.enabled = 1
                 ORDER BY weight DESC, topic.id LIMIT 1)
         FROM chosen
         JOIN article ON story_id = chosen.id
         JOIN source ON source.id = source_id
         ORDER BY trust DESC, article.id
         LIMIT 1",
    )?;
    let card = statement
        .query_row(
            params![now - NEW_FOR, MIN_CARD_SCORE, MIN_COUNTED_SCORE],
            |row| {
                Ok(CardStory {
                    story: ListedStory {
                        title: row.get(0)?,
                        link: row.get(1)?,
                        source: row.get(2)?,
                        sources: row.get(3)?,
                        date: row.get(4)?,
                        is_new: row.get(5)?,
                    },
                    topic: row.get(6)?,
                })
            },
        )
        .optional()?;
    Ok(card)
}

/// Registra que a notícia deste link virou cartão, para não aparecer de novo.
pub fn mark_shown(connection: &Connection, link: &str, now: i64) -> Result<(), StorageError> {
    connection.execute(
        "INSERT INTO notification (story_id, shown_at)
         SELECT story_id, ?2 FROM article WHERE canonical_url = ?1",
        params![link, now],
    )?;
    Ok(())
}
