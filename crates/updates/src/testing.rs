//! A server that offers updates, and signs them with a key of its own, for tests.
#![allow(clippy::unwrap_used, reason = "a test fails here")]

use std::sync::{Arc, Mutex};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use chesson_identity::REPOSITORY;
use chesson_net::testing::{Received, Reply, Server};
use minisign::KeyPair;
use semver::Version;
use serde_json::json;

use crate::{Channel, Key, ThisCopy};

/// What the copy of the app in these tests needs.
pub const TARGET: &str = "test-x86_64-nsis";

/// The files by their release and name, the newest last.
type Files = Mutex<Vec<(String, Vec<u8>)>>;

/// Stands in for GitHub, and for whoever signs the updates.
#[allow(missing_debug_implementations, reason = "it has a private key")]
pub struct Shop {
    /// Gets the requests.
    pub server: Server,
    keys: KeyPair,
    files: Arc<Files>,
}

/// What a [`Shop`] does with a request, in the place of its answer.
pub type Twist = dyn Fn(&Received, Reply) -> Reply + Send + Sync;

impl Default for Shop {
    fn default() -> Self {
        Self::new()
    }
}

impl Shop {
    /// A shop that offers nothing yet.
    pub fn new() -> Self {
        Self::with(Box::new(|_, reply| reply))
    }

    /// The same, where `twist` changes the answers.
    ///
    /// # Panics
    /// The server panics if a request has a range that makes no sense.
    pub fn with(twist: Box<Twist>) -> Self {
        let files = Arc::<Files>::default();
        let stock = Arc::clone(&files);
        let server = Server::start(move |request| {
            let stock = stock.lock().unwrap();
            let place = REPOSITORY
                .trim_start_matches("https://github.com")
                .to_owned();
            let file = request
                .path
                .strip_prefix(&format!("{place}/releases/download/"))
                .and_then(|path| stock.iter().rev().find(|(name, _)| name == path));
            let reply = match (file, request.header("range")) {
                (None, _) => Reply::new(404, "Not Found"),
                (Some((_, file)), None) => Reply::new(200, &file[..]),
                (Some((_, file)), Some(range)) => {
                    let from = range.trim_start_matches("bytes=").trim_end_matches('-');
                    let from: usize = from.parse().unwrap();
                    let part = format!("bytes {from}-{}/{}", file.len() - 1, file.len());
                    Reply::new(206, &file[from..]).with("content-range", part)
                }
            };
            twist(request, reply)
        });
        Self {
            server,
            keys: KeyPair::generate_unencrypted_keypair(minisign::KeyAlgorithm::Ed25519).unwrap(),
            files,
        }
    }

    /// The public key of this shop, as Tauri has it in its configuration.
    ///
    /// # Panics
    /// Panics if it can't be written as text.
    pub fn key_text(&self) -> String {
        STANDARD.encode(self.keys.pk.to_box().unwrap().to_string())
    }

    /// A copy of the app that trusts this shop.
    ///
    /// # Panics
    /// Panics if the version makes no sense.
    pub fn copy(&self, version: &str) -> ThisCopy {
        ThisCopy {
            version: Version::parse(version).unwrap(),
            target: Some(TARGET.to_owned()),
            key: Key::new(&self.key_text()),
            needs_permission: false,
        }
    }

    /// The signature of a package, as `tauri signer sign --app-version` makes it.
    ///
    /// # Panics
    /// Panics if it can't be made.
    pub fn sign(&self, package: &[u8], version: &str) -> String {
        let comment = format!("timestamp:1700000000\tfile:app\tversion:{version}");
        let signature = minisign::sign(
            Some(&self.keys.pk),
            &self.keys.sk,
            package,
            Some(&comment),
            None,
        );
        STANDARD.encode(signature.unwrap().into_string())
    }

    /// Offers this version, properly signed.
    pub fn offer(&self, channel: Channel, version: &str, package: &[u8]) {
        self.offer_signed(channel, version, package, &self.sign(package, version));
    }

    /// Offers this version with any signature.
    pub fn offer_signed(&self, channel: Channel, version: &str, package: &[u8], signature: &str) {
        let file = format!("v{version}/app_{version}.exe");
        let manifest = json!({
            "version": version,
            "platforms": { TARGET: {
                "url": format!("{REPOSITORY}/releases/download/{file}"),
                "signature": signature,
                "size": package.len(),
            }},
        });
        self.put(&file, package);
        let channel = match channel {
            Channel::Stable => "updates/stable.json",
            Channel::Beta => "updates/beta.json",
        };
        self.put(channel, manifest.to_string().as_bytes());
    }

    /// Puts any file in a release, such as `updates/beta.json`.
    ///
    /// # Panics
    /// Panics if a request before made the server panic.
    pub fn put(&self, file: &str, content: &[u8]) {
        let mut files = self.files.lock().unwrap();
        files.push((file.to_owned(), content.to_owned()));
    }

    /// The files that were asked for, by the ends of their paths.
    pub fn asked_for(&self) -> Vec<String> {
        let received = self.server.received().into_iter();
        received
            .filter_map(|request| Some(request.path.split_once("/download/")?.1.to_owned()))
            .collect()
    }
}
