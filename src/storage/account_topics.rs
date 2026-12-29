//! Temas de cada conta.
//!
//! Os temas prontos são os mesmos para todos, e cada conta guarda só o peso que deu a eles.
//! Quando ela muda o nome ou as palavras, ganha uma cópia só dela.

use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};
use serde_json::json;

use super::{StorageError, topics};
use crate::pipeline::same_words;

/// Quantos temas uma conta pode ter.
pub const MAX_TOPICS: usize = 50;

/// Quanto cada "Menos" tira do peso do tema, que vai de 0 a 40. Vale no computador e no site.
const LESS: u8 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SavedTopic {
    /// O número pode mudar quando o tema pronto vira um tema da conta.
    Done(i64),
    /// Outro tema da conta já usa o nome.
    NameTaken,
    /// A conta já tem [`MAX_TOPICS`] temas.
    Full,
    Unknown,
}

/// O peso de um tema antes e depois de "Menos disso".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoweredTopic {
    pub before: u8,
    pub weight: u8,
}

/// Cria um tema da conta e marca com ele as notícias que já estão no banco.
pub fn create_topic(
    connection: &mut Connection,
    account_id: i64,
    name: &str,
    keywords: &[String],
    weight: u8,
) -> Result<SavedTopic, StorageError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let names = names(&transaction, account_id)?;
    if is_taken(&names, name, None) {
        return Ok(SavedTopic::NameTaken);
    }
    if names.len() >= MAX_TOPICS {
        return Ok(SavedTopic::Full);
    }
    // O que ela apagou antes já não dá mais para desfazer.
    transaction.execute(
        "DELETE FROM topic WHERE account_id = ?1 AND id IN (
             SELECT topic_id FROM account_topic WHERE account_id = ?1 AND removed = 1)",
        [account_id],
    )?;
    let topic_id = insert(&transaction, account_id, name, keywords, weight, true)?;
    transaction.commit()?;
    topics::tag_topic(connection, topic_id, keywords)?;
    Ok(SavedTopic::Done(topic_id))
}

/// Muda o nome, as palavras e o peso de um tema da conta.
pub fn change_topic(
    connection: &mut Connection,
    account_id: i64,
    topic_id: i64,
    name: &str,
    keywords: &[String],
    weight: u8,
) -> Result<SavedTopic, StorageError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let current: Option<(String, bool, bool)> = transaction
        .query_row(
            "SELECT name, topic.account_id IS NOT NULL, account_topic.enabled
             FROM account_topic JOIN topic ON topic.id = topic_id
             WHERE account_topic.account_id = ?1 AND topic_id = ?2 AND removed = 0",
            [account_id, topic_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?;
    let Some((current_name, is_own, enabled)) = current else {
        return Ok(SavedTopic::Unknown);
    };
    if is_taken(&names(&transaction, account_id)?, name, Some(topic_id)) {
        return Ok(SavedTopic::NameTaken);
    }

    let same_keywords = has_keywords(&transaction, topic_id, keywords)?;
    if is_own || (same_keywords && current_name == name) {
        transaction.execute(
            "UPDATE topic SET name = ?3 WHERE id = ?2 AND account_id = ?1",
            params![account_id, topic_id, name],
        )?;
        if !same_keywords {
            transaction.execute("DELETE FROM topic_keyword WHERE topic_id = ?1", [topic_id])?;
            transaction.execute("DELETE FROM story_topic WHERE topic_id = ?1", [topic_id])?;
            insert_keywords(&transaction, topic_id, keywords)?;
        }
        weigh_topic(&transaction, account_id, topic_id, weight)?;
        transaction.commit()?;
        if !same_keywords {
            topics::tag_topic(connection, topic_id, keywords)?;
        }
        return Ok(SavedTopic::Done(topic_id));
    }

    let copy_id = insert(&transaction, account_id, name, keywords, weight, enabled)?;
    transaction.execute(
        "UPDATE account_source_topic SET topic_id = ?3 WHERE account_id = ?1 AND topic_id = ?2",
        [account_id, topic_id, copy_id],
    )?;
    remove_topic(&transaction, account_id, topic_id, true)?;
    transaction.commit()?;
    topics::tag_topic(connection, copy_id, keywords)?;
    Ok(SavedTopic::Done(copy_id))
}

/// Muda só o peso. Devolve `false` se o tema não é da conta.
pub fn weigh_topic(
    connection: &Connection,
    account_id: i64,
    topic_id: i64,
    weight: u8,
) -> Result<bool, StorageError> {
    let changed = connection.execute(
        "UPDATE account_topic SET weight = ?3
         WHERE account_id = ?1 AND topic_id = ?2 AND removed = 0",
        params![account_id, topic_id, weight],
    )?;
    Ok(changed == 1)
}

/// Diminui um pouco o peso do tema, até zero. Devolve `None` se ele não é da conta.
pub fn lower_topic(
    connection: &mut Connection,
    account_id: i64,
    topic_id: i64,
) -> Result<Option<LoweredTopic>, StorageError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let before: Option<u8> = transaction
        .query_row(
            "SELECT weight FROM account_topic
             WHERE account_id = ?1 AND topic_id = ?2 AND removed = 0",
            [account_id, topic_id],
            |row| row.get(0),
        )
        .optional()?;
    let Some(before) = before else {
        return Ok(None);
    };
    let weight = before.saturating_sub(LESS);
    weigh_topic(&transaction, account_id, topic_id, weight)?;
    transaction.commit()?;
    Ok(Some(LoweredTopic { before, weight }))
}

/// Liga ou desliga o tema na nota das notícias.
pub fn use_topic(
    connection: &Connection,
    account_id: i64,
    topic_id: i64,
    enabled: bool,
) -> Result<bool, StorageError> {
    let changed = connection.execute(
        "UPDATE account_topic SET enabled = ?3
         WHERE account_id = ?1 AND topic_id = ?2 AND removed = 0",
        params![account_id, topic_id, enabled],
    )?;
    Ok(changed == 1)
}

/// Tira o tema da conta, ou traz de volta com `removed` falso.
pub fn remove_topic(
    connection: &Connection,
    account_id: i64,
    topic_id: i64,
    removed: bool,
) -> Result<bool, StorageError> {
    let changed = connection.execute(
        "UPDATE account_topic SET removed = ?3
         WHERE account_id = ?1 AND topic_id = ?2 AND removed <> ?3",
        params![account_id, topic_id, removed],
    )?;
    Ok(changed == 1)
}

fn insert(
    transaction: &Transaction<'_>,
    account_id: i64,
    name: &str,
    keywords: &[String],
    weight: u8,
    enabled: bool,
) -> Result<i64, StorageError> {
    transaction.execute(
        "INSERT INTO topic (name, weight, account_id) VALUES (?1, ?2, ?3)",
        params![name, weight, account_id],
    )?;
    let topic_id = transaction.last_insert_rowid();
    insert_keywords(transaction, topic_id, keywords)?;
    transaction.execute(
        "INSERT INTO account_topic (account_id, topic_id, weight, enabled)
         VALUES (?1, ?2, ?3, ?4)",
        params![account_id, topic_id, weight, enabled],
    )?;
    Ok(topic_id)
}

fn insert_keywords(
    transaction: &Transaction<'_>,
    topic_id: i64,
    keywords: &[String],
) -> Result<(), StorageError> {
    transaction.execute(
        "INSERT OR IGNORE INTO topic_keyword (topic_id, keyword)
         SELECT ?1, value FROM json_each(?2)",
        params![topic_id, json!(keywords).to_string()],
    )?;
    Ok(())
}

/// Diz se as palavras do tema são exatamente estas, em qualquer ordem.
fn has_keywords(
    transaction: &Transaction<'_>,
    topic_id: i64,
    keywords: &[String],
) -> Result<bool, StorageError> {
    let same = transaction.query_row(
        "WITH wanted AS (SELECT DISTINCT value FROM json_each(?2)),
              current AS (SELECT keyword FROM topic_keyword WHERE topic_id = ?1)
         SELECT NOT EXISTS (SELECT * FROM wanted EXCEPT SELECT * FROM current)
            AND NOT EXISTS (SELECT * FROM current EXCEPT SELECT * FROM wanted)",
        params![topic_id, json!(keywords).to_string()],
        |row| row.get(0),
    )?;
    Ok(same)
}

fn names(
    transaction: &Transaction<'_>,
    account_id: i64,
) -> Result<Vec<(i64, String)>, StorageError> {
    let mut statement = transaction.prepare_cached(
        "SELECT topic_id, name FROM account_topic JOIN topic ON topic.id = topic_id
         WHERE account_topic.account_id = ?1 AND removed = 0",
    )?;
    let names = statement.query_map([account_id], |row| Ok((row.get(0)?, row.get(1)?)))?;
    Ok(names.collect::<Result<_, _>>()?)
}

/// `Negócios` e `negocios` contam como o mesmo nome.
fn is_taken(names: &[(i64, String)], name: &str, except: Option<i64>) -> bool {
    names
        .iter()
        .any(|(id, other)| Some(*id) != except && same_words(other, name))
}
