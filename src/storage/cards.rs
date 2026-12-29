//! Notícias que viram cartão na tela.

use rusqlite::{Connection, OptionalExtension, params};

use super::StorageError;
use super::stories::{ListedStory, NEW_FOR};
use crate::notify::{MAX_CARDS_PER_HOUR, MIN_CARD_SCORE, QuietHours};
use crate::pipeline::{MIN_COUNTED_SCORE, SUMMARY_PENALTY};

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
///
/// No horário de silêncio não há cartão, e o que chegou nele também não vira cartão depois.
pub fn next_card(
    connection: &Connection,
    now: i64,
    quiet: QuietHours,
) -> Result<Option<CardStory>, StorageError> {
    if is_quiet(connection, now, quiet)? {
        return Ok(None);
    }
    let shown: i64 = connection
        .prepare_cached("SELECT count(*) FROM notification WHERE shown_at > ?1")?
        .query_row([now - HOUR], |row| row.get(0))?;
    if shown >= MAX_CARDS_PER_HOUR {
        return Ok(None);
    }

    let mut statement = connection.prepare_cached(
        "WITH chosen AS (
             SELECT story.id, story.title, score,
                    min(count(DISTINCT source_id), count(DISTINCT canonical_url)) AS sources,
                    max(coalesce(published_at, first_seen_at)) AS date
             FROM story
             JOIN article ON story_id = story.id
             JOIN source ON source.id = source_id
             WHERE state = 'nova'
               AND (strftime('%H', first_seen_at, 'unixepoch', 'localtime') - ?5 + 24) % 24 >= ?6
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
                 WHERE story_id = chosen.id AND topic.enabled = 1 AND account_id IS NULL
                 ORDER BY weight - iif(in_title, 0, ?4) DESC, topic.id LIMIT 1)
         FROM chosen
         JOIN article ON story_id = chosen.id
         JOIN source ON source.id = source_id
         ORDER BY trust DESC, article.id
         LIMIT 1",
    )?;
    let card = statement
        .query_row(
            params![
                now - NEW_FOR,
                MIN_CARD_SCORE,
                MIN_COUNTED_SCORE,
                SUMMARY_PENALTY,
                quiet.from,
                quiet.length()
            ],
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

/// Usa o relógio do SQLite, que já conhece o fuso do computador.
fn is_quiet(connection: &Connection, now: i64, quiet: QuietHours) -> Result<bool, StorageError> {
    let quiet = connection
        .prepare_cached(
            "SELECT (strftime('%H', ?1, 'unixepoch', 'localtime') - ?2 + 24) % 24 < ?3",
        )?
        .query_row([now, quiet.from, quiet.length()], |row| row.get(0))?;
    Ok(quiet)
}

/// Registra que a notícia deste link virou cartão, para não aparecer de novo.
pub fn mark_shown(connection: &Connection, link: &str, now: i64) -> Result<(), StorageError> {
    connection.execute(
        "INSERT INTO notification (story_id, shown_at)
         SELECT story_id, ?2 FROM article WHERE canonical_url = ?1 LIMIT 1",
        params![link, now],
    )?;
    Ok(())
}

/// Quanto cada "Menos" tira do peso do tema, que vai de 0 a 40. Vale no computador e no site.
pub(super) const LESS: u8 = 5;

/// O que a pessoa fez com o cartão.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CardAction {
    Open,
    Save,
    /// Quer menos notícias deste tema.
    Less(String),
}

impl CardAction {
    fn name(&self) -> &'static str {
        match self {
            Self::Open => "abrir",
            Self::Save => "salvar",
            Self::Less(_) => "menos",
        }
    }
}

/// Faz o que a pessoa pediu no cartão da notícia deste link e guarda a escolha.
///
/// Depois de `Less`, as notas só mudam quando forem refeitas.
pub fn act_on_card(
    connection: &mut Connection,
    link: &str,
    action: &CardAction,
) -> Result<(), StorageError> {
    let transaction = connection.transaction()?;
    match action {
        CardAction::Open => super::mark_opened(&transaction, link)?,
        CardAction::Save => {
            transaction.execute(
                "UPDATE story SET state = 'salva'
                 WHERE id = (SELECT story_id FROM article WHERE canonical_url = ?1)",
                [link],
            )?;
        }
        CardAction::Less(topic) => {
            transaction.execute(
                "UPDATE topic SET weight = max(weight - ?2, 0)
                 WHERE name = ?1 AND account_id IS NULL",
                params![topic, LESS],
            )?;
        }
    }
    transaction.execute(
        "UPDATE notification SET action = ?2
         WHERE story_id = (SELECT story_id FROM article WHERE canonical_url = ?1)",
        params![link, action.name()],
    )?;
    transaction.commit()?;
    Ok(())
}
