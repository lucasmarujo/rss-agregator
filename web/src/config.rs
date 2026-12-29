//! Endereço, porta, pasta de arquivos e login do site.
//!
//! São lidos das variáveis `WEB_HOST`, `WEB_PORT` e `WEB_STATIC_DIR`.
//!
//! O login usa `WEB_PUBLIC_URL`, `GOOGLE_CLIENT_ID` e `GOOGLE_CLIENT_SECRET`.

use std::env::{self, VarError};
use std::error::Error;
use std::fmt;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::PathBuf;

use reqwest::Url;

/// Nome mostrado no site. É provisório e fica só aqui.
pub const SITE_NAME: &str = "Wave Tech";

const DEFAULT_HOST: IpAddr = IpAddr::V4(Ipv4Addr::LOCALHOST);
const DEFAULT_PORT: u16 = 3000;
const DEFAULT_STATIC_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/static");

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub host: IpAddr,
    pub port: u16,
    /// CSS, fontes e imagens. O padrão é a pasta do código-fonte.
    pub static_dir: PathBuf,
    pub login: LoginConfig,
}

/// Quem pode entrar no site.
#[derive(Clone, PartialEq, Eq)]
pub enum LoginConfig {
    /// Sem login, só quando o endereço é deste computador.
    Off,
    /// O site está na rede sem os dados do Google, então fica fechado.
    Missing,
    Google {
        client_id: String,
        client_secret: String,
        /// Endereço que as pessoas digitam, sem a barra do fim.
        public_url: String,
    },
}

/// O segredo do Google nunca aparece num log.
impl fmt::Debug for LoginConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Off => f.write_str("Off"),
            Self::Missing => f.write_str("Missing"),
            Self::Google { public_url, .. } => f.debug_tuple("Google").field(public_url).finish(),
        }
    }
}

impl LoginConfig {
    fn from_values(
        host: IpAddr,
        client_id: Option<String>,
        client_secret: Option<String>,
        public_url: Option<String>,
    ) -> Result<Self, ConfigError> {
        // Variável vazia vale como não definida.
        let filled = |value: Option<String>| value.filter(|value| !value.trim().is_empty());
        match (filled(client_id), filled(client_secret)) {
            (None, None) if host.is_loopback() => Ok(Self::Off),
            (None, None) => Ok(Self::Missing),
            (Some(client_id), Some(client_secret)) => Ok(Self::Google {
                client_id: client_id.trim().into(),
                client_secret: client_secret.trim().into(),
                public_url: read_public_url(filled(public_url))?,
            }),
            _ => Err(ConfigError::IncompleteLogin),
        }
    }
}

/// Fora deste computador, só vale HTTPS: o cookie da sessão não pode andar aberto na rede.
fn read_public_url(value: Option<String>) -> Result<String, ConfigError> {
    let value = value.ok_or(ConfigError::IncompleteLogin)?;
    let url = value.trim().trim_end_matches('/');
    let valid = Url::parse(url).is_ok_and(|url| {
        let local = matches!(url.host_str(), Some("localhost" | "127.0.0.1"));
        url.path() == "/"
            && url.query().is_none()
            && url.has_host()
            && (url.scheme() == "https" || url.scheme() == "http" && local)
    });
    if valid {
        Ok(url.into())
    } else {
        Err(ConfigError::InvalidPublicUrl(value))
    }
}

impl Config {
    /// Lê a configuração do ambiente. O que não for definido usa o padrão.
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_values(
            read_var("WEB_HOST")?,
            read_var("WEB_PORT")?,
            read_var("WEB_STATIC_DIR")?,
            [
                read_var("GOOGLE_CLIENT_ID")?,
                read_var("GOOGLE_CLIENT_SECRET")?,
                read_var("WEB_PUBLIC_URL")?,
            ],
        )
    }

    fn from_values(
        host: Option<String>,
        port: Option<String>,
        static_dir: Option<String>,
        [client_id, client_secret, public_url]: [Option<String>; 3],
    ) -> Result<Self, ConfigError> {
        let host = match host {
            Some(value) => value.parse().map_err(|_| ConfigError::InvalidHost(value))?,
            None => DEFAULT_HOST,
        };
        let port = match port {
            Some(value) => value.parse().map_err(|_| ConfigError::InvalidPort(value))?,
            None => DEFAULT_PORT,
        };
        let static_dir = static_dir.map_or_else(|| DEFAULT_STATIC_DIR.into(), PathBuf::from);
        Ok(Self {
            host,
            port,
            static_dir,
            login: LoginConfig::from_values(host, client_id, client_secret, public_url)?,
        })
    }

    pub fn address(&self) -> SocketAddr {
        SocketAddr::new(self.host, self.port)
    }
}

fn read_var(name: &'static str) -> Result<Option<String>, ConfigError> {
    match env::var(name) {
        Ok(value) => Ok(Some(value)),
        Err(VarError::NotPresent) => Ok(None),
        Err(VarError::NotUnicode(_)) => Err(ConfigError::NotUnicode(name)),
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum ConfigError {
    InvalidHost(String),
    InvalidPort(String),
    NotUnicode(&'static str),
    /// Falta uma das três variáveis do login.
    IncompleteLogin,
    InvalidPublicUrl(String),
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidHost(value) => {
                write!(f, "WEB_HOST precisa ser um endereço IP, mas é \"{value}\"")
            }
            Self::InvalidPort(value) => write!(
                f,
                "WEB_PORT precisa ser um número de 0 a 65535, mas é \"{value}\""
            ),
            Self::NotUnicode(name) => write!(f, "{name} tem caracteres inválidos"),
            Self::IncompleteLogin => f.write_str(
                "o login precisa de GOOGLE_CLIENT_ID, GOOGLE_CLIENT_SECRET e WEB_PUBLIC_URL",
            ),
            Self::InvalidPublicUrl(value) => write!(
                f,
                "WEB_PUBLIC_URL precisa ser como https://site.com, mas é \"{value}\""
            ),
        }
    }
}

impl Error for ConfigError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(host: Option<&str>, port: Option<&str>) -> Result<Config, ConfigError> {
        Config::from_values(
            host.map(String::from),
            port.map(String::from),
            None,
            [None, None, None],
        )
    }

    fn login(host: &str, values: [Option<&str>; 3]) -> Result<LoginConfig, ConfigError> {
        let values = values.map(|value| value.map(String::from));
        Config::from_values(Some(host.into()), None, None, values).map(|config| config.login)
    }

    #[test]
    fn uses_local_defaults() {
        let config = config(None, None).unwrap();
        assert_eq!(config.address().to_string(), "127.0.0.1:3000");
    }

    #[test]
    fn reads_custom_values() {
        let config = config(Some("0.0.0.0"), Some("8080")).unwrap();
        assert_eq!(config.address().to_string(), "0.0.0.0:8080");
    }

    #[test]
    fn rejects_invalid_host() {
        assert_eq!(
            config(Some("site"), None),
            Err(ConfigError::InvalidHost("site".into()))
        );
    }

    #[test]
    fn only_this_computer_opens_without_login() {
        assert_eq!(login("127.0.0.1", [None; 3]), Ok(LoginConfig::Off));
        assert_eq!(login("0.0.0.0", [None; 3]), Ok(LoginConfig::Missing));
        let empty = [Some(""), Some(" "), Some("https://site.com")];
        assert_eq!(login("0.0.0.0", empty), Ok(LoginConfig::Missing));
    }

    #[test]
    fn login_needs_all_the_values() {
        for values in [
            [Some("id"), None, Some("https://site.com")],
            [None, Some("secret"), Some("https://site.com")],
            [Some("id"), Some("secret"), None],
        ] {
            assert_eq!(
                login("127.0.0.1", values),
                Err(ConfigError::IncompleteLogin)
            );
        }
    }

    #[test]
    fn login_only_leaves_this_computer_with_https() {
        for (url, expected) in [
            ("https://site.com/", Some("https://site.com")),
            ("http://localhost:3000", Some("http://localhost:3000")),
            ("http://site.com", None),
            ("https://site.com/app", None),
            ("site.com", None),
        ] {
            let found = login("0.0.0.0", [Some("id"), Some("secret"), Some(url)]);
            match expected {
                Some(expected) => assert!(
                    matches!(&found, Ok(LoginConfig::Google { public_url, .. }) if public_url == expected),
                    "{found:?}"
                ),
                None => assert_eq!(found, Err(ConfigError::InvalidPublicUrl(url.into()))),
            }
        }
    }

    #[test]
    fn secret_stays_out_of_the_logs() {
        let found = login(
            "0.0.0.0",
            [Some("id"), Some("hidden"), Some("https://a.com")],
        );
        assert!(!format!("{found:?}").contains("hidden"));
    }

    #[test]
    fn rejects_invalid_port() {
        for port in ["abc", "", "65536", "-1"] {
            assert_eq!(
                config(None, Some(port)),
                Err(ConfigError::InvalidPort(port.into()))
            );
        }
    }
}
