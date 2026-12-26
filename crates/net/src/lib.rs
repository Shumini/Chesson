//! The only way out to the network (NFR-SEC-02). Every request goes over HTTPS to a host in [`CONTACTS`], and names the
//! app. Nothing leaves the computer while the player has the app offline.
//!
//! Besides the sites there are the files that this project publishes, which [`Client::download`] brings.
//!
//! The sites ask for one request at a time (NFR-LEG-05), so requests to the same site wait for each other here, whoever
//! makes them.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

#[cfg(any(test, feature = "testing"))]
pub mod testing;

use std::{
    fmt,
    io::{self, Read},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
        mpsc::{RecvTimeoutError, SyncSender, sync_channel},
    },
    thread,
    time::{Duration, Instant},
};

use chesson_identity::{NAME, REPOSITORY};
use time::{OffsetDateTime, format_description::well_known::Rfc2822};
use tracing::{info, warn};
use ureq::{
    Agent,
    http::{HeaderMap, Response, StatusCode, header},
    tls::{RootCerts, TlsConfig},
};

/// How the app names itself, with an address where its makers can be found.
fn user_agent() -> String {
    format!("{NAME}/{} (+{REPOSITORY})", env!("CARGO_PKG_VERSION"))
}

/// More than the biggest month of games that a person can play.
const MAX_BODY: u64 = 128 * 1024 * 1024;
/// How often a waiting request looks whether it should stop.
const TICK: Duration = Duration::from_millis(100);
const MAX_REDIRECTS: usize = 3;

const GITHUB: &str = "github.com";
/// GitHub sends whoever asks for such a file on to this server.
const GITHUB_FILES: &str = "release-assets.githubusercontent.com";

/// A file that this project publishes on GitHub.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProjectFile<'a> {
    /// The tag of the release that holds it.
    pub release: &'a str,
    /// Its name there.
    pub name: &'a str,
}

impl ProjectFile<'_> {
    /// Its path on GitHub.
    fn path(self) -> String {
        let project = REPOSITORY.trim_start_matches("https://github.com");
        let Self { release, name } = self;
        format!("{project}/releases/download/{release}/{name}")
    }
}

/// A host that the app can contact.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Contact {
    /// The name of its server.
    pub host: &'static str,
    /// What people call the site.
    pub name: &'static str,
    /// Why the app contacts it, for the Network page (FR-DAT-08).
    pub purpose: Purpose,
}

/// What a host is there for. The page says it in the player's language, and what the host is sent (NFR-PRIV-03).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    /// It has the games of the player's accounts.
    Games,
    /// It says which updates and puzzle packs there are.
    Releases,
    /// It sends these updates and packs.
    Files,
}

/// Every host that the app can contact, in the order they are shown.
pub const CONTACTS: [Contact; 4] = [
    Contact::of(Site::ChessCom),
    Contact::of(Site::Lichess),
    Contact {
        host: GITHUB,
        name: "GitHub",
        purpose: Purpose::Releases,
    },
    Contact {
        host: GITHUB_FILES,
        name: "GitHub",
        purpose: Purpose::Files,
    },
];

impl Contact {
    const fn of(site: Site) -> Self {
        Self {
            host: site.host(),
            name: site.name(),
            purpose: Purpose::Games,
        }
    }
}

/// A chess site that the app fetches games from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Site {
    /// Chess.com's public data.
    ChessCom,
    /// Lichess.
    Lichess,
}

impl Site {
    /// Every site, in the order they are shown.
    pub const ALL: [Self; 2] = [Self::ChessCom, Self::Lichess];

    /// The name of its server.
    pub const fn host(self) -> &'static str {
        match self {
            Self::ChessCom => "api.chess.com",
            Self::Lichess => "lichess.org",
        }
    }

    /// Its name in the library.
    pub const fn id(self) -> &'static str {
        match self {
            Self::ChessCom => "chesscom",
            Self::Lichess => "lichess",
        }
    }

    /// The site with this [id](Self::id).
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|site| site.id() == id)
    }

    /// What people call it.
    pub const fn name(self) -> &'static str {
        match self {
            Self::ChessCom => "Chess.com",
            Self::Lichess => "Lichess",
        }
    }

    const fn index(self) -> usize {
        match self {
            Self::ChessCom => 0,
            Self::Lichess => 1,
        }
    }
}

/// Why there is no answer.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NetError {
    /// The player has the app offline.
    #[error("{NAME} is set to stay offline.")]
    Offline,
    /// The caller stopped the request.
    #[error("The request was stopped.")]
    Stopped,
    /// There is no connection, or it broke off. It may work later.
    #[error("{site} can't be reached: {reason}")]
    Unreachable {
        /// The site's name.
        site: &'static str,
        /// What went wrong.
        reason: String,
    },
    /// The connection isn't safe, or the answer isn't one that this client takes. Trying again soon won't help.
    #[error("The connection to {site} was refused: {reason}")]
    Refused {
        /// The site's name.
        site: &'static str,
        /// What went wrong.
        reason: String,
    },
}

/// A site's answer, whatever its status.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Answer {
    /// The HTTP status.
    pub status: u16,
    /// Names this version of the answer, for [`Request::unless`].
    pub etag: Option<String>,
    /// The site's time when it answered. The computer's own clock may be wrong.
    pub date: Option<OffsetDateTime>,
    /// How long the site asks to wait.
    pub retry_after: Option<Duration>,
    /// What it sent.
    pub body: Vec<u8>,
}

/// What a site gave the player so that it knows them. Never shown, not even by `Debug`.
#[derive(Clone, PartialEq, Eq)]
pub struct Token(String);

impl Token {
    /// Reads what the player pasted. `None` if no site gives such tokens: Lichess's have letters, digits and `_`, and
    /// may have 512 of them.
    pub fn new(text: &str) -> Option<Self> {
        let text = text.trim();
        let allowed = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
        ((1..=512).contains(&text.len()) && text.bytes().all(allowed))
            .then(|| Self(text.to_owned()))
    }

    /// The token itself, for the keychain.
    pub fn secret(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Token")
    }
}

/// Whether requests to a site have a token.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenUse {
    /// The player gave none.
    None,
    /// They do.
    Sent,
    /// The site no longer takes it, so they go without.
    Refused,
}

/// What to ask a site for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    site: Site,
    path: String,
    accept: &'static str,
    unless: Option<String>,
    token: Option<Token>,
}

impl Request {
    /// Asks a site for what is at this path, which may have a query. The caller encodes what it puts in there.
    pub fn new(site: Site, path: &str, accept: &'static str) -> Self {
        Self {
            site,
            // Without the slash, the path could go on with the name of the host.
            path: format!("/{}", path.trim_start_matches('/')),
            accept,
            unless: None,
            token: None,
        }
    }

    /// The site it goes to.
    pub fn site(&self) -> Site {
        self.site
    }

    /// Asks for it only if it is no longer the version with this etag. If it still is, the answer has status 304 and
    /// no body.
    #[must_use]
    pub fn unless(mut self, etag: Option<String>) -> Self {
        self.unless = etag;
        self
    }

    /// Asks with this token, whatever the client has. If the site refuses it, the answer has status 401.
    #[must_use]
    pub fn with_token(mut self, token: Token) -> Self {
        self.token = Some(token);
        self
    }
}

/// Sends requests. Clones share their connections and the offline switch.
#[derive(Debug, Clone)]
pub struct Client(Arc<Inner>);

#[derive(Debug)]
struct Inner {
    agent: Agent,
    offline: AtomicBool,
    origins: Origins,
    /// Held by the request to each site that is under way.
    turns: [Mutex<()>; Site::ALL.len()],
    /// Until when each site asked to be left alone.
    rests: [Mutex<Option<Instant>>; Site::ALL.len()],
    /// The token for each site, and whether the site refused it.
    tokens: [Mutex<Option<(Token, bool)>>; Site::ALL.len()],
}

/// Where the servers are. Tests have their own.
#[derive(Debug)]
struct Origins {
    /// By [`Site::index`].
    sites: [String; Site::ALL.len()],
    github: String,
    github_files: String,
}

/// What comes of a request, piece by piece.
enum Part {
    /// The answer without its content.
    Head(Answer),
    /// The next part of the content.
    Body(Vec<u8>),
}

type Parts = SyncSender<Result<Option<Part>, ureq::Error>>;

impl Default for Client {
    fn default() -> Self {
        Self::new()
    }
}

impl Client {
    /// A client for the real sites.
    pub fn new() -> Self {
        let origins = Origins {
            sites: Site::ALL.map(|site| format!("https://{}", site.host())),
            github: format!("https://{GITHUB}"),
            github_files: format!("https://{GITHUB_FILES}"),
        };
        Self::to(origins, true)
    }

    fn to(origins: Origins, https_only: bool) -> Self {
        #[cfg(not(target_os = "android"))]
        let roots = RootCerts::PlatformVerifier;
        #[cfg(target_os = "android")]
        let roots = RootCerts::WebPki;
        let tls = TlsConfig::builder()
            .root_certs(roots)
            .unversioned_rustls_crypto_provider(Arc::new(
                rustls::crypto::aws_lc_rs::default_provider(),
            ))
            .build();
        let agent = Agent::config_builder()
            .https_only(https_only)
            .tls_config(tls)
            .user_agent(user_agent())
            // A redirect could lead to any host, so `follow` looks at each one.
            .max_redirects(0)
            .http_status_as_error(false)
            .timeout_connect(Some(Duration::from_secs(20)))
            .timeout_recv_response(Some(Duration::from_secs(60)))
            .timeout_per_read(Some(Duration::from_secs(60)))
            .build()
            .new_agent();
        Self(Arc::new(Inner {
            agent,
            offline: AtomicBool::new(false),
            origins,
            turns: Default::default(),
            rests: Default::default(),
            tokens: Default::default(),
        }))
    }

    /// Refuses all requests from now on, and breaks off those under way, or allows them again (FR-DAT-08).
    pub fn set_offline(&self, offline: bool) {
        self.0.offline.store(offline, Ordering::Relaxed);
    }

    /// Whether the player has the app offline.
    pub fn is_offline(&self) -> bool {
        self.0.offline.load(Ordering::Relaxed)
    }

    /// Notes that a site asked to be left alone until then. [`get`](Self::get) doesn't look at it: whoever asks the
    /// site can wait, or say that it is busy.
    pub fn rest(&self, site: Site, until: Instant) {
        *lock(&self.0.rests[site.index()]) = Some(until);
    }

    /// Until when a site asked to be left alone, whoever it told. May have passed.
    pub fn rests_until(&self, site: Site) -> Option<Instant> {
        *lock(&self.0.rests[site.index()])
    }

    /// Sends this token with every request to the site from now on, and to no other site. If the site refuses it, the
    /// requests go without.
    pub fn set_token(&self, site: Site, token: Option<Token>) {
        *lock(&self.0.tokens[site.index()]) = token.map(|token| (token, false));
    }

    /// Whether requests to the site have a token.
    pub fn token_use(&self, site: Site) -> TokenUse {
        match &*lock(&self.0.tokens[site.index()]) {
            None => TokenUse::None,
            Some((_, false)) => TokenUse::Sent,
            Some((_, true)) => TokenUse::Refused,
        }
    }

    /// Sends a request once the site's earlier ones are answered, and waits for the whole answer. `stop` is asked ten
    /// times a second whether to give up.
    ///
    /// # Errors
    /// Fails without an answer. An answer with an error status is still an answer.
    pub fn get(&self, request: Request, stop: &dyn Fn() -> bool) -> Result<Answer, NetError> {
        let mut answer = Answer::default();
        let take = &mut |part| {
            match part {
                Part::Head(head) => answer = head,
                Part::Body(bytes) => answer.body.extend(bytes),
            }
            true
        };
        self.send(
            request.site.name(),
            move |inner, gone, parts| inner.fetch(&request, gone, parts),
            stop,
            take,
        )?;
        Ok(answer)
    }

    /// Downloads one of the files that this project publishes, from this byte on. `take` gets the bytes piece by piece,
    /// each with its place in the file, and says whether to go on. The first piece is at 0 when the server starts from
    /// the beginning, whatever was asked for.
    ///
    /// The answer has no body. If its status isn't 200 or 206, nothing was taken. 416 means that the file ends before
    /// that byte.
    ///
    /// # Errors
    /// Fails if the file didn't come to its end, also when `stop` or `take` ended it. What was taken until then is good.
    pub fn download(
        &self,
        file: ProjectFile<'_>,
        from: u64,
        stop: &dyn Fn() -> bool,
        take: &mut dyn FnMut(u64, &[u8]) -> bool,
    ) -> Result<Answer, NetError> {
        let path = file.path();
        let mut answer = Answer::default();
        let mut place = 0;
        let take = &mut |part| match part {
            Part::Head(head) => {
                if head.status == StatusCode::PARTIAL_CONTENT.as_u16() {
                    place = from;
                }
                answer = head;
                true
            }
            Part::Body(bytes) if matches!(answer.status, 200 | 206) => {
                let goes_on = take(place, &bytes);
                place += bytes.len() as u64;
                goes_on
            }
            // The text of an error page.
            Part::Body(_) => true,
        };
        self.send(
            "GitHub",
            move |inner, gone, parts| inner.fetch_file(&path, from, gone, parts),
            stop,
            take,
        )?;
        Ok(answer)
    }

    /// Does a request on a thread of its own, and hands on what comes of it. Reading can hang for as long as the timeouts
    /// allow, so that thread can be left behind.
    fn send(
        &self,
        site: &'static str,
        fetch: impl FnOnce(&Inner, &AtomicBool, &Parts) -> Result<(), ureq::Error> + Send + 'static,
        stop: &dyn Fn() -> bool,
        take: &mut dyn FnMut(Part) -> bool,
    ) -> Result<(), NetError> {
        let started = Instant::now();
        let mut status = 0;
        let result = self.receive(site, fetch, stop, &mut |part| {
            if let Part::Head(head) = &part {
                status = head.status;
            }
            take(part)
        });
        let seconds = started.elapsed().as_secs_f32();
        // Not what was asked for, because it has the names of players.
        match &result {
            Ok(()) => info!(site, status, seconds, "answered"),
            Err(NetError::Offline | NetError::Stopped) => {}
            Err(e) => warn!(seconds, "{e}"),
        }
        result
    }

    fn receive(
        &self,
        site: &'static str,
        fetch: impl FnOnce(&Inner, &AtomicBool, &Parts) -> Result<(), ureq::Error> + Send + 'static,
        stop: &dyn Fn() -> bool,
        take: &mut dyn FnMut(Part) -> bool,
    ) -> Result<(), NetError> {
        self.may_go_on(stop)?;
        // A few pieces, so that a slow disk slows a download down instead of filling the memory.
        let (sender, parts) = sync_channel(4);
        let abandoned = Arc::new(AtomicBool::new(false));
        let (inner, gone) = (Arc::clone(&self.0), Arc::clone(&abandoned));
        thread::spawn(move || {
            let end = fetch(&inner, &gone, &sender).map(|()| None);
            // Nobody may wait for it any more.
            let _ = sender.send(end);
        });
        let received = loop {
            let part = parts.recv_timeout(TICK);
            if let Ok(Ok(None)) = part {
                break Ok(());
            }
            if let Err(e) = self.may_go_on(stop) {
                break Err(e);
            }
            match part {
                Ok(Ok(Some(part))) => {
                    if !take(part) {
                        break Err(NetError::Stopped);
                    }
                }
                Ok(Ok(None)) | Err(RecvTimeoutError::Timeout) => {}
                Ok(Err(e)) => {
                    let reason = e.to_string();
                    break Err(if is_lasting(&e) {
                        NetError::Refused { site, reason }
                    } else {
                        NetError::Unreachable { site, reason }
                    });
                }
                Err(RecvTimeoutError::Disconnected) => {
                    let reason = "the request failed".to_owned();
                    break Err(NetError::Unreachable { site, reason });
                }
            }
        };
        abandoned.store(received.is_err(), Ordering::Relaxed);
        received
    }

    fn may_go_on(&self, stop: &dyn Fn() -> bool) -> Result<(), NetError> {
        if self.is_offline() {
            Err(NetError::Offline)
        } else if stop() {
            Err(NetError::Stopped)
        } else {
            Ok(())
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Inner {
    /// Sends the request when it is its turn, and reads the answer. Ends early when nobody waits for it any more.
    fn fetch(
        &self,
        request: &Request,
        abandoned: &AtomicBool,
        parts: &Parts,
    ) -> Result<(), ureq::Error> {
        // Held until the answer is read, also when nobody waits for it, because the site is still busy with it.
        let _turn = lock(&self.turns[request.site.index()]);
        self.may_go_on(abandoned)?;
        self.read(self.ask(request)?, MAX_BODY, abandoned, parts)
    }

    /// Fetches one of the project's files from this byte on.
    fn fetch_file(
        &self,
        path: &str,
        from: u64,
        abandoned: &AtomicBool,
        parts: &Parts,
    ) -> Result<(), ureq::Error> {
        self.may_go_on(abandoned)?;
        let Origins {
            github,
            github_files,
            ..
        } = &self.origins;
        let mut address = format!("{github}{path}");
        for _ in 0..=MAX_REDIRECTS {
            // The place in the file counts in the bytes as they are stored.
            let mut call = self
                .agent
                .get(&address)
                .header(header::ACCEPT_ENCODING, "identity");
            if from > 0 {
                call = call.header(header::RANGE, format!("bytes={from}-"));
            }
            let response = call.call()?;
            if !is_redirect(&response) {
                let range = text(response.headers(), header::CONTENT_RANGE).unwrap_or_default();
                if response.status() == StatusCode::PARTIAL_CONTENT
                    && !range.starts_with(&format!("bytes {from}-"))
                {
                    return Err(io::Error::other("it sent another part of the file").into());
                }
                return self.read(response, u64::MAX, abandoned, parts);
            }
            let to = text(response.headers(), header::LOCATION).unwrap_or_default();
            address = [github, github_files]
                .into_iter()
                .find_map(|origin| on_site(origin, to).map(|path| format!("{origin}{path}")))
                .ok_or(ureq::Error::RedirectFailed)?;
        }
        Err(ureq::Error::TooManyRedirects)
    }

    fn may_go_on(&self, abandoned: &AtomicBool) -> io::Result<()> {
        if abandoned.load(Ordering::Relaxed) || self.offline.load(Ordering::Relaxed) {
            return Err(io::ErrorKind::ConnectionAborted.into());
        }
        Ok(())
    }

    /// Reads the answer, up to this many bytes.
    fn read(
        &self,
        response: Response<ureq::Body>,
        limit: u64,
        abandoned: &AtomicBool,
        parts: &Parts,
    ) -> Result<(), ureq::Error> {
        let give = |part| {
            // Only fails when nobody waits for it any more.
            let given = parts.send(Ok(Some(part)));
            given.map_err(|_| io::Error::from(io::ErrorKind::ConnectionAborted))
        };
        let headers = response.headers();
        give(Part::Head(Answer {
            status: response.status().as_u16(),
            etag: text(headers, header::ETAG).map(str::to_owned),
            date: text(headers, header::DATE)
                .and_then(|date| OffsetDateTime::parse(date, &Rfc2822).ok()),
            retry_after: text(headers, header::RETRY_AFTER)
                .and_then(|seconds| seconds.trim().parse().ok())
                .map(Duration::from_secs),
            body: Vec::new(),
        }))?;
        let mut body = response.into_body();
        let mut reader = body.with_config().limit(limit).reader();
        let mut buffer = vec![0; 64 * 1024];
        loop {
            self.may_go_on(abandoned)?;
            match reader.read(&mut buffer) {
                Ok(0) => return Ok(()),
                Ok(n) => give(Part::Body(buffer[..n].to_vec()))?,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e.into()),
            }
        }
    }

    /// Sends the request with its own token or the client's. When the site refuses the client's, once more without it,
    /// because the games are public and only come slower that way.
    fn ask(&self, request: &Request) -> Result<Response<ureq::Body>, ureq::Error> {
        if let Some(token) = &request.token {
            return self.follow(request, Some(token));
        }
        let kept = &self.tokens[request.site.index()];
        let token = match &*lock(kept) {
            Some((token, false)) => Some(token.clone()),
            _ => None,
        };
        let response = self.follow(request, token.as_ref())?;
        if token.is_none() || response.status() != StatusCode::UNAUTHORIZED {
            return Ok(response);
        }
        warn!(site = request.site.name(), "the token was refused");
        // The player may have given another one meanwhile.
        if let Some((now, is_refused)) = &mut *lock(kept)
            && Some(&*now) == token.as_ref()
        {
            *is_refused = true;
        }
        self.follow(request, None)
    }

    /// Sends the request, also to where the site redirects it, as long as that is on the same site.
    fn follow(
        &self,
        request: &Request,
        token: Option<&Token>,
    ) -> Result<Response<ureq::Body>, ureq::Error> {
        let origin = &self.origins.sites[request.site.index()];
        let mut path = request.path.clone();
        for _ in 0..=MAX_REDIRECTS {
            let mut call = self
                .agent
                .get(format!("{origin}{path}"))
                .header(header::ACCEPT, request.accept);
            if let Some(etag) = &request.unless {
                call = call.header(header::IF_NONE_MATCH, etag);
            }
            if let Some(token) = token {
                call = call.header(header::AUTHORIZATION, format!("Bearer {}", token.secret()));
            }
            let response = call.call()?;
            if !is_redirect(&response) {
                return Ok(response);
            }
            let to = text(response.headers(), header::LOCATION).unwrap_or_default();
            on_site(origin, to)
                .ok_or(ureq::Error::RedirectFailed)?
                .clone_into(&mut path);
        }
        Err(ureq::Error::TooManyRedirects)
    }
}

/// Whether the answer names another address. 304 is no redirect.
fn is_redirect(response: &Response<ureq::Body>) -> bool {
    matches!(response.status().as_u16(), 301 | 302 | 303 | 307 | 308)
}

/// The path of an address that a redirect gives, if it is on the server at `origin`.
fn on_site<'a>(origin: &str, to: &'a str) -> Option<&'a str> {
    let path = to.strip_prefix(origin).unwrap_or(to);
    // Two slashes would name another host.
    (path.starts_with('/') && !path.starts_with("//")).then_some(path)
}

/// Whether the same request will fail the same way for some time.
fn is_lasting(error: &ureq::Error) -> bool {
    use ureq::Error as E;
    match error {
        E::RedirectFailed
        | E::TooManyRedirects
        | E::BodyExceedsLimit(_)
        | E::Tls(_)
        | E::Rustls(_)
        | E::RequireHttpsOnly(_) => true,
        // A handshake that fails is told as a failed read.
        E::Io(e) => e
            .get_ref()
            .and_then(|inner| inner.downcast_ref::<rustls::Error>())
            .is_some(),
        _ => false,
    }
}

fn text(headers: &HeaderMap, name: header::HeaderName) -> Option<&str> {
    headers.get(name)?.to_str().ok()
}

#[cfg(test)]
mod tests;
