//! Busca contra um servidor HTTP falso, neste computador.

use std::io::{BufRead, BufReader, Write};
use std::net::{IpAddr, TcpListener};
use std::thread;

use super::*;

const LIMIT: usize = 64 * 1024;

/// Servidor que responde a cada pedido com o que `answer` devolver.
/// `answer` recebe o caminho e o pedido inteiro, em letras minúsculas.
fn serve(answer: impl Fn(&str, &str) -> Vec<u8> + Send + Sync + 'static) -> Url {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let request: String = BufReader::new(&stream)
                .lines()
                .map_while(Result::ok)
                .take_while(|line| !line.is_empty())
                .map(|line| line.to_lowercase() + "\n")
                .collect();
            let path = request.split(' ').nth(1).unwrap_or_default();
            // O cliente pode desistir no meio, como no teste do arquivo grande.
            let _ = stream.write_all(&answer(path, &request));
        }
    });
    Url::parse(&format!("http://{address}/feed")).unwrap()
}

fn reply(status: &str, headers: &str, body: &[u8]) -> Vec<u8> {
    let length = body.len();
    let mut bytes = format!(
        "HTTP/1.1 {status}\r\nConnection: close\r\nContent-Length: {length}\r\n{headers}\r\n"
    )
    .into_bytes();
    bytes.extend_from_slice(body);
    bytes
}

fn redirect_to(location: &str) -> Vec<u8> {
    reply("302 Found", &format!("Location: {location}\r\n"), b"")
}

fn only_loopback(address: IpAddr) -> bool {
    address.is_loopback()
}

fn block_on<T>(future: impl Future<Output = T>) -> T {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(future)
}

fn fetch_with(url: &Url, validators: &Validators) -> Result<Fetched, FeedError> {
    let fetcher = Fetcher::with_limits(only_loopback, Duration::from_secs(5), LIMIT)?;
    block_on(fetcher.fetch(url, validators))
}

fn fetch(url: &Url) -> Result<Fetched, FeedError> {
    fetch_with(url, &Validators::default())
}

#[test]
fn returns_the_content_and_what_to_send_next_time() {
    let url = serve(|_, request| {
        assert!(request.contains("user-agent: rss-agregator/"));
        assert!(!request.contains("if-none-match"));
        reply(
            "200 OK",
            "ETag: \"v1\"\r\nLast-Modified: Mon, 21 Dec 2026 18:12:39 GMT\r\n",
            b"<rss/>",
        )
    });

    assert_eq!(
        fetch(&url).unwrap(),
        Fetched::Content {
            bytes: b"<rss/>".to_vec(),
            url,
            validators: Validators {
                etag: Some("\"v1\"".into()),
                last_modified: Some("Mon, 21 Dec 2026 18:12:39 GMT".into()),
            },
        }
    );
}

#[test]
fn asks_only_for_changes_when_it_has_validators() {
    let url = serve(|_, request| {
        let asked = request.contains("if-none-match: \"v1\"")
            && request.contains("if-modified-since: mon, 21 dec 2026 18:12:39 gmt");
        let status = if asked { "304 Not Modified" } else { "200 OK" };
        reply(status, "", b"")
    });
    let validators = Validators {
        etag: Some("\"v1\"".into()),
        last_modified: Some("Mon, 21 Dec 2026 18:12:39 GMT".into()),
    };

    assert_eq!(fetch_with(&url, &validators).unwrap(), Fetched::NotModified);
}

#[test]
fn reports_the_status_and_how_long_to_wait() {
    let url = serve(|_, _| reply("429 Too Many Requests", "Retry-After: 120\r\n", b""));

    assert!(matches!(
        fetch(&url),
        Err(FeedError::Status { status: 429, retry_after: Some(wait) })
            if wait == Duration::from_secs(120)
    ));

    let url = serve(|_, _| reply("500 Internal Server Error", "", b""));

    assert!(matches!(
        fetch(&url),
        Err(FeedError::Status {
            status: 500,
            retry_after: None
        })
    ));
}

#[test]
fn reads_retry_after_as_a_date() {
    let now = httpdate::parse_http_date("Mon, 21 Dec 2026 18:00:00 GMT").unwrap();
    let wait = |value: &'static str| {
        let mut headers = HeaderMap::new();
        headers.insert(RETRY_AFTER, value.parse().unwrap());
        retry_after(&headers, now)
    };

    assert_eq!(
        wait("Mon, 21 Dec 2026 18:01:00 GMT"),
        Some(Duration::from_secs(60))
    );
    assert_eq!(wait("Mon, 21 Dec 2026 17:00:00 GMT"), Some(Duration::ZERO));
    assert_eq!(wait("later"), None);
}

#[test]
fn stops_at_the_size_limit() {
    let url = serve(|_, _| reply("200 OK", "", &vec![b'a'; LIMIT]));
    assert!(fetch(&url).is_ok());

    let url = serve(|_, _| reply("200 OK", "", &vec![b'a'; LIMIT + 1]));
    assert!(matches!(fetch(&url), Err(FeedError::TooLarge)));
}

#[test]
fn stops_when_the_site_takes_too_long() {
    let url = serve(|_, _| {
        thread::sleep(Duration::from_secs(2));
        reply("200 OK", "", b"<rss/>")
    });
    let fetcher = Fetcher::with_limits(only_loopback, Duration::from_millis(200), LIMIT).unwrap();

    let result = block_on(fetcher.fetch(&url, &Validators::default()));

    assert!(matches!(result, Err(FeedError::Timeout)));
}

#[test]
fn follows_redirects_and_returns_the_final_url() {
    let url = serve(|path, _| match path {
        "/feed" => redirect_to("/new"),
        _ => reply("200 OK", "", b"<rss/>"),
    });

    let Fetched::Content { url: last, .. } = fetch(&url).unwrap() else {
        panic!("the server sent content");
    };

    assert_eq!(last.path(), "/new");
}

#[test]
fn gives_up_on_endless_redirects() {
    let url = serve(|_, _| redirect_to("/feed"));

    assert!(matches!(fetch(&url), Err(FeedError::TooManyRedirects)));
}

#[test]
fn blocks_redirects_to_forbidden_addresses() {
    for location in ["http://10.0.0.1/", "http://[fe80::1]/", "ftp://127.0.0.1/"] {
        let url = serve(move |_, _| redirect_to(location));

        assert!(
            matches!(fetch(&url), Err(FeedError::BlockedAddress)),
            "{location}"
        );
    }
}

#[test]
fn real_rule_blocks_this_computer_by_number_and_by_name() {
    let mut url = serve(|_, _| reply("200 OK", "", b"secret"));
    let fetcher = Fetcher::new().unwrap();

    for host in ["127.0.0.1", "localhost"] {
        url.set_host(Some(host)).unwrap();
        let result = block_on(fetcher.fetch(&url, &Validators::default()));

        assert!(matches!(result, Err(FeedError::BlockedAddress)), "{host}");
    }
}

#[test]
fn network_errors_do_not_show_the_address() {
    let closed = TcpListener::bind("127.0.0.1:0").unwrap().local_addr();
    let url = Url::parse(&format!("http://{}/private-feed", closed.unwrap())).unwrap();

    let error = fetch(&url).unwrap_err();

    assert!(matches!(error, FeedError::Network(_)));
    assert!(!format!("{error:?} {error}").contains("private-feed"));
}
