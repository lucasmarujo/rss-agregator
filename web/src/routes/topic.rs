//! Notícias de um tema.

use std::collections::HashSet;

use askama::Template;
use axum::Extension;
use axum::extract::{Path, State};

use super::{Feed, Page, Reader, read, render};
use crate::domain::{Article, Topic, photos_first};
use crate::error::AppError;

#[derive(Template)]
#[template(path = "topic.html")]
struct TopicPage {
    current: &'static str,
    topic: Topic,
    articles: Vec<Article>,
    /// Números das notícias que o leitor salvou.
    saved: HashSet<u64>,
}

pub async fn show(
    State(feed): State<Feed>,
    Extension(Reader(account)): Extension<Reader>,
    Path(id): Path<String>,
) -> Page {
    let id = id.parse().map_err(|_| AppError::NotFound)?;
    let (topic, mut articles, saved) = read(feed, move |feed| {
        let Some(topic) = feed.topic(account, id)? else {
            return Ok(None);
        };
        Ok(Some((
            topic,
            feed.articles_by_topic(account, id)?,
            feed.saved_ids(account)?,
        )))
    })
    .await?
    .ok_or(AppError::NotFound)?;
    photos_first(&mut articles);
    render(TopicPage {
        current: "",
        topic,
        articles,
        saved,
    })
}
