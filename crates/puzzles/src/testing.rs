//! Small packs, a key and a server that offers them, for tests.
#![allow(clippy::unwrap_used, reason = "a test fails here")]

use std::{
    collections::BTreeSet,
    fs,
    path::Path,
    sync::{Arc, Mutex},
    time::Duration,
};

use aws_lc_rs::{
    digest::{SHA256, digest},
    rand::SystemRandom,
    signature::Ed25519KeyPair,
};
use chesson_net::testing::{Received, Reply, Server};
use rusqlite::{Connection, params};

use crate::{
    CATALOGUE, Offer, PackName, Packs, PublicKey, SigningKey, Version,
    catalogue::to_hex,
    format::{APPLICATION_ID, FORMAT, INDEXES, TABLES},
    sign,
};

/// The version of the packs here, unless a test says otherwise.
pub const VERSION: &str = "2026-12-01";

/// Puzzles of Lichess: id, position, moves, rating, deviation, themes and source game.
pub type Puzzle = (
    &'static str,
    &'static str,
    &'static str,
    u32,
    u32,
    &'static [&'static str],
    &'static str,
);

/// Four real puzzles, in order of rating.
pub const PUZZLES: [Puzzle; 4] = [
    (
        "0009B",
        "r2qr1k1/b1p2ppp/pp4n1/P1P1p3/4P1n1/B2P2Pb/3NBP1P/RN1QR1K1 b - - 1 16",
        "b6c5 e2g4 h3g4 d1g4",
        1112,
        74,
        &["advantage", "middlegame", "short"],
        "4MWQCxQ6/black#32",
    ),
    (
        "0008Q",
        "8/4R3/1p2P3/p4r2/P6p/1P3Pk1/4K3/8 w - - 1 64",
        "e7f7 f5e5 e2f1 e5e6",
        1383,
        73,
        &["advantage", "endgame", "rookEndgame", "short"],
        "MQSyb3KW#127",
    ),
    (
        "0000D",
        "5rk1/1p3ppp/pq3b2/8/8/1P1Q1N2/P4PPP/3R2K1 w - - 2 27",
        "d3d6 f8d8 d6d8 f6d8",
        1501,
        74,
        &["advantage", "endgame", "short"],
        "F8M8OS71#53",
    ),
    (
        "00008",
        "r6k/pp2r2p/4Rp1Q/3p4/8/1N1P2R1/PqP2bPP/7K b - - 0 24",
        "f2g3 e6e7 b2b1 b3c1 b1c1 h6c1",
        1913,
        75,
        &["crushing", "hangingPiece", "long", "middlegame"],
        "787zsVup/black#48",
    ),
];

/// A new key, and its public half.
///
/// # Panics
/// Panics if the system has no randomness.
pub fn key() -> (SigningKey, PublicKey) {
    let made = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
    let key = SigningKey::from_pkcs8(made.as_ref()).unwrap();
    let public = key.public().unwrap();
    (key, public)
}

/// Writes a pack with these puzzles, ready for use.
///
/// # Panics
/// Panics if it can't be written.
pub fn write_pack(path: &Path, pack: PackName, version: &str, puzzles: &[Puzzle]) {
    let mut conn = Connection::open(path).unwrap();
    let conn = conn.transaction().unwrap();
    conn.pragma_update(None, "application_id", APPLICATION_ID)
        .unwrap();
    conn.pragma_update(None, "user_version", FORMAT).unwrap();
    conn.execute_batch(TABLES).unwrap();
    conn.execute(
        "INSERT INTO pack VALUES (?1, ?2, 'https://database.lichess.org', 'CC0-1.0')",
        [pack.as_str(), version],
    )
    .unwrap();
    let themes: BTreeSet<&str> = puzzles
        .iter()
        .flat_map(|puzzle| puzzle.5)
        .copied()
        .collect();
    let themes: Vec<&str> = themes.into_iter().collect();
    for (number, theme) in (0_u32..).zip(&themes) {
        conn.execute("INSERT INTO themes VALUES (?1, ?2)", params![number, theme])
            .unwrap();
    }
    let place = |theme| u32::try_from(themes.binary_search(theme).unwrap()).unwrap();
    for (number, (id, fen, moves, rating, deviation, its, game)) in (1_u32..).zip(puzzles) {
        conn.execute(
            "INSERT INTO puzzles VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![number, id, fen, moves, rating, deviation, game],
        )
        .unwrap();
        for theme in *its {
            conn.execute(
                "INSERT INTO puzzle_themes VALUES (?1, ?2, ?3)",
                params![place(theme), rating, number],
            )
            .unwrap();
        }
    }
    conn.execute_batch(INDEXES).unwrap();
    conn.commit().unwrap();
}

/// Writes a starter pack with many puzzles, all the same but for their ids. `what` tells the rating and the themes of
/// each, by its place from 0 on. The ratings may not fall.
///
/// # Panics
/// Panics if it can't be written.
pub fn write_many(path: &Path, puzzles: u32, what: impl Fn(u32) -> (u32, &'static [&'static str])) {
    let (_, fen, moves, .., game) = PUZZLES[0];
    let many = (0..puzzles).map(|i| {
        let (rating, themes) = what(i);
        // A pack of a test lives as long as the test.
        let id: &'static str = Box::leak(format!("{i:06}").into_boxed_str());
        (id, fen, moves, rating, 80, themes, game)
    });
    let many: Vec<Puzzle> = many.collect();
    write_pack(path, PackName::Starter, VERSION, &many);
}

/// A pack as it is published: how it is offered, and its file.
///
/// # Panics
/// Panics if it can't be made.
pub fn published(pack: PackName, version: &str) -> (Offer, Vec<u8>) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("pack");
    write_pack(&path, pack, version, &PUZZLES);
    let unpacked = fs::read(path).unwrap();
    let file = zstd::encode_all(&*unpacked, 1).unwrap();
    let offer = Offer {
        pack,
        version: Version::new(version).unwrap(),
        format: FORMAT,
        puzzles: 4,
        file: format!("{pack}-{version}.sqlite.zst"),
        size: file.len() as u64,
        sha256: to_hex(digest(&SHA256, &file).as_ref()),
        unpacked_size: unpacked.len() as u64,
    };
    (offer, file)
}

/// Stands in for GitHub, and offers packs that are signed with a key of its own.
#[derive(Debug)]
pub struct Shop {
    /// Gets the requests.
    pub server: Server,
    key: SigningKey,
    public: PublicKey,
    stock: Arc<Mutex<Stock>>,
}

#[derive(Debug, Default)]
struct Stock {
    catalogue: String,
    offers: Vec<Offer>,
    files: Vec<(String, Vec<u8>)>,
}

/// What a [`Shop`] does with a request, in the place of its answer.
pub type Twist = dyn Fn(&Received, Reply) -> Reply + Send + Sync;

impl Shop {
    /// A shop with nothing in it.
    pub fn new() -> Self {
        Self::with(|_, reply| reply)
    }

    /// A shop where `twist` changes the answers.
    ///
    /// # Panics
    /// The server panics if a request has a range that makes no sense.
    pub fn with(twist: impl Fn(&Received, Reply) -> Reply + Send + Sync + 'static) -> Self {
        let stock = Arc::new(Mutex::new(Stock::default()));
        let shelf = Arc::clone(&stock);
        let server = Server::start(move |request| {
            let stock = shelf.lock().unwrap();
            let name = request.path.rsplit('/').next().unwrap();
            let file = stock.files.iter().find(|(file, _)| file == name);
            let reply = match (name == CATALOGUE, file) {
                (true, _) => Reply::new(200, stock.catalogue.clone()),
                (false, Some((_, file))) => part_of(file, request),
                (false, None) => Reply::new(404, ""),
            };
            twist(request, reply)
        });
        let (key, public) = key();
        let shop = Self {
            server,
            key,
            public,
            stock,
        };
        shop.sign();
        shop
    }

    /// Offers a pack from now on.
    ///
    /// # Panics
    /// Panics if it can't be made.
    pub fn offer(&self, pack: PackName, version: &str) -> Offer {
        let (offer, file) = published(pack, version);
        self.offer_as(offer.clone(), file);
        offer
    }

    /// Offers this file as a pack that may be another one.
    ///
    /// # Panics
    /// Panics if the server has failed.
    pub fn offer_as(&self, offer: Offer, file: Vec<u8>) {
        let mut stock = self.stock.lock().unwrap();
        stock.files.push((offer.file.clone(), file));
        stock.offers.push(offer);
        drop(stock);
        self.sign();
    }

    fn sign(&self) {
        let mut stock = self.stock.lock().unwrap();
        stock.catalogue = sign(&stock.offers, &self.key);
    }

    /// The packs in this folder, which take what the shop has signed. They never wait long, and have a disk with much
    /// room.
    pub fn packs(&self, folder: &Path) -> Packs {
        Packs::with(
            folder.to_owned(),
            self.public,
            |_| Ok(u64::MAX),
            |_| Duration::from_millis(1),
        )
    }

    #[cfg(test)]
    pub(crate) fn public(&self) -> PublicKey {
        self.public
    }
}

impl Default for Shop {
    fn default() -> Self {
        Self::new()
    }
}

/// The file, or the part of it that the request asks for.
fn part_of(file: &[u8], request: &Received) -> Reply {
    let Some(range) = request.header("range") else {
        return Reply::new(200, file);
    };
    let from = range.trim_start_matches("bytes=").trim_end_matches('-');
    match file.get(from.parse::<usize>().unwrap()..) {
        Some(rest) if !rest.is_empty() => Reply::new(206, rest).with(
            "content-range",
            format!("bytes {from}-{}/{}", file.len() - 1, file.len()),
        ),
        _ => Reply::new(416, ""),
    }
}
