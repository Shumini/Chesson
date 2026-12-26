use std::{io::Write, net::TcpListener, sync::atomic::AtomicUsize, time::Instant};

use rustls::pki_types::PrivatePkcs8KeyDer;

use super::*;
use crate::testing::{Reply, Server};

const A_FILE: ProjectFile<'_> = ProjectFile {
    release: "v1",
    name: "a.zst",
};
const JSON: &str = "application/json";

fn never() -> bool {
    false
}

fn https_only(origin: &str) -> Client {
    let origins = Origins {
        sites: Site::ALL.map(|_| origin.to_owned()),
        github: origin.to_owned(),
        github_files: origin.to_owned(),
    };
    Client::to(origins, true)
}

fn refused(result: Result<Answer, NetError>) -> String {
    match result {
        Err(NetError::Refused { reason, .. }) => reason,
        other => panic!("{other:?}"),
    }
}

fn unreachable(result: Result<Answer, NetError>) -> String {
    match result {
        Err(NetError::Unreachable { reason, .. }) => reason,
        other => panic!("{other:?}"),
    }
}

// Verifies: NFR-LEG-05
#[test]
fn a_request_names_the_app_and_brings_back_the_answer() {
    let server = Server::start(|_| {
        Reply::new(200, "hello")
            .with("etag", "\"v1\"")
            .with("date", "Tue, 22 Dec 2026 13:28:23 GMT")
    });
    let client = server.client(Site::Lichess);
    let answer = client
        .get(Request::new(Site::Lichess, "/a?b=c", JSON), &never)
        .unwrap();
    assert_eq!((answer.status, &*answer.body), (200, &b"hello"[..]));
    assert_eq!(answer.etag.as_deref(), Some("\"v1\""));
    assert_eq!(answer.date.unwrap().unix_timestamp(), 1_797_946_103);

    let received = server.received();
    assert_eq!(received[0].path, "/a?b=c");
    let agent = received[0].header("user-agent").unwrap();
    assert!(agent.starts_with(&format!("{NAME}/")), "{agent}");
    assert!(agent.contains("https://github.com/"), "{agent}");
}

// Verifies: FR-IMP-04
#[test]
fn an_unchanged_answer_is_not_sent_again() {
    let server = Server::start(|request| match request.header("if-none-match") {
        Some("\"v1\"") => Reply::new(304, ""),
        _ => Reply::new(200, "new"),
    });
    let client = server.client(Site::ChessCom);
    let request = Request::new(Site::ChessCom, "/", JSON).unless(Some("\"v1\"".to_owned()));
    let answer = client.get(request, &never).unwrap();
    assert_eq!((answer.status, answer.body.len()), (304, 0));
}

// Verifies: FR-IMP-11
#[test]
fn errors_are_answers_with_how_long_to_wait() {
    let server = Server::start(|_| Reply::new(429, "slow down").with("retry-after", "60"));
    let client = server.client(Site::ChessCom);
    let answer = client
        .get(Request::new(Site::ChessCom, "/", JSON), &never)
        .unwrap();
    assert_eq!(answer.status, 429);
    assert_eq!(answer.retry_after, Some(Duration::from_mins(1)));
}

// Verifies: FR-IMP-01, NFR-LEG-05
#[test]
fn requests_to_one_site_wait_for_each_other() {
    let server = Server::start(|_| Reply {
        delay: Duration::from_millis(20),
        ..Reply::new(200, "")
    });
    let client = server.client(Site::ChessCom);
    thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| {
                client
                    .get(Request::new(Site::ChessCom, "/", JSON), &never)
                    .unwrap()
            });
        }
    });
    assert_eq!((server.received().len(), server.most_at_once()), (8, 1));
}

// Verifies: NFR-SEC-02
#[test]
fn a_path_cannot_name_another_host() {
    for path in ["@example.org/", ".example.org/", "//example.org/"] {
        let request = Request::new(Site::Lichess, path, JSON);
        assert!(request.path.starts_with('/'), "{path}");
        assert!(!request.path.starts_with("//"), "{path}");
    }
}

// Verifies: NFR-SEC-02
#[test]
fn a_redirect_is_followed_on_the_same_site_only() {
    let elsewhere = Server::start(|_| Reply::new(200, "elsewhere"));
    let target = format!("{}/stolen", elsewhere.origin());
    let server = Server::start(move |request| match &*request.path {
        "/old" => Reply::new(301, "").with("location", "/new"),
        "/new" => Reply::new(200, "moved"),
        "/away" => Reply::new(302, "").with("location", target.clone()),
        "/slashes" => Reply::new(302, "").with("location", target.replace("http:", "")),
        _ => Reply::new(302, "").with("location", "/loop"),
    });
    let client = server.client(Site::Lichess);
    let get = |path| client.get(Request::new(Site::Lichess, path, JSON), &never);
    assert_eq!(get("/old").unwrap().body, b"moved");
    refused(get("/away"));
    refused(get("/slashes"));
    refused(get("/loop"));
    assert_eq!(elsewhere.received(), []);
}

// Verifies: NFR-SEC-02
#[test]
fn a_certificate_that_the_system_does_not_know_is_refused() {
    let made = rcgen::generate_simple_self_signed(["localhost".to_owned()]).unwrap();
    let key = PrivatePkcs8KeyDer::from(made.signing_key.serialize_der());
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let config = rustls::ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![made.cert.der().clone()], key.into())
        .unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let requests = Arc::new(AtomicUsize::new(0));
    let seen = Arc::clone(&requests);
    thread::spawn(move || {
        for mut stream in listener.incoming().map_while(Result::ok) {
            let mut session = rustls::ServerConnection::new(Arc::new(config.clone())).unwrap();
            let mut stream = rustls::Stream::new(&mut session, &mut stream);
            let mut request = [0; 1024];
            if stream.read(&mut request).is_ok_and(|n| n > 0) {
                seen.fetch_add(1, Ordering::SeqCst);
                let _ = stream.write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 0\r\n\r\n");
            }
        }
    });

    let origin = format!("https://localhost:{port}");
    let client = https_only(&origin);
    let reason = refused(client.get(Request::new(Site::Lichess, "/", JSON), &never));
    assert!(reason.to_lowercase().contains("certificate"), "{reason}");
    assert_eq!(requests.load(Ordering::SeqCst), 0);
}

// Verifies: NFR-SEC-02
#[test]
fn nothing_is_sent_without_encryption() {
    let server = Server::start(|_| Reply::new(200, ""));
    let client = https_only(server.origin());
    refused(client.get(Request::new(Site::Lichess, "/", JSON), &never));
    let download = client.download(A_FILE, 0, &never, &mut |_, _| true);
    assert!(matches!(download, Err(NetError::Refused { .. })));
    assert_eq!(server.received(), []);
}

// Verifies: NFR-SEC-02, FR-DAT-08
#[test]
fn every_host_is_among_the_contacts() {
    let client = Client::new();
    let Origins {
        sites,
        github,
        github_files,
    } = &client.0.origins;
    let origins = sites.iter().chain([github, github_files]);
    let contacts = CONTACTS.map(|contact| format!("https://{}", contact.host));
    assert!(origins.eq(&contacts));
}

// Verifies: FR-DAT-08
#[test]
fn offline_nothing_is_sent_and_a_request_under_way_ends() {
    let server = Server::start(|_| Reply {
        delay: Duration::from_secs(5),
        ..Reply::new(200, "")
    });
    let client = server.client(Site::Lichess);
    let request = Request::new(Site::Lichess, "/", JSON);
    let started = Instant::now();
    thread::scope(|scope| {
        let under_way = scope.spawn(|| client.get(request.clone(), &never));
        while server.received().is_empty() {
            thread::sleep(Duration::from_millis(5));
        }
        client.set_offline(true);
        assert_eq!(under_way.join().unwrap(), Err(NetError::Offline));
    });
    assert!(started.elapsed() < Duration::from_secs(2));
    assert_eq!(client.get(request, &never), Err(NetError::Offline));
    assert_eq!(server.received().len(), 1);
}

// Verifies: FR-APP-07
#[test]
fn a_request_can_be_stopped_and_its_turn_ends_with_the_answer() {
    let server = Server::start(|request| Reply {
        delay: Duration::from_millis(if request.path == "/slow" { 600 } else { 0 }),
        ..Reply::new(200, "")
    });
    let client = server.client(Site::Lichess);
    let slow = Request::new(Site::Lichess, "/slow", JSON);
    let stop = AtomicBool::new(false);
    let started = Instant::now();
    thread::scope(|scope| {
        let under_way = scope.spawn(|| client.get(slow.clone(), &|| stop.load(Ordering::Relaxed)));
        while server.received().is_empty() {
            thread::sleep(Duration::from_millis(5));
        }
        stop.store(true, Ordering::Relaxed);
        assert_eq!(under_way.join().unwrap(), Err(NetError::Stopped));
    });
    assert!(started.elapsed() < Duration::from_millis(500));
    assert_eq!(client.get(slow, &|| true), Err(NetError::Stopped));
    assert_eq!(server.received().len(), 1);
    client
        .get(Request::new(Site::Lichess, "/next", JSON), &never)
        .unwrap();
    assert_eq!(server.most_at_once(), 1);
}

#[test]
fn a_connection_that_breaks_is_an_error() {
    let server = Server::start(|_| Reply::default());
    let client = server.client(Site::ChessCom);
    unreachable(client.get(Request::new(Site::ChessCom, "/", JSON), &never));
    // Nobody listens at the other site.
    unreachable(client.get(Request::new(Site::Lichess, "/", JSON), &never));
}

// Verifies: FR-IMP-03, NFR-SEC-03
#[test]
fn a_token_goes_to_its_own_site_only_and_is_never_shown() {
    let server = Server::start(|_| Reply::new(200, ""));
    let elsewhere = Server::start(|_| Reply::new(200, ""));
    let token = Token::new(" lip_secret\n").unwrap();
    assert_eq!(format!("{token:?}"), "Token");

    let lichess = server.client(Site::Lichess);
    lichess.set_token(Site::Lichess, Some(token.clone()));
    assert_eq!(lichess.token_use(Site::Lichess), TokenUse::Sent);
    let request = Request::new(Site::Lichess, "/", JSON);
    lichess.get(request.clone(), &never).unwrap();
    let received = server.received();
    let sent = received[0].header("authorization");
    assert_eq!(sent, Some("Bearer lip_secret"));

    let chesscom = elsewhere.client(Site::ChessCom);
    chesscom.set_token(Site::Lichess, Some(token.clone()));
    let other = Request::new(Site::ChessCom, "/", JSON);
    chesscom.get(other, &never).unwrap();
    assert_eq!(elsewhere.received()[0].header("authorization"), None);

    let request = request.with_token(token);
    assert!(!format!("{request:?} {lichess:?}").contains("secret"));
}

// Verifies: FR-IMP-03
#[test]
fn a_refused_token_is_left_out() {
    let server = Server::start(|request| match request.header("authorization") {
        Some("Bearer good") | None => Reply::new(200, "games"),
        Some(_) => Reply::new(401, ""),
    });
    let client = server.client(Site::Lichess);
    let get = || {
        let request = Request::new(Site::Lichess, "/", JSON);
        client.get(request, &never).unwrap().status
    };
    client.set_token(Site::Lichess, Token::new("old"));
    assert_eq!((get(), get()), (200, 200));
    // The first one was sent again without it, and the second one never had it.
    assert_eq!(server.received().len(), 3);
    assert_eq!(client.token_use(Site::Lichess), TokenUse::Refused);

    let try_out = |token| {
        let request = Request::new(Site::Lichess, "/", JSON);
        let request = request.with_token(Token::new(token).unwrap());
        client.get(request, &never).unwrap().status
    };
    assert_eq!((try_out("bad"), try_out("good")), (401, 200));
    assert_eq!(client.token_use(Site::Lichess), TokenUse::Refused);

    client.set_token(Site::Lichess, Token::new("good"));
    assert_eq!(get(), 200);
    assert_eq!(client.token_use(Site::Lichess), TokenUse::Sent);
    client.set_token(Site::Lichess, None);
    assert_eq!(client.token_use(Site::Lichess), TokenUse::None);
}

#[test]
fn a_token_has_only_letters_digits_and_underscores() {
    assert_eq!(Token::new("  lip_aB3 ").unwrap().secret(), "lip_aB3");
    let long = "a".repeat(513);
    for text in ["", " ", "a b", "a\r\nhost: b", "é", &long] {
        assert_eq!(Token::new(text), None, "{text:?}");
    }
}

/// What a server that can go on in the middle answers when it has this file.
fn part_of(file: &[u8], request: &testing::Received) -> Reply {
    let Some(range) = request.header("range") else {
        return Reply::new(200, file);
    };
    let from = range.trim_start_matches("bytes=").trim_end_matches('-');
    match file.get(from.parse::<usize>().unwrap()..) {
        Some(rest) if !rest.is_empty() => Reply::new(206, rest).with(
            "content-range",
            format!("bytes {from}-{}/{}", file.len() - 1, file.len()),
        ),
        _ => Reply::new(416, "no such part"),
    }
}

/// Downloads a file from this byte on. Returns the status, and what came with its place.
fn download(client: &Client, from: u64) -> Result<(u16, Option<u64>, Vec<u8>), NetError> {
    let (mut place, mut content) = (None, Vec::new());
    let answer = client.download(A_FILE, from, &never, &mut |at, bytes| {
        assert_eq!(at, place.unwrap_or(at) + content.len() as u64);
        place.get_or_insert(at);
        content.extend_from_slice(bytes);
        true
    })?;
    assert_eq!(answer.body, []);
    Ok((answer.status, place, content))
}

// Verifies: FR-DAT-01, NFR-SEC-02
#[test]
fn a_file_comes_from_the_server_that_github_names_and_from_any_place_on() {
    let file: Vec<u8> = (0..200_000_u32).flat_map(u32::to_le_bytes).collect();
    let stored = file.clone();
    let files = Server::start(move |request| part_of(&stored, request));
    let target = format!("{}/stored?key=1", files.origin());
    let github = Server::start(move |_| Reply::new(302, "moved").with("location", target.clone()));
    let client = github.client_with_files_at(&files);
    // Tokens are for the chess sites.
    client.set_token(Site::Lichess, Token::new("lip_secret"));
    assert_eq!(download(&client, 0).unwrap(), (200, Some(0), file.clone()));
    let rest = file[70_001..].to_vec();
    assert_eq!(
        download(&client, 70_001).unwrap(),
        (206, Some(70_001), rest)
    );
    let beyond = file.len() as u64;
    assert_eq!(download(&client, beyond).unwrap(), (416, None, vec![]));

    let asked = github.received();
    assert_eq!(asked[0].path, A_FILE.path());
    for request in asked.iter().chain(&files.received()) {
        assert_eq!(request.header("authorization"), None);
        assert_eq!(request.header("accept-encoding"), Some("identity"));
    }
}

// Verifies: FR-DAT-01
#[test]
fn a_server_that_only_sends_whole_files_starts_from_the_beginning() {
    let server = Server::start(|_| Reply::new(200, "content"));
    let client = server.client_for_files();
    let whole = (200, Some(0), b"content".to_vec());
    assert_eq!(download(&client, 3).unwrap(), whole);

    let wrong = Server::start(|_| Reply::new(206, "tent").with("content-range", "bytes 0-3/7"));
    let client = wrong.client_for_files();
    assert!(matches!(
        download(&client, 3),
        Err(NetError::Unreachable { .. })
    ));
}

// Verifies: NFR-SEC-02
#[test]
fn a_download_goes_to_no_other_server() {
    let elsewhere = Server::start(|_| Reply::new(200, "elsewhere"));
    let target = elsewhere.origin().to_owned();
    let server = Server::start(move |_| Reply::new(302, "").with("location", target.clone()));
    let result = download(&server.client_for_files(), 0);
    assert!(matches!(result, Err(NetError::Refused { .. })));
    assert_eq!(elsewhere.received(), []);
}

// Verifies: FR-DAT-08, FR-APP-07
#[test]
fn a_download_ends_when_it_is_no_longer_wanted() {
    let server = Server::start(|_| Reply::new(200, vec![0; 1_000_000]));
    let client = server.client_for_files();
    let mut taken = 0;
    let result = client.download(A_FILE, 0, &never, &mut |_, bytes| {
        taken += bytes.len();
        false
    });
    assert_eq!(result, Err(NetError::Stopped));
    assert!(taken < 1_000_000);

    let result = client.download(A_FILE, 0, &never, &mut |_, _| {
        client.set_offline(true);
        true
    });
    assert_eq!(result, Err(NetError::Offline));
}

#[test]
fn a_file_that_breaks_off_keeps_what_came() {
    let server = Server::start(|_| Reply::new(200, "part").with("content-length", "7"));
    let mut content = Vec::new();
    let result = server
        .client_for_files()
        .download(A_FILE, 0, &never, &mut |_, bytes| {
            content.extend_from_slice(bytes);
            true
        });
    assert!(matches!(result, Err(NetError::Unreachable { .. })));
    assert_eq!(content, b"part");
}

// Verifies: NFR-PRIV-03
#[test]
fn the_privacy_policy_names_every_host() {
    let policy = include_str!("../../../PRIVACY.md");
    for Contact { host, name, .. } in CONTACTS {
        assert!(policy.contains(&format!("| {name}, `{host}` |")), "{host}");
    }
}
