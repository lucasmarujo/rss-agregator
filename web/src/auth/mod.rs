//! Quem pode ver o site: contas, sessões e login com o Google.

mod google;
mod session;

use std::sync::{Mutex, PoisonError};

use rss_agregator::storage::{self, Account, GoogleProfile, StorageError};
use rusqlite::Connection;

pub use google::{Endpoints, Google, GoogleError};
pub use session::{
    LOGIN_COOKIE, SESSION_COOKIE, Token, cookie, cookie_value, expired_cookie, read_cookie,
};

/// Por quanto tempo a pessoa continua conectada: 30 dias, em segundos.
pub const SESSION_AGE: i64 = 30 * 24 * 60 * 60;
/// Tempo para terminar o login na página do Google: 10 minutos, em segundos.
pub const LOGIN_AGE: i64 = 10 * 60;

/// Como o site trata quem chega.
pub enum Login {
    /// Aberto, sem conta. Só para uso neste computador.
    Off,
    /// Fechado: o login com o Google ainda não foi configurado.
    Unavailable,
    Google(Box<Google>),
}

pub struct Access {
    pub login: Login,
    /// Os cookies só andam por HTTPS. Fica falso apenas no endereço local.
    pub secure: bool,
    connection: Mutex<Connection>,
}

impl Access {
    pub fn new(login: Login, secure: bool, connection: Connection) -> Self {
        Self {
            login,
            secure,
            connection: Mutex::new(connection),
        }
    }

    /// Guarda a conta e abre uma sessão nela.
    pub fn sign_in(
        &self,
        profile: &GoogleProfile,
        token: &Token,
        now: i64,
    ) -> Result<(), StorageError> {
        self.with(|connection| {
            storage::sign_in(connection, profile, &token.hash(), now, now + SESSION_AGE)
        })
    }

    pub fn account(&self, token: &Token, now: i64) -> Result<Option<Account>, StorageError> {
        self.with(|connection| storage::account_of_session(connection, &token.hash(), now))
    }

    /// A conta de quem usa o site sem login, neste computador.
    pub fn local_account(&self, now: i64) -> Result<i64, StorageError> {
        self.with(|connection| storage::local_account(connection, now))
    }

    pub fn sign_out(&self, token: &Token) -> Result<(), StorageError> {
        self.with(|connection| storage::close_session(connection, &token.hash()))
    }

    fn with<T>(&self, action: impl FnOnce(&mut Connection) -> T) -> T {
        // Cada gravação é uma transação, então um pânico anterior não deixa nada pela metade.
        action(
            &mut self
                .connection
                .lock()
                .unwrap_or_else(PoisonError::into_inner),
        )
    }
}
