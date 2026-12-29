//! Login com o Google, pelo fluxo de código do OAuth 2.0.
//!
//! O site só pede o nome e o e-mail, e não guarda nenhum código de acesso do Google.

use std::error::Error;
use std::fmt;
use std::time::Duration;

use reqwest::{Client, Url, redirect};
use rss_agregator::storage::GoogleProfile;
use serde::Deserialize;

use super::Token;

/// Para onde o Google devolve a pessoa. Precisa estar cadastrado no painel do Google.
pub const CALLBACK_PATH: &str = "/auth/google/callback";

const TIMEOUT: Duration = Duration::from_secs(10);
const SCOPES: &str = "openid email profile";

/// Endereços do Google. Os testes trocam pelos de um servidor falso.
#[derive(Debug, Clone)]
pub struct Endpoints {
    pub authorize: Url,
    pub token: Url,
    pub profile: Url,
}

impl Endpoints {
    pub fn google() -> Result<Self, GoogleError> {
        let parse = |url| Url::parse(url).map_err(|_| GoogleError::InvalidAddress);
        Ok(Self {
            authorize: parse("https://accounts.google.com/o/oauth2/v2/auth")?,
            token: parse("https://oauth2.googleapis.com/token")?,
            profile: parse("https://openidconnect.googleapis.com/v1/userinfo")?,
        })
    }
}

/// Não tem `Debug` para o segredo nunca parar num log.
pub struct Google {
    client: Client,
    endpoints: Endpoints,
    client_id: String,
    client_secret: String,
    callback: String,
}

#[derive(Deserialize)]
struct TokenAnswer {
    access_token: String,
}

#[derive(Deserialize)]
struct ProfileAnswer {
    sub: String,
    email: String,
    #[serde(default)]
    email_verified: bool,
    name: Option<String>,
}

impl Google {
    /// `public_url` é o endereço do site, sem a barra do fim.
    pub fn new(
        client_id: String,
        client_secret: String,
        public_url: &str,
        endpoints: Endpoints,
    ) -> Result<Self, GoogleError> {
        let client = Client::builder()
            .timeout(TIMEOUT)
            .redirect(redirect::Policy::none())
            .build()?;
        Ok(Self {
            client,
            endpoints,
            client_id,
            client_secret,
            callback: format!("{public_url}{CALLBACK_PATH}"),
        })
    }

    /// Página do Google onde a pessoa escolhe a conta. `state` volta junto com ela.
    pub fn login_url(&self, state: &Token) -> Url {
        let mut url = self.endpoints.authorize.clone();
        url.query_pairs_mut()
            .append_pair("client_id", &self.client_id)
            .append_pair("redirect_uri", &self.callback)
            .append_pair("response_type", "code")
            .append_pair("scope", SCOPES)
            .append_pair("state", state.as_str())
            .append_pair("prompt", "select_account");
        url
    }

    /// Troca o código que veio na volta pelos dados da pessoa.
    pub async fn profile(&self, code: &str) -> Result<GoogleProfile, GoogleError> {
        let form = [
            ("code", code),
            ("client_id", &self.client_id),
            ("client_secret", &self.client_secret),
            ("redirect_uri", &self.callback),
            ("grant_type", "authorization_code"),
        ];
        let answer: TokenAnswer = self
            .client
            .post(self.endpoints.token.clone())
            .form(&form)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        let profile: ProfileAnswer = self
            .client
            .get(self.endpoints.profile.clone())
            .bearer_auth(answer.access_token)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;

        if !profile.email_verified {
            return Err(GoogleError::UnverifiedEmail);
        }
        Ok(GoogleProfile {
            id: profile.sub,
            name: profile.name.unwrap_or_else(|| profile.email.clone()),
            email: profile.email,
        })
    }
}

#[derive(Debug)]
pub enum GoogleError {
    Network(reqwest::Error),
    UnverifiedEmail,
    InvalidAddress,
}

impl fmt::Display for GoogleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Network(error) => write!(f, "o Google não respondeu como esperado: {error}"),
            Self::UnverifiedEmail => f.write_str("o e-mail da conta não foi confirmado"),
            Self::InvalidAddress => f.write_str("endereço do Google inválido"),
        }
    }
}

impl Error for GoogleError {}

impl From<reqwest::Error> for GoogleError {
    fn from(error: reqwest::Error) -> Self {
        Self::Network(error)
    }
}
