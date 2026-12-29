//! Notícias que o leitor salvou.

use askama::Template;
use axum::Extension;
use axum::extract::State;

use super::{Feed, Page, Reader, read, render};
use crate::domain::Article;

#[derive(Template)]
#[template(path = "saved.html")]
struct SavedPage {
    current: &'static str,
    articles: Vec<Article>,
    /// Só há o que filtrar quando a lista tem notícias e vídeos.
    mixed: bool,
}

pub async fn show(State(feed): State<Feed>, Extension(Reader(account)): Extension<Reader>) -> Page {
    let articles = read(feed, move |feed| feed.saved(account)).await?;
    let videos = articles.iter().filter(|item| item.is_video()).count();
    render(SavedPage {
        current: "saved",
        mixed: videos > 0 && videos < articles.len(),
        articles,
    })
}
