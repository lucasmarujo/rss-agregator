//! Página Hoje.

use askama::Template;
use axum::extract::State;

use super::{Feed, Page, render};
use crate::domain::Article;

#[derive(Template)]
#[template(path = "home.html")]
struct HomePage {
    current: &'static str,
    /// A manchete, que aparece sobre a praia.
    lead: Option<Article>,
    news: Vec<Article>,
}

pub async fn show(State(feed): State<Feed>) -> Page {
    let mut news = feed.articles()?.into_iter();
    render(HomePage {
        current: "home",
        lead: news.next(),
        news: news.collect(),
    })
}
