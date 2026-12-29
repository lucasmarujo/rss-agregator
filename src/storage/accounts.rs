//! Contas, e as sessões do site abertas nelas.

use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};

use super::StorageError;

/// Conta de quem usa a pílula ou o site sem login, neste computador. O Google só usa números.
const LOCAL: &str = "local";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub id: i64,
    pub email: String,
    pub name: String,
}

/// Quem entrou, segundo o Google.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoogleProfile {
    /// Número da pessoa no Google, que nunca muda.
    pub id: String,
    pub email: String,
    pub name: String,
}

/// Cria a conta, ou atualiza o nome e o e-mail dela, e abre uma sessão até `expires_at`.
///
/// A conta nova já começa com as fontes e os temas prontos.
/// Aproveita para apagar as sessões vencidas.
pub fn sign_in(
    connection: &mut Connection,
    profile: &GoogleProfile,
    token_hash: &[u8],
    now: i64,
    expires_at: i64,
) -> Result<(), StorageError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let is_new = account_id(&transaction, &profile.id)?.is_none();
    let account_id: i64 = transaction.query_row(
        "INSERT INTO account (google_id, email, name, created_at) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT (google_id) DO UPDATE SET email = excluded.email, name = excluded.name
         RETURNING id",
        params![profile.id, profile.email, profile.name, now],
        |row| row.get(0),
    )?;
    if is_new {
        start_following(&transaction, account_id, "origin = 'catalogo'")?;
    }
    transaction.execute("DELETE FROM session WHERE expires_at <= ?1", [now])?;
    transaction.execute(
        "INSERT INTO session (token_hash, account_id, expires_at) VALUES (?1, ?2, ?3)",
        params![token_hash, account_id, expires_at],
    )?;
    transaction.commit()?;
    Ok(())
}

/// Devolve a conta de quem usa a pílula ou o site sem login. Na primeira vez, ela é criada com todas as
/// fontes ligadas neste computador.
pub fn local_account(connection: &mut Connection, now: i64) -> Result<i64, StorageError> {
    if let Some(id) = account_id(connection, LOCAL)? {
        return Ok(id);
    }
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    // Outra página pode ter criado enquanto esta esperava.
    if let Some(id) = account_id(&transaction, LOCAL)? {
        return Ok(id);
    }
    transaction.execute(
        "INSERT INTO account (google_id, email, name, created_at) VALUES (?1, '', '', ?2)",
        params![LOCAL, now],
    )?;
    let id = transaction.last_insert_rowid();
    start_following(&transaction, id, "TRUE")?;
    transaction.commit()?;
    Ok(id)
}

/// Devolve a [`local_account`] para o programa da pílula.
///
/// Antes, a pílula marcava o que era salvo na própria notícia. Isso passa para os salvos da conta.
pub fn desktop_account(connection: &mut Connection, now: i64) -> Result<i64, StorageError> {
    let account_id = local_account(connection, now)?;
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    transaction.execute(
        "INSERT OR IGNORE INTO account_story (account_id, story_id, article_id, saved_at)
         SELECT ?1, story.id, min(article.id), ?2
         FROM story JOIN article ON article.story_id = story.id
         WHERE state = 'salva' GROUP BY story.id",
        [account_id, now],
    )?;
    transaction.execute(
        "UPDATE story SET state = 'aberta' WHERE state = 'salva'",
        [],
    )?;
    transaction.commit()?;
    Ok(account_id)
}

fn account_id(connection: &Connection, google_id: &str) -> Result<Option<i64>, StorageError> {
    let mut statement = connection.prepare_cached("SELECT id FROM account WHERE google_id = ?1")?;
    Ok(statement
        .query_row([google_id], |row| row.get(0))
        .optional()?)
}

/// Põe na conta as fontes ligadas que atendem a `condition` e os temas prontos.
fn start_following(
    transaction: &Transaction<'_>,
    account_id: i64,
    condition: &'static str,
) -> Result<(), StorageError> {
    transaction.execute(
        &format!(
            "INSERT INTO account_source (account_id, source_id, notify_level, hide_shorts)
             SELECT ?1, id, notify_level, coalesce(settings ->> 'hide_shorts', 0)
             FROM source WHERE enabled = 1 AND {condition}"
        ),
        [account_id],
    )?;
    transaction.execute(
        "INSERT INTO account_topic (account_id, topic_id, weight, enabled)
         SELECT ?1, id, weight, enabled FROM topic WHERE account_id IS NULL",
        [account_id],
    )?;
    Ok(())
}

/// Acha a conta de uma sessão que ainda vale.
pub fn account_of_session(
    connection: &Connection,
    token_hash: &[u8],
    now: i64,
) -> Result<Option<Account>, StorageError> {
    let mut statement = connection.prepare_cached(
        "SELECT account.id, email, name FROM session JOIN account ON account.id = account_id
         WHERE token_hash = ?1 AND expires_at > ?2",
    )?;
    let account = statement
        .query_row(params![token_hash, now], |row| {
            Ok(Account {
                id: row.get(0)?,
                email: row.get(1)?,
                name: row.get(2)?,
            })
        })
        .optional()?;
    Ok(account)
}

/// Encerra a sessão. As outras da mesma conta continuam abertas.
pub fn close_session(connection: &Connection, token_hash: &[u8]) -> Result<(), StorageError> {
    connection.execute("DELETE FROM session WHERE token_hash = ?1", [token_hash])?;
    Ok(())
}
