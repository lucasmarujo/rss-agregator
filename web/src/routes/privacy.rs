//! O que o site guarda de cada pessoa. Abre sem login, porque o Google mostra este endereço.

use askama::Template;

use super::{Page, render};

#[derive(Template)]
#[template(path = "privacy.html")]
struct Privacy;

pub async fn show() -> Page {
    render(Privacy)
}
