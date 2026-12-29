//! Ponto de entrada do site. A lógica fica na biblioteca, em `lib.rs`.

use std::error::Error;
use std::fs;
use std::process::ExitCode;
use std::sync::Arc;

use rss_agregator::config::Config as CoreConfig;
use rss_agregator::feed::Fetcher;
use rss_agregator::storage;
use rss_agregator_web::auth::{Access, Endpoints, Google, Login};
use rss_agregator_web::config::{Config, LoginConfig};
use rss_agregator_web::data::{AccountChoices, StoredFeed};
use rss_agregator_web::{collector, routes};
use rusqlite::Connection;
use tokio::net::TcpListener;

#[tokio::main]
async fn main() -> ExitCode {
    tracing_subscriber::fmt().init();
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Não foi possível abrir o site: {error}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<(), Box<dyn Error>> {
    let config = Config::from_env()?;
    let core = CoreConfig::from_env()?;
    fs::create_dir_all(&core.data_dir)?;
    let database = core.database();
    // A primeira conexão aplica as migrações, então vem antes das outras.
    let collecting = storage::open_for_collecting(&database)?;
    let feed = Arc::new(StoredFeed::new(storage::open(&database)?));
    let choices = AccountChoices::new(storage::open(&database)?, Fetcher::new()?);
    let address = config.address();
    let access = Arc::new(access(config.login, storage::open(&database)?)?);

    let listener = TcpListener::bind(address).await?;
    println!("Site aberto em http://{}", listener.local_addr()?);
    let app = routes::router(feed, Arc::new(choices), access, &config.static_dir);
    let stopped = collector::start(collecting)?;
    tokio::select! {
        result = axum::serve(listener, app) => Ok(result?),
        // Um site parado no tempo engana quem lê. Melhor cair e ser reiniciado.
        _ = stopped => Err("a coleta parou".into()),
    }
}

fn access(config: LoginConfig, connection: Connection) -> Result<Access, Box<dyn Error>> {
    let (login, secure) = match config {
        LoginConfig::Off => (Login::Off, false),
        LoginConfig::Missing => {
            eprintln!("Faltam os dados do Google: ninguém consegue entrar.");
            (Login::Unavailable, true)
        }
        LoginConfig::Google {
            client_id,
            client_secret,
            public_url,
        } => {
            let secure = public_url.starts_with("https://");
            let google = Google::new(client_id, client_secret, &public_url, Endpoints::google()?)?;
            (Login::Google(Box::new(google)), secure)
        }
    };
    Ok(Access::new(login, secure, connection))
}
