//! Servidor HTTP falso, neste computador, para os testes.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::Arc;
use std::thread;

use reqwest::Url;

/// Servidor que responde a cada pedido com o que `answer` devolver.
/// `answer` recebe o caminho e o pedido inteiro, em letras minúsculas.
pub(crate) fn serve(answer: impl Fn(&str, &str) -> Vec<u8> + Send + Sync + 'static) -> Url {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let answer = Arc::new(answer);
    thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let answer = Arc::clone(&answer);
            thread::spawn(move || {
                let request: String = BufReader::new(&stream)
                    .lines()
                    .map_while(Result::ok)
                    .take_while(|line| !line.is_empty())
                    .map(|line| line.to_lowercase() + "\n")
                    .collect();
                let path = request.split(' ').nth(1).unwrap_or_default();
                // O cliente pode desistir no meio, como no teste do arquivo grande.
                let _ = stream.write_all(&answer(path, &request));
            });
        }
    });
    Url::parse(&format!("http://{address}/feed")).unwrap()
}

pub(crate) fn reply(status: &str, headers: &str, body: &[u8]) -> Vec<u8> {
    let length = body.len();
    let mut bytes = format!(
        "HTTP/1.1 {status}\r\nConnection: close\r\nContent-Length: {length}\r\n{headers}\r\n"
    )
    .into_bytes();
    bytes.extend_from_slice(body);
    bytes
}

pub(crate) fn block_on<T>(future: impl Future<Output = T>) -> T {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(future)
}
