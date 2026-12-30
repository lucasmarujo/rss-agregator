//! Foto e resumo que o feed não mandou e que a página da notícia pode ter.

use rusqlite::{Connection, params};

use super::StorageError;

/// Quantas vezes tentar abrir a página. O mesmo número está no índice `article_incomplete`.
pub(super) const MAX_PAGE_TRIES: i64 = 3;

/// Um artigo em que falta a foto ou o resumo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IncompleteArticle {
    pub id: i64,
    pub link: String,
    pub title: String,
}

/// O que a visita à página de um artigo deu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageVisit {
    /// A página abriu. O que ela não tem fica vazio, e não vale procurar de novo.
    Opened {
        image: Option<String>,
        summary: Option<String>,
    },
    /// A página não abriu. Vale tentar de novo.
    Failed,
}

/// Lista os artigos ainda sem foto ou sem resumo, começando pelos mais novos.
///
/// Os que já falharam vão para o fim da fila, para não segurar os outros.
pub fn incomplete_articles(
    connection: &Connection,
    limit: u32,
) -> Result<Vec<IncompleteArticle>, StorageError> {
    let mut statement = connection.prepare_cached(
        "SELECT id, canonical_url, title FROM article
         WHERE (image_url IS NULL OR summary IS NULL) AND page_tries < 3
         ORDER BY page_tries, published_at DESC LIMIT ?1",
    )?;
    let articles = statement.query_map([limit], |row| {
        Ok(IncompleteArticle {
            id: row.get(0)?,
            link: row.get(1)?,
            title: row.get(2)?,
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
    let (image, summary, tries) = match visit {
        PageVisit::Opened { image, summary } => (image.as_ref(), summary.as_ref(), MAX_PAGE_TRIES),
        PageVisit::Failed => (None, None, 1),
    };
    connection.execute(
        // Em algumas fontes, a foto da página é sempre a mesma marca.
        "UPDATE article SET
             image_url = coalesce(image_url,
                 (SELECT ?2 FROM source
                  WHERE source.id = source_id AND coalesce(settings ->> 'page_image', 1))),
             summary = coalesce(summary, ?3),
             page_tries = min(page_tries + ?4, ?5)
         WHERE id = ?1",
        params![article_id, image, summary, tries, MAX_PAGE_TRIES],
    )?;
    Ok(())
}
