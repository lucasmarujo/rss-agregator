//! O que só a página da notícia tem: o resumo organizado e a foto ou a descrição que o feed não mandou.

use rusqlite::{Connection, OptionalExtension, params};

use super::StorageError;
use crate::pipeline::Digest;

/// Quantas vezes tentar abrir a página. O mesmo número está no índice `article_unread_page`.
pub(super) const MAX_PAGE_TRIES: i64 = 3;

/// Um artigo com a página ainda por abrir.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IncompleteArticle {
    pub id: i64,
    pub link: String,
    pub title: String,
    pub summary: Option<String>,
}

/// O que a visita à página de um artigo deu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageVisit {
    /// A página abriu. O que ela não tem fica vazio, e não vale procurar de novo.
    Opened {
        image: Option<String>,
        summary: Option<String>,
        digest: Option<Digest>,
    },
    /// A página não abriu. Vale tentar de novo.
    Failed,
}

/// Lista os artigos com a página ainda por abrir, começando pelos mais novos.
///
/// De um vídeo só vale abrir a página quando falta a foto ou a descrição.
///
/// Os que já falharam vão para o fim da fila, para não segurar os outros.
pub fn incomplete_articles(
    connection: &Connection,
    limit: u32,
) -> Result<Vec<IncompleteArticle>, StorageError> {
    let mut statement = connection.prepare_cached(
        "SELECT article.id, canonical_url, title, summary
         FROM article JOIN source ON source.id = source_id
         WHERE page_tries < 3
           AND (kind != 'youtube' OR image_url IS NULL OR summary IS NULL)
         ORDER BY page_tries, published_at DESC LIMIT ?1",
    )?;
    let articles = statement.query_map([limit], |row| {
        Ok(IncompleteArticle {
            id: row.get(0)?,
            link: row.get(1)?,
            title: row.get(2)?,
            summary: row.get(3)?,
        })
    })?;
    Ok(articles.collect::<Result<_, _>>()?)
}

/// Guarda o que a página tinha, sem trocar o que o feed mandou.
///
/// O artigo pode já ter sido apagado, e então nada muda.
pub fn save_page(
    connection: &Connection,
    article_id: i64,
    visit: &PageVisit,
) -> Result<(), StorageError> {
    let (image, summary, digest, tries) = match visit {
        PageVisit::Opened {
            image,
            summary,
            digest,
        } => (
            image.as_ref(),
            summary.as_ref(),
            digest.as_ref().map(Digest::to_text),
            MAX_PAGE_TRIES,
        ),
        PageVisit::Failed => (None, None, None, 1),
    };
    connection.execute(
        // Em algumas fontes, a foto da página é sempre a mesma marca.
        "UPDATE article SET
             image_url = coalesce(image_url,
                 (SELECT ?2 FROM source
                  WHERE source.id = source_id AND coalesce(settings ->> 'page_image', 1))),
             summary = coalesce(summary, ?3),
             digest = coalesce(?6, digest),
             page_tries = min(page_tries + ?4, ?5)
         WHERE id = ?1",
        params![article_id, image, summary, tries, MAX_PAGE_TRIES, digest],
    )?;
    Ok(())
}

/// O resumo organizado do artigo que tem este link, se a página dele já foi lida.
pub fn article_digest(connection: &Connection, link: &str) -> Result<Option<Digest>, StorageError> {
    let mut statement =
        connection.prepare_cached("SELECT digest FROM article WHERE canonical_url = ?1")?;
    let digest: Option<Option<String>> =
        statement.query_row([link], |row| row.get(0)).optional()?;
    Ok(digest.flatten().map(|text| Digest::from_text(&text)))
}
