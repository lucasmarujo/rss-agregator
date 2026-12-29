//! Nota de cada notícia no banco.

use rusqlite::{Connection, TransactionBehavior, params};

use super::StorageError;
use crate::pipeline::{SUMMARY_PENALTY, Score, Signals};

/// Refaz as notas e devolve quantas mudaram.
///
/// Chame de tempos em tempos, porque a novidade diminui, e também depois de mudar o peso
/// de um tema ou a confiança de uma fonte.
pub fn update_scores(connection: &mut Connection, now: i64) -> Result<usize, StorageError> {
    // Reserva a escrita antes de ler, para outro programa não mudar o banco no meio.
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let mut changed = Vec::new();
    {
        let mut statement = transaction.prepare_cached(
            "SELECT story.id, story.score,
                    (SELECT coalesce(max(weight - iif(in_title, 0, ?1)), 0)
                     FROM story_topic JOIN topic ON topic.id = topic_id
                     WHERE story_id = story.id AND topic.enabled = 1 AND account_id IS NULL),
                    max(source.trust),
                    -- Duas fontes com o mesmo link não confirmam nada uma da outra.
                    min(count(DISTINCT source.id), count(DISTINCT canonical_url)),
                    max(coalesce(published_at, first_seen_at))
             FROM story
             JOIN article ON article.story_id = story.id
             JOIN source ON source.id = source_id
             GROUP BY story.id",
        )?;
        let mut rows = statement.query([SUMMARY_PENALTY])?;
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
