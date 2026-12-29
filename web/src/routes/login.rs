//! Entrar com o Google, sair e a porta que só deixa passar quem entrou.

use std::fmt::Display;
use std::sync::Arc;

use askama::Template;
use axum::extract::{Query, Request, State};
use axum::http::{HeaderMap, HeaderName, HeaderValue, StatusCode, header};
use axum::middleware::Next;
use axum::response::{Html, IntoResponse, Redirect, Response};
use rss_agregator::scheduler::unix_now;
use rss_agregator::storage::{Account, StorageError};
use serde::Deserialize;

use crate::auth::{
    Access, LOGIN_AGE, LOGIN_COOKIE, Login, SESSION_AGE, SESSION_COOKIE, Token, cookie,
    expired_cookie, read_cookie,
};
use crate::data::RepositoryError;
use crate::error::AppError;

use super::Reader;

const LOGIN_PATH: &str = "/login";

#[derive(Template)]
#[template(path = "login.html")]
struct LoginPage {
    available: bool,
    failed: bool,
}

/// Deixa passar quem tem uma sessão. Os outros vão para a página de entrar.
///
/// Quem passa leva o número da conta, em [`Reader`]. Sem login, é a conta deste computador.
pub async fn require_account(
    State(access): State<Arc<Access>>,
    mut request: Request,
    next: Next,
) -> Response {
    if matches!(access.login, Login::Off) {
        return match with_accounts(access, |access| access.local_account(unix_now())).await {
            Ok(id) => {
                request.extensions_mut().insert(Reader(id));
                next.run(request).await
            }
            Err(error) => error.into_response(),
        };
    }
    match current_account(&access, request.headers()).await {
        Ok(Some(account)) => {
            request.extensions_mut().insert(Reader(account.id));
            request.extensions_mut().insert(account);
            let mut response = next.run(request).await;
            // Depois de sair, o botão "voltar" pede a página de novo.
            response.headers_mut().insert(
                header::CACHE_CONTROL,
                HeaderValue::from_static("private, no-cache"),
            );
            response
        }
        Ok(None) => Redirect::to(LOGIN_PATH).into_response(),
        Err(error) => error.into_response(),
    }
}

pub async fn show(
    State(access): State<Arc<Access>>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    if matches!(access.login, Login::Off) || current_account(&access, &headers).await?.is_some() {
        return Ok(Redirect::to("/").into_response());
    }
    page(&access, false)
}

/// Manda a pessoa para o Google.
pub async fn start(State(access): State<Arc<Access>>) -> Result<Response, AppError> {
    let Login::Google(google) = &access.login else {
        return Ok(Redirect::to(LOGIN_PATH).into_response());
    };
    let state = Token::random().map_err(internal)?;
    let login = cookie(LOGIN_COOKIE, &state, LOGIN_AGE, access.secure);
    let to_google = Redirect::to(google.login_url(&state).as_str());
    Ok(([(header::SET_COOKIE, login)], to_google).into_response())
}

/// O que o Google manda na volta. Sem `code`, a pessoa desistiu ou algo falhou lá.
#[derive(Deserialize)]
pub struct Answer {
    code: Option<String>,
    state: Option<String>,
}

pub async fn finish(
    State(access): State<Arc<Access>>,
    headers: HeaderMap,
    Query(answer): Query<Answer>,
) -> Result<Response, AppError> {
    let Login::Google(google) = &access.login else {
        return Ok(Redirect::to(LOGIN_PATH).into_response());
    };
    let expected = read_cookie(&headers, LOGIN_COOKIE);
    let received = answer.state.as_deref().and_then(Token::parse);
    // Sem esta conferência, outro site poderia entrar com uma conta no navegador da pessoa.
    let same_browser = expected.is_some() && expected == received;
    let Some(code) = answer.code.filter(|_| same_browser) else {
        return refuse(&access);
    };
    let profile = match google.profile(&code).await {
        Ok(profile) => profile,
        Err(error) => {
            eprintln!("Falha no login com o Google: {error}");
            return refuse(&access);
        }
    };

    let token = Token::random().map_err(internal)?;
    let session = cookie(SESSION_COOKIE, &token, SESSION_AGE, access.secure);
    let finished = expired_cookie(LOGIN_COOKIE, access.secure);
    with_accounts(access, move |access| {
        access.sign_in(&profile, &token, unix_now())
    })
    .await?;
    Ok((cookies([session, finished]), Redirect::to("/")).into_response())
}

pub async fn sign_out(
    State(access): State<Arc<Access>>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    let closed = expired_cookie(SESSION_COOKIE, access.secure);
    if let Some(token) = read_cookie(&headers, SESSION_COOKIE) {
        with_accounts(access, move |access| access.sign_out(&token)).await?;
    }
    Ok(([(header::SET_COOKIE, closed)], Redirect::to(LOGIN_PATH)).into_response())
}

async fn current_account(
    access: &Arc<Access>,
    headers: &HeaderMap,
) -> Result<Option<Account>, AppError> {
    let Some(token) = read_cookie(headers, SESSION_COOKIE) else {
        return Ok(None);
    };
    with_accounts(Arc::clone(access), move |access| {
        access.account(&token, unix_now())
    })
    .await
}

/// Usa o banco fora da thread que atende os pedidos.
async fn with_accounts<T: Send + 'static>(
    access: Arc<Access>,
    action: impl FnOnce(&Access) -> Result<T, StorageError> + Send + 'static,
) -> Result<T, AppError> {
    let result = tokio::task::spawn_blocking(move || action(&access))
        .await
        .map_err(internal)?;
    Ok(result.map_err(RepositoryError::from)?)
}

fn internal(error: impl Display) -> AppError {
    RepositoryError(error.to_string()).into()
}

fn page(access: &Access, failed: bool) -> Result<Response, AppError> {
    let page = LoginPage {
        available: matches!(access.login, Login::Google(_)),
        failed,
    };
    Ok(Html(page.render()?).into_response())
}

/// Mostra a página de entrar com o aviso de que não deu certo.
fn refuse(access: &Access) -> Result<Response, AppError> {
    let finished = expired_cookie(LOGIN_COOKIE, access.secure);
    let page = page(access, true)?;
    Ok((
        StatusCode::BAD_REQUEST,
        [(header::SET_COOKIE, finished)],
        page,
    )
        .into_response())
}

fn cookies(values: [String; 2]) -> axum::response::AppendHeaders<[(HeaderName, String); 2]> {
    axum::response::AppendHeaders(values.map(|value| (header::SET_COOKIE, value)))
}
