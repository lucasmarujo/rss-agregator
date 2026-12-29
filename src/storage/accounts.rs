//! Contas do site e as sessões abertas nelas.

use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};

use super::StorageError;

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
/// Aproveita para apagar as sessões vencidas.
pub fn sign_in(
    connection: &mut Connection,
    profile: &GoogleProfile,
    token_hash: &[u8],
    now: i64,
    expires_at: i64,
) -> Result<(), StorageError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let account_id: i64 = transaction.query_row(
        "INSERT INTO account (google_id, email, name, created_at) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT (google_id) DO UPDATE SET email = excluded.email, name = excluded.name
         RETURNING id",
        params![profile.id, profile.email, profile.name, now],
        |row| row.get(0),
    )?;
    transaction.execute("DELETE FROM session WHERE expires_at <= ?1", [now])?;
    transaction.execute(
        "INSERT INTO session (token_hash, account_id, expires_at) VALUES (?1, ?2, ?3)",
        params![token_hash, account_id, expires_at],
    )?;
    transaction.commit()?;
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
