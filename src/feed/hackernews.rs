//! Adaptador do Hacker News, pela busca da Algolia, que responde em JSON.

use feed_rs::parser::{ParseErrorKind, ParseFeedError};
use reqwest::Url;
use serde_json::Value;

use super::{FeedError, FeedItem};

/// Lê as histórias de uma resposta da busca.
///
/// História sem identificador ou com link que não dá para abrir fica de fora, sem
/// derrubar as outras.
pub fn parse(bytes: &[u8]) -> Result<Vec<FeedItem>, FeedError> {
    let response: Value = serde_json::from_slice(bytes).map_err(ParseFeedError::JsonSerde)?;
    let stories = response["hits"]
        .as_array()
        .ok_or(ParseFeedError::ParseError(ParseErrorKind::NoFeedRoot))?;
    Ok(stories.iter().filter_map(to_item).collect())
}

fn to_item(story: &Value) -> Option<FeedItem> {
    let id = text(story, "objectID")?;
    let url = match text(story, "url") {
        Some(address) => web_url(address)?,
        // Pergunta ou texto publicado no próprio site.
        None => discussion_url(id)?,
    };

    Some(FeedItem {
        external_id: id.to_owned(),
        url,
        title: text(story, "title").map(as_html),
        // Este campo já vem em HTML.
        summary: text(story, "story_text").map(str::to_owned),
        author: text(story, "author").map(as_html),
        image_url: None,
        published_at: story["created_at_i"].as_i64(),
    })
}

/// Lê um campo de texto. Vazio vale como ausente.
fn text<'a>(story: &'a Value, field: &str) -> Option<&'a str> {
    let text = story[field].as_str()?.trim();
    (!text.is_empty()).then_some(text)
}

/// O `pipeline` limpa HTML. Sem isto, um título como `Vec<T>` perderia o `<T>`.
fn as_html(plain: &str) -> String {
    html_escape::encode_text(plain).into_owned()
}

fn web_url(address: &str) -> Option<String> {
    let url = Url::parse(address).ok()?;
    matches!(url.scheme(), "http" | "https").then(|| url.into())
}

fn discussion_url(id: &str) -> Option<String> {
    id.bytes()
        .all(|byte| byte.is_ascii_digit())
        .then(|| format!("https://news.ycombinator.com/item?id={id}"))
}
