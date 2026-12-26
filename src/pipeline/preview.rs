//! Teste de uma fonte antes de salvar: busca uma vez e mostra o que ela traz.

use std::cmp::Reverse;

use reqwest::Url;

use super::{Article, text};
use crate::feed::rss::{self, Feed};
use crate::feed::{
    Adapter, FeedError, Fetched, Fetcher, Validators, YouTubeLink, discover, youtube::YouTubeFeed,
};
use crate::storage::NewSource;

/// Quantos itens mostrar.
const SHOWN: usize = 5;
const NAME_LIMIT: usize = 100;

/// O que a pessoa confere antes de confirmar. Nada foi salvo ainda.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preview {
    /// Pronta para salvar com [`add_source`](crate::storage::add_source).
    pub source: NewSource,
    /// Os itens mais novos, do mais recente para o mais antigo.
    pub articles: Vec<Article>,
}

/// Acha e testa a fonte que a pessoa pediu.
///
/// `link` pode ser um `@canal`, um link do YouTube, um feed ou um site que anuncia o feed.
pub async fn preview(fetcher: &Fetcher, link: &str, now: i64) -> Result<Preview, FeedError> {
    let (url, feed, adapter, external_ref) = match YouTubeLink::recognize(link) {
        Some(channel) => {
            let YouTubeFeed { url, external_ref } = channel.find_feed(fetcher).await?;
            let url = Url::parse(&url).map_err(|_| FeedError::InvalidLink)?;
            let (bytes, address) = download(fetcher, &url).await?;
            let feed = rss::read(&bytes, &address)?;
            (url, feed, Adapter::YouTube, Some(external_ref))
        }
        None => {
            let (url, feed) = find_feed(fetcher, web_link(link)?).await?;
            (url, feed, Adapter::Rss, None)
        }
    };

    let mut articles: Vec<_> = feed
        .items
        .into_iter()
        .filter_map(|item| Article::from_item(item, now))
        .collect();
    if articles.is_empty() {
        return Err(FeedError::EmptyFeed);
    }
    // A ordenação é estável: itens sem data ficam no fim, na ordem do feed.
    articles.sort_by_key(|article| Reverse(article.published_at));
    articles.truncate(SHOWN);

    let name = feed
        .title
        .map(|title| text::shorten(&text::from_html(&title), NAME_LIMIT))
        .filter(|name| !name.is_empty())
        .or_else(|| url.host_str().map(str::to_owned))
        .unwrap_or_default();
    Ok(Preview {
        source: NewSource {
            name,
            url: url.into(),
            adapter,
            external_ref,
        },
        articles,
    })
}

/// Lê o endereço como feed. Se for uma página, procura o feed que ela anuncia.
async fn find_feed(fetcher: &Fetcher, url: Url) -> Result<(Url, Feed), FeedError> {
    let (bytes, address) = download(fetcher, &url).await?;
    match rss::read(&bytes, &address) {
        Ok(feed) => Ok((url, feed)),
        Err(FeedError::InvalidFeed(_)) => {
            let url = discover::feed_link(&String::from_utf8_lossy(&bytes), &address)
                .ok_or(FeedError::FeedNotFound)?;
            let (bytes, address) = download(fetcher, &url).await?;
            Ok((url, rss::read(&bytes, &address)?))
        }
        Err(error) => Err(error),
    }
}

async fn download(fetcher: &Fetcher, url: &Url) -> Result<(Vec<u8>, Url), FeedError> {
    match fetcher.fetch(url, &Validators::default()).await? {
        Fetched::Content { bytes, url, .. } => Ok((bytes, url)),
        // Só aconteceria num site com defeito, porque nada foi buscado antes.
        Fetched::NotModified => Err(FeedError::FeedNotFound),
    }
}

/// Aceita o link sem `https://`, como as pessoas costumam escrever.
fn web_link(text: &str) -> Result<Url, FeedError> {
    let text = text.trim();
    let url = if text.contains("://") {
        Url::parse(text)
    } else {
        Url::parse(&format!("https://{text}"))
    };
    url.ok()
        .filter(|url| matches!(url.scheme(), "http" | "https"))
        // Uma palavra solta não é um site.
        .filter(|url| url.host_str().is_some_and(|host| host.contains('.')))
        .ok_or(FeedError::InvalidLink)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::feed::fake_site::{block_on, reply, serve};

    const NOW: i64 = 1_800_000_000;
    const FEED: &str = r#"<rss version="2.0"><channel><title>My &lt;b&gt;Blog&lt;/b&gt; &amp;amp; more</title>
        <item><title>Old</title><link>/old</link><pubDate>Mon, 21 Dec 2026 10:00:00 GMT</pubDate></item>
        <item><title>No date</title><link>/none</link></item>
        <item><title>New</title><link>/new</link><pubDate>Tue, 22 Dec 2026 10:00:00 GMT</pubDate></item>
        <item><title>4</title><link>/4</link></item>
        <item><title>5</title><link>/5</link></item>
        <item><title>6</title><link>/6</link></item>
    </channel></rss>"#;

    /// Site com uma página, o feed que ela anuncia e páginas com problema.
    fn site() -> Url {
        serve(|path, _| {
            let body = match path {
                "/feed.xml" => FEED,
                "/" => {
                    r#"<html><link rel="alternate" type="application/rss+xml" href="/feed.xml"></html>"#
                }
                "/loop" => {
                    r#"<html><link rel="alternate" type="application/rss+xml" href="/loop"></html>"#
                }
                "/empty" => r#"<rss version="2.0"><channel><title>Empty</title></channel></rss>"#,
                "/unnamed" => {
                    r#"<rss version="2.0"><channel><item><title>A</title><link>/a</link></item></channel></rss>"#
                }
                _ => "<html>no feed here</html>",
            };
            reply("200 OK", "", body.as_bytes())
        })
    }

    fn try_link(link: &str) -> Result<Preview, FeedError> {
        block_on(preview(&Fetcher::for_tests(), link, NOW))
    }

    #[test]
    fn shows_the_newest_items_of_a_feed() {
        let url = site().join("/feed.xml").unwrap();

        let preview = try_link(url.as_str()).unwrap();

        assert_eq!(
            preview.source,
            NewSource {
                name: "My Blog & more".into(),
                url: url.into(),
                adapter: Adapter::Rss,
                external_ref: None,
            }
        );
        let titles: Vec<_> = preview.articles.iter().map(|a| a.title.as_str()).collect();
        assert_eq!(titles, ["New", "Old", "No date", "4", "5"]);
    }

    #[test]
    fn finds_the_feed_of_a_website() {
        let site = site();

        let preview = try_link(site.join("/").unwrap().as_str()).unwrap();

        assert_eq!(preview.source.url, site.join("/feed.xml").unwrap().as_str());
    }

    #[test]
    fn uses_the_address_when_the_feed_has_no_name() {
        let url = site().join("/unnamed").unwrap();

        assert_eq!(try_link(url.as_str()).unwrap().source.name, "127.0.0.1");
    }

    #[test]
    fn explains_what_is_wrong() {
        let site = site();
        let at = |path| try_link(site.join(path).unwrap().as_str());

        assert!(matches!(at("/page"), Err(FeedError::FeedNotFound)));
        assert!(matches!(at("/loop"), Err(FeedError::InvalidFeed(_))));
        assert!(matches!(at("/empty"), Err(FeedError::EmptyFeed)));
        for text in ["", "OpenAI", "localhost", "a b.com", "ftp://example.com"] {
            assert!(
                matches!(try_link(text), Err(FeedError::InvalidLink)),
                "{text}"
            );
        }
    }

    #[test]
    fn accepts_a_link_without_https() {
        assert_eq!(
            web_link(" example.com/feed ").unwrap().as_str(),
            "https://example.com/feed"
        );
    }
}
