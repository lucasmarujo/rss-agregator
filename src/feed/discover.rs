//! Acha o feed que um site anuncia na própria página.

use reqwest::Url;

const FEED_TYPES: [&str; 3] = [
    "application/rss+xml",
    "application/atom+xml",
    "application/feed+json",
];

/// Devolve o primeiro feed anunciado, que os sites costumam usar para o principal.
///
/// `page` é o endereço da página, para completar os links relativos.
pub fn feed_link(html: &str, page: &Url) -> Option<Url> {
    html.match_indices('<').find_map(|(start, _)| {
        let tag = &html[start + 1..];
        let (name, attributes) = tag.split_at_checked(4)?;
        if !name.eq_ignore_ascii_case("link") || !attributes.starts_with(char::is_whitespace) {
            return None;
        }

        let (mut is_alternate, mut is_feed, mut address) = (false, false, None);
        for (name, value) in Attributes(attributes) {
            match name.to_ascii_lowercase().as_str() {
                "rel" => {
                    is_alternate = value
                        .split_whitespace()
                        .any(|word| word.eq_ignore_ascii_case("alternate"));
                }
                "type" => {
                    let kind = value.split(';').next().unwrap_or_default().trim();
                    is_feed = FEED_TYPES.iter().any(|t| kind.eq_ignore_ascii_case(t));
                }
                "href" => address = Some(html_escape::decode_html_entities(value)),
                _ => {}
            }
        }
        let url = page.join(address?.trim()).ok()?;
        (is_alternate && is_feed && matches!(url.scheme(), "http" | "https")).then_some(url)
    })
}

/// Percorre os atributos de uma marca, até o `>` dela.
struct Attributes<'a>(&'a str);

impl<'a> Iterator for Attributes<'a> {
    type Item = (&'a str, &'a str);

    fn next(&mut self) -> Option<Self::Item> {
        let text = self
            .0
            .trim_start_matches(|c: char| c.is_whitespace() || c == '/');
        let name_end = text.find(|c: char| c.is_whitespace() || matches!(c, '=' | '>' | '/'))?;
        let (name, rest) = text.split_at(name_end);
        if name.is_empty() && !rest.starts_with('=') {
            return None;
        }

        let Some(value) = rest.trim_start().strip_prefix('=') else {
            self.0 = rest;
            return Some((name, ""));
        };
        let value = value.trim_start();
        let quote = value.chars().next().filter(|c| matches!(c, '"' | '\''));
        let (value, rest) = match quote {
            Some(quote) => value[1..].split_once(quote)?,
            None => value.split_at(value.find(|c: char| c.is_whitespace() || c == '>')?),
        };
        self.0 = rest;
        Some((name, value))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find(html: &str) -> Option<String> {
        let page = Url::parse("https://example.com/blog/").unwrap();
        feed_link(html, &page).map(String::from)
    }

    #[test]
    fn finds_the_feed_however_the_tag_is_written() {
        for html in [
            r#"<link rel="alternate" type="application/rss+xml" title="a > b" href="/feed.xml">"#,
            r#"<link type="application/atom+xml" rel="alternate" href="https://example.com/feed.xml" />"#,
            "<LINK REL='Alternate home' TYPE='application/RSS+xml; charset=utf-8' HREF='../feed.xml'>",
            "<link rel=alternate type=application/feed+json href=/feed.xml>",
            "<link\n  data-x crossorigin rel = \"alternate\" type = \"application/rss+xml\"\n href = \" /feed.xml \"/>",
        ] {
            assert_eq!(
                find(html).as_deref(),
                Some("https://example.com/feed.xml"),
                "{html}"
            );
        }
        assert_eq!(
            find(r#"<link rel="alternate" type="application/rss+xml" href="/f?a=1&amp;b=2">"#)
                .as_deref(),
            Some("https://example.com/f?a=1&b=2")
        );
    }

    #[test]
    fn uses_the_first_feed_and_skips_the_other_links() {
        let html = r#"<!DOCTYPE html><html><head>
            <link rel="stylesheet" href="/style.css">
            <link rel="alternate" hreflang="en" href="/en">
            <link rel="alternate" type="application/json+oembed" href="/oembed">
            <link rel="alternate" type="application/rss+xml" href="javascript:alert(1)">
            <link rel="alternate" type="application/rss+xml" href="/main.xml">
            <link rel="alternate" type="application/rss+xml" href="/comments.xml">"#;

        assert_eq!(find(html).as_deref(), Some("https://example.com/main.xml"));
    }

    #[test]
    fn survives_pages_without_a_feed_or_with_broken_tags() {
        for html in [
            "",
            "<html>é</html>",
            "<",
            "<link",
            "<link ",
            "<link>",
            "<linké rel",
            "<link rel=\"alternate\" type=\"application/rss+xml\">",
            "<link rel=\"alternate\" type=\"application/rss+xml\" href=\"/open",
            "<link = = '' / rel>",
            "<links rel=\"alternate\" type=\"application/rss+xml\" href=\"/a\">",
        ] {
            assert_eq!(find(html), None, "{html}");
        }
    }
}
