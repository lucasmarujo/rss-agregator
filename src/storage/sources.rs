//! Estado da busca de cada fonte.

use rusqlite::{Connection, params};

use super::StorageError;
use crate::feed::{Adapter, Validators};

/// Uma fonte ligada que já passou da hora de ser buscada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DueSource {
    pub id: i64,
    pub url: String,
    pub adapter: Adapter,
    pub validators: Validators,
    pub content_hash: Option<String>,
    /// Quantas buscas seguidas falharam.
    pub failure_count: u32,
    /// Espera própria entre buscas, em segundos, para feeds que mudam pouco ou são enormes.
    pub fetch_interval: Option<i64>,
    /// Único site para onde os links podem apontar, para feeds feitos por terceiros.
    pub link_host: Option<String>,
    /// Deixa de fora os vídeos curtos do YouTube.
    pub hide_shorts: bool,
    /// Só aceita notícias de IA, para fontes que também falam de outros assuntos.
    pub only_ai: bool,
}

/// Uma fonte escolhida pela pessoa, ainda fora do banco.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewSource {
    pub name: String,
    pub url: String,
    pub adapter: Adapter,
    /// Código do canal ou da playlist na plataforma.
    pub external_ref: Option<String>,
}

/// Salva a fonte, para ser buscada logo. Devolve `false` se ela já estava na lista.
pub fn add_source(connection: &Connection, source: &NewSource) -> Result<bool, StorageError> {
    let added = connection.execute(
        "INSERT INTO source (name, url, kind, origin, external_ref)
         VALUES (?1, ?2, ?3, 'usuario', ?4)
         ON CONFLICT (url) DO NOTHING",
        params![
            source.name,
            source.url,
            source.adapter.kind(),
            source.external_ref,
        ],
    )?;
    Ok(added == 1)
}

/// Lista as fontes vencidas, começando pela que espera há mais tempo.
///
/// Fonte de uma plataforma que ainda não sabemos ler fica de fora, e também a que alguém
/// adicionou pelo site e ninguém mais segue.
pub fn due_sources(connection: &Connection, now: i64) -> Result<Vec<DueSource>, StorageError> {
    let mut statement = connection.prepare_cached(
        "SELECT id, url, etag, last_modified, content_hash, failure_count,
                settings ->> 'fetch_interval', settings ->> 'link_host', kind,
                coalesce(settings ->> 'hide_shorts', 0),
                coalesce(settings ->> 'only_ai', 0)
         FROM source
         WHERE enabled = 1 AND next_fetch_at <= ?1
           AND (origin = 'catalogo'
                OR NOT EXISTS (SELECT 1 FROM account_source WHERE source_id = source.id)
                OR EXISTS (SELECT 1 FROM account_source
                           WHERE source_id = source.id AND removed = 0 AND paused = 0))
         ORDER BY next_fetch_at, id",
    )?;
    let sources = statement.query_map([now], |row| {
        let Some(adapter) = Adapter::from_kind(row.get_ref(8)?.as_str()?) else {
            return Ok(None);
        };
        Ok(Some(DueSource {
            id: row.get(0)?,
            url: row.get(1)?,
            adapter,
            validators: Validators {
                etag: row.get(2)?,
                last_modified: row.get(3)?,
            },
            content_hash: row.get(4)?,
            failure_count: row.get(5)?,
            fetch_interval: row.get(6)?,
            link_host: row.get(7)?,
            hide_shorts: row.get(9)?,
            only_ai: row.get(10)?,
        }))
    })?;
    Ok(sources
        .filter_map(Result::transpose)
        .collect::<Result<_, _>>()?)
}

/// Registra que a busca deu certo e nada mudou.
pub fn mark_unchanged(
    connection: &Connection,
    source_id: i64,
    next_fetch_at: i64,
) -> Result<(), StorageError> {
    connection.execute(
        "UPDATE source
         SET next_fetch_at = ?2, failure_count = 0, failing_since = NULL, last_error = NULL
         WHERE id = ?1",
        params![source_id, next_fetch_at],
    )?;
    Ok(())
}

/// Registra que chegou conteúdo novo. Devolve `false` se a fonte foi apagada nesse meio tempo.
///
/// `first_fetch_at` guarda só a primeira vez.
pub fn mark_fetched(
    connection: &Connection,
    source_id: i64,
    validators: &Validators,
    content_hash: &str,
    now: i64,
    next_fetch_at: i64,
) -> Result<bool, StorageError> {
    let changed = connection.execute(
        "UPDATE source
         SET etag = ?2, last_modified = ?3, content_hash = ?4, next_fetch_at = ?5,
             first_fetch_at = coalesce(first_fetch_at, ?6),
             failure_count = 0, failing_since = NULL, last_error = NULL
         WHERE id = ?1",
        params![
            source_id,
            validators.etag,
            validators.last_modified,
            content_hash,
            next_fetch_at,
            now,
        ],
    )?;
    Ok(changed == 1)
}

/// Registra uma falha. `failing_since` guarda só a primeira da sequência.
pub fn mark_failed(
    connection: &Connection,
    source_id: i64,
    error: &str,
    now: i64,
    next_fetch_at: i64,
) -> Result<(), StorageError> {
    connection.execute(
        "UPDATE source
         SET next_fetch_at = ?4, failure_count = failure_count + 1,
             failing_since = coalesce(failing_since, ?3), last_error = ?2
         WHERE id = ?1",
        params![source_id, error, now, next_fetch_at],
    )?;
    Ok(())
}
