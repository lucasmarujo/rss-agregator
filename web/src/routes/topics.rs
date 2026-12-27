//! Temas que o leitor acompanha: o peso de cada um e criar outros.
//!
//! O que a pessoa muda fica no navegador, em `ts/topics.ts`.

use askama::Template;
use axum::extract::State;

use super::{Feed, Page, render};
use crate::domain::Topic;

#[derive(Template)]
#[template(path = "topics.html")]
struct TopicsPage {
    current: &'static str,
    topics: Vec<Topic>,
}

pub async fn show(State(feed): State<Feed>) -> Page {
    render(TopicsPage {
        current: "topics",
        topics: feed.topics()?,
    })
}
