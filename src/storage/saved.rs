//! Notícias que cada conta salvou. Elas não saem na limpeza de 30 dias.

use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};

use super::StorageError;
use super::reading::{ReadStory, picked_stories};

/// Quantas notícias uma conta pode guardar.
pub const MAX_SAVED: u32 = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SavedStory {
    Done,
    /// A conta já guarda [`MAX_SAVED`] notícias.
    Full,
    /// A notícia não existe, ou não é de uma fonte que a conta segue ou já seguiu.
    Unknown,
}

/// Guarda a notícia na conta. Salvar de novo não muda a data.
///
/// Vale também para as fontes que a conta deixou, para dar para desfazer [`unsave_story`].
pub fn save_story(
    connection: &mut Connection,
    account_id: i64,
    story_id: i64,
    now: i64,
) -> Result<SavedStory, StorageError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let (saved, already): (u32, bool) = transaction.query_row(
        "SELECT count(*), coalesce(max(story_id = ?2), 0) FROM account_story WHERE account_id = ?1",
        [account_id, story_id],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    if already {
        return Ok(SavedStory::Done);
    }
    // O artigo que a página mostra: o da fonte mais confiável entre as que a conta segue.
    let article_id: Option<i64> = transaction
        .query_row(
            "SELECT article.id
             FROM article
             JOIN source ON source.id = article.source_id
             JOIN account_source AS own ON own.account_id = ?1 AND own.source_id = source.id
             WHERE story_id = ?2
             ORDER BY removed, paused,
                      hide_shorts AND canonical_url LIKE '%youtube.com/shorts/%',
                      trust DESC, article.id
             LIMIT 1",
            [account_id, story_id],
            |row| row.get(0),
        )
        .optional()?;
    let Some(article_id) = article_id else {
        return Ok(SavedStory::Unknown);
    };
    if saved >= MAX_SAVED {
        return Ok(SavedStory::Full);
    }
    transaction.execute(
        "INSERT INTO account_story (account_id, story_id, article_id, saved_at)
         VALUES (?1, ?2, ?3, ?4)",
        params![account_id, story_id, article_id, now],
    )?;
    transaction.commit()?;
    Ok(SavedStory::Done)
}

/// Tira a notícia das salvas. Devolve `false` se ela não estava lá.
pub fn unsave_story(
    connection: &Connection,
    account_id: i64,
    story_id: i64,
) -> Result<bool, StorageError> {
    let changed = connection.execute(
        "DELETE FROM account_story WHERE account_id = ?1 AND story_id = ?2",
        [account_id, story_id],
    )?;
    Ok(changed == 1)
}

/// Lista o que a conta salvou, do mais recente para o mais antigo, ou só a notícia `story_id`.
///
/// As fontes delas, inclusive as que a conta deixou, vêm de
/// [`saved_sources`](super::saved_sources).
pub fn saved_stories(
    connection: &Connection,
    account_id: i64,
    story_id: Option<i64>,
) -> Result<Vec<ReadStory>, StorageError> {
    picked_stories(
        connection,
        account_id,
        "SELECT story_id, article_id, -saved_at AS place FROM account_story
         WHERE account_id = ?1 AND (?3 IS NULL OR story_id = ?3)",
        story_id,
    )
}
