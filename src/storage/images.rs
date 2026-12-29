//! Fotos que o feed não mandou e que a página da notícia pode ter.

use rusqlite::{Connection, params};

use super::StorageError;

/// Quantas vezes tentar abrir a página. O mesmo número está no índice `article_without_image`.
pub(super) const MAX_IMAGE_TRIES: i64 = 3;

/// O que a procura pela foto de um artigo deu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImageSearch {
    Found(String),
    /// A página abriu, mas não tem foto.
    Missing,
    /// A página não abriu. Vale tentar de novo.
    Failed,
}

/// Lista o número e o link dos artigos ainda sem foto, começando pelos mais novos.
///
/// Os que já falharam vão para o fim da fila, para não segurar os outros.
pub fn articles_without_image(
    connection: &Connection,
    limit: u32,
) -> Result<Vec<(i64, String)>, StorageError> {
    let mut statement = connection.prepare_cached(
        "SELECT id, canonical_url FROM article
         WHERE image_url IS NULL AND image_tries < 3
         ORDER BY image_tries, published_at DESC LIMIT ?1",
    )?;
    let articles = statement.query_map([limit], |row| Ok((row.get(0)?, row.get(1)?)))?;
    Ok(articles.collect::<Result<_, _>>()?)
}

/// Guarda o resultado da procura. O artigo pode já ter sido apagado, e então nada muda.
pub fn save_image(
    connection: &Connection,
    article_id: i64,
    search: &ImageSearch,
) -> Result<(), StorageError> {
    let (image_url, tries) = match search {
        ImageSearch::Found(url) => (Some(url), 1),
        ImageSearch::Missing => (None, MAX_IMAGE_TRIES),
        ImageSearch::Failed => (None, 1),
    };
    connection.execute(
        "UPDATE article SET image_url = ?2, image_tries = min(image_tries + ?3, ?4)
         WHERE id = ?1",
        params![article_id, image_url, tries, MAX_IMAGE_TRIES],
    )?;
    Ok(())
}
