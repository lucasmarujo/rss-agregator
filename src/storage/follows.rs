//! Fontes que cada conta segue. As mudanças de uma conta nunca aparecem nas outras.

use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};
use serde_json::json;

use super::{NewSource, StorageError, add_source};

/// Quantas fontes uma conta pode seguir.
pub const MAX_SOURCES: u32 = 100;

/// O que a pessoa escolhe em cada fonte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceChoices {
    pub name: String,
    /// `tudo`, `importante` ou `nunca`.
    pub notify_level: String,
    pub hide_shorts: bool,
    /// Temas que valem para tudo o que a fonte publica. Os que não são da conta são ignorados.
    pub topic_ids: Vec<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SavedSource {
    Done(i64),
    AlreadyFollowed,
    /// A conta já segue [`MAX_SOURCES`] fontes.
    Full,
    /// A fonte não existe, ou é de outra pessoa.
    Unknown,
}

/// Segue uma fonte que a pessoa testou. Se outra conta já a trouxe, a coleta é uma só.
pub fn follow_new_source(
    connection: &mut Connection,
    account_id: i64,
    source: &NewSource,
    choices: &SourceChoices,
) -> Result<SavedSource, StorageError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    add_source(&transaction, source)?;
    let source_id = transaction.query_row(
        "SELECT id FROM source WHERE url = ?1",
        [&source.url],
        |row| row.get(0),
    )?;
    let saved = follow(&transaction, account_id, source_id)?;
    if let SavedSource::Done(_) = saved {
        choose(&transaction, account_id, source_id, choices)?;
        transaction.commit()?;
    }
    Ok(saved)
}

/// Segue uma fonte pronta, ou volta a seguir uma que a pessoa removeu.
pub fn follow_source(
    connection: &mut Connection,
    account_id: i64,
    source_id: i64,
) -> Result<SavedSource, StorageError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    // Sem esta conferência, dava para achar as fontes das outras pessoas chutando números.
    let allowed: bool = transaction.query_row(
        "SELECT EXISTS (SELECT 1 FROM source WHERE id = ?2 AND origin = 'catalogo')
             OR EXISTS (SELECT 1 FROM account_source WHERE account_id = ?1 AND source_id = ?2)",
        [account_id, source_id],
        |row| row.get(0),
    )?;
    if !allowed {
        return Ok(SavedSource::Unknown);
    }
    let saved = follow(&transaction, account_id, source_id)?;
    transaction.commit()?;
    Ok(saved)
}

fn follow(
    transaction: &Transaction<'_>,
    account_id: i64,
    source_id: i64,
) -> Result<SavedSource, StorageError> {
    let removed: Option<bool> = transaction
        .query_row(
            "SELECT removed FROM account_source WHERE account_id = ?1 AND source_id = ?2",
            [account_id, source_id],
            |row| row.get(0),
        )
        .optional()?;
    if removed == Some(false) {
        return Ok(SavedSource::AlreadyFollowed);
    }
    let followed: u32 = transaction.query_row(
        "SELECT count(*) FROM account_source WHERE account_id = ?1 AND removed = 0",
        [account_id],
        |row| row.get(0),
    )?;
    if followed >= MAX_SOURCES {
        return Ok(SavedSource::Full);
    }
    transaction.execute(
        "INSERT INTO account_source (account_id, source_id, notify_level)
         SELECT ?1, id, notify_level FROM source WHERE id = ?2
         ON CONFLICT (account_id, source_id) DO UPDATE SET removed = 0",
        [account_id, source_id],
    )?;
    // Uma fonte pronta pode estar desligada até a primeira pessoa querer.
    transaction.execute(
        "UPDATE source SET enabled = 1, next_fetch_at = 0 WHERE id = ?1 AND enabled = 0",
        [source_id],
    )?;
    Ok(SavedSource::Done(source_id))
}

/// Muda as escolhas de uma fonte da conta. Devolve `false` se a conta não a segue.
pub fn change_source(
    connection: &mut Connection,
    account_id: i64,
    source_id: i64,
    choices: &SourceChoices,
) -> Result<bool, StorageError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let changed = choose(&transaction, account_id, source_id, choices)?;
    transaction.commit()?;
    Ok(changed)
}

fn choose(
    transaction: &Transaction<'_>,
    account_id: i64,
    source_id: i64,
    choices: &SourceChoices,
) -> Result<bool, StorageError> {
    let changed = transaction.execute(
        "UPDATE account_source SET name = ?3, notify_level = ?4, hide_shorts = ?5
         WHERE account_id = ?1 AND source_id = ?2 AND removed = 0",
        params![
            account_id,
            source_id,
            choices.name,
            choices.notify_level,
            choices.hide_shorts,
        ],
    )?;
    if changed == 0 {
        return Ok(false);
    }
    transaction.execute(
        "DELETE FROM account_source_topic WHERE account_id = ?1 AND source_id = ?2",
        [account_id, source_id],
    )?;
    transaction.execute(
        "INSERT INTO account_source_topic (account_id, source_id, topic_id)
         SELECT account_id, ?2, topic_id FROM account_topic
         WHERE account_id = ?1 AND removed = 0
           AND topic_id IN (SELECT value FROM json_each(?3))",
        params![account_id, source_id, json!(choices.topic_ids).to_string()],
    )?;
    Ok(true)
}

/// Esconde as notícias da fonte, ou volta a mostrar. Devolve `false` se a conta não a segue.
pub fn pause_source(
    connection: &Connection,
    account_id: i64,
    source_id: i64,
    paused: bool,
) -> Result<bool, StorageError> {
    let changed = connection.execute(
        "UPDATE account_source SET paused = ?3
         WHERE account_id = ?1 AND source_id = ?2 AND removed = 0",
        params![account_id, source_id, paused],
    )?;
    Ok(changed == 1)
}

/// Liga a fonte, mesmo que a conta ainda não a siga, ou desliga sem perder as escolhas.
///
/// Desligada, ela fica pausada: continua na lista do site.
pub fn use_source(
    connection: &mut Connection,
    account_id: i64,
    source_id: i64,
    on: bool,
) -> Result<SavedSource, StorageError> {
    if on {
        let saved = follow_source(connection, account_id, source_id)?;
        if matches!(saved, SavedSource::Full | SavedSource::Unknown) {
            return Ok(saved);
        }
    }
    Ok(if pause_source(connection, account_id, source_id, !on)? {
        SavedSource::Done(source_id)
    } else {
        SavedSource::Unknown
    })
}

/// Tira a fonte da conta. As escolhas ficam, para [`follow_source`] trazer tudo de volta.
pub fn remove_source(
    connection: &Connection,
    account_id: i64,
    source_id: i64,
) -> Result<bool, StorageError> {
    let changed = connection.execute(
        "UPDATE account_source SET removed = 1
         WHERE account_id = ?1 AND source_id = ?2 AND removed = 0",
        [account_id, source_id],
    )?;
    Ok(changed == 1)
}
