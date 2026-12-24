//! Página Suas fontes.

use askama::Template;
use axum::extract::State;

use super::{Feed, Page, render};
use crate::domain::Source;

#[derive(Template)]
#[template(path = "sources.html")]
struct SourcesPage {
    current: &'static str,
    sources: Vec<Source>,
}

pub async fn show(State(feed): State<Feed>) -> Page {
    render(SourcesPage {
        current: "sources",
        sources: feed.sources()?,
    })
}
