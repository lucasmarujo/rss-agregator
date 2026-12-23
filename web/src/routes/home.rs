//! Página Hoje.

use askama::Template;
use axum::extract::State;

use super::{Feed, Page, render};
use crate::domain::Article;

#[derive(Template)]
#[template(path = "home.html")]
struct HomePage {
    current: &'static str,
    articles: Vec<Article>,
}

pub async fn show(State(feed): State<Feed>) -> Page {
    render(HomePage {
        current: "home",
        articles: feed.articles()?,
    })
}
