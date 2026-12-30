//! Transforma o HTML dos feeds em texto simples.
//!
//! O resultado é texto, não HTML seguro: `&lt;b&gt;` vira `<b>` de propósito. Quem mostrar
//! numa página ainda precisa escapar.

/// Partes que nunca são texto da notícia.
const HIDDEN: &[&str] = &["script", "style", "template", "noscript", "iframe", "svg"];

/// Marcas que ficam no meio de uma frase. As outras separam palavras.
const INLINE: &[&str] = &[
    "a", "abbr", "b", "bdi", "bdo", "cite", "code", "data", "del", "dfn", "em", "font", "i", "ins",
    "kbd", "mark", "q", "s", "samp", "small", "span", "strike", "strong", "sub", "sup", "time",
    "tt", "u", "var", "wbr",
];

const BLOCK: &[&str] = &[
    "address",
    "article",
    "aside",
    "audio",
    "blockquote",
    "body",
    "br",
    "button",
    "canvas",
    "caption",
    "center",
    "col",
    "colgroup",
    "dd",
    "details",
    "div",
    "dl",
    "dt",
    "embed",
    "fieldset",
    "figcaption",
    "figure",
    "footer",
    "form",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "head",
    "header",
    "hr",
    "html",
    "img",
    "input",
    "label",
    "legend",
    "li",
    "link",
    "main",
    "meta",
    "nav",
    "object",
    "ol",
    "optgroup",
    "option",
    "p",
    "param",
    "picture",
    "pre",
    "section",
    "select",
    "source",
    "summary",
    "table",
    "tbody",
    "td",
    "textarea",
    "tfoot",
    "th",
    "thead",
    "title",
    "tr",
    "track",
    "ul",
    "video",
];

/// Tira as marcas de HTML, traduz códigos como `&amp;` e junta os espaços.
///
/// Só some o que é HTML conhecido. Assim um título como `Vec<T> em Rust` fica inteiro.
pub(super) fn from_html(html: &str) -> String {
    let mut text = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(start) = rest.find('<') {
        text.push_str(&rest[..start]);
        rest = &rest[start..];
        match Tag::read(rest) {
            Some(tag) => {
                if tag.separates {
                    text.push(' ');
                }
                rest = &rest[tag.length..];
            }
            None => {
                text.push('<');
                rest = &rest[1..];
            }
        }
    }
    text.push_str(rest);

    collapse(&html_escape::decode_html_entities(&text))
}

/// Corta em até `limit` letras, sem partir palavra, e termina com reticências.
pub(super) fn shorten(text: &str, limit: usize) -> String {
    if text.chars().count() <= limit {
        return text.to_owned();
    }

    let cut: String = text.chars().take(limit.saturating_sub(1)).collect();
    let next_is_space = text[cut.len()..].starts_with(' ');
    let whole_words = match cut.rfind(' ') {
        Some(space) if !next_is_space => &cut[..space],
        _ => &cut,
    };
    let end = whole_words.trim_end_matches([' ', ',', ';', ':', '.', '-']);
    format!("{end}…")
}

/// Uma marca no começo do texto, com tudo o que deve sumir junto com ela.
struct Tag {
    length: usize,
    separates: bool,
}

impl Tag {
    fn read(html: &str) -> Option<Self> {
        if let Some(comment) = html.strip_prefix("<!--") {
            let length = comment.find("-->").map_or(html.len(), |end| 4 + end + 3);
            return Some(Self {
                length,
                separates: false,
            });
        }

        let inside = &html[1..];
        let closing = inside.starts_with('/');
        let inside = inside.strip_prefix('/').unwrap_or(inside);
        let name_end = inside
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
            .unwrap_or(inside.len());
        // Nome de marca em HTML não diferencia maiúsculas.
        let name = inside[..name_end].to_ascii_lowercase();
        let name = name.as_str();

        let hidden = HIDDEN.contains(&name);
        let custom = name.contains('-') && name.starts_with(|c: char| c.is_ascii_alphabetic());
        let inline = INLINE.contains(&name);
        let doctype = html[1..]
            .get(..8)
            .is_some_and(|word| word.eq_ignore_ascii_case("!doctype"));
        if !(hidden || custom || inline || doctype || BLOCK.contains(&name)) {
            return None;
        }

        // Marca sem fim: o feed cortou o texto no meio dela.
        let mut length = tag_end(html).unwrap_or(html.len());
        if hidden && !closing && !html[..length].ends_with("/>") {
            length = closing_tag(html, length, name).unwrap_or(html.len());
        }
        Some(Self {
            length,
            separates: !inline,
        })
    }
}

/// Fim da marca. Um `>` entre aspas faz parte de um atributo.
pub(super) fn tag_end(html: &str) -> Option<usize> {
    let mut quote = None;
    for (index, byte) in html.bytes().enumerate() {
        match (quote, byte) {
            (Some(open), _) if byte == open => quote = None,
            (None, b'"' | b'\'') => quote = Some(byte),
            (None, b'>') => return Some(index + 1),
            _ => {}
        }
    }
    None
}

/// Onde termina o `</name>` que fecha uma parte escondida.
pub(super) fn closing_tag(html: &str, from: usize, name: &str) -> Option<usize> {
    let mut position = from;
    loop {
        position += html[position..].find("</")?;
        let after = &html[position + 2..];
        if after
            .get(..name.len())
            .is_some_and(|found| found.eq_ignore_ascii_case(name))
        {
            return Some(position + tag_end(&html[position..])?);
        }
        position += 2;
    }
}

/// Junta espaços e quebras de linha, e tira letras invisíveis que bagunçam o texto.
fn collapse(text: &str) -> String {
    let visible: String = text
        .chars()
        .filter(|c| !is_invisible(*c))
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    visible.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Marcas que invertem a direção do texto ou não aparecem na tela.
/// O U+200D fica, porque une emojis.
fn is_invisible(c: char) -> bool {
    matches!(c, '\u{200b}' | '\u{202a}'..='\u{202e}' | '\u{2060}' | '\u{2066}'..='\u{2069}' | '\u{feff}')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turns_html_into_plain_text() {
        for (html, expected) in [
            ("plain text", "plain text"),
            (
                "<p>One <b>two</b>, three.</p><p>Four</p>",
                "One two, three. Four",
            ),
            ("a<br/>b<BR>c", "a b c"),
            ("  many \n\t spaces&nbsp; here ", "many spaces here"),
            (
                "caf&eacute; &#8220;ok&#x201D; &amp; &hellip;",
                "café “ok” & …",
            ),
            (
                "x<script>if (a</b>c) {}</script>y<style>p{}</style>z",
                "x y z",
            ),
            ("<SCRIPT>a</Script >b", "b"),
            ("a<!-- <p>hidden</p> -->b", "ab"),
            (r#"<a title="1 > 0" href='x'>link</a>"#, "link"),
            ("<lite-youtube videoid=\"1\"></lite-youtube>video", "video"),
            ("<!DOCTYPE html><html><body>page</body></html>", "page"),
            ("a\u{202e}b\u{200b}c\u{0}d", "abc d"),
        ] {
            assert_eq!(from_html(html), expected, "{html}");
        }
    }

    #[test]
    fn keeps_what_only_looks_like_html() {
        for text in [
            "Vec<T> in Rust",
            "1 < 2 and 3 > 2",
            "I <3 cats",
            "a <",
            "</",
            "<é>",
            "<!ação>",
        ] {
            assert_eq!(from_html(text), text);
        }
        assert_eq!(from_html("Use &lt;b&gt; in HTML"), "Use <b> in HTML");
    }

    #[test]
    fn broken_html_does_not_show_code() {
        assert_eq!(from_html("text <a href=\"https://exam"), "text");
        assert_eq!(from_html("text <script>alert(1)"), "text");
        assert_eq!(from_html("text <!-- open"), "text");
    }

    #[test]
    fn shortens_between_words() {
        assert_eq!(shorten("one two three", 13), "one two three");
        assert_eq!(shorten("one two three", 12), "one two…");
        assert_eq!(shorten("one two, three", 9), "one two…");
        assert_eq!(shorten("one two three", 8), "one two…");
        assert_eq!(shorten("çççççççççç", 5), "çççç…");
    }
}
