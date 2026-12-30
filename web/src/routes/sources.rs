//! Fontes que o leitor acompanha: a lista, adicionar, editar e o que cada uma salva na conta.

use askama::Template;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::{Extension, Json};
use rss_agregator::feed::{Adapter, FeedError};
use rss_agregator::pipeline::Preview;
use rss_agregator::storage::SavedSource;
use serde::{Deserialize, Serialize};

use super::{Choices, Feed, Page, Reader, read, render, save};
use crate::data::TestError;
use crate::domain::{ReadySource, Source, SourceForm, SourceKind, Topic};
use crate::error::{AppError, Refusal};
use crate::lang::Lang;
use crate::t;

const MAX_LINK: usize = 300;

#[derive(Template)]
#[template(path = "sources.html")]
struct SourcesPage {
    current: &'static str,
    sources: Vec<Source>,
}

pub async fn show(State(feed): State<Feed>, Extension(Reader(account)): Extension<Reader>) -> Page {
    render(SourcesPage {
        current: "sources",
        sources: read(feed, move |feed| feed.sources(account)).await?,
    })
}

#[derive(Template)]
#[template(path = "source_new.html")]
struct NewSourcePage {
    current: &'static str,
    /// Sempre vazio: os campos são os mesmos da página de editar.
    source: Option<Source>,
    ready: Vec<ReadySource>,
    topics: Vec<Topic>,
}

pub async fn add(State(feed): State<Feed>, Extension(Reader(account)): Extension<Reader>) -> Page {
    let (ready, topics) = read(feed, move |feed| {
        Ok((feed.ready_sources(account)?, feed.topics(account)?))
    })
    .await?;
    render(NewSourcePage {
        current: "sources",
        source: None,
        ready,
        topics,
    })
}

#[derive(Template)]
#[template(path = "source_edit.html")]
struct EditSourcePage {
    current: &'static str,
    edited: Source,
    /// A mesma fonte, para os campos que a página de adicionar também usa.
    source: Option<Source>,
    topics: Vec<Topic>,
}

pub async fn edit(
    State(feed): State<Feed>,
    Extension(Reader(account)): Extension<Reader>,
    Path(id): Path<String>,
) -> Page {
    let id = id.parse().map_err(|_| AppError::NotFound)?;
    let (source, topics) = read(feed, move |feed| {
        Ok((feed.source(account, id)?, feed.topics(account)?))
    })
    .await?;
    render(EditSourcePage {
        current: "sources",
        edited: source.clone().ok_or(AppError::NotFound)?,
        source,
        topics,
    })
}

#[derive(Deserialize)]
pub struct Link {
    link: String,
}

/// O que o teste achou, para a pessoa conferir antes de salvar.
#[derive(Serialize)]
pub struct Found {
    name: String,
    kind: &'static str,
    /// Só canais do YouTube têm Shorts.
    is_channel: bool,
    /// Títulos mais novos da fonte.
    titles: Vec<String>,
}

pub async fn test(
    State(choices): State<Choices>,
    reader: Extension<Reader>,
    Json(Link { link }): Json<Link>,
) -> Result<Json<Found>, Refusal> {
    let preview = preview(&choices, &link).await?;
    let url = preview.source.url;
    if save(choices, reader, move |choices, account| {
        choices.follows(account, &url)
    })
    .await?
    {
        return Err(already_followed());
    }
    let kind = match preview.source.adapter {
        Adapter::YouTube => SourceKind::Youtube,
        Adapter::Rss | Adapter::HackerNews => SourceKind::Feed,
    };
    Ok(Json(Found {
        name: preview.source.name,
        kind: kind.label(),
        is_channel: kind == SourceKind::Youtube,
        titles: preview
            .articles
            .into_iter()
            .map(|article| article.title)
            .collect(),
    }))
}

#[derive(Deserialize)]
pub struct NewSourceForm {
    link: String,
    #[serde(flatten)]
    form: SourceForm,
}

/// Testa de novo antes de salvar: o endereço que vale é o que o teste acha, e não o que o
/// navegador manda.
pub async fn create(
    State(choices): State<Choices>,
    reader: Extension<Reader>,
    Json(NewSourceForm { link, form }): Json<NewSourceForm>,
) -> Result<StatusCode, Refusal> {
    let form = form.check().map_err(Refusal::Because)?;
    let source = preview(&choices, &link).await?.source;
    let saved = save(choices, reader, move |choices, account| {
        choices.add_source(account, &source, form)
    })
    .await?;
    answer(saved)
}

pub async fn follow(
    State(choices): State<Choices>,
    reader: Extension<Reader>,
    Path(id): Path<i64>,
) -> Result<StatusCode, Refusal> {
    let saved = save(choices, reader, move |choices, account| {
        choices.follow_source(account, id)
    });
    answer(saved.await?)
}

pub async fn change(
    State(choices): State<Choices>,
    reader: Extension<Reader>,
    Path(id): Path<i64>,
    Json(form): Json<SourceForm>,
) -> Result<StatusCode, Refusal> {
    let form = form.check().map_err(Refusal::Because)?;
    let changed = save(choices, reader, move |choices, account| {
        choices.change_source(account, id, form)
    });
    done(changed.await?)
}

#[derive(Deserialize)]
pub struct Paused {
    paused: bool,
}

pub async fn pause(
    State(choices): State<Choices>,
    reader: Extension<Reader>,
    Path(id): Path<i64>,
    Json(Paused { paused }): Json<Paused>,
) -> Result<StatusCode, Refusal> {
    let changed = save(choices, reader, move |choices, account| {
        choices.pause_source(account, id, paused)
    });
    done(changed.await?)
}

pub async fn remove(
    State(choices): State<Choices>,
    reader: Extension<Reader>,
    Path(id): Path<i64>,
) -> Result<StatusCode, Refusal> {
    let removed = save(choices, reader, move |choices, account| {
        choices.remove_source(account, id)
    });
    done(removed.await?)
}

async fn preview(choices: &Choices, link: &str) -> Result<Preview, Refusal> {
    if link.chars().count() > MAX_LINK {
        return Err(Refusal::Because(t(
            "Este link é comprido demais.",
            "This link is too long.",
        )));
    }
    choices.test(link).await.map_err(|error| match error {
        TestError::Busy => Refusal::Busy,
        TestError::Feed(error) => Refusal::Failed(explain(&error)),
    })
}

/// Por que o teste não deu certo. O motivo vem do núcleo em português.
fn explain(error: &FeedError) -> String {
    if Lang::current() == Lang::Portuguese {
        return format!("Não deu certo: {error}.");
    }
    let reason = match error {
        FeedError::InvalidFeed(_) => "the content is not a valid feed",
        FeedError::BlockedAddress => "this address cannot be opened",
        FeedError::Timeout => "the site took too long to answer",
        FeedError::TooLarge => "the content is larger than allowed",
        FeedError::TooManyRedirects => "the site redirected too many times",
        FeedError::Status { status, .. } => {
            return format!("It did not work: the site answered with error {status}.");
        }
        FeedError::InvalidLink => "this does not look like a link",
        FeedError::FeedNotFound => "no feed was found at this address",
        FeedError::EmptyFeed => "this feed is empty",
        FeedError::ChannelNotFound => "this channel was not found on YouTube",
        FeedError::Network(_) => "it was not possible to connect to the site",
    };
    format!("It did not work: {reason}.")
}

fn already_followed() -> Refusal {
    Refusal::Because(t(
        "Você já segue esta fonte.",
        "You already follow this source.",
    ))
}

fn answer(saved: SavedSource) -> Result<StatusCode, Refusal> {
    match saved {
        SavedSource::Done(_) => Ok(StatusCode::NO_CONTENT),
        SavedSource::AlreadyFollowed => Err(already_followed()),
        SavedSource::Full => Err(Refusal::Because(t(
            "Você já segue 100 fontes, que é o máximo. Remova uma para adicionar outra.",
            "You already follow 100 sources, which is the limit. Remove one to add another.",
        ))),
        SavedSource::Unknown => Err(Refusal::NotFound),
    }
}

/// A mudança só vale se a fonte ou o tema for da conta.
pub(super) fn done(changed: bool) -> Result<StatusCode, Refusal> {
    if changed {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(Refusal::NotFound)
    }
}
