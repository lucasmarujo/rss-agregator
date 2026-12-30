//! Migrações: cada mudança nas tabelas é um arquivo SQL, aplicado uma vez e em ordem.

use rusqlite::{Connection, TransactionBehavior};

use super::StorageError;

/// Para mudar as tabelas, acrescente um arquivo no fim. Nunca edite um já publicado.
const MIGRATIONS: &[&str] = &[
    include_str!("migrations/001_initial.sql"),
    include_str!("migrations/002_source_error.sql"),
    include_str!("migrations/003_expired_link.sql"),
    include_str!("migrations/004_initial_topics.sql"),
    include_str!("migrations/005_filtered_article.sql"),
    include_str!("migrations/006_first_fetch.sql"),
    include_str!("migrations/007_card_weights.sql"),
    include_str!("migrations/008_preference.sql"),
    include_str!("migrations/009_account.sql"),
    include_str!("migrations/010_account_choices.sql"),
    include_str!("migrations/011_account_story.sql"),
    include_str!("migrations/012_page_summary.sql"),
    include_str!("migrations/013_page_digest.sql"),
];

/// Aplica o que falta, tudo ou nada. O `user_version` guarda quantas já entraram.
pub(super) fn apply(connection: &mut Connection) -> Result<(), StorageError> {
    // Reserva a escrita antes de ler a versão, para dois programas não migrarem juntos.
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let version: u32 = transaction.pragma_query_value(None, "user_version", |row| row.get(0))?;

    let applied = version as usize;
    let Some(pending) = MIGRATIONS.get(applied..) else {
        return Err(StorageError::NewerSchema {
            found: applied,
            supported: MIGRATIONS.len(),
        });
    };
    if pending.is_empty() {
        return Ok(());
    }

    for sql in pending {
        transaction.execute_batch(sql)?;
    }
    transaction.pragma_update(None, "user_version", MIGRATIONS.len() as u32)?;
    transaction.commit()?;
    Ok(())
}
