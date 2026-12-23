//! Liga o servidor numa porta livre e faz pedidos HTTP de verdade.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

use rss_agregator_web::config::SITE_NAME;
use rss_agregator_web::routes;
use tokio::net::TcpListener;

async fn get(path: &'static str) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = tokio::spawn(async move { axum::serve(listener, routes::router()).await });
    let response = tokio::task::spawn_blocking(move || request(address, path))
        .await
        .unwrap();
    server.abort();
    response
}

fn request(address: SocketAddr, path: &str) -> String {
    let mut stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    write!(
        stream,
        "GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n"
    )
    .unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    response
}

#[tokio::test]
async fn home_answers_with_the_site_name() {
    let response = get("/").await;
    assert!(response.starts_with("HTTP/1.1 200 OK"), "{response}");
    assert!(response.ends_with(SITE_NAME), "{response}");
}

#[tokio::test]
async fn unknown_page_answers_404() {
    let response = get("/nao-existe").await;
    assert!(response.starts_with("HTTP/1.1 404 Not Found"), "{response}");
}
