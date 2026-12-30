//! Página Hoje.

use std::collections::HashSet;

use askama::Template;
use axum::Extension;
use axum::extract::State;

use super::{Feed, Page, Reader, read, render};
use crate::domain::{Article, photos_first, take_lead};

/// Notícias antes dos vídeos: uma fileira do Jornal.
const NEWS_BEFORE_VIDEOS: usize = 3;

#[derive(Template)]
#[template(path = "home.html")]
struct HomePage {
    current: &'static str,
    /// A manchete, que aparece sobre a praia ou no alto da folha.
    lead: Option<Article>,
    news: Vec<Article>,
    videos: Vec<Article>,
    more: Vec<Article>,
    news_count: usize,
    /// Números das notícias que o leitor salvou.
    saved: HashSet<u64>,
}

pub async fn show(State(feed): State<Feed>, Extension(Reader(account)): Extension<Reader>) -> Page {
    let (articles, saved) = read(feed, move |feed| {
        Ok((feed.articles(account)?, feed.saved_ids(account)?))
    })
    .await?;
    let (videos, mut news): (Vec<_>, Vec<_>) = articles.into_iter().partition(Article::is_video);
    let news_count = news.len();
    let lead = take_lead(&mut news);
    photos_first(&mut news);
    let mut news = news.into_iter();
    render(HomePage {
        current: "home",
        lead,
        news: news.by_ref().take(NEWS_BEFORE_VIDEOS).collect(),
        videos,
        more: news.collect(),
        news_count,
        saved,
    })
}
