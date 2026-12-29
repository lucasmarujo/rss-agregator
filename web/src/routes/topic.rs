//! Notícias de um tema.

use askama::Template;
use axum::Extension;
use axum::extract::{Path, State};

use super::{Feed, Page, Reader, read, render};
use crate::domain::{Article, Topic};
use crate::error::AppError;

#[derive(Template)]
#[template(path = "topic.html")]
struct TopicPage {
    current: &'static str,
    topic: Topic,
    articles: Vec<Article>,
}

pub async fn show(
    State(feed): State<Feed>,
    Extension(Reader(account)): Extension<Reader>,
    Path(id): Path<String>,
) -> Page {
    let id = id.parse().map_err(|_| AppError::NotFound)?;
    let (topic, articles) = read(feed, move |feed| {
        let Some(topic) = feed.topic(account, id)? else {
            return Ok(None);
        };
        Ok(Some((topic, feed.articles_by_topic(account, id)?)))
    })
    .await?
    .ok_or(AppError::NotFound)?;
    render(TopicPage {
        current: "",
        topic,
        articles,
    })
}
