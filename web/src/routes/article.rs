//! Página da notícia: resumo, botão para ler na fonte e botão de salvar.

use askama::Template;
use axum::Extension;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use rss_agregator::storage::SavedStory;

use super::{Choices, Feed, Page, Reader, read, render};
use crate::domain::{Article, Block};
use crate::error::{AppError, Refusal};
use crate::t;

const NEXT_ARTICLES: usize = 3;

#[derive(Template)]
#[template(path = "article.html")]
struct ArticlePage {
    current: &'static str,
    article: Article,
    saved: bool,
    next: Vec<Article>,
}

pub async fn show(
    State(feed): State<Feed>,
    Extension(Reader(account)): Extension<Reader>,
    Path(id): Path<String>,
) -> Page {
    let id = id.parse().map_err(|_| AppError::NotFound)?;
    let (article, saved, mut next) = read(feed, move |feed| {
        let Some(article) = feed.article(account, id)? else {
            return Ok(None);
        };
        Ok(Some((
            article,
            feed.is_saved(account, id)?,
            feed.articles(account)?,
        )))
    })
    .await?
    .ok_or(AppError::NotFound)?;
    next.retain(|item| item.id != id && !item.is_video());
    next.truncate(NEXT_ARTICLES);
    render(ArticlePage {
        current: "",
        article,
        saved,
        next,
    })
}

pub async fn save(
    State(choices): State<Choices>,
    reader: Extension<Reader>,
    Path(id): Path<i64>,
) -> Result<StatusCode, Refusal> {
    let saved = super::save(choices, reader, move |choices, account| {
        choices.save_story(account, id)
    });
    match saved.await? {
        SavedStory::Done => Ok(StatusCode::NO_CONTENT),
        SavedStory::Full => Err(Refusal::Because(t(
            "Você já tem 500 notícias salvas, que é o máximo. Tire uma para salvar outra.",
            "You already have 500 saved stories, which is the limit. Remove one to save another.",
        ))),
        SavedStory::Unknown => Err(Refusal::NotFound),
    }
}

pub async fn unsave(
    State(choices): State<Choices>,
    reader: Extension<Reader>,
    Path(id): Path<i64>,
) -> Result<StatusCode, Refusal> {
    // Se ela já tinha saído, em outra aba, o resultado é o que a pessoa queria.
    super::save(choices, reader, move |choices, account| {
        choices.unsave_story(account, id)
    })
    .await?;
    Ok(StatusCode::NO_CONTENT)
}
