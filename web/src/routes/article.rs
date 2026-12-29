//! Página da notícia: resumo e botão para ler na fonte.

use askama::Template;
use axum::extract::{Path, State};

use super::{Feed, Page, read, render};
use crate::domain::{Article, Block};
use crate::error::AppError;

const NEXT_ARTICLES: usize = 3;

#[derive(Template)]
#[template(path = "article.html")]
struct ArticlePage {
    current: &'static str,
    article: Article,
    next: Vec<Article>,
}

pub async fn show(State(feed): State<Feed>, Path(id): Path<String>) -> Page {
    let id = id.parse().map_err(|_| AppError::NotFound)?;
    let (article, mut next) = read(feed, move |feed| {
        let Some(article) = feed.article(id)? else {
            return Ok(None);
        };
        Ok(Some((article, feed.articles()?)))
    })
    .await?
    .ok_or(AppError::NotFound)?;
    next.retain(|item| item.id != id && !item.is_video());
    next.truncate(NEXT_ARTICLES);
    render(ArticlePage {
        current: "",
        article,
        next,
    })
}
