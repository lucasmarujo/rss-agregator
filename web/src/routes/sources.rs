//! Fontes que o leitor acompanha: a lista, adicionar e editar.
//!
//! O que a pessoa muda fica no navegador, em `ts/store.ts`.

use askama::Template;
use axum::extract::{Path, State};

use super::{Feed, Page, read, render};
use crate::domain::{Source, Topic};
use crate::error::AppError;

#[derive(Template)]
#[template(path = "sources.html")]
struct SourcesPage {
    current: &'static str,
    sources: Vec<Source>,
}

pub async fn show(State(feed): State<Feed>) -> Page {
    render(SourcesPage {
        current: "sources",
        sources: read(feed, |feed| feed.sources()).await?,
    })
}

#[derive(Template)]
#[template(path = "source_new.html")]
struct NewSourcePage {
    current: &'static str,
    /// Sempre vazio: os campos são os mesmos da página de editar.
    source: Option<Source>,
    /// Para avisar quando a pessoa já segue a fonte.
    sources: Vec<Source>,
    topics: Vec<Topic>,
}

pub async fn add(State(feed): State<Feed>) -> Page {
    let (sources, topics) = read(feed, |feed| Ok((feed.sources()?, feed.topics()?))).await?;
    render(NewSourcePage {
        current: "sources",
        source: None,
        sources,
        topics,
    })
}

#[derive(Template)]
#[template(path = "source_edit.html")]
struct EditSourcePage {
    current: &'static str,
    id: String,
    /// Vazio quando a fonte só existe no navegador de quem a adicionou.
    source: Option<Source>,
    topics: Vec<Topic>,
}

pub async fn edit(State(feed): State<Feed>, Path(id): Path<String>) -> Page {
    let number = id.parse().ok();
    let (source, topics) = read(feed, move |feed| {
        let source = match number {
            Some(number) => feed.source(number)?,
            None => None,
        };
        Ok((source, feed.topics()?))
    })
    .await?;
    if source.is_none() && !is_browser_id(&id) {
        return Err(AppError::NotFound);
    }
    render(EditSourcePage {
        current: "sources",
        id,
        source,
        topics,
    })
}

/// Fontes e temas criados no navegador têm um "n" antes do número, como em `ts/store.ts`.
pub(super) fn is_browser_id(id: &str) -> bool {
    id.strip_prefix('n').is_some_and(|number| {
        !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit())
    })
}
