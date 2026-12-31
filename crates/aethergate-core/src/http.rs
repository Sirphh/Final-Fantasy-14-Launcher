//! Requests for Square Enix's public pages and pictures.

use std::{sync::OnceLock, time::Duration};

use reqwest::{
    blocking::{Client, ClientBuilder},
    redirect::Policy,
};

use crate::bulletin::read_body;

type StandIn = Box<dyn Fn(&str) -> Option<Vec<u8>> + Send + Sync>;
static STAND_IN: OnceLock<StandIn> = OnceLock::new();

/// Answer every later request from the News, Home and World status in place of the network.
/// For tests of an interface.
#[doc(hidden)]
pub fn stand_in(answer: impl Fn(&str) -> Option<Vec<u8>> + Send + Sync + 'static) {
    let _ = STAND_IN.set(Box::new(answer));
}

fn builder() -> ClientBuilder {
    Client::builder()
        .user_agent(concat!("Aethergate/", env!("CARGO_PKG_VERSION")))
        .redirect(Policy::none())
        .connect_timeout(Duration::from_secs(4))
        // For the answer and then for each read. A limit on a request covers all of it.
        .timeout(Duration::from_secs(9))
        // Pages are read in bursts. A connection that waits any longer may have died in the
        // meantime, for example while the computer slept.
        .pool_idle_timeout(Duration::from_secs(10))
}

/// Shared by all requests, which then share connections, certificates and one thread.
pub(crate) fn client() -> Result<&'static Client, String> {
    static CLIENT: OnceLock<Result<Client, String>> = OnceLock::new();
    CLIENT
        .get_or_init(|| {
            builder()
                .https_only(true)
                .build()
                .map_err(|error| error.to_string())
        })
        .as_ref()
        .map_err(Clone::clone)
}

pub(crate) fn get(url: &str, limit: u64) -> Result<Vec<u8>, String> {
    match STAND_IN.get() {
        Some(answer) => answer(url).ok_or_else(|| "No answer".into()),
        None => load(client()?, url, limit, Duration::from_secs(6)),
    }
}

fn load(client: &Client, url: &str, limit: u64, time: Duration) -> Result<Vec<u8>, String> {
    let response = client
        .get(url)
        .timeout(time)
        .send()
        .map_err(|error| error.without_url().to_string())?;
    if !response.status().is_success() {
        return Err(format!(
            "Could not load the public page ({})",
            response.status()
        ));
    }
    read_body(response, limit)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader, Write},
        net::TcpListener,
        sync::mpsc,
        thread,
        time::Instant,
    };

    /// 100,000 times the letter "a".
    fn compressed() -> Vec<u8> {
        let start = b"\x1f\x8b\x08\x00\x00\x00\x00\x00\x02\xff\xed\xc1\x31\x01\x00\x00\x00\xc2\xa0\xac\xeb\x5f\xc2\x1a\x1e\x40\x01";
        let end = b"\xaf\x06\x87\xfa\xe2\x1b\xa0\x86\x01\x00";
        [&start[..], &[0; 96], end].concat()
    }

    /// Answer requests for plain HTTP and report each one as (connection, path, headers).
    fn server(
        answer: impl Fn(&str, &mut dyn Write) + Send + Sync + 'static,
    ) -> (String, mpsc::Receiver<(usize, String, String)>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let (log, requests) = mpsc::channel();
        let answer = std::sync::Arc::new(answer);
        thread::spawn(move || {
            for (number, stream) in listener.incoming().enumerate() {
                let (log, answer) = (log.clone(), answer.clone());
                thread::spawn(move || {
                    let mut stream = stream.unwrap();
                    let mut reader = BufReader::new(stream.try_clone().unwrap());
                    loop {
                        let mut head = String::new();
                        while !head.ends_with("\r\n\r\n") {
                            if reader.read_line(&mut head).unwrap_or(0) == 0 {
                                return;
                            }
                        }
                        let path = head.split(' ').nth(1).unwrap().to_owned();
                        let _ = log.send((number, path.clone(), head.to_ascii_lowercase()));
                        answer(&path, &mut stream);
                    }
                });
            }
        });
        (address, requests)
    }

    fn reply(stream: &mut dyn Write, head: &str, body: &[u8]) {
        let length = body.len();
        let mut answer =
            format!("HTTP/1.1 {head}\r\ncontent-length: {length}\r\n\r\n").into_bytes();
        answer.extend_from_slice(body);
        let _ = stream.write_all(&answer);
    }

    #[test]
    fn pages_are_compressed_and_limited_after_unpacking() {
        let (address, requests) = server(|_, stream| {
            reply(stream, "200 OK\r\ncontent-encoding: gzip", &compressed());
        });
        let client = builder().build().unwrap();
        let get = |limit| load(&client, &address, limit, Duration::from_secs(6));
        assert_eq!(get(100_000).unwrap(), [b'a'; 100_000]);
        assert!(get(99_999).is_err());
        assert!(requests.recv().unwrap().2.contains("accept-encoding: gzip"));
        // The updater counts bytes and must get files exactly as they are stored.
        let client = builder().no_gzip().build().unwrap();
        assert_eq!(
            load(&client, &address, 1000, Duration::from_secs(6)).unwrap(),
            compressed()
        );
    }

    #[test]
    fn requests_share_a_connection_and_never_follow_a_redirect() {
        let (address, requests) = server(|path, stream| match path {
            "/page" => reply(stream, "200 OK", b"page"),
            "/missing" => reply(stream, "404 Not Found", b"missing"),
            _ => reply(stream, "302 Found\r\nlocation: /page", b""),
        });
        let client = builder().build().unwrap();
        let get = |path| {
            let url = format!("{address}{path}");
            load(&client, &url, 1000, Duration::from_secs(6))
        };
        assert_eq!(get("/page").unwrap(), b"page");
        assert!(get("/moved").unwrap_err().contains("302"));
        assert!(get("/missing").unwrap_err().contains("404"));
        assert_eq!(get("/page").unwrap(), b"page");
        let requests: Vec<_> = requests.try_iter().collect();
        let paths: Vec<_> = requests.iter().map(|(_, path, _)| path.as_str()).collect();
        assert_eq!(paths, ["/page", "/moved", "/missing", "/page"]);
        assert!(requests.iter().all(|(connection, ..)| *connection == 0));
    }

    #[test]
    fn an_answer_that_trickles_in_ends_with_the_time_limit() {
        let (address, _requests) = server(|_, stream| {
            let _ = write!(stream, "HTTP/1.1 200 OK\r\ncontent-length: 1000\r\n\r\n");
            while stream.write_all(b"a").is_ok() {
                thread::sleep(Duration::from_millis(20));
            }
        });
        let client = builder().build().unwrap();
        let start = Instant::now();
        assert!(load(&client, &address, 1000, Duration::from_millis(300)).is_err());
        assert!(start.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn only_https_is_allowed() {
        let (address, requests) = server(|_, stream| reply(stream, "200 OK", b"page"));
        assert!(get(&address, 1000).is_err());
        assert!(requests.try_recv().is_err());
    }
}
