//! O idioma da interface. As notícias, as fontes e os temas ficam como foram escritos.

use axum::extract::Request;
use axum::http::HeaderMap;
use axum::middleware::Next;
use axum::response::Response;

use crate::auth::cookie_value;

/// O cookie da escolha. Quem o grava é o botão do alto da página.
const COOKIE: &str = "lang";

tokio::task_local! {
    static CURRENT: Lang;
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Lang {
    #[default]
    Portuguese,
    English,
}

impl Lang {
    /// O idioma do pedido que está sendo atendido. Fora de um pedido, é o português.
    pub fn current() -> Self {
        CURRENT.try_with(|lang| *lang).unwrap_or_default()
    }

    /// Faz `action` neste idioma. Serve para outra thread, que não conhece o pedido.
    pub fn run<T>(self, action: impl FnOnce() -> T) -> T {
        CURRENT.sync_scope(self, action)
    }

    fn chosen(headers: &HeaderMap) -> Self {
        match cookie_value(headers, COOKIE) {
            Some("en") => Self::English,
            _ => Self::Portuguese,
        }
    }
}

/// O texto no idioma do pedido.
pub fn t<'a>(portuguese: &'a str, english: &'a str) -> &'a str {
    match Lang::current() {
        Lang::Portuguese => portuguese,
        Lang::English => english,
    }
}

/// Atende o pedido no idioma que a pessoa escolheu.
pub async fn choose(request: Request, next: Next) -> Response {
    let lang = Lang::chosen(request.headers());
    CURRENT.scope(lang, next.run(request)).await
}

#[cfg(test)]
mod tests {
    use axum::http::{HeaderValue, header};

    use super::*;

    #[test]
    fn portuguese_is_the_default() {
        assert_eq!(t("Salvos", "Saved"), "Salvos");
        assert_eq!(Lang::English.run(|| t("Salvos", "Saved")), "Saved");
    }

    #[test]
    fn reads_the_choice_from_the_cookie() {
        for (cookie, lang) in [
            ("mode=dark; lang=en", Lang::English),
            ("lang=pt", Lang::Portuguese),
            ("lang=xx", Lang::Portuguese),
            ("slang=en", Lang::Portuguese),
        ] {
            let mut headers = HeaderMap::new();
            headers.insert(header::COOKIE, HeaderValue::from_static(cookie));
            assert_eq!(Lang::chosen(&headers), lang, "{cookie}");
        }
        assert_eq!(Lang::chosen(&HeaderMap::new()), Lang::Portuguese);
    }
}
