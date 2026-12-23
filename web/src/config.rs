//! Endereço, porta e pasta de arquivos do site.
//!
//! São lidos das variáveis `WEB_HOST`, `WEB_PORT` e `WEB_STATIC_DIR`.

use std::env::{self, VarError};
use std::error::Error;
use std::fmt;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::PathBuf;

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
}

impl Config {
    /// Lê a configuração do ambiente. O que não for definido usa o padrão.
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_values(
            read_var("WEB_HOST")?,
            read_var("WEB_PORT")?,
            read_var("WEB_STATIC_DIR")?,
        )
    }

    fn from_values(
        host: Option<String>,
        port: Option<String>,
        static_dir: Option<String>,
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
        }
    }
}

impl Error for ConfigError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(host: Option<&str>, port: Option<&str>) -> Result<Config, ConfigError> {
        Config::from_values(host.map(String::from), port.map(String::from), None)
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
    fn rejects_invalid_port() {
        for port in ["abc", "", "65536", "-1"] {
            assert_eq!(
                config(None, Some(port)),
                Err(ConfigError::InvalidPort(port.into()))
            );
        }
    }
}
