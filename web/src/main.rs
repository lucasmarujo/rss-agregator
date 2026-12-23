//! Ponto de entrada do site. A lógica fica na biblioteca, em `lib.rs`.

use std::error::Error;
use std::process::ExitCode;
use std::sync::Arc;

use rss_agregator_web::config::Config;
use rss_agregator_web::data::SampleFeed;
use rss_agregator_web::routes;
use tokio::net::TcpListener;

#[tokio::main]
async fn main() -> ExitCode {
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
    let listener = TcpListener::bind(config.address()).await?;
    println!("Site aberto em http://{}", listener.local_addr()?);
    let app = routes::router(Arc::new(SampleFeed::new()), &config.static_dir);
    axum::serve(listener, app).await?;
    Ok(())
}
