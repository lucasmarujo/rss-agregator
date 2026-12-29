//! Adaptador genérico: lê RSS, Atom e JSON Feed.

use feed_rs::model::{Entry, Link, MediaObject};
use feed_rs::parser;
use reqwest::Url;

use super::{FeedError, FeedItem};

/// Miniatura mais estreita que isto é ícone ou rosto, e não foto da notícia.
const MIN_WIDTH: u32 = 120;

/// Um feed lido, com o nome que ele dá a si mesmo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Feed {
    pub title: Option<String>,
    pub items: Vec<FeedItem>,
}

/// Lê um feed.
///
/// `bytes` é a resposta sem conversão de texto, porque o próprio XML diz em que
/// codificação está. `feed_url` completa os links relativos.
/// Item sem um link que dê para abrir fica de fora, sem derrubar os outros.
pub fn read(bytes: &[u8], feed_url: &Url) -> Result<Feed, FeedError> {
    let feed = parser::Builder::new()
        .base_uri(Some(feed_url))
        .build()
        .parse(bytes)?;

    Ok(Feed {
        title: feed.title.and_then(|text| filled(text.content)),
        items: feed
            .entries
            .into_iter()
            .filter_map(|entry| to_item(entry, feed_url))
            .collect(),
    })
}

/// Lê só os itens de um feed.
pub fn parse(bytes: &[u8], feed_url: &Url) -> Result<Vec<FeedItem>, FeedError> {
    Ok(read(bytes, feed_url)?.items)
}

fn to_item(entry: Entry, feed_url: &Url) -> Option<FeedItem> {
    let url = article_url(&entry, feed_url)?;
    let image_url = image_url(&entry.media, feed_url);
    let summary = entry
        .summary
        .and_then(|text| filled(text.content))
        .or_else(|| entry.content?.body.and_then(filled))
        // Feeds de vídeo só têm a descrição da mídia.
        .or_else(|| {
            let mut media = entry.media.into_iter();
            media.find_map(|object| filled(object.description?.content))
        });

    Some(FeedItem {
        external_id: entry.id,
        url,
        title: entry.title.and_then(|text| filled(text.content)),
        summary,
        author: entry
            .authors
            .into_iter()
            .find_map(|person| person.name.and_then(filled)),
        image_url,
        published_at: entry
            .published
            .or(entry.updated)
            .map(|date| date.timestamp().as_second()),
    })
}

/// Link da página. Sem ele, usa o identificador, que muitos feeds preenchem com o endereço.
fn article_url(entry: &Entry, feed_url: &Url) -> Option<String> {
    match entry.links.iter().find(|link| is_page(link)) {
        Some(link) => web_url(&link.href, feed_url),
        None => Url::parse(&entry.id)
            .ok()
            .and_then(|id| web_url(id.as_str(), feed_url)),
    }
}

/// Descarta os links que não levam à página, como o áudio de um podcast.
fn is_page(link: &Link) -> bool {
    matches!(link.rel.as_deref(), None | Some("alternate"))
}

/// Prefere a miniatura. Sem ela, usa o primeiro anexo que for imagem.
fn image_url(media: &[MediaObject], feed_url: &Url) -> Option<String> {
    let thumbnails = media
        .iter()
        .flat_map(|object| &object.thumbnails)
        .filter(|thumbnail| thumbnail.image.width.is_none_or(|width| width >= MIN_WIDTH))
        .map(|thumbnail| thumbnail.image.uri.as_str());
    let images = media
        .iter()
        .flat_map(|object| &object.content)
        .filter(|content| {
            content
                .content_type
                .as_ref()
                .is_some_and(|kind| kind.ty().as_str().eq_ignore_ascii_case("image"))
        })
        .filter_map(|content| content.url.as_ref().map(Url::as_str));

    thumbnails
        .chain(images)
        .find_map(|address| web_url(address, feed_url))
}

/// Completa o endereço e aceita só `http` e `https`.
fn web_url(address: &str, feed_url: &Url) -> Option<String> {
    let url = feed_url.join(address.trim()).ok()?;
    matches!(url.scheme(), "http" | "https").then(|| url.into())
}

fn filled(text: String) -> Option<String> {
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}
