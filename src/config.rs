//! Configurações do programa.
//!
//! Por enquanto, só a pasta dos dados, que pode ser trocada pela variável `RSS_DATA_DIR`.

use std::env;
use std::error::Error;
use std::ffi::OsString;
use std::fmt;
use std::path::PathBuf;

const DATA_DIR_VAR: &str = "RSS_DATA_DIR";
const APP_DIR: &str = "rss-agregator";
const DATABASE_FILE: &str = "feed.db";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    /// Pasta onde fica o banco.
    pub data_dir: PathBuf,
}

impl Config {
    /// Lê a configuração do ambiente. Sem `RSS_DATA_DIR`, usa a pasta de dados da pessoa.
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_values(|name| env::var_os(name))
    }

    fn from_values(read: impl Fn(&str) -> Option<OsString>) -> Result<Self, ConfigError> {
        // Variável vazia vale como não definida.
        let folder = |name| {
            read(name)
                .filter(|value| !value.is_empty())
                .map(PathBuf::from)
        };

        let data_dir = folder(DATA_DIR_VAR)
            .or_else(|| {
                let base = if cfg!(windows) {
                    folder("LOCALAPPDATA")
                } else {
                    folder("XDG_DATA_HOME")
                        .or_else(|| folder("HOME").map(|home| home.join(".local/share")))
                };
                Some(base?.join(APP_DIR))
            })
            .ok_or(ConfigError::NoDataDir)?;
        Ok(Self { data_dir })
    }

    pub fn database(&self) -> PathBuf {
        self.data_dir.join(DATABASE_FILE)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum ConfigError {
    /// O sistema não diz onde guardar os dados.
    NoDataDir,
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoDataDir => write!(
                f,
                "não achei a pasta de dados; escolha uma na variável {DATA_DIR_VAR}"
            ),
        }
    }
}

impl Error for ConfigError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn database(values: &[(&str, &str)]) -> Result<PathBuf, ConfigError> {
        let read = |name: &str| {
            let (_, value) = values.iter().find(|(key, _)| *key == name)?;
            Some(value.into())
        };
        Config::from_values(read).map(|config| config.database())
    }

    #[test]
    fn uses_the_data_folder_of_the_person() {
        let values = [("LOCALAPPDATA", "base"), ("XDG_DATA_HOME", "base")];

        let expected = PathBuf::from("base").join("rss-agregator").join("feed.db");
        assert_eq!(database(&values), Ok(expected));
    }

    #[test]
    fn uses_the_chosen_folder() {
        let values = [("RSS_DATA_DIR", "chosen"), ("LOCALAPPDATA", "base")];

        assert_eq!(
            database(&values),
            Ok(PathBuf::from("chosen").join("feed.db"))
        );
    }

    #[test]
    fn asks_for_a_folder_when_there_is_none() {
        assert_eq!(database(&[]), Err(ConfigError::NoDataDir));
        assert_eq!(
            database(&[("RSS_DATA_DIR", ""), ("LOCALAPPDATA", ""), ("HOME", "")]),
            Err(ConfigError::NoDataDir)
        );
    }
}
