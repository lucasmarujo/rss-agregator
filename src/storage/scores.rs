//! Nota de cada notícia para a conta deste computador.
//!
//! O site não usa estas notas: ele calcula as de cada conta na hora de ler.

use rusqlite::{Connection, TransactionBehavior, params};

use super::StorageError;
use super::stories::{TAGGED, VISIBLE};
use crate::pipeline::{SUMMARY_PENALTY, Score, Signals};

/// Refaz as notas e devolve quantas mudaram.
///
/// Chame de tempos em tempos, porque a novidade diminui, e também depois de mudar o peso
/// de um tema ou as fontes da conta.
pub fn update_scores(
    connection: &mut Connection,
    account_id: i64,
    now: i64,
) -> Result<usize, StorageError> {
    // Reserva a escrita antes de ler, para outro programa não mudar o banco no meio.
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let mut changed = Vec::new();
    {
        let mut statement = transaction.prepare_cached(&format!(
            "WITH {VISIBLE}, {TAGGED},
             best AS (SELECT story_id, max(points) AS points FROM tagged GROUP BY story_id)
             SELECT story.id, score, coalesce(points, 0), max(trust),
                    -- Duas fontes com o mesmo link não confirmam nada uma da outra.
                    min(count(DISTINCT source_id), count(DISTINCT canonical_url)),
                    max(coalesce(published_at, first_seen_at))
             FROM visible
             JOIN story ON story.id = visible.story_id
             LEFT JOIN best ON best.story_id = story.id
             GROUP BY story.id"
        ))?;
        let mut rows = statement.query([account_id, SUMMARY_PENALTY])?;
        while let Some(row) = rows.next()? {
            let signals = Signals {
                topic_weight: row.get(2)?,
                trust: row.get(3)?,
                sources: row.get(4)?,
                newest: row.get(5)?,
            };
            let score = Score::new(signals, now).total();
            if score != row.get::<_, i64>(1)? {
                changed.push((row.get::<_, i64>(0)?, score));
            }
        }

        let mut update = transaction.prepare_cached("UPDATE story SET score = ?2 WHERE id = ?1")?;
        for (story_id, score) in &changed {
            update.execute(params![story_id, score])?;
        }
    }
    transaction.commit()?;
    Ok(changed.len())
}
