//! Fontes que o leitor acompanha: a lista e a página de adicionar.
//!
//! O que a pessoa adiciona fica no navegador, em `ts/store.ts`.

use askama::Template;
use axum::extract::State;

use super::{Feed, Page, render};
use crate::domain::{Source, Topic};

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

#[derive(Template)]
#[template(path = "source_new.html")]
struct NewSourcePage {
    current: &'static str,
    /// Para avisar quando a pessoa já segue a fonte.
    sources: Vec<Source>,
    topics: Vec<Topic>,
}

pub async fn add(State(feed): State<Feed>) -> Page {
    render(NewSourcePage {
        current: "sources",
        sources: feed.sources()?,
        topics: feed.topics()?,
    })
}
