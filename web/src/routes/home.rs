//! Página Hoje.

use askama::Template;
use axum::extract::State;

use super::{Feed, Page, render};
use crate::domain::Article;

#[derive(Template)]
#[template(path = "home.html")]
struct HomePage {
    current: &'static str,
    /// A manchete, que aparece sobre a praia ou no alto da folha.
    lead: Option<Article>,
    news: Vec<Article>,
    news_count: usize,
}

pub async fn show(State(feed): State<Feed>) -> Page {
    let articles = feed.articles()?;
    let news_count = articles.len();
    let mut news = articles.into_iter();
    render(HomePage {
        current: "home",
        lead: news.next(),
        news: news.collect(),
        news_count,
    })
}
