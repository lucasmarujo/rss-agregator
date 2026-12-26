//! Acha títulos parecidos, para juntar a mesma notícia de fontes diferentes.

use std::collections::{BTreeSet, HashMap};

use super::topic::words;

/// Diferença máxima entre as datas de duas publicações da mesma notícia: 48 horas.
pub const WINDOW: i64 = 48 * 60 * 60;

/// Parte das palavras que precisa ser igual, em porcentagem.
/// Em notícias reais, abaixo disso quase sempre eram assuntos diferentes.
const MIN_SIMILARITY: usize = 60;
/// Títulos curtos demais, como "Weekly update", se repetem sem ser a mesma notícia.
const MIN_COMMON_WORDS: usize = 3;

/// Palavras que aparecem em qualquer título.
const COMMON: &[&str] = &[
    "about", "after", "an", "and", "are", "as", "ask", "at", "be", "by", "can", "com", "como",
    "da", "das", "de", "do", "dos", "em", "for", "from", "has", "have", "hn", "how", "in", "into",
    "is", "it", "its", "mais", "na", "nas", "new", "no", "nos", "of", "on", "or", "os", "our",
    "para", "por", "que", "se", "show", "tell", "that", "the", "this", "to", "um", "uma", "was",
    "we", "what", "why", "will", "with", "you", "your",
];

/// Títulos já conhecidos, com um índice de palavras para comparar só com poucos deles.
#[derive(Debug, Default)]
pub struct TitleIndex {
    titles: Vec<Title>,
    by_word: HashMap<String, Vec<usize>>,
}

#[derive(Debug)]
struct Title {
    story_id: i64,
    date: i64,
    words: BTreeSet<String>,
}

impl TitleIndex {
    /// Guarda o título de um artigo da notícia `story_id`. `date` é a data do artigo.
    pub fn add(&mut self, story_id: i64, date: i64, title: &str) {
        let words = main_words(title);
        for word in &words {
            let titles = self.by_word.entry(word.clone()).or_default();
            titles.push(self.titles.len());
        }
        self.titles.push(Title {
            story_id,
            date,
            words,
        });
    }

    /// Devolve a notícia com o título mais parecido, se houver uma parecida o bastante.
    pub fn find(&self, date: i64, title: &str) -> Option<i64> {
        let words = main_words(title);
        let mut common: HashMap<usize, usize> = HashMap::new();
        for index in words.iter().filter_map(|word| self.by_word.get(word)) {
            for title in index {
                *common.entry(*title).or_default() += 1;
            }
        }

        common
            .into_iter()
            .filter_map(|(index, common)| {
                let known = &self.titles[index];
                let all = words.len() + known.words.len() - common;
                let similarity = common * 100 / all;
                let same = common >= MIN_COMMON_WORDS
                    && similarity >= MIN_SIMILARITY
                    && (known.date - date).abs() <= WINDOW
                    && same_numbers(&known.words, &words);
                same.then_some((similarity, known.story_id))
            })
            // No empate, fica com a notícia mais antiga.
            .max_by_key(|(similarity, story_id)| (*similarity, -story_id))
            .map(|(_, story_id)| story_id)
    }
}

/// As palavras que dizem do que o título trata, sem o plural com `s`.
fn main_words(title: &str) -> BTreeSet<String> {
    words(title)
        .into_iter()
        // Letra solta costuma ser resto de `OpenAI's`.
        .filter(|word| word.len() > 1 || is_number(word))
        .filter(|word| !COMMON.contains(&word.as_str()))
        .map(|word| match word.strip_suffix('s') {
            Some(singular) if singular.len() > 2 => singular.to_owned(),
            _ => word,
        })
        .collect()
}

/// Números diferentes separam versões e edições, como `1.100` e `1.101`.
/// Um título sem número nenhum combina com qualquer um.
fn same_numbers(one: &BTreeSet<String>, other: &BTreeSet<String>) -> bool {
    let numbers = |words: &BTreeSet<String>| -> Vec<String> {
        words
            .iter()
            .filter(|word| is_number(word))
            .cloned()
            .collect()
    };
    let (one, other) = (numbers(one), numbers(other));
    one.is_empty() || other.is_empty() || one == other
}

fn is_number(word: &str) -> bool {
    word.contains(|c: char| c.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn similar(one: &str, other: &str) -> bool {
        let mut index = TitleIndex::default();
        index.add(7, 0, one);
        index.find(0, other) == Some(7)
    }

    #[test]
    fn recognizes_the_same_news() {
        for (one, other) in [
            (
                "Lab releases its new open model",
                "Lab Releases New Open Models",
            ),
            (
                "Joint statement from Lab A1 and Lab B2 on safety",
                "Joint statement from Lab B2 and Lab A1 on safety",
            ),
            (
                "Friend’s AI pendant now does errands — for a whopping $999 a month",
                "Friend's AI pendant is now $999 per month",
            ),
            (
                "Prefeitura lança edital de inovação",
                "Prefeitura lanca edital de inovacao",
            ),
        ] {
            assert!(similar(one, other), "{one} / {other}");
        }
    }

    #[test]
    fn keeps_different_news_apart() {
        for (one, other) in [
            ("tool v2.1.357", "tool v2.1.358"),
            (
                "Announcing Rust stable release 1.100.1",
                "Announcing Rust stable release 1.101.0",
            ),
            ("Weekly update", "Weekly update"),
            (
                "Lab expands partnership with cloud company",
                "Lab expands office in another city",
            ),
            ("How to do it", "What is it for"),
            ("", ""),
        ] {
            assert!(!similar(one, other), "{one} / {other}");
        }
    }

    #[test]
    fn compares_only_near_dates() {
        let mut index = TitleIndex::default();
        index.add(1, 1_000_000, "Lab opens research center");

        for (date, expected) in [
            (1_000_000 + WINDOW, Some(1)),
            (1_000_000 - WINDOW, Some(1)),
            (1_000_001 + WINDOW, None),
            (999_999 - WINDOW, None),
        ] {
            assert_eq!(index.find(date, "Lab opens research center"), expected);
        }
    }

    #[test]
    fn prefers_the_most_similar_and_then_the_oldest() {
        let mut index = TitleIndex::default();
        index.add(1, 0, "Lab opens big research center downtown");
        index.add(3, 0, "Lab opens research center");
        index.add(2, 0, "Lab opens research center");

        assert_eq!(index.find(0, "Lab opens research center"), Some(2));
    }
}
