//! Ponto de entrada do programa. A lógica fica na biblioteca, em `lib.rs`.

use std::env;
use std::error::Error;
use std::fs;
use std::io;
use std::process::ExitCode;

use rss_agregator::config::Config;
use rss_agregator::feed::Fetcher;
use rss_agregator::platform::Instance;
use rss_agregator::storage::StorageError;
use rss_agregator::{scheduler, storage, terminal, ui};
use rusqlite::Connection;

const USAGE: &str = "Uso:
  rss-agregator                    abre a pílula e busca as notícias
  rss-agregator adicionar <link>   adiciona um feed, um site ou um canal do YouTube";

fn main() -> ExitCode {
    tracing_subscriber::fmt().init();

    let arguments: Vec<String> = env::args_os()
        .skip(1)
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let result = match arguments[..] {
        [] => run(None),
        ["adicionar", link] => run(Some(link)),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::FAILURE;
        }
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Não deu certo: {error}");
            if let Some(cause) = error.source() {
                eprintln!("Motivo: {cause}");
            }
            ExitCode::FAILURE
        }
    }
}

/// Adiciona a fonte de `link`. Sem link, busca as notícias até a pessoa fechar o programa.
fn run(link: Option<&str>) -> Result<(), Box<dyn Error>> {
    let config = Config::from_env()?;
    fs::create_dir_all(&config.data_dir)?;

    if let Some(link) = link {
        let connection = open_database(&config)?;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        return runtime.block_on(terminal::add_source(
            &Fetcher::new()?,
            &connection,
            link,
            scheduler::unix_now(),
            &mut io::stdin().lock(),
            &mut io::stdout(),
        ));
    }

    let Some(instance) = Instance::claim(&config.data_dir)? else {
        println!("O programa já está aberto. A pílula voltou para a tela.");
        return Ok(());
    };
    let connection = open_database(&config)?;
    println!("Banco em {}", config.database().display());
    println!("Buscando notícias. Para parar, aperte Ctrl+C.");
    ui::run(Fetcher::new()?, connection, instance)
}

/// Abre o banco com as fontes prontas e os temas em dia.
fn open_database(config: &Config) -> Result<Connection, StorageError> {
    let mut connection = storage::open(&config.database())?;
    storage::add_catalog(&mut connection)?;
    storage::retag_stories(&mut connection)?;
    Ok(connection)
}
