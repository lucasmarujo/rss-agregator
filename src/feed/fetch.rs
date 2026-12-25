//! Busca uma fonte na internet, com limites de tempo, tamanho e endereço.

use std::error::Error;
use std::time::{Duration, SystemTime};

use reqwest::header::{
    ETAG, HeaderMap, HeaderName, IF_MODIFIED_SINCE, IF_NONE_MATCH, LAST_MODIFIED, RETRY_AFTER,
};
use reqwest::{Client, StatusCode, Url, redirect};

use super::FeedError;
use super::address::{self, AddressRule, GuardedResolver};

const TIMEOUT: Duration = Duration::from_secs(15);
const MAX_BYTES: usize = 5 * 1024 * 1024;
const MAX_REDIRECTS: usize = 5;
const USER_AGENT: &str = concat!(env!("CARGO_PKG_NAME"), "/", env!("CARGO_PKG_VERSION"));

/// O que o site informou na última busca, para ele responder só se algo mudou.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Validators {
    pub etag: Option<String>,
    pub last_modified: Option<String>,
}

/// Resposta de uma busca que deu certo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fetched {
    /// Nada mudou desde a última busca.
    NotModified,
    Content {
        bytes: Vec<u8>,
        /// Endereço final, depois dos redirecionamentos.
        url: Url,
        validators: Validators,
    },
}

/// Cliente de rede da coleta. Crie um só: as cópias dividem as mesmas conexões.
#[derive(Clone)]
pub struct Fetcher {
    client: Client,
    allowed: AddressRule,
    max_bytes: usize,
}

impl Fetcher {
    pub fn new() -> Result<Self, FeedError> {
        Self::with_limits(address::is_public, TIMEOUT, MAX_BYTES)
    }

    /// Os testes usam outra regra de endereço, porque o servidor falso é local.
    fn with_limits(
        allowed: AddressRule,
        timeout: Duration,
        max_bytes: usize,
    ) -> Result<Self, FeedError> {
        let client = Client::builder()
            .user_agent(USER_AGENT)
            .timeout(timeout)
            .redirect(redirect_policy(allowed))
            .dns_resolver(GuardedResolver { allowed })
            // Um proxy resolveria os nomes no nosso lugar, sem a conferência.
            .no_proxy()
            .referer(false)
            .build()?;

        Ok(Self {
            client,
            allowed,
            max_bytes,
        })
    }

    /// Busca o conteúdo de `url`. Envie os `validators` da última busca, se houver.
    pub async fn fetch(&self, url: &Url, validators: &Validators) -> Result<Fetched, FeedError> {
        address::check_url(url, self.allowed)?;

        let mut request = self.client.get(url.clone());
        if let Some(etag) = &validators.etag {
            request = request.header(IF_NONE_MATCH, etag);
        }
        if let Some(date) = &validators.last_modified {
            request = request.header(IF_MODIFIED_SINCE, date);
        }
        let mut response = request.send().await?;

        let status = response.status();
        if status == StatusCode::NOT_MODIFIED {
            return Ok(Fetched::NotModified);
        }
        if !status.is_success() {
            return Err(FeedError::Status {
                status: status.as_u16(),
                retry_after: retry_after(response.headers(), SystemTime::now()),
            });
        }

        let url = response.url().clone();
        let validators = Validators {
            etag: header(response.headers(), ETAG),
            last_modified: header(response.headers(), LAST_MODIFIED),
        };
        // Conta os bytes já descompactados: um arquivo pequeno pode virar um enorme.
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await? {
            if bytes.len() + chunk.len() > self.max_bytes {
                return Err(FeedError::TooLarge);
            }
            bytes.extend_from_slice(&chunk);
        }

        Ok(Fetched::Content {
            bytes,
            url,
            validators,
        })
    }
}

/// Confere de novo o endereço a cada redirecionamento.
fn redirect_policy(allowed: AddressRule) -> redirect::Policy {
    redirect::Policy::custom(move |attempt| {
        if attempt.previous().len() > MAX_REDIRECTS {
            return attempt.error(FeedError::TooManyRedirects);
        }
        match address::check_url(attempt.url(), allowed) {
            Ok(()) => attempt.follow(),
            Err(error) => attempt.error(error),
        }
    })
}

fn header(headers: &HeaderMap, name: HeaderName) -> Option<String> {
    Some(headers.get(name)?.to_str().ok()?.to_owned())
}

/// Lê o `Retry-After`, que pode vir em segundos ou como data.
fn retry_after(headers: &HeaderMap, now: SystemTime) -> Option<Duration> {
    let value = header(headers, RETRY_AFTER)?;
    if let Ok(seconds) = value.trim().parse() {
        return Some(Duration::from_secs(seconds));
    }
    let date = httpdate::parse_http_date(&value).ok()?;
    Some(date.duration_since(now).unwrap_or_default())
}

impl From<reqwest::Error> for FeedError {
    fn from(error: reqwest::Error) -> Self {
        if error.is_timeout() {
            return Self::Timeout;
        }

        // Nossos bloqueios voltam embrulhados no erro da biblioteca de rede.
        let mut source = error.source();
        while let Some(inner) = source {
            match inner.downcast_ref::<FeedError>() {
                Some(Self::BlockedAddress) => return Self::BlockedAddress,
                Some(Self::TooManyRedirects) => return Self::TooManyRedirects,
                _ => source = inner.source(),
            }
        }

        // Sem o endereço, para os logs não guardarem o que a pessoa acompanha.
        Self::Network(error.without_url())
    }
}

#[cfg(test)]
const TEST_MAX_BYTES: usize = 64 * 1024;

#[cfg(test)]
fn only_loopback(address: std::net::IpAddr) -> bool {
    address.is_loopback()
}

#[cfg(test)]
impl Fetcher {
    /// Só alcança o servidor falso, neste computador.
    pub(crate) fn for_tests() -> Self {
        Self::with_limits(only_loopback, Duration::from_secs(5), TEST_MAX_BYTES).unwrap()
    }
}

#[cfg(test)]
mod tests;
