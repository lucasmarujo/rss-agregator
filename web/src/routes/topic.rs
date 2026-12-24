//! Notícias de um tema.

use askama::Template;
use axum::extract::{Path, State};

use super::{Feed, Page, render};
use crate::domain::{Article, Topic};
use crate::error::AppError;

#[derive(Template)]
#[template(path = "topic.html")]
struct TopicPage {
    current: &'static str,
    topic: Topic,
    articles: Vec<Article>,
}

pub async fn show(State(feed): State<Feed>, Path(id): Path<String>) -> Page {
    let id = id.parse().map_err(|_| AppError::NotFound)?;
    let topic = feed.topic(id)?.ok_or(AppError::NotFound)?;
    render(TopicPage {
        current: "",
        topic,
        articles: feed.articles_by_topic(id)?,
    })
}
