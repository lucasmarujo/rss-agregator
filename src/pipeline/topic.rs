//! Descobre os temas de um texto pelas palavras de cada tema.

use std::collections::HashMap;

/// Temas prontos para comparar com muitos textos.
#[derive(Debug, Default)]
pub struct TopicMatcher {
    /// Os termos pela primeira palavra: o `id` do tema e as palavras que vêm depois dela.
    ///
    /// Assim o tempo depende do tamanho do texto, e não de quantas contas criaram temas.
    terms: HashMap<String, Vec<(i64, Vec<String>)>>,
}

impl TopicMatcher {
    /// Recebe pares de `id` do tema e termo. Um termo pode ter várias palavras.
    pub fn new(terms: impl IntoIterator<Item = (i64, String)>) -> Self {
        let mut by_first: HashMap<String, Vec<_>> = HashMap::new();
        for (topic, term) in terms {
            let mut words = words(&term).into_iter();
            // Um termo só de pontuação combinaria com tudo.
            if let Some(first) = words.next() {
                by_first
                    .entry(first)
                    .or_default()
                    .push((topic, words.collect()));
            }
        }
        Self { terms: by_first }
    }

    /// Devolve os temas que aparecem em algum dos textos, sem repetir.
    pub fn find(&self, texts: &[&str]) -> Vec<i64> {
        let mut found = Vec::new();
        for text in texts {
            let text = words(text);
            for (index, word) in text.iter().enumerate() {
                let next = &text[index + 1..];
                let singular = word.strip_suffix('s');
                for first in [Some(word.as_str()), singular].into_iter().flatten() {
                    let terms = self.terms.get(first).into_iter().flatten();
                    found.extend(
                        terms
                            .filter(|(_, rest)| starts_with(next, rest))
                            .map(|(topic, _)| *topic),
                    );
                }
            }
        }
        found.sort_unstable();
        found.dedup();
        found
    }
}

/// Diz se dois textos têm as mesmas palavras, sem ligar para maiúsculas nem acentos.
pub fn same_words(one: &str, other: &str) -> bool {
    words(one) == words(other)
}

fn starts_with(text: &[String], term: &[String]) -> bool {
    text.len() >= term.len() && text.iter().zip(term).all(|(word, term)| same(word, term))
}

/// Aceita também o plural com `s`, como em `agents` e `modelos`.
fn same(word: &str, term: &str) -> bool {
    word.strip_prefix(term)
        .is_some_and(|end| end.is_empty() || end == "s")
}

/// Separa as palavras, sem maiúsculas nem acentos. `C++` e `C#` contam como palavras.
pub(super) fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !(c.is_alphanumeric() || matches!(c, '+' | '#')))
        // O `#` do começo é de hashtag.
        .map(|word| word.trim_start_matches(['+', '#']))
        .filter(|word| !word.is_empty())
        .map(|word| {
            word.chars()
                .flat_map(char::to_lowercase)
                .map(without_accent)
                .collect()
        })
        .collect()
}

pub(super) fn without_accent(letter: char) -> char {
    match letter {
        'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        _ => letter,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn matches(term: &str, text: &str) -> bool {
        !TopicMatcher::new([(1, term.to_owned())])
            .find(&[text])
            .is_empty()
    }

    #[test]
    fn finds_whole_words_in_any_form() {
        for (term, text) in [
            ("GPT", "Meet GPT-6.3 today"),
            ("gpt", "GPT"),
            ("agent", "Building agents, step by step"),
            ("Claude Code", "What's new in claude-code 2"),
            ("tool use", "Better tool\nuse"),
            ("segurança", "SEGURANCA em primeiro lugar"),
            ("regulacao", "Regulação da IA"),
            ("C++", "Modern C++ tips"),
            ("AI", "#AI news"),
        ] {
            assert!(matches(term, text), "{term} / {text}");
        }
    }

    #[test]
    fn ignores_parts_of_other_words() {
        for (term, text) in [
            ("IDE", "A new idea to provide video"),
            ("GPT", "ChatGPT"),
            ("C", "C++ and C#"),
            ("Claude Code", "Claude writes code"),
            ("agent", "agentss"),
            ("model", ""),
            ("", "anything"),
            ("--", "a -- b"),
        ] {
            assert!(!matches(term, text), "{term} / {text}");
        }
    }

    #[test]
    fn returns_each_topic_once() {
        let matcher = TopicMatcher::new(
            [(2, "paper"), (1, "GPT"), (2, "benchmark"), (3, "funding")]
                .map(|(topic, term)| (topic, term.to_owned())),
        );

        assert_eq!(matcher.find(&["GPT paper", "a benchmark"]), [1, 2]);
        assert!(matcher.find(&["nothing"]).is_empty());
        assert!(TopicMatcher::default().find(&["GPT"]).is_empty());
    }

    #[test]
    fn many_topics_do_not_make_it_slow() {
        let terms = (0..100_000).map(|topic| (topic, format!("palavra{topic} seguinte")));
        let matcher = TopicMatcher::new(terms.chain([(-1, "agent".to_owned())]));
        let text = "uma notícia comum sobre agents e palavra77 seguinte ".repeat(10);

        let start = std::time::Instant::now();
        for _ in 0..200 {
            assert_eq!(matcher.find(&[&text]), [-1, 77]);
        }
        assert!(start.elapsed().as_secs() < 2, "{:?}", start.elapsed());
    }

    #[test]
    fn compares_names_without_accents() {
        assert!(same_words("Negócios", " negocios"));
        assert!(!same_words("Negócios", "Negócio"));
    }

    #[test]
    fn does_not_join_words_of_different_texts() {
        let matcher = TopicMatcher::new([(1, "tool use".to_owned())]);

        assert!(matcher.find(&["A new tool", "Use it"]).is_empty());
    }
}
