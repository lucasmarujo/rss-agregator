//! Temas que o leitor acompanha: o peso de cada um, criar e editar. Tudo é salvo na conta.

use askama::Template;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::{Extension, Json};
use rss_agregator::storage::{LoweredTopic, SavedTopic};
use serde::{Deserialize, Serialize};

use super::sources::done;
use super::{Choices, Feed, Page, Reader, read, render, save};
use crate::domain::{Topic, TopicForm, check_weight};
use crate::error::{AppError, Refusal};
use crate::t;

#[derive(Template)]
#[template(path = "topics.html")]
struct TopicsPage {
    current: &'static str,
    topics: Vec<Topic>,
}

pub async fn show(State(feed): State<Feed>, Extension(Reader(account)): Extension<Reader>) -> Page {
    render(TopicsPage {
        current: "topics",
        topics: read(feed, move |feed| feed.topics(account)).await?,
    })
}

#[derive(Template)]
#[template(path = "topic_edit.html")]
struct EditTopicPage {
    current: &'static str,
    topic: Topic,
}

pub async fn edit(
    State(feed): State<Feed>,
    Extension(Reader(account)): Extension<Reader>,
    Path(id): Path<String>,
) -> Page {
    let id = id.parse().map_err(|_| AppError::NotFound)?;
    let topic = read(feed, move |feed| feed.topic(account, id)).await?;
    render(EditTopicPage {
        current: "topics",
        topic: topic.ok_or(AppError::NotFound)?,
    })
}

pub async fn create(
    State(choices): State<Choices>,
    reader: Extension<Reader>,
    Json(form): Json<TopicForm>,
) -> Result<StatusCode, Refusal> {
    let form = form.check().map_err(Refusal::Because)?;
    let saved = save(choices, reader, move |choices, account| {
        choices.create_topic(account, &form)
    });
    answer(saved.await?)
}

pub async fn change(
    State(choices): State<Choices>,
    reader: Extension<Reader>,
    Path(id): Path<i64>,
    Json(form): Json<TopicForm>,
) -> Result<StatusCode, Refusal> {
    let form = form.check().map_err(Refusal::Because)?;
    let saved = save(choices, reader, move |choices, account| {
        choices.change_topic(account, id, &form)
    });
    answer(saved.await?)
}

#[derive(Deserialize)]
pub struct Weight {
    weight: u8,
}

pub async fn weigh(
    State(choices): State<Choices>,
    reader: Extension<Reader>,
    Path(id): Path<i64>,
    Json(Weight { weight }): Json<Weight>,
) -> Result<StatusCode, Refusal> {
    let weight = check_weight(weight).map_err(Refusal::Because)?;
    let changed = save(choices, reader, move |choices, account| {
        choices.weigh_topic(account, id, weight)
    });
    done(changed.await?)
}

/// O peso de antes serve para desfazer.
#[derive(Serialize)]
pub struct Lowered {
    before: u8,
    weight: u8,
}

/// "Menos disso": o tema passa a contar um pouco menos na escolha das notícias.
pub async fn lower(
    State(choices): State<Choices>,
    reader: Extension<Reader>,
    Path(id): Path<i64>,
) -> Result<Json<Lowered>, Refusal> {
    let lowered = save(choices, reader, move |choices, account| {
        choices.lower_topic(account, id)
    });
    let LoweredTopic { before, weight } = lowered.await?.ok_or(Refusal::NotFound)?;
    Ok(Json(Lowered { before, weight }))
}

#[derive(Deserialize)]
pub struct Enabled {
    enabled: bool,
}

pub async fn turn(
    State(choices): State<Choices>,
    reader: Extension<Reader>,
    Path(id): Path<i64>,
    Json(Enabled { enabled }): Json<Enabled>,
) -> Result<StatusCode, Refusal> {
    let changed = save(choices, reader, move |choices, account| {
        choices.use_topic(account, id, enabled)
    });
    done(changed.await?)
}

pub async fn remove(
    State(choices): State<Choices>,
    reader: Extension<Reader>,
    Path(id): Path<i64>,
) -> Result<StatusCode, Refusal> {
    let removed = save(choices, reader, move |choices, account| {
        choices.remove_topic(account, id, true)
    });
    done(removed.await?)
}

pub async fn restore(
    State(choices): State<Choices>,
    reader: Extension<Reader>,
    Path(id): Path<i64>,
) -> Result<StatusCode, Refusal> {
    let restored = save(choices, reader, move |choices, account| {
        choices.remove_topic(account, id, false)
    });
    done(restored.await?)
}

fn answer(saved: SavedTopic) -> Result<StatusCode, Refusal> {
    match saved {
        SavedTopic::Done(_) => Ok(StatusCode::NO_CONTENT),
        SavedTopic::NameTaken => Err(Refusal::Because(t(
            "Você já tem um tema com este nome.",
            "You already have a topic with this name.",
        ))),
        SavedTopic::Full => Err(Refusal::Because(t(
            "Você já tem 50 temas, que é o máximo. Apague um para criar outro.",
            "You already have 50 topics, which is the limit. Delete one to create another.",
        ))),
        SavedTopic::Unknown => Err(Refusal::NotFound),
    }
}
