//! Fontes prontas, que a pessoa só liga e desliga.

use rusqlite::{Connection, params};

use super::StorageError;

struct CatalogSource {
    name: &'static str,
    url: &'static str,
    enabled: bool,
    notify_level: &'static str,
    /// Regras próprias da fonte, no formato da coluna `settings`.
    settings: &'static str,
}

impl CatalogSource {
    const fn new(name: &'static str, url: &'static str) -> Self {
        Self {
            name,
            url,
            enabled: true,
            notify_level: "importante",
            settings: r#"{"version":1}"#,
        }
    }
}

/// As fontes da seção 6 do planejamento que são RSS ou Atom.
const CATALOG: [CatalogSource; 10] = [
    CatalogSource::new("OpenAI", "https://openai.com/news/rss.xml"),
    CatalogSource {
        // Feito por terceiros: só valem os links que levam ao site da Anthropic.
        settings: r#"{"version":1,"link_host":"anthropic.com"}"#,
        ..CatalogSource::new(
            "Anthropic",
            "https://raw.githubusercontent.com/Olshansk/rss-feeds/main/feeds/feed_anthropic_news.xml",
        )
    },
    CatalogSource::new("Google DeepMind", "https://deepmind.google/blog/rss.xml"),
    CatalogSource::new("Google AI", "https://blog.google/technology/ai/rss/"),
    CatalogSource::new("Hugging Face", "https://huggingface.co/blog/feed.xml"),
    CatalogSource::new(
        "TechCrunch AI",
        "https://techcrunch.com/category/artificial-intelligence/feed/",
    ),
    CatalogSource::new(
        "The Verge AI",
        "https://www.theverge.com/rss/ai-artificial-intelligence/index.xml",
    ),
    CatalogSource::new(
        "Simon Willison",
        "https://simonwillison.net/atom/everything/",
    ),
    CatalogSource::new(
        "Versões do Claude Code",
        "https://github.com/anthropics/claude-code/releases.atom",
    ),
    CatalogSource {
        // São centenas de artigos por dia: desligada, sem avisos e buscada uma vez por dia.
        enabled: false,
        notify_level: "nunca",
        settings: r#"{"version":1,"fetch_interval":86400}"#,
        ..CatalogSource::new("arXiv cs.AI", "https://rss.arxiv.org/rss/cs.AI")
    },
];

/// Põe no banco as fontes prontas que ainda não estão lá e devolve quantas entraram.
///
/// Pode ser chamada toda vez que o programa abre: o que a pessoa já mudou fica como está.
pub fn add_catalog(connection: &mut Connection) -> Result<usize, StorageError> {
    let transaction = connection.transaction()?;
    let mut added = 0;
    {
        let mut insert = transaction.prepare(
            "INSERT INTO source (name, url, kind, origin, enabled, notify_level, settings)
             VALUES (?1, ?2, 'rss', 'catalogo', ?3, ?4, ?5)
             ON CONFLICT (url) DO NOTHING",
        )?;
        for source in &CATALOG {
            added += insert.execute(params![
                source.name,
                source.url,
                source.enabled,
                source.notify_level,
                source.settings,
            ])?;
        }
    }
    transaction.commit()?;
    Ok(added)
}
