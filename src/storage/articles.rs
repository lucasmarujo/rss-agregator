//! Gravação dos artigos.

use rusqlite::{Connection, Transaction, params};

use super::{StorageError, topics};
use crate::pipeline::Article;

/// Por quanto tempo uma notícia fica no banco: 30 dias, em segundos.
const KEEP: i64 = 30 * 24 * 60 * 60;

/// Grava os artigos novos de uma fonte e devolve quantos entraram.
///
/// Fica de fora o que já está ou já esteve no banco, pelo link ou pelo identificador da
/// fonte, e o que foi publicado há mais de 30 dias.
/// Recebe a transação para quem chama gravar tudo da fonte de uma vez só.
pub fn save_articles(
    transaction: &Transaction<'_>,
    source_id: i64,
    articles: &[Article],
    now: i64,
) -> Result<usize, StorageError> {
    let mut is_known = transaction.prepare_cached(
        "SELECT EXISTS (SELECT 1 FROM article WHERE canonical_url = ?1)
             OR EXISTS (SELECT 1 FROM article WHERE source_id = ?2 AND external_id = ?3)
             OR EXISTS (SELECT 1 FROM expired_link WHERE canonical_url = ?1)",
    )?;
    let mut insert_story =
        transaction.prepare_cached("INSERT INTO story (title, first_seen_at) VALUES (?1, ?2)")?;
    let mut insert_article = transaction.prepare_cached(
        "INSERT INTO article (source_id, story_id, external_id, canonical_url, title,
                              summary, author, image_url, published_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
    )?;

    let matcher = topics::matcher(transaction)?;

    let date = |article: &Article| article.published_at.unwrap_or(now);
    let mut recent: Vec<_> = articles
        .iter()
        .filter(|article| date(article) > now - KEEP)
        .collect();
    // A lista desempata pelo `id`: a mais nova entra por último para aparecer primeiro.
    recent.sort_by_key(|article| date(article));

    let mut saved = 0;
    for article in recent {
        let known: bool = is_known.query_row(
            params![article.canonical_url, source_id, article.external_id],
            |row| row.get(0),
        )?;
        if known {
            continue;
        }

        // Cada artigo começa como uma notícia própria. Juntar títulos parecidos vem depois.
        let story_id = insert_story.insert(params![article.title, now])?;
        insert_article.execute(params![
            source_id,
            story_id,
            article.external_id,
            article.canonical_url,
            article.title,
            article.summary,
            article.author,
            article.image_url,
            article.published_at,
        ])?;
        let texts = [
            article.title.as_str(),
            article.summary.as_deref().unwrap_or_default(),
        ];
        topics::tag(transaction, &matcher, story_id, &texts)?;
        saved += 1;
    }
    Ok(saved)
}

/// Apaga as notícias que chegaram há mais de 30 dias, menos as salvas, e devolve quantas foram.
pub fn delete_old_stories(connection: &mut Connection, now: i64) -> Result<usize, StorageError> {
    let limit = now - KEEP;
    let transaction = connection.transaction()?;
    // Pela data, `save_articles` já recusa quem foi publicado antes de chegar aqui.
    // Os outros voltariam enquanto o feed ainda os mandasse.
    transaction.execute(
        "INSERT OR IGNORE INTO expired_link (canonical_url)
         SELECT canonical_url
         FROM story JOIN article ON article.story_id = story.id
         WHERE first_seen_at <= ?1 AND state <> 'salva'
           AND (published_at IS NULL OR published_at >= first_seen_at)",
        [limit],
    )?;
    // Os artigos, temas e avisos da notícia saem junto com ela.
    let deleted = transaction.execute(
        "DELETE FROM story WHERE first_seen_at <= ?1 AND state <> 'salva'",
        [limit],
    )?;
    transaction.commit()?;
    Ok(deleted)
}
