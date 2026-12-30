//! Artigo limpo, pronto para ir ao banco.

use super::{link, text};
use crate::feed::FeedItem;

const TITLE_LIMIT: usize = 300;
pub(super) const SUMMARY_LIMIT: usize = 500;
/// Título tirado do resumo, quando o feed não manda um.
const BORROWED_TITLE_LIMIT: usize = 120;

/// Quantas palavras um resumo com link precisa ter. "Link to: https://..." não diz nada.
const MIN_WORDS_BY_LINK: usize = 3;

/// Um item de feed com o link limpo e os textos sem HTML.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Article {
    pub external_id: String,
    pub canonical_url: String,
    pub title: String,
    pub summary: Option<String>,
    pub author: Option<String>,
    pub image_url: Option<String>,
    pub published_at: Option<i64>,
}

impl Article {
    /// Limpa um item. Devolve `None` se não sobrar título nem resumo para mostrar.
    ///
    /// `now` é a hora atual, em segundos desde 1970: data no futuro vira agora, para a
    /// notícia não ficar presa no topo da lista.
    pub fn from_item(item: FeedItem, now: i64) -> Option<Self> {
        let clean = |html: Option<String>, limit| {
            let text = text::shorten(&text::from_html(&html?), limit);
            (!text.is_empty()).then_some(text)
        };

        let summary = clean(item.summary, SUMMARY_LIMIT);
        let title = clean(item.title, TITLE_LIMIT).or_else(|| {
            let summary = summary.as_deref()?;
            Some(text::shorten(summary, BORROWED_TITLE_LIMIT))
        })?;

        Some(Self {
            external_id: item.external_id,
            canonical_url: link::canonical(&item.url),
            summary: summary.filter(|summary| says_more(summary, &title)),
            title,
            author: clean(item.author, TITLE_LIMIT),
            image_url: item.image_url,
            published_at: item.published_at.map(|date| date.min(now)),
        })
    }
}

/// Resumo vazio, igual ao título ou que é quase só um link não acrescenta nada.
pub(super) fn says_more(summary: &str, title: &str) -> bool {
    let is_link = |word: &&str| word.starts_with("http://") || word.starts_with("https://");
    let links = summary.split_whitespace().filter(is_link).count();
    let words = summary.split_whitespace().count() - links;
    summary != title && words > 0 && (links == 0 || words >= MIN_WORDS_BY_LINK)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_000;

    fn item() -> FeedItem {
        FeedItem {
            external_id: "1".into(),
            url: "https://example.com/a?utm_source=rss".into(),
            title: Some("New <em>model</em> &amp; tools".into()),
            summary: Some("<p>A short summary.</p>".into()),
            author: Some(" Ana ".into()),
            image_url: Some("https://example.com/a.jpg".into()),
            published_at: Some(900),
        }
    }

    #[test]
    fn cleans_the_link_and_the_texts() {
        assert_eq!(
            Article::from_item(item(), NOW),
            Some(Article {
                external_id: "1".into(),
                canonical_url: "https://example.com/a".into(),
                title: "New model & tools".into(),
                summary: Some("A short summary.".into()),
                author: Some("Ana".into()),
                image_url: Some("https://example.com/a.jpg".into()),
                published_at: Some(900),
            })
        );
    }

    #[test]
    fn uses_the_summary_when_there_is_no_title() {
        let article = Article::from_item(
            FeedItem {
                title: Some("<br>".into()),
                ..item()
            },
            NOW,
        )
        .unwrap();

        assert_eq!(article.title, "A short summary.");
        assert_eq!(article.summary, None);
    }

    #[test]
    fn a_link_is_not_a_summary() {
        for (html, expected) in [
            (
                "<a href='https://example.com/b'>https://example.com/b...</a>",
                None,
            ),
            ("https://example.com/b http://example.com/c", None),
            ("Link to: https://example.com/b", None),
            (
                "The code is at https://example.com/b",
                Some("The code is at https://example.com/b"),
            ),
        ] {
            let article = Article::from_item(
                FeedItem {
                    summary: Some(html.into()),
                    ..item()
                },
                NOW,
            );
            assert_eq!(article.unwrap().summary.as_deref(), expected, "{html}");
        }
    }

    #[test]
    fn drops_items_without_any_text() {
        let empty = FeedItem {
            title: None,
            summary: Some("<img src='a.png'>".into()),
            ..item()
        };

        assert_eq!(Article::from_item(empty, NOW), None);
    }

    #[test]
    fn future_dates_become_now() {
        let future = FeedItem {
            published_at: Some(NOW + 5),
            ..item()
        };

        assert_eq!(
            Article::from_item(future, NOW).unwrap().published_at,
            Some(NOW)
        );
    }
}
