//! Leitura de feeds RSS e Atom, com exemplos inventados.

use reqwest::Url;
use rss_agregator::feed::{FeedError, FeedItem, rss};

const RSS: &[u8] = include_bytes!("fixtures/rss.xml");
const ATOM: &[u8] = include_bytes!("fixtures/atom.xml");

fn read(bytes: &[u8]) -> Result<Vec<FeedItem>, FeedError> {
    let feed_url = Url::parse("https://news.example.com/feed.xml").unwrap();
    rss::parse(bytes, &feed_url)
}

#[test]
fn reads_every_field_of_an_rss_item() {
    let items = read(RSS).unwrap();

    assert_eq!(
        items[0],
        FeedItem {
            external_id: "news-1".into(),
            url: "https://news.example.com/new-model?utm_source=rss".into(),
            title: Some("Lab’s new model & tools".into()),
            summary: Some("<p>A <b>short</b> summary.</p>".into()),
            author: Some("Ana Example".into()),
            image_url: Some("https://news.example.com/thumb.jpg".into()),
            published_at: Some(1_797_876_759),
        }
    );
}

#[test]
fn reads_the_name_of_the_feed() {
    let feed_url = Url::parse("https://news.example.com/feed.xml").unwrap();
    let feed = b"<rss version=\"2.0\"><channel><title> My blog </title></channel></rss>";
    let unnamed = b"<rss version=\"2.0\"><channel></channel></rss>";

    let title = |bytes| rss::read(bytes, &feed_url).unwrap().title;
    assert_eq!(title(&feed[..]).as_deref(), Some("My blog"));
    assert_eq!(title(&unnamed[..]), None);
}

#[test]
fn completes_relative_links_and_converts_time_zones() {
    let item = &read(RSS).unwrap()[1];

    assert_eq!(item.url, "https://news.example.com/relative");
    assert_eq!(item.published_at, Some(1_797_876_759));
}

#[test]
fn uses_only_image_attachments_as_image() {
    let items = read(RSS).unwrap();

    assert_eq!(
        items[1].image_url.as_deref(),
        Some("https://news.example.com/cover.png")
    );
    assert_eq!(items[2].image_url, None);
}

#[test]
fn uses_the_media_description_when_there_is_no_summary() {
    let feed = r#"<feed xmlns="http://www.w3.org/2005/Atom" xmlns:media="http://search.yahoo.com/mrss/">
        <title>Channel</title>
        <entry>
            <id>yt:video:abc</id>
            <title>New video</title>
            <link rel="alternate" href="https://www.youtube.com/watch?v=abc"/>
            <media:group>
                <media:title>New video</media:title>
                <media:content url="https://www.youtube.com/v/abc" type="application/x-shockwave-flash"/>
                <media:thumbnail url="https://i1.ytimg.com/vi/abc/hqdefault.jpg"/>
                <media:description>About the video.</media:description>
            </media:group>
        </entry>
    </feed>"#;

    let item = &read(feed.as_bytes()).unwrap()[0];

    assert_eq!(item.summary.as_deref(), Some("About the video."));
    assert_eq!(item.url, "https://www.youtube.com/watch?v=abc");
    assert_eq!(
        item.image_url.as_deref(),
        Some("https://i1.ytimg.com/vi/abc/hqdefault.jpg")
    );
}

#[test]
fn uses_the_guid_when_the_link_is_missing() {
    let item = &read(RSS).unwrap()[2];

    assert_eq!(item.url, "https://news.example.com/only-guid");
}

#[test]
fn accepts_items_without_title_or_valid_date() {
    let item = &read(RSS).unwrap()[3];

    assert_eq!(item.title, None);
    assert_eq!(item.summary.as_deref(), Some("Post without a title"));
    assert_eq!(item.published_at, None);
    assert!(!item.external_id.is_empty());
}

#[test]
fn keeps_the_generated_id_between_reads() {
    assert_eq!(read(RSS).unwrap(), read(RSS).unwrap());
}

#[test]
fn skips_items_without_a_link_that_can_be_opened() {
    let items = read(RSS).unwrap();

    assert_eq!(items.len(), 4);
    assert!(items.iter().all(|item| item.url.starts_with("https://")));
}

#[test]
fn reads_atom_with_the_page_link_and_publish_date() {
    let item = &read(ATOM).unwrap()[0];

    assert_eq!(item.external_id, "tag:blog.example.com,2026:1");
    assert_eq!(item.url, "https://blog.example.com/v2");
    assert_eq!(item.summary.as_deref(), Some("Short summary"));
    assert_eq!(item.author.as_deref(), Some("Release Bot"));
    assert_eq!(item.published_at, Some(1_798_084_501));
}

#[test]
fn falls_back_to_content_and_update_date() {
    let item = &read(ATOM).unwrap()[1];

    assert_eq!(item.summary.as_deref(), Some("<p>Full text</p>"));
    assert_eq!(item.published_at, Some(1_797_984_000));
}

#[test]
fn respects_the_encoding_declared_in_the_xml() {
    let mut xml = br#"<?xml version="1.0" encoding="ISO-8859-1"?><rss version="2.0"><channel><title>t</title><item><link>https://news.example.com/1</link><title>Not"#.to_vec();
    xml.push(0xED); // "í" em ISO-8859-1
    xml.extend_from_slice(b"cia</title></item></channel></rss>");

    assert_eq!(read(&xml).unwrap()[0].title.as_deref(), Some("Notícia"));
}

#[test]
fn accepts_a_feed_without_items() {
    let xml = br#"<rss version="2.0"><channel><title>t</title></channel></rss>"#;

    assert_eq!(read(xml).unwrap(), []);
}

#[test]
fn rejects_what_is_not_a_feed() {
    let cut = &RSS[..RSS.len() / 2];

    for bytes in [
        &b""[..],
        b"plain text",
        b"<html><body>Error</body></html>",
        cut,
    ] {
        assert!(matches!(read(bytes), Err(FeedError::InvalidFeed(_))));
    }
}
