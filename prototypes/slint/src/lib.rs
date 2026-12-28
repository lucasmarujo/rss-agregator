//! Notícias falsas da lista, iguais às do protótipo em Tauri.

/// As primeiras notícias ainda não foram lidas.
const NEW_STORIES: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SampleStory {
    pub title: &'static str,
    pub source: &'static str,
    pub age: &'static str,
    pub is_new: bool,
}

/// Lê o arquivo que os dois protótipos usam: título, fonte e idade em cada linha.
pub fn sample_stories() -> Vec<SampleStory> {
    include_str!("../../stories.txt")
        .lines()
        .enumerate()
        .filter_map(|(index, line)| {
            let mut parts = line.split(" | ");
            Some(SampleStory {
                title: parts.next()?,
                source: parts.next()?,
                age: parts.next()?,
                is_new: index < NEW_STORIES,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_fifty_stories() {
        let stories = sample_stories();

        assert_eq!(stories.len(), 50);
        assert_eq!(stories.iter().filter(|story| story.is_new).count(), 3);
        assert_eq!(
            stories[0],
            SampleStory {
                title: "Novo modelo de linguagem roda inteiro no celular",
                source: "Tech de Exemplo",
                age: "há 3 min",
                is_new: true,
            }
        );
    }
}
