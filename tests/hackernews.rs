//! Leitura da busca do Hacker News, com histórias inventadas.

use rss_agregator::feed::{FeedError, FeedItem, hackernews};
use rss_agregator::pipeline::Article;

const STORIES: &[u8] = include_bytes!("fixtures/hackernews.json");

fn read() -> Vec<FeedItem> {
    hackernews::parse(STORIES).unwrap()
}

#[test]
fn reads_a_story_with_a_link() {
    assert_eq!(
        read()[0],
        FeedItem {
            external_id: "101".into(),
            url: "https://news.example.com/vec?utm_source=hn".into(),
            title: Some("Show HN: Vec&lt;T&gt; &amp; tools for AI".into()),
            summary: None,
            author: Some("ana".into()),
            image_url: None,
            published_at: Some(1_797_876_759),
        }
    );
}

#[test]
fn keeps_symbols_of_the_title_after_the_cleaning() {
    let article = Article::from_item(read().remove(0), 1_800_000_000).unwrap();

    assert_eq!(article.title, "Show HN: Vec<T> & tools for AI");
    assert_eq!(article.canonical_url, "https://news.example.com/vec");
}

#[test]
fn a_question_links_to_its_discussion() {
    let article = Article::from_item(read().remove(1), 1_800_000_000).unwrap();

    assert_eq!(
        article.canonical_url,
        "https://news.ycombinator.com/item?id=102"
    );
    assert_eq!(
        article.summary.as_deref(),
        Some("I'm curious. Tell me more.")
    );
}

#[test]
fn skips_only_the_broken_stories() {
    let items = read();

    let ids: Vec<_> = items.iter().map(|item| item.external_id.as_str()).collect();
    assert_eq!(ids, ["101", "102", "105"]);
    assert_eq!(items[2].title, None);
    assert_eq!(items[2].published_at, None);
}

#[test]
fn accepts_an_empty_search() {
    assert!(hackernews::parse(br#"{"hits":[]}"#).unwrap().is_empty());
}

#[test]
fn refuses_what_is_not_a_search_response() {
    for bytes in [&b"<html></html>"[..], b"", b"[]", br#"{"hits":"x"}"#] {
        assert!(matches!(
            hackernews::parse(bytes),
            Err(FeedError::InvalidFeed(_))
        ));
    }
}
