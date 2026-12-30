//! Códigos sorteados e os cookies que os guardam.

use std::fmt::Write;

use axum::http::{HeaderMap, header};
use sha2::{Digest, Sha256};

/// Sessão de quem já entrou.
pub const SESSION_COOKIE: &str = "session";
/// Liga a volta do Google ao navegador que começou o login.
pub const LOGIN_COOKIE: &str = "login";

const TOKEN_BYTES: usize = 32;

/// Um código que ninguém consegue adivinhar. Não tem `Debug` para nunca parar num log.
#[derive(Clone, PartialEq, Eq)]
pub struct Token(String);

impl Token {
    pub fn random() -> Result<Self, getrandom::Error> {
        let mut bytes = [0; TOKEN_BYTES];
        getrandom::fill(&mut bytes)?;
        let mut text = String::with_capacity(TOKEN_BYTES * 2);
        for byte in bytes {
            // Escrever numa String nunca falha.
            let _ = write!(text, "{byte:02x}");
        }
        Ok(Self(text))
    }

    /// Aceita só o formato que [`Token::random`] cria.
    pub fn parse(text: &str) -> Option<Self> {
        let valid = text.len() == TOKEN_BYTES * 2 && text.bytes().all(|b| b.is_ascii_hexdigit());
        valid.then(|| Self(text.into()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// O que fica no banco no lugar do código.
    pub fn hash(&self) -> [u8; 32] {
        Sha256::digest(self.0.as_bytes()).into()
    }
}

/// Monta um cookie que o JavaScript da página não lê e que outros sites não enviam em formulários.
pub fn cookie(name: &str, token: &Token, max_age: i64, secure: bool) -> String {
    write_cookie(name, token.as_str(), max_age, secure)
}

/// Apaga o cookie do navegador.
pub fn expired_cookie(name: &str, secure: bool) -> String {
    write_cookie(name, "", 0, secure)
}

fn write_cookie(name: &str, value: &str, max_age: i64, secure: bool) -> String {
    let secure = if secure { "; Secure" } else { "" };
    format!("{name}={value}; Path=/; Max-Age={max_age}; HttpOnly; SameSite=Lax{secure}")
}

pub fn read_cookie(headers: &HeaderMap, name: &str) -> Option<Token> {
    cookie_value(headers, name).and_then(Token::parse)
}

pub fn cookie_value<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(key, _)| *key == name)
        .map(|(_, value)| value)
}

#[cfg(test)]
mod tests {
    use axum::http::HeaderValue;

    use super::*;

    #[test]
    fn tokens_are_long_and_never_repeat() {
        let (first, second) = (Token::random().unwrap(), Token::random().unwrap());

        assert_eq!(first.as_str().len(), 64);
        assert!(first != second);
        assert_ne!(first.hash(), second.hash());
    }

    #[test]
    fn finds_the_cookie_among_the_others() {
        let token = Token::random().unwrap();
        let mut headers = HeaderMap::new();
        let value = format!("mode=dark; mysession=x; session={}", token.as_str());
        headers.insert(header::COOKIE, HeaderValue::from_str(&value).unwrap());

        assert!(read_cookie(&headers, SESSION_COOKIE) == Some(token));
        assert!(read_cookie(&headers, LOGIN_COOKIE).is_none());
    }

    #[test]
    fn refuses_a_cookie_out_of_format() {
        for value in ["session=", "session=abc", "session"] {
            let mut headers = HeaderMap::new();
            headers.insert(header::COOKIE, HeaderValue::from_static(value));
            assert!(read_cookie(&headers, SESSION_COOKIE).is_none(), "{value}");
        }
    }

    #[test]
    fn cookie_is_closed_to_scripts_and_http() {
        let token = Token::random().unwrap();
        let text = cookie(SESSION_COOKIE, &token, 60, true);
        for part in ["HttpOnly", "SameSite=Lax", "Secure", "Max-Age=60", "Path=/"] {
            assert!(text.contains(part), "faltou {part}");
        }
        assert!(!cookie(SESSION_COOKIE, &token, 60, false).contains("Secure"));
    }
}
