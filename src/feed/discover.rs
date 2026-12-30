//! Acha o feed, a foto e o resumo que um site anuncia na própria página.

use reqwest::Url;

const FEED_TYPES: [&str; 3] = [
    "application/rss+xml",
    "application/atom+xml",
    "application/feed+json",
];

/// Como as páginas anunciam a foto. A primeira é a preferida.
const IMAGE_NAMES: [&str; 2] = ["og:image", "twitter:image"];
/// Como as páginas anunciam o resumo, na ordem de preferência.
const SUMMARY_NAMES: [&str; 3] = ["og:description", "description", "twitter:description"];
/// Endereços maiores que isto costumam ser defeito da página.
const MAX_IMAGE_URL: usize = 2_000;

/// Devolve o primeiro feed anunciado, que os sites costumam usar para o principal.
///
/// `page` é o endereço da página, para completar os links relativos.
pub fn feed_link(html: &str, page: &Url) -> Option<Url> {
    tags(html, "link").find_map(|attributes| {
        let (mut is_alternate, mut is_feed, mut address) = (false, false, None);
        for (name, value) in attributes {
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

/// Devolve a foto que a página mostra quando alguém divide o link dela.
pub fn page_image(html: &str, page: &Url) -> Option<Url> {
    announced(html, &IMAGE_NAMES, |address| {
        page.join(address).ok().filter(|url| {
            matches!(url.scheme(), "http" | "https") && url.as_str().len() <= MAX_IMAGE_URL
        })
    })
}

/// Devolve o resumo que a própria página anuncia, do jeito que está escrito nela.
pub fn page_summary(html: &str) -> Option<String> {
    announced(html, &SUMMARY_NAMES, |text| Some(text.to_owned()))
}

/// Procura nas marcas `<meta>` o valor do nome preferido: o primeiro de `names` que a página tiver.
///
/// `read` recusa os valores que não servem. Vazio nunca serve.
fn announced<T>(html: &str, names: &[&str], read: impl Fn(&str) -> Option<T>) -> Option<T> {
    let mut best: Option<(usize, T)> = None;
    for attributes in tags(html, "meta") {
        let (mut place, mut content) = (None, None);
        for (name, value) in attributes {
            match name.to_ascii_lowercase().as_str() {
                "property" | "name" => {
                    place = names.iter().position(|n| value.eq_ignore_ascii_case(n));
                }
                "content" => content = Some(html_escape::decode_html_entities(value)),
                _ => {}
            }
        }
        let (Some(place), Some(content)) = (place, content) else {
            continue;
        };
        let content = content.trim();
        if content.is_empty() || best.as_ref().is_some_and(|(found, _)| *found <= place) {
            continue;
        }
        if let Some(value) = read(content) {
            if place == 0 {
                return Some(value);
            }
            best = Some((place, value));
        }
    }
    best.map(|(_, value)| value)
}

/// Acha as marcas com este nome, de quatro letras, e devolve os atributos de cada uma.
fn tags<'a>(html: &'a str, wanted: &str) -> impl Iterator<Item = Attributes<'a>> {
    html.match_indices('<').filter_map(move |(start, _)| {
        let (name, attributes) = html[start + 1..].split_at_checked(wanted.len())?;
        (name.eq_ignore_ascii_case(wanted) && attributes.starts_with(char::is_whitespace))
            .then_some(Attributes(attributes))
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

    #[test]
    fn finds_the_summary_the_page_announces() {
        for (html, expected) in [
            (
                r#"<meta name="twitter:description" content="third">
                   <meta name="description" content="second">
                   <meta property="og:description" content=" It&#39;s first ">"#,
                Some("It's first"),
            ),
            (
                r#"<meta property="og:description" content=" ">
                   <meta name="twitter:description" content="third">
                   <META NAME="Description" CONTENT="second">
                   <meta name="description" content="again">"#,
                Some("second"),
            ),
            (r#"<meta name="description">"#, None),
            (r#"<meta name="keywords" content="ai">"#, None),
            ("<p>Only text</p>", None),
        ] {
            assert_eq!(page_summary(html).as_deref(), expected, "{html}");
        }
    }

    fn image(html: &str) -> Option<String> {
        let page = Url::parse("https://example.com/news/1").unwrap();
        page_image(html, &page).map(String::from)
    }

    #[test]
    fn finds_the_photo_of_the_page() {
        for html in [
            r#"<meta property="og:image" content="https://example.com/a.jpg?w=1&amp;h=2">"#,
            r#"<META content='/a.jpg?w=1&amp;h=2' property='OG:Image' data-x=""/>"#,
            r#"<meta name="twitter:image" content="/b.jpg">
               <meta property="og:image:width" content="1200">
               <meta property="og:image" content="/a.jpg?w=1&h=2">"#,
        ] {
            assert_eq!(
                image(html).as_deref(),
                Some("https://example.com/a.jpg?w=1&h=2"),
                "{html}"
            );
        }
        assert_eq!(
            image(r#"<meta name="twitter:image" content="/b.jpg">"#).as_deref(),
            Some("https://example.com/b.jpg")
        );
    }

    #[test]
    fn ignores_photos_that_cannot_be_shown() {
        let long = format!(
            r#"<meta property="og:image" content="/{}">"#,
            "a".repeat(3_000)
        );
        for html in [
            "",
            "<meta",
            r#"<meta property="og:image">"#,
            r#"<meta property="og:image" content=" ">"#,
            r#"<meta property="og:image" content="data:image/png;base64,AA">"#,
            r#"<meta property="og:image" content="javascript:alert(1)">"#,
            r#"<metal property="og:image" content="/a.jpg">"#,
            long.as_str(),
        ] {
            assert_eq!(image(html), None, "{html}");
        }
    }
}
