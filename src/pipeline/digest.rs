//! Resumo organizado de uma notícia: trechos curtos da página dela, com as palavras dela.
//!
//! Nada aqui escreve texto novo. O código escolhe frases inteiras, nunca a matéria toda.

use std::collections::{HashMap, HashSet};

use super::article::says_more;
use super::page::{Piece, pieces};
use super::text;

/// Quantas letras o resumo pode ter, e que parte da notícia ele pode mostrar, em porcentagem.
const MAX_LENGTH: usize = 2_400;
const MAX_SHARE: usize = 30;
/// Com menos texto que isto, a página não mostrou a notícia.
const MIN_TEXT: usize = 600;
const POINT_LIMIT: usize = 320;
const MIN_POINT: usize = 40;
const HEADING_LIMIT: usize = 120;
const MAX_SECTIONS: usize = 8;
const POINTS_PER_SECTION: usize = 3;
/// Uma palavra desta lista no subtítulo mostra que a notícia acabou.
const ENDINGS: [&str; 22] = [
    "about the author",
    "acknowledg",
    "agradecimentos",
    "citation",
    "comment",
    "comentários",
    "explore more",
    "footnotes",
    "keep reading",
    "latest",
    "leia também",
    "more from",
    "more in",
    "most popular",
    "newsletter",
    "read more",
    "recommended",
    "references",
    "related",
    "relacionad",
    "share",
    "veja também",
];
/// Avisos do site que ficam no meio do texto.
const NOTICES: [&str; 17] = [
    "affiliate",
    "all rights reserved",
    "assine",
    "click here",
    "cookie",
    "does not support",
    "email digest",
    "homepage feed",
    "inscreva-se",
    "javascript",
    "newsletter",
    "privacy policy",
    "sign in",
    "sign up",
    "subscribe",
    "techcrunch event",
    "terms of service",
];
/// Quem começa assim depende da frase de antes.
const DANGLING: [&str; 34] = [
    "and", "but", "he", "her", "his", "it", "its", "or", "she", "so", "that", "their", "then",
    "these", "they", "this", "those", "we", "you", "also", "however", "instead", "ela", "ele",
    "eles", "essa", "esse", "isso", "mas", "além", "também", "porém", "já", "e",
];
/// Um ponto depois disto não termina a frase.
const ABBREVIATIONS: [&str; 18] = [
    "mr", "mrs", "ms", "dr", "sr", "sra", "jr", "st", "vs", "inc", "ltd", "corp", "e.g", "i.e",
    "no", "fig", "u.s", "etc",
];

/// O que uma parte do resumo mostra.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Section {
    /// O começo da notícia.
    Opening,
    /// Um subtítulo da própria notícia.
    Titled(String),
    Main,
    Numbers,
    Quotes,
    More,
}

/// Trechos da notícia, na ordem dela e separados por assunto.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Digest {
    pub sections: Vec<(Section, Vec<String>)>,
    /// A página só mostra uma parte da notícia para quem não assina.
    pub partial: bool,
}

impl Digest {
    /// O texto que vai para o banco: uma linha por trecho, com uma marca na frente.
    pub fn to_text(&self) -> String {
        let mut lines = Vec::new();
        if self.partial {
            lines.push("!".to_owned());
        }
        for (section, points) in &self.sections {
            lines.push(match section {
                Section::Opening => "@opening".into(),
                Section::Main => "@main".into(),
                Section::Numbers => "@numbers".into(),
                Section::Quotes => "@quotes".into(),
                Section::More => "@more".into(),
                Section::Titled(title) => format!("#{title}"),
            });
            lines.extend(points.iter().map(|point| format!("-{point}")));
        }
        lines.join("\n")
    }

    /// Lê o que [`Digest::to_text`] escreveu. Uma linha desconhecida é ignorada.
    pub fn from_text(text: &str) -> Self {
        let mut digest = Self::default();
        for line in text.lines() {
            let section = match line {
                "!" => {
                    digest.partial = true;
                    continue;
                }
                "@opening" => Section::Opening,
                "@main" => Section::Main,
                "@numbers" => Section::Numbers,
                "@quotes" => Section::Quotes,
                "@more" => Section::More,
                _ => {
                    if let Some(title) = line.strip_prefix('#') {
                        Section::Titled(title.into())
                    } else {
                        let points = digest.sections.last_mut().map(|(_, points)| points);
                        if let (Some(point), Some(points)) = (line.strip_prefix('-'), points) {
                            points.push(point.into());
                        }
                        continue;
                    }
                }
            };
            digest.sections.push((section, Vec::new()));
        }
        digest
    }
}

/// Uma parte da notícia, como ela está na página.
#[derive(Default)]
struct Part {
    title: Option<String>,
    texts: Vec<String>,
}

/// Monta o resumo da página. `summary` já aparece acima dele, então não se repete.
///
/// Devolve `None` se a página não tiver o texto da notícia.
pub fn page_digest(html: &str, title: &str, summary: Option<&str>) -> Option<Digest> {
    let parts = parts(html, title);
    let length = parts.iter().flat_map(|part| &part.texts);
    let length: usize = length.map(|text| text.chars().count()).sum();
    if length < MIN_TEXT {
        return None;
    }

    let mut writer = Writer {
        left: MAX_LENGTH.min(length * MAX_SHARE / 100),
        seen: HashSet::new(),
        summary: summary.map(words).unwrap_or_default(),
        sections: Vec::new(),
    };
    let titled = parts.iter().filter(|part| part.title.is_some()).count();
    if titled >= 2 {
        writer.follow(&parts);
    } else {
        writer.choose(&parts, title);
    }
    (!writer.sections.is_empty()).then(|| Digest {
        sections: writer.sections,
        partial: is_locked(html),
    })
}

/// O aviso que sites de assinatura deixam para os buscadores.
fn is_locked(html: &str) -> bool {
    html.match_indices("isAccessibleForFree").any(|(at, name)| {
        let value: String = html[at + name.len()..]
            .chars()
            .filter(|c| c.is_ascii_alphabetic())
            .take(5)
            .collect();
        value.eq_ignore_ascii_case("false")
    })
}

fn parts(html: &str, title: &str) -> Vec<Part> {
    let mut parts = vec![Part::default()];
    let mut seen = HashSet::new();
    for piece in pieces(html) {
        match piece {
            Piece::Heading(html) => {
                let heading = text::from_html(html);
                let heading = heading.trim_end_matches(['#', ' ', ':']);
                let lower = heading.to_lowercase();
                if ENDINGS.iter().any(|ending| lower.starts_with(ending)) {
                    break;
                }
                if !heading.is_empty() && heading != title {
                    parts.push(Part {
                        title: Some(text::shorten(heading, HEADING_LIMIT)),
                        texts: Vec::new(),
                    });
                }
            }
            Piece::Paragraph(html) | Piece::Item(html) => {
                let text = text::from_html(html);
                // Alguns sites repetem o mesmo texto para a tela grande e a pequena.
                if is_news(html, &text, title)
                    && seen.insert(text.clone())
                    && let Some(part) = parts.last_mut()
                {
                    part.texts.push(text);
                }
            }
        }
    }
    parts.retain(|part| !part.texts.is_empty());
    parts
}

/// Tira avisos do site, legendas curtas e listas de links.
fn is_news(html: &str, text: &str, title: &str) -> bool {
    let lower = text.to_lowercase();
    let is_caption = ["figure ", "fig. ", "figura "]
        .iter()
        .any(|name| lower.starts_with(name));
    let is_only_link = html.trim_start().starts_with("<a") && html.trim_end().ends_with("</a>");
    text.chars().count() >= MIN_POINT
        && !is_only_link
        && !is_caption
        && !text.contains(char::REPLACEMENT_CHARACTER)
        && says_more(text, title)
        && !NOTICES.iter().any(|notice| lower.contains(notice))
}

struct Writer {
    /// Quantas letras ainda cabem.
    left: usize,
    seen: HashSet<String>,
    summary: HashSet<String>,
    sections: Vec<(Section, Vec<String>)>,
}

impl Writer {
    /// Segue os subtítulos da notícia: de cada parte, o começo dos primeiros parágrafos.
    fn follow(&mut self, parts: &[Part]) {
        let sections = parts.len().min(MAX_SECTIONS);
        for (at, part) in parts.iter().take(MAX_SECTIONS).enumerate() {
            // O que uma parte não usa fica para as seguintes.
            let mut room = self.left / (sections - at);
            let points = part.texts.iter().filter_map(|text| {
                let first = sentences(text)
                    .into_iter()
                    .find(|text| stands_alone(text) && self.is_new(text))?;
                let point = text::shorten(first, POINT_LIMIT);
                room = room.checked_sub(point.chars().count())?;
                Some(point)
            });
            let points: Vec<_> = points.take(POINTS_PER_SECTION).collect();
            let section = match &part.title {
                Some(title) => Section::Titled(title.clone()),
                None => Section::Opening,
            };
            self.add(section, points);
        }
    }

    /// Sem subtítulos para seguir, escolhe as frases mais importantes e junta as parecidas.
    fn choose(&mut self, parts: &[Part], title: &str) {
        let texts: Vec<_> = parts.iter().flat_map(|part| &part.texts).collect();
        let mut counts: HashMap<String, f64> = HashMap::new();
        for word in texts.iter().flat_map(|text| words(text)) {
            *counts.entry(word).or_default() += 1.0;
        }
        let title = words(title);
        let total = texts.len() as f64;
        let mut ranked: Vec<(usize, &str, f64)> = Vec::new();
        for (paragraph, text) in texts.iter().enumerate() {
            for (at, sentence) in sentences(text).into_iter().enumerate() {
                let fits = sentence.chars().count() <= POINT_LIMIT;
                if !fits || !stands_alone(sentence) || !self.is_new(sentence) {
                    continue;
                }
                let words = words(sentence);
                let known: f64 = words.iter().map(|word| counts[word].min(6.0)).sum();
                let shared = words.intersection(&title).count() as f64;
                let score = known / (words.len() as f64 + 4.0)
                    + shared * 0.4
                    + if at == 0 { 0.6 } else { 0.0 }
                    + (1.0 - paragraph as f64 / total);
                ranked.push((ranked.len(), sentence, score));
            }
        }
        ranked.sort_by(|one, other| other.2.total_cmp(&one.2));

        // As partes disputam o mesmo espaço, então a principal escolhe primeiro.
        for (section, most, fits) in [
            (Section::Main, 4, (|_| true) as fn(&str) -> bool),
            (Section::Numbers, 3, has_number),
            (Section::Quotes, 2, has_quote),
            (Section::More, 4, |_| true),
        ] {
            let mut chosen: Vec<(usize, &str)> = Vec::new();
            let mut room = self.left;
            for (at, sentence, _) in &ranked {
                let length = sentence.chars().count();
                if chosen.len() == most {
                    break;
                }
                if length <= room && fits(sentence) && !self.seen.contains(*sentence) {
                    chosen.push((*at, sentence));
                    room -= length;
                }
            }
            chosen.sort_unstable();
            self.add(
                section,
                chosen.into_iter().map(|(_, text)| text.into()).collect(),
            );
        }
    }

    /// Diz se a frase traz algo que o resumo do alto e os outros trechos não têm.
    fn is_new(&self, sentence: &str) -> bool {
        let words = words(sentence);
        let known = words.intersection(&self.summary).count();
        !self.seen.contains(sentence) && !words.is_empty() && known * 10 < words.len() * 7
    }

    fn add(&mut self, section: Section, points: Vec<String>) {
        if points.is_empty() {
            return;
        }
        for point in &points {
            self.left = self.left.saturating_sub(point.chars().count());
            self.seen.insert(point.clone());
        }
        self.sections.push((section, points));
    }
}

/// Separa as frases. Um ponto no meio de número, sigla ou endereço não termina nenhuma.
fn sentences(text: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let mut start = 0;
    for (at, mark) in text.match_indices(['.', '!', '?', '…']) {
        let mut end = at + mark.len();
        // As aspas e os parênteses que fecham ficam na mesma frase.
        while let Some(c) = text[end..].chars().next().filter(|c| "\"”’')".contains(*c)) {
            end += c.len_utf8();
        }
        let mut after = text[end..].chars();
        let ends = match after.next() {
            None => true,
            Some(' ') => after.next().is_some_and(|c| !c.is_lowercase()),
            Some(_) => false,
        };
        let word = text[start..at]
            .rsplit([' ', '('])
            .next()
            .unwrap_or_default();
        let is_short = mark == "."
            && ((word.chars().count() == 1 && word.chars().all(char::is_alphabetic))
                || text[start..at].trim().chars().all(|c| c.is_ascii_digit())
                || ABBREVIATIONS.contains(&word.to_lowercase().as_str()));
        if ends && !is_short {
            found.push(text[start..end].trim());
            start = end;
        }
    }
    found.push(text[start..].trim());
    found.retain(|sentence| !sentence.is_empty());
    found
}

/// As palavras que dizem algo. As curtas quase sempre só ligam as outras.
fn words(text: &str) -> HashSet<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| word.chars().count() > 3 || word.chars().any(|c| c.is_numeric()))
        .map(str::to_lowercase)
        .collect()
}

/// Diz se dá para entender a frase sem as que estão em volta dela.
fn stands_alone(sentence: &str) -> bool {
    let first = sentence.split(|c: char| !c.is_alphanumeric()).next();
    let first = first.unwrap_or_default().to_lowercase();
    let quotes_close = sentence.matches('“').count() == sentence.matches('”').count()
        && sentence.matches('"').count().is_multiple_of(2);
    sentence.chars().count() >= MIN_POINT
        && !DANGLING.contains(&first.as_str())
        && !sentence.ends_with([':', ',', ';'])
        && quotes_close
}

/// Uma quantia ou porcentagem. O número de uma versão ou de um ano não conta.
fn has_number(sentence: &str) -> bool {
    const AMOUNTS: [&str; 10] = [
        "%",
        "$",
        "€",
        "£",
        "percent",
        "million",
        "billion",
        "milh",
        "bilh",
        "por cento",
    ];
    sentence.chars().any(|c| c.is_ascii_digit())
        && AMOUNTS.iter().any(|amount| sentence.contains(amount))
}

/// Uma fala entre aspas, e não só uma palavra.
fn has_quote(sentence: &str) -> bool {
    let inside = |open, close| {
        sentence
            .split_once(open)
            .and_then(|(_, rest)| rest.split_once(close))
            .is_some_and(|(quote, _)| quote.split(' ').count() >= 5)
    };
    inside('“', '”') || inside('"', '"')
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Um parágrafo com três frases sobre `subject`, todas com palavras diferentes.
    fn paragraph(subject: &str) -> String {
        format!(
            "<p>The {subject} team released a new version of the product on Monday morning. \
             It was the second launch of {subject} since the beginning of the summer season. \
             Customers of {subject} can install everything from the official website today.</p>"
        )
    }

    fn page(inside: &str) -> String {
        format!("<main><h1>The title</h1>{inside}</main>")
    }

    fn all(digest: &Digest) -> String {
        digest.to_text()
    }

    #[test]
    fn follows_the_headings_of_the_story() {
        let html = page(&format!(
            "{}<h2>What <b>changed</b></h2>{}<h3>Prices</h3>{}<ul><li>The basic plan costs ten dollars every single month.</li></ul>\
             <h2>Related stories</h2>{}",
            paragraph("Alpha"),
            paragraph("Bravo"),
            paragraph("Charlie"),
            paragraph("Delta")
        ));
        let digest = page_digest(&html, "The title", None).unwrap();
        let sections: Vec<_> = digest.sections.iter().map(|(section, _)| section).collect();
        assert_eq!(
            sections,
            [
                &Section::Opening,
                &Section::Titled("What changed".into()),
                &Section::Titled("Prices".into())
            ]
        );
        assert_eq!(
            digest.sections[1].1,
            ["The Bravo team released a new version of the product on Monday morning."]
        );
        assert!(!all(&digest).contains("Delta"), "{digest:?}");
        assert!(!digest.partial);
    }

    #[test]
    fn groups_the_best_sentences_when_there_are_no_headings() {
        let names = [
            "Alpha", "Bravo", "Charlie", "Delta", "Echo", "Foxtrot", "Golf",
        ];
        let html = page(&format!(
            "{}<p>Sales of the product grew 40% during the whole third quarter of this year.</p>\
             <p>“We never expected to grow this quickly in Brazil,” said the company founder.</p>",
            names.map(paragraph).concat()
        ));
        let digest = page_digest(&html, "The title", None).unwrap();
        let of = |wanted: Section| {
            let mut found = digest
                .sections
                .iter()
                .filter(|(section, _)| *section == wanted);
            found
                .next()
                .map(|(_, points)| points.join(" "))
                .unwrap_or_default()
        };
        assert!(!of(Section::Main).is_empty());
        let everything = all(&digest);
        assert!(everything.contains("40%"), "{everything}");
        assert!(everything.contains("“We never expected"), "{everything}");
        for line in everything.lines().filter(|line| line.starts_with('-')) {
            assert_eq!(everything.matches(line).count(), 1, "repetida: {line}");
            assert!(!line.starts_with("-It "), "depende da anterior: {line}");
        }
    }

    #[test]
    fn never_shows_most_of_the_story() {
        let names: Vec<_> = (0..200).map(|at| format!("Name{at}")).collect();
        for (count, heading) in [
            (8, ""),
            (8, "<h2>Part</h2>"),
            (200, ""),
            (200, "<h2>Part</h2>"),
        ] {
            let html = page(
                &names[..count]
                    .iter()
                    .map(|name| format!("{heading}{}", paragraph(name)))
                    .collect::<String>(),
            );
            let digest = page_digest(&html, "The title", None).unwrap();
            let shown: usize = digest
                .sections
                .iter()
                .flat_map(|(_, points)| points)
                .map(|point| point.chars().count())
                .sum();
            let whole = text::from_html(&html).chars().count();
            assert!(shown <= MAX_LENGTH, "{shown}");
            assert!(shown * 100 <= whole * MAX_SHARE, "{shown} de {whole}");
        }
    }

    #[test]
    fn leaves_out_what_is_not_the_story() {
        let html = page(&format!(
            "{}<p>Subscribe to our newsletter and get the best stories every single morning.</p>\
             <p>Figure 2. The office of the company in the center of the city.</p>\
             <li><a href='/x'>Another story of the site that you may also want to read</a></li>\
             <nav><p>A long sentence that lives inside of the menu of this website.</p></nav>",
            ["Alpha", "Bravo", "Charlie"].map(paragraph).concat()
        ));
        let digest = all(&page_digest(&html, "The title", None).unwrap());
        for wrong in ["Subscribe", "Figure 2", "Another story", "menu"] {
            assert!(!digest.contains(wrong), "{wrong}: {digest}");
        }
    }

    #[test]
    fn does_not_repeat_the_summary_above_it() {
        let summary = "The Alpha team released a new version of the product on Monday morning";
        let html = page(&["Alpha", "Bravo", "Charlie"].map(paragraph).concat());
        let digest = all(&page_digest(&html, "The title", Some(summary)).unwrap());
        assert!(!digest.contains(summary), "{digest}");
    }

    #[test]
    fn says_when_the_source_is_for_subscribers() {
        let text = ["Alpha", "Bravo", "Charlie"].map(paragraph).concat();
        for (mark, partial) in [
            (r#""isAccessibleForFree":false"#, true),
            (r#""isAccessibleForFree": "False""#, true),
            (r#""isAccessibleForFree":true"#, false),
            ("", false),
        ] {
            let html = format!("<script>{{{mark}}}</script>{}", page(&text));
            let digest = page_digest(&html, "The title", None).unwrap();
            assert_eq!(digest.partial, partial, "{mark}");
        }
    }

    #[test]
    fn gives_nothing_without_the_text_of_the_story() {
        for html in [
            String::new(),
            page(&paragraph("Alpha")),
            format!(
                "<body>{}</body>",
                ["A", "B", "C", "D"].map(paragraph).concat()
            ),
        ] {
            assert_eq!(page_digest(&html, "The title", None), None);
        }
    }

    #[test]
    fn splits_sentences_only_where_they_end() {
        assert_eq!(
            sentences(
                "Mr. Silva paid $3.5 million. “It was cheap.” The U.S. team left! Version 1. Next"
            ),
            [
                "Mr. Silva paid $3.5 million.",
                "“It was cheap.”",
                "The U.S. team left!",
                "Version 1.",
                "Next"
            ]
        );
        assert_eq!(sentences("1. Set up the tools"), ["1. Set up the tools"]);
        assert!(sentences("").is_empty());
    }

    #[test]
    fn comes_back_the_same_from_the_database() {
        let digest = Digest {
            sections: vec![
                (Section::Opening, vec!["- A".into(), "#B".into()]),
                (Section::Titled("@main".into()), vec!["C".into()]),
                (Section::Main, vec!["!".into()]),
                (Section::Numbers, vec!["1".into()]),
                (Section::Quotes, vec!["“D”".into()]),
                (Section::More, vec!["E".into()]),
            ],
            partial: true,
        };
        assert_eq!(Digest::from_text(&digest.to_text()), digest);
        assert_eq!(Digest::from_text("?\n-lost"), Digest::default());
    }
}
