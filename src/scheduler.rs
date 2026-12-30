//! Agendador: decide quando cada fonte deve ser buscada de novo.

use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{BuildHasher, DefaultHasher, Hash, Hasher, RandomState};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use reqwest::Url;
use rusqlite::Connection;
use tokio::task::JoinSet;

use crate::feed::{FeedError, Fetched, Fetcher, Validators, discover, youtube};
use crate::pipeline::{Article, is_about_ai, page_digest, page_summary};
use crate::storage::{self, DueSource, IncompleteArticle, PageVisit, StorageError};

const MINUTE: i64 = 60;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;

/// Espera entre duas buscas da mesma fonte, se ela não pedir uma maior.
const INTERVAL: i64 = 15 * MINUTE;
/// Variação sorteada somada à espera, para as fontes não serem buscadas todas juntas.
const MAX_JITTER: i64 = 3 * MINUTE;
/// Maior espera depois de falhas seguidas.
const MAX_BACKOFF: i64 = 6 * HOUR;
/// Maior espera que aceitamos quando é o site que pede.
const MAX_RETRY_AFTER: i64 = DAY;
/// Quantas fontes são buscadas ao mesmo tempo.
const MAX_FETCHES: usize = 4;
/// Quantas páginas de notícia são abertas por volta.
const PAGES_PER_ROUND: u32 = 40;
/// De quanto em quanto tempo o agendador procura fontes vencidas.
const TICK: Duration = Duration::from_secs(60);

/// Resumo de uma rodada de buscas.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Report {
    pub sources: usize,
    pub failures: usize,
    pub new_articles: usize,
}

/// Apaga as notícias antigas e busca as fontes vencidas, para sempre. Para encerrar, descarte o `Future`.
///
/// Chama `after_round` com a hora no fim de cada volta, mesmo sem busca, para refazer as notas
/// e atualizar as telas.
/// O banco fica livre durante as esperas, para outras tarefas da mesma thread.
pub async fn run(
    fetcher: &Fetcher,
    connection: &RefCell<Connection>,
    mut after_round: impl FnMut(&mut Connection, i64),
) {
    loop {
        let now = unix_now();
        // Pode rodar a cada volta: com o índice por data, quase não custa nada.
        let deleted = storage::delete_old_stories(&mut connection.borrow_mut(), now);
        match deleted {
            Ok(0) => {}
            Ok(stories) => tracing::info!(stories, "notícias antigas apagadas"),
            Err(error) => tracing::error!(?error, "falha ao apagar notícias antigas"),
        }
        match run_due(fetcher, connection, now).await {
            Ok(report) if report.sources > 0 => tracing::info!(?report, "fontes buscadas"),
            Ok(_) => {}
            Err(error) => tracing::error!(?error, "falha no banco durante a coleta"),
        }
        after_round(&mut connection.borrow_mut(), now);
        tokio::time::sleep(TICK).await;
    }
}

/// Busca uma vez cada fonte vencida e grava o que chegou.
///
/// Erro de uma fonte fica registrado nela e não atrapalha as outras. Só um problema no
/// banco interrompe a rodada.
pub async fn run_due(
    fetcher: &Fetcher,
    connection: &RefCell<Connection>,
    now: i64,
) -> Result<Report, StorageError> {
    let mut waiting = storage::due_sources(&connection.borrow(), now)?.into_iter();
    let mut running = JoinSet::new();
    let mut sources = HashMap::new();
    let mut report = Report::default();

    loop {
        while running.len() < MAX_FETCHES
            && let Some(source) = waiting.next()
        {
            let task = running.spawn(collect(fetcher.clone(), source.clone(), now));
            sources.insert(task.id(), source);
        }
        let Some(finished) = running.join_next_with_id().await else {
            return Ok(report);
        };

        let (task, result) = match finished {
            Ok((task, result)) => (task, result.map_err(Failure::from)),
            // Um defeito nosso ao ler o feed conta como falha só desta fonte.
            Err(error) => (error.id(), Err(Failure::internal())),
        };
        let Some(source) = sources.remove(&task) else {
            continue;
        };

        report.sources += 1;
        match result {
            Ok(collected) => {
                report.new_articles +=
                    save(&mut connection.borrow_mut(), &source, &collected, now)?;
            }
            Err(failure) => {
                report.failures += 1;
                // Só o número da fonte: os logs não guardam o que a pessoa acompanha.
                tracing::warn!(source = source.id, error = failure.message, "fonte falhou");
                let wait = failure_delay(source.failure_count, failure.retry_after, random());
                storage::mark_failed(
                    &connection.borrow(),
                    source.id,
                    &failure.message,
                    now,
                    now + wait,
                )?;
            }
        }
    }
}

/// Lê a página de cada notícia uma vez, para sempre: monta o resumo organizado e procura a foto
/// e a descrição que o feed não mandou.
///
/// Só o site mostra isso, então o desktop não chama isto. Pode rodar junto com [`run`].
pub async fn run_pages(fetcher: &Fetcher, connection: &RefCell<Connection>) {
    loop {
        match complete_articles(fetcher, connection).await {
            Ok(found) if found == Found::default() => {}
            Ok(found) => tracing::info!(?found, "notícias completadas"),
            Err(error) => tracing::error!(?error, "falha no banco ao completar notícias"),
        }
        tokio::time::sleep(TICK).await;
    }
}

/// O que as páginas das notícias tinham.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Found {
    pub images: usize,
    pub summaries: usize,
    pub digests: usize,
}

/// Abre as páginas dos artigos mais novos ainda não lidos e conta o que achou nelas.
pub async fn complete_articles(
    fetcher: &Fetcher,
    connection: &RefCell<Connection>,
) -> Result<Found, StorageError> {
    let articles = storage::incomplete_articles(&connection.borrow(), PAGES_PER_ROUND)?;
    let mut waiting = articles.into_iter();
    let mut running = JoinSet::new();
    let mut found = Found::default();
    loop {
        while running.len() < MAX_FETCHES
            && let Some(article) = waiting.next()
        {
            let fetcher = fetcher.clone();
            running.spawn(async move { (article.id, visit_page(&fetcher, &article).await) });
        }
        match running.join_next().await {
            None => return Ok(found),
            Some(Ok((article_id, visit))) => {
                if let PageVisit::Opened {
                    image,
                    summary,
                    digest,
                } = &visit
                {
                    found.images += usize::from(image.is_some());
                    found.summaries += usize::from(summary.is_some());
                    found.digests += usize::from(digest.is_some());
                }
                storage::save_page(&connection.borrow(), article_id, &visit)?;
            }
            Some(Err(error)) => tracing::error!(%error, "defeito ao abrir uma página"),
        }
    }
}

async fn visit_page(fetcher: &Fetcher, article: &IncompleteArticle) -> PageVisit {
    let nothing = PageVisit::Opened {
        image: None,
        summary: None,
        digest: None,
    };
    let Ok(url) = Url::parse(&article.link) else {
        return nothing;
    };
    match fetcher.fetch(&url, &Validators::default()).await {
        Ok(Fetched::Content { bytes, url, .. }) => {
            let html = String::from_utf8_lossy(&bytes);
            let summary = page_summary(
                discover::page_summary(&html).as_deref(),
                &html,
                &article.title,
            );
            // O site mostra a descrição do feed e, sem ela, a da página.
            let shown = article.summary.as_deref().or(summary.as_deref());
            PageVisit::Opened {
                image: discover::page_image(&html, &url).map(String::from),
                digest: page_digest(&html, &article.title, shown),
                summary,
            }
        }
        Ok(Fetched::NotModified) | Err(FeedError::BlockedAddress | FeedError::TooLarge) => nothing,
        Err(_) => PageVisit::Failed,
    }
}

/// O que uma busca trouxe.
enum Collected {
    Unchanged,
    Changed {
        articles: Vec<Article>,
        /// O que ficou de fora por não falar de IA.
        filtered: Vec<Article>,
        validators: Validators,
        content_hash: String,
    },
}

struct Failure {
    message: String,
    retry_after: Option<Duration>,
}

impl Failure {
    fn internal() -> Self {
        Self {
            message: "erro interno ao ler a fonte".into(),
            retry_after: None,
        }
    }
}

impl From<FeedError> for Failure {
    fn from(error: FeedError) -> Self {
        Self {
            message: error.to_string(),
            retry_after: match error {
                FeedError::Status { retry_after, .. } => retry_after,
                _ => None,
            },
        }
    }
}

/// Busca, lê e limpa uma fonte. Não toca no banco.
async fn collect(fetcher: Fetcher, source: DueSource, now: i64) -> Result<Collected, FeedError> {
    let url = Url::parse(&source.url).map_err(|_| FeedError::BlockedAddress)?;
    let (bytes, url, validators) = match fetcher.fetch(&url, &source.validators).await? {
        Fetched::NotModified => return Ok(Collected::Unchanged),
        Fetched::Content {
            bytes,
            url,
            validators,
        } => (bytes, url, validators),
    };

    let content_hash = hash(&bytes);
    if source.content_hash.as_ref() == Some(&content_hash) {
        return Ok(Collected::Unchanged);
    }

    let (articles, filtered) = source
        .adapter
        .parse(&bytes, &url)?
        .into_iter()
        .filter_map(|item| Article::from_item(item, now))
        .filter(|article| match &source.link_host {
            Some(host) => points_to(&article.canonical_url, host),
            None => true,
        })
        .filter(|article| !(source.hide_shorts && youtube::is_short(&article.canonical_url)))
        .partition(|article| {
            let summary = article.summary.as_deref().unwrap_or_default();
            !source.only_ai || is_about_ai(&[&article.title, summary])
        });
    Ok(Collected::Changed {
        articles,
        filtered,
        validators,
        content_hash,
    })
}

/// Diz se o link é do site `host` ou de um subdomínio dele.
fn points_to(link: &str, host: &str) -> bool {
    Url::parse(link).is_ok_and(|url| {
        url.host_str()
            .and_then(|found| found.strip_suffix(host))
            .is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
    })
}

/// Grava o resultado de uma fonte, tudo ou nada, e devolve quantos artigos são novos.
fn save(
    connection: &mut Connection,
    source: &DueSource,
    collected: &Collected,
    now: i64,
) -> Result<usize, StorageError> {
    let next_fetch_at = now + success_delay(source.fetch_interval, random());
    match collected {
        Collected::Unchanged => {
            storage::mark_unchanged(connection, source.id, next_fetch_at)?;
            Ok(0)
        }
        Collected::Changed {
            articles,
            filtered,
            validators,
            content_hash,
        } => {
            let transaction = connection.transaction()?;
            let exists = storage::mark_fetched(
                &transaction,
                source.id,
                validators,
                content_hash,
                now,
                next_fetch_at,
            )?;
            if !exists {
                return Ok(0);
            }
            let saved = storage::save_articles(&transaction, source.id, articles, now)?;
            storage::save_filtered(&transaction, source.id, filtered, now)?;
            transaction.commit()?;
            Ok(saved)
        }
    }
}

/// Uma fonte pode pedir uma espera maior que a normal, nunca menor.
fn success_delay(fetch_interval: Option<i64>, random: u64) -> i64 {
    fetch_interval.unwrap_or(INTERVAL).max(INTERVAL) + jitter(random)
}

/// Dobra a espera a cada falha seguida. Se o site pedir mais tempo, respeita.
fn failure_delay(previous_failures: u32, retry_after: Option<Duration>, random: u64) -> i64 {
    let doubled = INTERVAL.saturating_mul(1 << previous_failures.min(10));
    let backoff = (doubled + jitter(random)).min(MAX_BACKOFF);
    let requested = retry_after.map_or(0, |wait| i64::try_from(wait.as_secs()).unwrap_or(i64::MAX));
    backoff.max(requested.min(MAX_RETRY_AFTER))
}

fn jitter(random: u64) -> i64 {
    (random % (MAX_JITTER as u64 + 1)) as i64
}

/// Um número qualquer, só para espalhar as buscas. Não serve para segurança.
fn random() -> u64 {
    RandomState::new().hash_one(())
}

/// Resumo do conteúdo, para parar cedo quando o site não avisa que nada mudou.
///
/// A conta pode mudar entre versões do Rust. Nesse caso o feed só é lido uma vez a mais.
fn hash(bytes: &[u8]) -> String {
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

/// Hora atual, em segundos desde 1970 (UTC).
pub fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_secs() as i64)
}

#[cfg(test)]
mod tests;
