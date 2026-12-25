//! A web server on this machine that stands in for a site, for tests.

use std::{
    io::{BufRead, BufReader, Write},
    net::{TcpListener, TcpStream},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
    time::Duration,
};

use crate::{Client, Origins, Site};

/// A request as the server got it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Received {
    /// The path with its query.
    pub path: String,
    /// The headers, with their names in lower case.
    pub headers: Vec<(String, String)>,
}

impl Received {
    /// The value of a header, by its name in lower case.
    pub fn header(&self, name: &str) -> Option<&str> {
        let (_, value) = self.headers.iter().find(|(header, _)| header == name)?;
        Some(value)
    }
}

/// What the server answers.
#[derive(Debug, Clone, Default)]
pub struct Reply {
    /// The HTTP status. 0 closes the connection without an answer.
    pub status: u16,
    /// Headers to send with it.
    pub headers: Vec<(&'static str, String)>,
    /// The content.
    pub body: Vec<u8>,
    /// How long it takes the server to answer.
    pub delay: Duration,
}

impl Reply {
    /// An answer with this status and content.
    pub fn new(status: u16, body: impl Into<Vec<u8>>) -> Self {
        Self {
            status,
            body: body.into(),
            ..Self::default()
        }
    }

    /// The answer with one more header.
    #[must_use]
    pub fn with(mut self, name: &'static str, value: impl Into<String>) -> Self {
        self.headers.push((name, value.into()));
        self
    }
}

/// The server. It stops listening when the test ends.
#[derive(Debug)]
pub struct Server {
    origin: String,
    received: Arc<Mutex<Vec<Received>>>,
    most_at_once: Arc<AtomicUsize>,
}

impl Server {
    /// Starts a server that answers every request with what `reply` returns.
    ///
    /// # Panics
    /// Panics if the machine has no free port.
    #[allow(clippy::unwrap_used, reason = "a test fails here")]
    pub fn start(reply: impl Fn(&Received) -> Reply + Send + Sync + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let server = Self {
            origin: format!("http://{}", listener.local_addr().unwrap()),
            received: Arc::default(),
            most_at_once: Arc::default(),
        };
        let reply = Arc::new(reply);
        let received = Arc::clone(&server.received);
        let most_at_once = Arc::clone(&server.most_at_once);
        let open = Arc::new(AtomicUsize::new(0));
        thread::spawn(move || {
            for stream in listener.incoming().map_while(Result::ok) {
                let reply = Arc::clone(&reply);
                let received = Arc::clone(&received);
                let most_at_once = Arc::clone(&most_at_once);
                let open = Arc::clone(&open);
                thread::spawn(move || {
                    while let Some(request) = read_request(&stream) {
                        let now = open.fetch_add(1, Ordering::SeqCst) + 1;
                        most_at_once.fetch_max(now, Ordering::SeqCst);
                        lock(&received).push(request.clone());
                        let answer = reply(&request);
                        thread::sleep(answer.delay);
                        open.fetch_sub(1, Ordering::SeqCst);
                        let is_cut = answer
                            .headers
                            .iter()
                            .any(|(name, _)| *name == "content-length");
                        if answer.status == 0 || write_reply(&stream, &answer).is_err() || is_cut {
                            return;
                        }
                    }
                });
            }
        });
        server
    }

    /// Where the server is, such as `http://127.0.0.1:1234`.
    pub fn origin(&self) -> &str {
        &self.origin
    }

    /// A client whose requests to `site` come here, and whose other requests fail.
    pub fn client(&self, site: Site) -> Client {
        let mut origins = Origins::nowhere();
        origins.sites[site.index()].clone_from(&self.origin);
        Client::to(origins, false)
    }

    /// A client that looks here for the files of this project, and whose other requests fail.
    pub fn client_for_files(&self) -> Client {
        self.client_with_files_at(self)
    }

    /// The same, where this server may send the client on to another one.
    pub fn client_with_files_at(&self, files: &Self) -> Client {
        let mut origins = Origins::nowhere();
        origins.github.clone_from(&self.origin);
        origins.github_files.clone_from(&files.origin);
        Client::to(origins, false)
    }

    /// The requests so far.
    pub fn received(&self) -> Vec<Received> {
        lock(&self.received).clone()
    }

    /// The most requests that were waiting for an answer at the same time.
    pub fn most_at_once(&self) -> usize {
        self.most_at_once.load(Ordering::SeqCst)
    }
}

impl Origins {
    fn nowhere() -> Self {
        let nowhere = "http://127.0.0.1:1".to_owned();
        Self {
            sites: Site::ALL.map(|_| nowhere.clone()),
            github: nowhere.clone(),
            github_files: nowhere,
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn read_request(stream: &TcpStream) -> Option<Received> {
    let mut lines = BufReader::new(stream).lines().map_while(Result::ok);
    let path = lines.next()?.split(' ').nth(1)?.to_owned();
    let headers = lines
        .take_while(|line| !line.is_empty())
        .filter_map(|line| {
            let (name, value) = line.split_once(':')?;
            Some((name.to_ascii_lowercase(), value.trim().to_owned()))
        })
        .collect();
    Some(Received { path, headers })
}

fn write_reply(mut stream: &TcpStream, reply: &Reply) -> std::io::Result<()> {
    let mut answer = Vec::new();
    write!(answer, "HTTP/1.1 {} Reply\r\n", reply.status)?;
    for (name, value) in &reply.headers {
        write!(answer, "{name}: {value}\r\n")?;
    }
    // A test can promise more than it sends.
    let is_told = reply
        .headers
        .iter()
        .any(|(name, _)| *name == "content-length");
    if reply.status != 304 && !is_told {
        write!(answer, "content-length: {}\r\n", reply.body.len())?;
    }
    answer.extend_from_slice(b"\r\n");
    answer.extend_from_slice(&reply.body);
    stream.write_all(&answer)
}
