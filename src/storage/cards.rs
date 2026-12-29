//! Notícias que viram cartão na tela.

use rusqlite::{Connection, OptionalExtension, params};

use super::stories::{ListedStory, NEW_FOR, TAGGED, VISIBLE};
use super::{SavedStory, StorageError, lower_topic, save_story};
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
    account_id: i64,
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

    let mut statement = connection.prepare_cached(&format!(
        "WITH {VISIBLE}, {TAGGED},
         chosen AS (
             SELECT story_id, score,
                    min(count(DISTINCT source_id), count(DISTINCT canonical_url)) AS sources,
                    max(coalesce(published_at, first_seen_at)) AS date
             FROM visible JOIN story ON story.id = story_id
             WHERE state = 'nova'
               AND (strftime('%H', first_seen_at, 'unixepoch', 'localtime') - ?6 + 24) % 24 >= ?7
               AND NOT EXISTS (SELECT 1 FROM notification
                               WHERE notification.story_id = visible.story_id)
             GROUP BY story_id
             HAVING date > ?3
                AND max(first_seen_at > first_fetch_at
                        AND (notify_level = 'tudo'
                             OR notify_level = 'importante' AND score >= ?4))
             ORDER BY score DESC, date DESC, story_id DESC
             LIMIT 1
         )
         SELECT title, canonical_url, source, sources, date, score >= ?5,
                (SELECT name FROM tagged JOIN topic ON topic.id = topic_id
                 WHERE tagged.story_id = chosen.story_id
                 ORDER BY points DESC, topic_id LIMIT 1)
         FROM chosen JOIN visible USING (story_id)
         WHERE place = 1"
    ))?;
    let card = statement
        .query_row(
            params![
                account_id,
                SUMMARY_PENALTY,
                now - NEW_FOR,
                MIN_CARD_SCORE,
                MIN_COUNTED_SCORE,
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
/// Devolve `false` se não deu para salvar: a notícia já saiu, ou os salvos estão cheios.
/// Depois de `Less`, as notas só mudam quando forem refeitas.
pub fn act_on_card(
    connection: &mut Connection,
    account_id: i64,
    link: &str,
    action: &CardAction,
    now: i64,
) -> Result<bool, StorageError> {
    let done = match action {
        CardAction::Open => true,
        CardAction::Save => save_by_link(connection, account_id, link, now)?,
        CardAction::Less(topic) => {
            lower_by_name(connection, account_id, topic)?;
            true
        }
    };
    // Quem salvou já viu a notícia, então ela também sai do contador.
    if done && !matches!(action, CardAction::Less(_)) {
        super::mark_opened(connection, link)?;
    }
    connection.execute(
        "UPDATE notification SET action = ?2
         WHERE story_id = (SELECT story_id FROM article WHERE canonical_url = ?1)",
        params![link, action.name()],
    )?;
    Ok(done)
}

fn save_by_link(
    connection: &mut Connection,
    account_id: i64,
    link: &str,
    now: i64,
) -> Result<bool, StorageError> {
    let story_id = connection
        .query_row(
            "SELECT story_id FROM article WHERE canonical_url = ?1",
            [link],
            |row| row.get(0),
        )
        .optional()?;
    let Some(story_id) = story_id else {
        return Ok(false);
    };
    Ok(save_story(connection, account_id, story_id, now)? == SavedStory::Done)
}

/// Numa conta, dois temas nunca têm o mesmo nome.
fn lower_by_name(
    connection: &mut Connection,
    account_id: i64,
    name: &str,
) -> Result<(), StorageError> {
    let topic_id = connection
        .query_row(
            "SELECT topic_id FROM account_topic AS own JOIN topic ON topic.id = topic_id
             WHERE own.account_id = ?1 AND removed = 0 AND name = ?2",
            params![account_id, name],
            |row| row.get(0),
        )
        .optional()?;
    if let Some(topic_id) = topic_id {
        lower_topic(connection, account_id, topic_id)?;
    }
    Ok(())
}
