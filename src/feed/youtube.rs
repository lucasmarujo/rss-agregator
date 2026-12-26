//! YouTube: acha o feed oficial de um canal ou de uma playlist, sem chave de API.
//!
//! O feed é Atom, então quem lê os vídeos é o adaptador [`rss`](super::rss).

use reqwest::Url;

use super::{FeedError, Fetched, Fetcher, Validators};

const FEED: &str = "https://www.youtube.com/feeds/videos.xml";
/// Marca, na página do canal, o endereço que tem o código dele. O nome e a descrição do
/// canal não conseguem imitar isto, porque o YouTube troca `<` e aspas nesses textos.
const CHANNEL_MARK: &str = r#"<link rel="canonical" href="https://www.youtube.com/channel/"#;

/// Feed de um canal ou de uma playlist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YouTubeFeed {
    pub url: String,
    /// Código do canal (`UC...`) ou da playlist, que não muda se o nome mudar.
    pub external_ref: String,
}

/// O que a pessoa colou, já reconhecido como do YouTube.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum YouTubeLink {
    /// O link já tem o código, então não precisa abrir página nenhuma.
    Feed(YouTubeFeed),
    /// Página de um canal pelo nome. O código está dentro dela.
    ChannelPage(Url),
}

impl YouTubeLink {
    /// Reconhece um `@nome` ou o link de um canal ou de uma playlist.
    ///
    /// Devolve `None` para todo o resto, inclusive o link de um vídeo.
    pub fn recognize(text: &str) -> Option<Self> {
        let text = text.trim();
        if text.starts_with('@') {
            return channel_page(&[text]);
        }

        let url = if text.contains("://") {
            Url::parse(text).ok()?
        } else {
            Url::parse(&format!("https://{text}")).ok()?
        };
        if !matches!(url.scheme(), "http" | "https")
            || !matches!(
                url.host_str()?,
                "youtube.com" | "www.youtube.com" | "m.youtube.com"
            )
        {
            return None;
        }

        let mut path = url.path_segments()?;
        match (path.next()?, path.next()) {
            ("channel", Some(id)) if is_channel_id(id) => Some(Self::Feed(feed("channel_id", id))),
            ("playlist", _) => {
                let (_, id) = url.query_pairs().find(|(name, _)| name == "list")?;
                is_id(&id).then(|| Self::Feed(feed("playlist_id", &id)))
            }
            (kind @ ("c" | "user"), Some(name)) if !name.is_empty() => channel_page(&[kind, name]),
            (handle, _) if handle.starts_with('@') => channel_page(&[handle]),
            _ => None,
        }
    }

    /// Diz qual é o feed. Só usa a internet se o link não tiver o código.
    pub async fn find_feed(self, fetcher: &Fetcher) -> Result<YouTubeFeed, FeedError> {
        let page = match self {
            Self::Feed(feed) => return Ok(feed),
            Self::ChannelPage(page) => page,
        };
        match fetcher.fetch(&page, &Validators::default()).await {
            Ok(Fetched::Content { bytes, .. }) => {
                channel_feed(&String::from_utf8_lossy(&bytes)).ok_or(FeedError::ChannelNotFound)
            }
            Ok(Fetched::NotModified) | Err(FeedError::Status { status: 404, .. }) => {
                Err(FeedError::ChannelNotFound)
            }
            Err(error) => Err(error),
        }
    }
}

/// Diz se o link é de um Short, o vídeo curto e vertical.
pub fn is_short(link: &str) -> bool {
    Url::parse(link).is_ok_and(|url| url.path().starts_with("/shorts/"))
}

fn channel_page(path: &[&str]) -> Option<YouTubeLink> {
    if path.contains(&"@") {
        return None;
    }
    let mut url = Url::parse("https://www.youtube.com").ok()?;
    // Um segmento que já veio codificado do link não pode ser codificado de novo.
    url.set_path(&path.join("/"));
    Some(YouTubeLink::ChannelPage(url))
}

/// Acha o código do canal na página dele.
fn channel_feed(page: &str) -> Option<YouTubeFeed> {
    let (_, rest) = page.split_once(CHANNEL_MARK)?;
    let (id, _) = rest.split_once('"')?;
    is_channel_id(id).then(|| feed("channel_id", id))
}

fn feed(parameter: &str, id: &str) -> YouTubeFeed {
    YouTubeFeed {
        url: format!("{FEED}?{parameter}={id}"),
        external_ref: id.to_owned(),
    }
}

fn is_channel_id(id: &str) -> bool {
    id.len() == 24 && id.starts_with("UC") && is_id(id)
}

fn is_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::feed::fake_site::{block_on, reply, serve};

    const ID: &str = "UCabcdefghijklmnopqrst-_";

    fn page(address: &str) -> Option<YouTubeLink> {
        Some(YouTubeLink::ChannelPage(Url::parse(address).unwrap()))
    }

    fn find(status: &'static str, body: &'static str) -> Result<YouTubeFeed, FeedError> {
        let url = serve(move |_, _| reply(status, "", body.as_bytes()));
        block_on(YouTubeLink::ChannelPage(url).find_feed(&Fetcher::for_tests()))
    }

    #[test]
    fn recognizes_links_that_already_have_the_id() {
        for link in [
            "https://www.youtube.com/channel/UCabcdefghijklmnopqrst-_",
            "http://m.youtube.com/channel/UCabcdefghijklmnopqrst-_/videos?view=0",
            " youtube.com/channel/UCabcdefghijklmnopqrst-_ ",
        ] {
            let expected = YouTubeFeed {
                url: format!("https://www.youtube.com/feeds/videos.xml?channel_id={ID}"),
                external_ref: ID.into(),
            };
            assert_eq!(
                YouTubeLink::recognize(link),
                Some(YouTubeLink::Feed(expected)),
                "{link}"
            );
        }

        assert_eq!(
            YouTubeLink::recognize("https://www.youtube.com/playlist?si=x&list=PLabc-1"),
            Some(YouTubeLink::Feed(YouTubeFeed {
                url: "https://www.youtube.com/feeds/videos.xml?playlist_id=PLabc-1".into(),
                external_ref: "PLabc-1".into(),
            }))
        );
    }

    #[test]
    fn recognizes_channels_by_name() {
        for (text, address) in [
            ("@OpenAI", "https://www.youtube.com/@OpenAI"),
            ("youtube.com/@OpenAI", "https://www.youtube.com/@OpenAI"),
            (
                "https://www.youtube.com/@OpenAI/videos?x=1",
                "https://www.youtube.com/@OpenAI",
            ),
            ("@ação", "https://www.youtube.com/@a%C3%A7%C3%A3o"),
            (
                "https://www.youtube.com/@a%C3%A7%C3%A3o",
                "https://www.youtube.com/@a%C3%A7%C3%A3o",
            ),
            (
                "https://www.youtube.com/c/Name",
                "https://www.youtube.com/c/Name",
            ),
            (
                "https://www.youtube.com/user/Name",
                "https://www.youtube.com/user/Name",
            ),
        ] {
            assert_eq!(YouTubeLink::recognize(text), page(address), "{text}");
        }
    }

    #[test]
    fn ignores_everything_else() {
        for text in [
            "",
            "@",
            "OpenAI",
            "https://example.com/@OpenAI",
            "https://youtube.com.evil.example/@OpenAI",
            "https://youtube.com@evil.example/@OpenAI",
            "ftp://www.youtube.com/@OpenAI",
            "https://www.youtube.com/",
            "https://www.youtube.com/watch?v=abc",
            "https://www.youtube.com/channel/short",
            "https://www.youtube.com/playlist?list=",
            "https://www.youtube.com/playlist?list=a%26channel_id=b",
            "https://www.youtube.com/user/",
        ] {
            assert_eq!(YouTubeLink::recognize(text), None, "{text}");
        }
    }

    #[test]
    fn finds_the_id_inside_the_channel_page() {
        let found = find(
            "200 OK",
            r#"<meta content="https://www.youtube.com/channel/UCxxxxxxxxxxxxxxxxxxxxxx">
               <link rel="canonical" href="https://www.youtube.com/channel/UCabcdefghijklmnopqrst-_">"#,
        );

        assert_eq!(found.unwrap().external_ref, ID);
    }

    #[test]
    fn explains_when_the_channel_does_not_exist() {
        for (status, body) in [
            ("404 Not Found", ""),
            ("200 OK", "<html>another page</html>"),
            (
                "200 OK",
                r#"<link rel="canonical" href="https://www.youtube.com/channel/wrong">"#,
            ),
        ] {
            assert!(matches!(
                find(status, body),
                Err(FeedError::ChannelNotFound)
            ));
        }
        assert!(matches!(
            find("500 Internal Server Error", ""),
            Err(FeedError::Status { status: 500, .. })
        ));
    }

    #[test]
    fn recognizes_shorts() {
        assert!(is_short("https://www.youtube.com/shorts/abc"));
        assert!(!is_short("https://www.youtube.com/watch?v=abc"));
    }
}
