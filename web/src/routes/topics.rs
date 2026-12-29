//! Temas que o leitor acompanha: o peso de cada um, criar e editar.
//!
//! O que a pessoa muda fica no navegador, em `ts/topics.ts`.

use askama::Template;
use axum::extract::{Path, State};

use super::sources::is_browser_id;
use super::{Feed, Page, read, render};
use crate::domain::Topic;
use crate::error::AppError;

#[derive(Template)]
#[template(path = "topics.html")]
struct TopicsPage {
    current: &'static str,
    topics: Vec<Topic>,
}

pub async fn show(State(feed): State<Feed>) -> Page {
    render(TopicsPage {
        current: "topics",
        topics: read(feed, |feed| feed.topics()).await?,
    })
}

#[derive(Template)]
#[template(path = "topic_edit.html")]
struct EditTopicPage {
    current: &'static str,
    id: String,
    /// Vazio quando o tema foi criado no navegador: quem preenche é o `ts/topics.ts`.
    topic: Option<Topic>,
    /// Para avisar quando o nome já é de outro tema.
    topics: Vec<Topic>,
}

impl EditTopicPage {
    fn weight(&self) -> u8 {
        self.topic
            .as_ref()
            .map_or(Topic::INITIAL_WEIGHT, |topic| topic.weight)
    }
}

pub async fn edit(State(feed): State<Feed>, Path(id): Path<String>) -> Page {
    let topics = read(feed, |feed| feed.topics()).await?;
    let topic = id
        .parse()
        .ok()
        .and_then(|number: u64| topics.iter().find(|topic| topic.id == number).cloned());
    if topic.is_none() && !is_browser_id(&id) {
        return Err(AppError::NotFound);
    }
    render(EditTopicPage {
        current: "topics",
        id,
        topic,
        topics,
    })
}
