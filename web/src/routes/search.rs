//! Busca nas notícias guardadas, com filtros de data, tema e fonte.

use std::collections::HashSet;

use askama::Template;
use axum::Extension;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use serde::Deserialize;

use super::{Feed, Page, Reader, read, render};
use crate::data::MAX_RESULTS;
use crate::domain::{Article, Search, Source, Topic};
use crate::t;

const MAX_TEXT: usize = 100;
/// As datas que dá para escolher, além dos 30 dias.
fn periods() -> [(u8, &'static str); 2] {
    [
        (1, t("Últimas 24 horas", "Last 24 hours")),
        (7, t("Últimos 7 dias", "Last 7 days")),
    ]
}

/// O que vem no endereço. Fica como texto porque o formulário manda vazio o que não foi escolhido.
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Address {
    q: String,
    days: String,
    topic: String,
    source: String,
}

#[derive(Template)]
#[template(path = "search.html")]
struct SearchPage {
    current: &'static str,
    search: Search,
    periods: [(u8, &'static str); 2],
    topics: Vec<Topic>,
    sources: Vec<Source>,
    articles: Vec<Article>,
    /// Achou mais do que a página mostra.
    has_more: bool,
    saved: HashSet<u64>,
}

pub async fn show(
    State(feed): State<Feed>,
    Extension(Reader(account)): Extension<Reader>,
    address: Result<Query<Address>, QueryRejection>,
) -> Page {
    // Um endereço estragado abre a busca vazia, em vez de um erro.
    let Query(address) = address.unwrap_or_default();
    let page = read(feed, move |feed| {
        let topics = feed.topics(account)?;
        let mut sources = feed.sources(account)?;
        // A busca não olha as fontes pausadas.
        sources.retain(|source| !source.paused);
        let text: String = address.q.trim().chars().take(MAX_TEXT).collect();
        let days = address.days.parse().ok();
        let topic = address.topic.parse().ok();
        let source = address.source.parse().ok();
        // Um filtro que não está na lista é ignorado: a pessoa pode ter apagado o tema.
        let search = Search {
            text,
            days: days
                .filter(|days| periods().iter().any(|(period, _)| period == days))
                .unwrap_or(Search::MAX_DAYS),
            topic: topic.filter(|id| topics.iter().any(|topic| topic.id == *id)),
            source: source.filter(|id| sources.iter().any(|source| source.id == *id)),
        };
        let mut articles = if search.is_started() {
            feed.search(account, &search)?
        } else {
            Vec::new()
        };
        let has_more = articles.len() > MAX_RESULTS;
        articles.truncate(MAX_RESULTS);
        Ok(SearchPage {
            current: "search",
            search,
            periods: periods(),
            topics,
            sources,
            articles,
            has_more,
            saved: feed.saved_ids(account)?,
        })
    });
    render(page.await?)
}
