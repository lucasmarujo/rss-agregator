//! Resumo tirado da página da notícia, com as palavras dela.

use super::article::{SUMMARY_LIMIT, says_more};
use super::text;

/// Frases que alguns sites anunciam em todas as páginas e que não falam da notícia.
const SLOGANS: [&str; 3] = [
    "We’re on a journey to advance and democratize artificial intelligence",
    "A Blog post by ",
    "Anthropic is an AI safety and research company",
];
/// Um parágrafo menor que isto costuma ser legenda, data ou nome de quem escreveu.
const MIN_PARAGRAPH: usize = 80;
/// Partes da página que não são o texto da notícia.
const ASIDE: [&str; 11] = [
    "script", "style", "template", "noscript", "iframe", "svg", "nav", "aside", "footer", "form",
    "figure",
];

/// Escolhe o resumo da página: o que ela anuncia ou, sem ele, o primeiro parágrafo da notícia.
///
/// Devolve `None` se nenhum dos dois disser algo além do título.
pub fn page_summary(announced: Option<&str>, html: &str, title: &str) -> Option<String> {
    let announced = announced
        .and_then(|text| clean(text, title))
        .filter(|text| !SLOGANS.iter().any(|slogan| text.starts_with(slogan)));
    announced.or_else(|| {
        pieces(html)
            .filter_map(|piece| match piece {
                Piece::Paragraph(html) => Some(html),
                Piece::Heading(_) | Piece::Item(_) => None,
            })
            .filter_map(|paragraph| clean(paragraph, title))
            .find(|text| text.chars().count() >= MIN_PARAGRAPH)
    })
}

fn clean(html: &str, title: &str) -> Option<String> {
    let summary = text::shorten(&text::from_html(html), SUMMARY_LIMIT);
    // Página em outra codificação chega com letras trocadas por este sinal.
    let readable = !summary.contains(char::REPLACEMENT_CHARACTER);
    (readable && says_more(&summary, title)).then_some(summary)
}

/// Um pedaço do texto da notícia, ainda com as marcas de HTML de dentro dele.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Piece<'a> {
    Heading(&'a str),
    Paragraph(&'a str),
    /// Um item de lista sem parágrafos dentro.
    Item(&'a str),
}

/// Os pedaços da notícia, a partir do título dela na parte principal da página.
///
/// Sem parte principal, nenhum: o começo de uma página qualquer costuma ser menu ou aviso.
/// Só `<article>` não basta para achar o texto, porque alguns sites marcam assim cada comentário.
pub(super) fn pieces(html: &str) -> impl Iterator<Item = Piece<'_>> {
    let from = |html: &'_ str, names: &[&str]| {
        html.match_indices('<')
            .map(|(at, _)| at)
            .find(|at| names.iter().any(|name| opens(&html[*at..], name)))
    };
    let main = &html[from(html, &["main", "article"]).unwrap_or(html.len())..];
    let mut rest = &main[from(main, &["h1"]).unwrap_or(0)..];
    std::iter::from_fn(move || {
        loop {
            rest = &rest[rest.find('<')?..];
            if opens(rest, "p") {
                let inside = &rest[text::tag_end(rest)?..];
                let (paragraph, after) = inside.split_at(text::closing_tag(inside, 0, "p")?);
                rest = after;
                return Some(Piece::Paragraph(paragraph));
            }
            if let Some(name) = ["h2", "h3"].into_iter().find(|name| opens(rest, name)) {
                let inside = &rest[text::tag_end(rest)?..];
                let (heading, after) = inside.split_at(text::closing_tag(inside, 0, name)?);
                rest = after;
                return Some(Piece::Heading(heading));
            }
            if opens(rest, "li") {
                let inside = &rest[text::tag_end(rest)?..];
                // O `</li>` pode faltar, e então o item vai até a próxima marca destas.
                let end = inside.match_indices('<').map(|(at, _)| at).find(|at| {
                    let tag = &inside[*at..];
                    ["p", "ul", "ol", "li", "/li", "/ul", "/ol"]
                        .iter()
                        .any(|name| opens(tag, name))
                })?;
                let (item, after) = inside.split_at(end);
                rest = after;
                if item.trim().is_empty() {
                    continue;
                }
                return Some(Piece::Item(item));
            }
            rest = match ASIDE.iter().find(|name| opens(rest, name)) {
                Some(name) => &rest[text::closing_tag(rest, 0, name)?..],
                None => &rest[1..],
            };
        }
    })
}

/// Diz se `html` começa com a marca `name`, e não com outra de nome parecido.
fn opens(html: &str, name: &str) -> bool {
    html[1..]
        .split_at_checked(name.len())
        .is_some_and(|(found, after)| {
            found.eq_ignore_ascii_case(name)
                && after.starts_with(|c: char| c.is_whitespace() || matches!(c, '>' | '/'))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    const LONG: &str = "This paragraph is long enough to tell the reader what happened, and it comes from the page itself.";

    #[test]
    fn prefers_what_the_page_announces() {
        let html = format!("<article><p>{LONG}</p></article>");
        for (announced, expected) in [
            (" What   <b>changed</b> today. ", "What changed today."),
            ("The title", LONG),
            ("https://example.com", LONG),
            ("", LONG),
            ("Not\u{fffd}cia", LONG),
            ("A Blog post by Ana on Hugging Face", LONG),
        ] {
            assert_eq!(
                page_summary(Some(announced), &html, "The title").as_deref(),
                Some(expected),
                "{announced}"
            );
        }
        assert_eq!(
            page_summary(None, &html, "The title").as_deref(),
            Some(LONG)
        );
    }

    #[test]
    fn reads_the_first_paragraph_of_the_article() {
        for html in [
            format!(
                "<p>{LONG} Menu.</p><main><p>By Ana</p><pre>a</pre><p class='x'>{LONG}</p></main>"
            ),
            format!(
                "<main><p>{LONG} Notice.</p><ARTICLE id=a><H1>t</H1><P>{LONG}</P></ARTICLE></main>"
            ),
            format!(
                "<main><h1>t</h1><p>{LONG}</p><article><p>{LONG} A comment.</p></article></main>"
            ),
            format!(
                "<article><nav><p>{LONG} Nav.</p></nav><script>'<p>{LONG}'</script><p><em>{LONG}</em></p>"
            ),
        ] {
            assert_eq!(
                page_summary(None, &html, "t").as_deref(),
                Some(LONG),
                "{html}"
            );
        }
    }

    #[test]
    fn invents_nothing_when_the_page_has_no_text() {
        for html in [
            String::new(),
            "<".into(),
            "<article".into(),
            "<article><p".into(),
            "<article><p>Short.</p></article>".into(),
            format!("<body><p>{LONG}</p></body>"),
            format!("<main><noscript><p>{LONG}</p></noscript></main>"),
            format!("<main><p>{LONG}"),
            format!("<main><é>{LONG}"),
        ] {
            assert_eq!(page_summary(None, &html, "t"), None, "{html}");
        }
    }
}
