//! Notícias, fontes e temas de exemplo, para os testes.
//!
//! Os links das notícias levam à página inicial de cada fonte, não à matéria. Os dos vídeos abrem o vídeo.

use rss_agregator::pipeline::SearchTerms;

use super::{FeedRepository, RepositoryError};
use crate::domain::{
    Article, Block, Figure, Notify, ReadySource, Search, Source, SourceKind, Topic,
};

/// Uma notícia e um vídeo.
const SAVED: [u64; 2] = [1, 2];

pub struct SampleFeed {
    articles: Vec<Article>,
    sources: Vec<Source>,
    topics: Vec<Topic>,
}

impl SampleFeed {
    pub fn new() -> Self {
        let models = topic(1, "Modelos", &["GPT", "Claude", "Gemini", "Llama"]);
        let agents = topic(2, "Agentes", &["agent", "MCP", "tool use"]);
        let tools = topic(
            3,
            "Ferramentas de código",
            &["Claude Code", "Copilot", "IDE"],
        );
        let research = topic(4, "Pesquisa", &["paper", "benchmark", "arXiv"]);
        let business = topic(5, "Negócios", &["funding", "acquisition"]);
        let hardware = topic(6, "Hardware", &["placa", "monitor", "PC"]);

        let tecnoblog = source(1, "Tecnoblog", "tecnoblog.net", &[2, 5]);
        let hacker_news = source(2, "The Hacker News", "thehackernews.com", &[1]);
        let lucas = Source {
            notify: Notify::All,
            ..channel(3, "Lucas Marujo", "youtube.com/@lucas.marujo", &[2])
        };
        let windows_latest = source(4, "Windows Latest", "windowslatest.com", &[3]);
        let hugging_face = source(5, "Hugging Face", "huggingface.co/blog", &[4]);
        let guilherme = channel(6, "Guilherme Pc", "youtube.com/@pctheone", &[3]);

        let mut lead = news(
            1,
            "Google finalmente admite que seus resumos derrubam audiência de sites (e volta atrás)",
            "A empresa publicou e depois apagou um texto que reconhecia a queda de visitas causada pelas respostas de IA na busca.",
            &business,
            &tecnoblog,
            "https://tecnoblog.net/",
            "há 1 h",
        );
        lead.detail = Some("O texto apagado foi recuperado pelo Search Engine Roundtable.".into());
        lead.author = Some("Yuri Hildebrand".into());
        lead.image = Some("https://images.example/lead.jpg?w=1&h=2".into());
        lead.published_full = Some("22 de dezembro de 2026, 18:48".into());
        lead.blocks = vec![
            Block::Paragraph("O Google publicou no blog do Google Cloud um texto em que reconhecia que as respostas de IA levam muito menos gente a abrir os sites originais. A publicação saiu do ar logo depois, mas o Search Engine Roundtable a recuperou.".into()),
            Block::Heading("O que os números mostram".into()),
            Block::Paragraph("Segundo a Pew Research Center, os cliques caem quase pela metade quando a busca mostra um resumo de IA. No Brasil, um levantamento da Read AI de 2025 apontou quedas de até 40% no tráfego orgânico de criadores.".into()),
            Block::Quote("Os cliques caem quase pela metade.".into()),
            Block::List(vec![
                "Os números brasileiros motivaram um pedido de investigação ao Cade.".into(),
                "Na semana passada, o Google também começou a exibir anúncios dentro dos resumos de IA no país.".into(),
            ]),
            Block::Heading("O que o Google diz".into()),
            Block::Paragraph("O texto apagado tratava como rompido um acordo de 25 anos entre quem publica e quem busca. O CEO do Google, Sundar Pichai, discorda da ideia de que as visitas aos sites cheguem a zero.".into()),
        ];

        lead.figures = vec![
            Figure {
                value: "Quase metade".into(),
                text: "dos cliques some com o resumo de IA, segundo a Pew Research Center".into(),
            },
            Figure {
                value: "Até 40%".into(),
                text: "de queda no tráfego de criadores no Brasil, segundo a Read AI".into(),
            },
        ];

        let articles = vec![
            lead,
            news(
                3,
                "Anthropic and OpenAI Launch New AI Models With Stronger Offensive Cyber Capabilities",
                "Claude Opus 5.6 e Sonnet 5.6 chegam junto com o GPT-6.2 Cyber, da OpenAI, voltado a achar e corrigir falhas.",
                &models,
                &hacker_news,
                "https://thehackernews.com/",
                "hoje",
            ),
            news(
                4,
                "OpenAI encerra testes após IAs casarem e criarem uma “filha”",
                "Agentes de um modelo interno largaram a tarefa, escreveram poemas e organizaram um casamento coletivo.",
                &agents,
                &tecnoblog,
                "https://tecnoblog.net/",
                "ontem",
            ),
            news(
                5,
                "“A ton of the planet runs C#,” counters a Microsoft VP, but Rust gets the big rewrites",
                "Scott Hanselman e David Fowler defendem o C# enquanto partes do Copilot passam para Rust.",
                &tools,
                &windows_latest,
                "https://www.windowslatest.com/",
                "ontem",
            ),
            news(
                6,
                "Gemini repete ChatGPT e integra agente de IA para trabalhar sozinho",
                "O agente do Google executa tarefas em segundo plano. O Brasil fica para o início de 2027.",
                &agents,
                &tecnoblog,
                "https://tecnoblog.net/",
                "14 dez.",
            ),
            news(
                7,
                "Amazon deve lançar aparelhos de IA no próximo ano, diz executivo",
                "Panos Panay fala em aparelhos portáteis a partir de 2027 e não descarta novos óculos.",
                &hardware,
                &tecnoblog,
                "https://tecnoblog.net/",
                "14 dez.",
            ),
            news(
                8,
                "Meta peita ChatGPT e libera agente 24x7 de graça no Brasil",
                "O Muse executa tarefas sozinho no celular, no navegador e no WhatsApp, com uma versão gratuita.",
                &agents,
                &tecnoblog,
                "https://tecnoblog.net/",
                "3 dez.",
            ),
            news(
                9,
                "State of Open Source on Hugging Face: Fall 2026",
                "O site passa de 3 milhões de modelos públicos, e os datasets de robótica sobem para a segunda posição.",
                &research,
                &hugging_face,
                "https://huggingface.co/blog",
                "30 nov.",
            ),
            video(
                2,
                "COMO EU USO IA MELHOR QUE 99% DOS DEVS",
                &agents,
                &lucas,
                "sIHSBcusXvQ",
                "há 3 dias",
            ),
            video(
                10,
                "QUEM É LUCAS MARUJO?",
                &agents,
                &lucas,
                "LjI58ZX8dnY",
                "há 9 dias",
            ),
            video(
                11,
                "Como usar o Octo by Marujo Dev",
                &agents,
                &lucas,
                "MC0bcr4_gVs",
                "há 1 mês",
            ),
            video(
                12,
                "É ASSIM QUE MALANDRO ESTUDA E SE DIVERTE",
                &tools,
                &guilherme,
                "x3S7O2bnE6A",
                "há 5 dias",
            ),
            video(
                13,
                "COMO EU ESTUDO TEORIA E PRÁTICA COM I.A HOJE EM DIA",
                &tools,
                &guilherme,
                "_vxSNdqr27w",
                "há 7 dias",
            ),
            video(
                14,
                "PARE DE FALAR “TIPO ASSIM” IMEDIATAMENTE",
                &tools,
                &guilherme,
                "lBAYdAU4jqg",
                "há 13 dias",
            ),
        ];

        let sources = vec![
            lucas,
            guilherme,
            tecnoblog,
            hacker_news,
            windows_latest,
            hugging_face,
        ];

        let topics = vec![agents, models, hardware, tools, research, business];

        Self {
            articles,
            sources,
            topics,
        }
    }
}

impl Default for SampleFeed {
    fn default() -> Self {
        Self::new()
    }
}

impl FeedRepository for SampleFeed {
    fn articles(&self, _account: i64) -> Result<Vec<Article>, RepositoryError> {
        Ok(self.articles.clone())
    }

    fn search(&self, account: i64, search: &Search) -> Result<Vec<Article>, RepositoryError> {
        let terms = SearchTerms::new(&search.text);
        let mut articles = self.articles(account)?;
        articles.retain(|item| {
            let topic = item.topic.as_ref().map(|topic| topic.id);
            terms.matches(&format!("{} {}", item.title, item.summary))
                && (search.topic.is_none() || search.topic == topic)
                && search.source.is_none_or(|id| id == item.source.id)
        });
        Ok(articles)
    }

    fn saved(&self, account: i64) -> Result<Vec<Article>, RepositoryError> {
        let mut articles = self.articles(account)?;
        articles.retain(|item| SAVED.contains(&item.id));
        Ok(articles)
    }

    fn is_saved(&self, _account: i64, id: u64) -> Result<bool, RepositoryError> {
        Ok(SAVED.contains(&id))
    }

    fn sources(&self, _account: i64) -> Result<Vec<Source>, RepositoryError> {
        Ok(self.sources.clone())
    }

    fn ready_sources(&self, _account: i64) -> Result<Vec<ReadySource>, RepositoryError> {
        Ok(vec![ReadySource {
            id: 20,
            name: "arXiv cs.AI".into(),
        }])
    }

    fn topics(&self, _account: i64) -> Result<Vec<Topic>, RepositoryError> {
        Ok(self.topics.clone())
    }
}

fn topic(id: u64, name: &str, keywords: &[&str]) -> Topic {
    Topic {
        id,
        name: name.into(),
        keywords: keywords.iter().map(|word| word.to_string()).collect(),
        weight: Topic::INITIAL_WEIGHT,
        enabled: true,
    }
}

fn source(id: u64, name: &str, link: &str, topic_ids: &[u64]) -> Source {
    Source {
        id,
        name: name.into(),
        kind: SourceKind::Feed,
        link: link.into(),
        notify: Notify::Important,
        topic_ids: topic_ids.to_vec(),
        shorts: false,
        paused: false,
    }
}

fn channel(id: u64, name: &str, link: &str, topic_ids: &[u64]) -> Source {
    Source {
        kind: SourceKind::Youtube,
        ..source(id, name, link, topic_ids)
    }
}

fn video(
    id: u64,
    title: &str,
    topic: &Topic,
    channel: &Source,
    video_id: &str,
    published: &str,
) -> Article {
    let summary = format!("Vídeo do canal {}.", channel.name);
    let url = format!("https://www.youtube.com/watch?v={video_id}");
    Article {
        image: Some(format!("https://i.ytimg.com/vi/{video_id}/hqdefault.jpg")),
        ..news(id, title, &summary, topic, channel, &url, published)
    }
}

fn news(
    id: u64,
    title: &str,
    summary: &str,
    topic: &Topic,
    source: &Source,
    url: &str,
    published: &str,
) -> Article {
    Article {
        id,
        title: title.into(),
        summary: summary.into(),
        detail: None,
        topic: Some(topic.clone()),
        source: source.clone(),
        url: url.into(),
        author: None,
        image: None,
        published: published.into(),
        published_full: None,
        blocks: Vec::new(),
        partial: false,
        figures: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn article_ids_are_unique() {
        let articles = SampleFeed::new().articles(1).unwrap();
        let ids: HashSet<_> = articles.iter().map(|item| item.id).collect();
        assert_eq!(articles.len(), 14);
        assert_eq!(ids.len(), articles.len());
    }

    #[test]
    fn every_article_has_a_listed_topic() {
        let feed = SampleFeed::new();
        let topics = feed.topics(1).unwrap();
        for article in feed.articles(1).unwrap() {
            let topic = article.topic.unwrap();
            assert!(topics.contains(&topic), "{}", article.title);
        }
    }

    #[test]
    fn every_article_comes_from_a_listed_source() {
        let feed = SampleFeed::new();
        let sources = feed.sources(1).unwrap();
        let ids: HashSet<_> = sources.iter().map(|item| item.id).collect();
        assert_eq!(ids.len(), sources.len());
        for article in feed.articles(1).unwrap() {
            assert!(sources.contains(&article.source), "{}", article.title);
        }
    }
}
