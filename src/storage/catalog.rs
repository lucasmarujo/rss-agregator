//! Fontes prontas, que a pessoa só liga e desliga.

use rusqlite::{Connection, params};

use super::StorageError;

struct CatalogSource {
    name: &'static str,
    url: &'static str,
    /// Adaptador que lê a fonte.
    kind: &'static str,
    enabled: bool,
    notify_level: &'static str,
    /// Pontos que a fonte dá para a nota, de 0 a 20.
    trust: i64,
    /// Regras próprias da fonte, no formato da coluna `settings`.
    settings: &'static str,
}

impl CatalogSource {
    const fn new(name: &'static str, url: &'static str) -> Self {
        Self {
            name,
            url,
            kind: "rss",
            enabled: true,
            notify_level: "importante",
            trust: 10,
            settings: r#"{"version":1}"#,
        }
    }

    /// Fonte de quem faz os modelos: a notícia dela já é a confirmação.
    const fn official(name: &'static str, url: &'static str) -> Self {
        Self {
            trust: 20,
            ..Self::new(name, url)
        }
    }
}

/// Histórias com pelo menos 50 pontos e um destes termos de IA no título.
const HACKER_NEWS: &str = concat!(
    "https://hn.algolia.com/api/v1/search_by_date?tags=story&hitsPerPage=50",
    "&numericFilters=points%3E%3D50&restrictSearchableAttributes=title&typoTolerance=false",
    "&query=AI+LLM+OpenAI+Anthropic+Claude+ChatGPT+Gemini+DeepMind",
    // Sem isto, a busca exigiria todos os termos no mesmo título.
    "&optionalWords=AI+LLM+OpenAI+Anthropic+Claude+ChatGPT+Gemini+DeepMind",
);

/// As fontes da seção 6 do planejamento.
const CATALOG: [CatalogSource; 11] = [
    CatalogSource::official("OpenAI", "https://openai.com/news/rss.xml"),
    CatalogSource {
        // Feito por terceiros: só valem os links que levam ao site da Anthropic.
        settings: r#"{"version":1,"link_host":"anthropic.com"}"#,
        ..CatalogSource::official(
            "Anthropic",
            "https://raw.githubusercontent.com/Olshansk/rss-feeds/main/feeds/feed_anthropic_news.xml",
        )
    },
    CatalogSource::official("Google DeepMind", "https://deepmind.google/blog/rss.xml"),
    CatalogSource::official("Google AI", "https://blog.google/technology/ai/rss/"),
    CatalogSource::new("Hugging Face", "https://huggingface.co/blog/feed.xml"),
    CatalogSource::new(
        "TechCrunch AI",
        "https://techcrunch.com/category/artificial-intelligence/feed/",
    ),
    CatalogSource::new(
        "The Verge AI",
        "https://www.theverge.com/rss/ai-artificial-intelligence/index.xml",
    ),
    CatalogSource {
        // Também fala de banco de dados e Python.
        settings: r#"{"version":1,"only_ai":true}"#,
        ..CatalogSource::new(
            "Simon Willison",
            "https://simonwillison.net/atom/everything/",
        )
    },
    CatalogSource::new(
        "Versões do Claude Code",
        "https://github.com/anthropics/claude-code/releases.atom",
    ),
    CatalogSource {
        kind: "hackernews",
        ..CatalogSource::new("Hacker News", HACKER_NEWS)
    },
    CatalogSource {
        // São centenas de artigos por dia: desligada, sem avisos e buscada uma vez por dia.
        enabled: false,
        notify_level: "nunca",
        settings: r#"{"version":1,"fetch_interval":86400,"page_image":false}"#,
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
            "INSERT INTO source (name, url, kind, origin, enabled, notify_level, settings, trust)
             VALUES (?1, ?2, ?3, 'catalogo', ?4, ?5, ?6, ?7)
             ON CONFLICT (url) DO NOTHING",
        )?;
        for source in &CATALOG {
            added += insert.execute(params![
                source.name,
                source.url,
                source.kind,
                source.enabled,
                source.notify_level,
                source.settings,
                source.trust,
            ])?;
        }
    }
    transaction.commit()?;
    Ok(added)
}
