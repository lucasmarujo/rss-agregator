//! Ponto de entrada do programa. A lógica fica na biblioteca, em `lib.rs`.

use std::error::Error;
use std::fs;
use std::process::ExitCode;

use rss_agregator::config::Config;
use rss_agregator::feed::Fetcher;
use rss_agregator::{scheduler, storage};

fn main() -> ExitCode {
    tracing_subscriber::fmt().init();

    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Não foi possível iniciar a coleta: {error}");
            if let Some(cause) = error.source() {
                eprintln!("Motivo: {cause}");
            }
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let config = Config::from_env()?;
    fs::create_dir_all(&config.data_dir)?;
    let mut connection = storage::open(&config.database())?;
    storage::add_catalog(&mut connection)?;
    let fetcher = Fetcher::new()?;

    println!("Banco em {}", config.database().display());
    println!("Buscando notícias. Para parar, aperte Ctrl+C.");
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(scheduler::run(&fetcher, &mut connection));
    Ok(())
}
