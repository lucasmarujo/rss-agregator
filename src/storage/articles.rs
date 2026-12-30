//! Gravação dos artigos.

use rusqlite::{Connection, OptionalExtension, Transaction, params};

use super::pages::MAX_PAGE_TRIES;
use super::{StorageError, topics};
use crate::pipeline::{Article, SIMILAR_WINDOW, TitleIndex};

/// Por quanto tempo uma notícia fica no banco: 30 dias, em segundos.
const KEEP: i64 = 30 * 24 * 60 * 60;

/// Notícias que já passaram desse tempo e que ninguém salvou, no desktop nem no site.
const EXPIRED: &str = "first_seen_at <= ?1 AND state <> 'salva'
     AND NOT EXISTS (SELECT 1 FROM account_story WHERE story_id = story.id)";

/// Grava os artigos novos de uma fonte e devolve quantos entraram.
///
/// Fica de fora o que esta fonte já mandou, pelo link ou pelo identificador, o que já foi
/// apagado e o que foi publicado há mais de 30 dias.
/// Link igual ou título parecido com o de outro artigo entra na mesma notícia.
/// Recebe a transação para quem chama gravar tudo da fonte de uma vez só.
pub fn save_articles(
    transaction: &Transaction<'_>,
    source_id: i64,
    articles: &[Article],
    now: i64,
) -> Result<usize, StorageError> {
    let mut is_known = transaction.prepare_cached(
        "SELECT EXISTS (SELECT 1 FROM article WHERE source_id = ?2 AND canonical_url = ?1)
             OR EXISTS (SELECT 1 FROM article WHERE source_id = ?2 AND external_id = ?3)
             OR EXISTS (SELECT 1 FROM expired_link WHERE canonical_url = ?1)",
    )?;
    let mut story_of_link = transaction
        .prepare_cached("SELECT story_id FROM article WHERE canonical_url = ?1 LIMIT 1")?;
    let mut insert_story =
        transaction.prepare_cached("INSERT INTO story (title, first_seen_at) VALUES (?1, ?2)")?;
    let mut insert_article = transaction.prepare_cached(
        "INSERT INTO article (source_id, story_id, external_id, canonical_url, title,
                              summary, author, image_url, published_at, page_tries)
         SELECT id, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9,
                iif(?6 IS NULL OR coalesce(settings ->> 'page_image', 1), 0, ?10)
         FROM source WHERE id = ?1",
    )?;

    let matcher = topics::matcher(transaction)?;

    let date = |article: &Article| article.published_at.unwrap_or(now);
    let mut recent: Vec<_> = articles
        .iter()
        .filter(|article| date(article) > now - KEEP)
        .collect();
    // A lista desempata pelo `id`: a mais nova entra por último para aparecer primeiro.
    recent.sort_by_key(|article| date(article));

    // Só é montado se chegar algo novo, o que na maioria das buscas não acontece.
    let mut titles = None;
    let mut saved = 0;
    for article in recent {
        let known: bool = is_known.query_row(
            params![article.canonical_url, source_id, article.external_id],
            |row| row.get(0),
        )?;
        if known {
            continue;
        }

        let date = date(article);
        let titles = match &mut titles {
            Some(titles) => titles,
            // O primeiro artigo novo é o mais antigo deles.
            None => titles.insert(titles_since(transaction, date - SIMILAR_WINDOW)?),
        };
        let same_link = story_of_link
            .query_row([&article.canonical_url], |row| row.get(0))
            .optional()?;
        let story_id = match same_link.or_else(|| titles.find(date, &article.title)) {
            Some(story_id) => story_id,
            None => insert_story.insert(params![article.title, now])?,
        };
        titles.add(story_id, date, &article.title);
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
            MAX_PAGE_TRIES,
        ])?;
        let summary = article.summary.as_deref().unwrap_or_default();
        topics::tag(transaction, &matcher, story_id, &article.title, summary)?;
        saved += 1;
    }
    Ok(saved)
}

/// Guarda à parte os artigos que o filtro de assunto barrou, para conferir se ele errou.
///
/// Eles não viram notícia. A data guardada é a da primeira vez que foram barrados.
pub fn save_filtered(
    transaction: &Transaction<'_>,
    source_id: i64,
    articles: &[Article],
    now: i64,
) -> Result<(), StorageError> {
    let mut insert = transaction.prepare_cached(
        "INSERT OR IGNORE INTO filtered_article (source_id, canonical_url, title, filtered_at)
         VALUES (?1, ?2, ?3, ?4)",
    )?;
    for article in articles {
        insert.execute(params![
            source_id,
            article.canonical_url,
            article.title,
            now
        ])?;
    }
    Ok(())
}

/// Títulos dos artigos publicados a partir de `oldest`. Sem data, vale a de chegada.
fn titles_since(transaction: &Transaction<'_>, oldest: i64) -> Result<TitleIndex, StorageError> {
    let mut statement = transaction.prepare_cached(
        "SELECT story_id, coalesce(published_at, first_seen_at) AS date, article.title
         FROM article JOIN story ON story.id = story_id
         WHERE date >= ?1",
    )?;
    let mut rows = statement.query([oldest])?;
    let mut titles = TitleIndex::default();
    while let Some(row) = rows.next()? {
        let title = row.get_ref(2)?.as_str().map_err(rusqlite::Error::from)?;
        titles.add(row.get(0)?, row.get(1)?, title);
    }
    Ok(titles)
}

/// Apaga as notícias que chegaram há mais de 30 dias, menos as salvas, e devolve quantas foram.
///
/// O que o filtro de assunto barrou também sai depois desse tempo, sem entrar na conta.
pub fn delete_old_stories(connection: &mut Connection, now: i64) -> Result<usize, StorageError> {
    let limit = now - KEEP;
    let transaction = connection.transaction()?;
    // Pela data, `save_articles` já recusa quem foi publicado antes de chegar aqui.
    // Os outros voltariam enquanto o feed ainda os mandasse.
    transaction.execute(
        &format!(
            "INSERT OR IGNORE INTO expired_link (canonical_url)
             SELECT canonical_url
             FROM story JOIN article ON article.story_id = story.id
             WHERE {EXPIRED}
               AND (published_at IS NULL OR published_at >= first_seen_at)"
        ),
        [limit],
    )?;
    // Os artigos, temas e avisos da notícia saem junto com ela.
    let deleted = transaction.execute(&format!("DELETE FROM story WHERE {EXPIRED}"), [limit])?;
    transaction.execute(
        "DELETE FROM filtered_article WHERE filtered_at <= ?1",
        [limit],
    )?;
    transaction.commit()?;
    Ok(deleted)
}
