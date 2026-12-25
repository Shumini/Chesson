//! Signs lists of packs, and reads them as the app does.

#![allow(clippy::unwrap_used)]

use std::{fs, path::Path, process::Command};

use chesson_puzzle_pack::{PublishError, publish};
use chesson_puzzles::{
    CATALOGUE, CatalogueError, Offer, PackName, PublicKey, SigningKey, read, read_all,
    testing::{key, published},
};
use rustls_pki_types::{PrivatePkcs8KeyDer, pem::PemObject};
use tempfile::TempDir;

/// The first example key of RFC 8032, in the form that openssl writes.
const KEY: &str = "-----BEGIN PRIVATE KEY-----
MC4CAQAwBQYDK2VwBCIEIJ1hsZ3v/VpguoRK9JLsLMREScVpezJpGXA7rAMcrn9g
-----END PRIVATE KEY-----
";
const PUBLIC: PublicKey = PublicKey([
    0xd7, 0x5a, 0x98, 0x01, 0x82, 0xb1, 0x0a, 0xb7, 0xd5, 0x4b, 0xfe, 0xd3, 0xc9, 0x64, 0x07, 0x3a,
    0x0e, 0xe1, 0x72, 0xf3, 0xda, 0xa6, 0x23, 0x25, 0xaf, 0x02, 0x1a, 0x68, 0xf7, 0x07, 0x51, 0x1a,
]);

/// A folder with a pack, its manifest and a report, as the builder leaves it.
fn folder(pack: PackName, version: &str) -> (TempDir, Offer) {
    let dir = tempfile::tempdir().unwrap();
    let (offer, file) = published(pack, version);
    fs::write(dir.path().join(&offer.file), file).unwrap();
    let manifest = serde_json::to_string(&offer).unwrap();
    fs::write(dir.path().join("pack.json"), manifest).unwrap();
    fs::write(dir.path().join("pack.md"), "report").unwrap();
    (dir, offer)
}

fn signed(dir: &Path, before: Option<&[u8]>) -> Result<(Vec<u8>, Vec<Offer>), PublishError> {
    let list = fs::read(publish(dir, before, KEY, &PUBLIC)?).unwrap();
    let offers = read(&list, &PUBLIC).unwrap();
    Ok((list, offers))
}

// Verifies: NFR-SEC-06
#[test]
fn the_app_reads_the_signed_list_with_every_pack() {
    let (dir, starter) = folder(PackName::Starter, "2026-12-01");
    let (list, offers) = signed(dir.path(), None).unwrap();
    assert_eq!(offers, std::slice::from_ref(&starter));
    // Once more, with the list itself in the folder.
    assert_eq!(signed(dir.path(), Some(&list)).unwrap().1, [starter]);

    let (dir, full) = folder(PackName::Full, "2026-12-01");
    let (list, _) = signed(dir.path(), Some(&list)).unwrap();
    let (dir, newer) = folder(PackName::Starter, "2027-01-01");
    let (list, offers) = signed(dir.path(), Some(&list)).unwrap();
    assert_eq!(offers, [full, newer]);

    let (dir, _) = folder(PackName::Starter, "2026-12-01");
    let older = signed(dir.path(), Some(&list)).unwrap_err();
    assert!(matches!(older, PublishError::Older(_)), "{older}");
}

#[test]
fn a_published_pack_is_not_changed() {
    let (dir, offer) = folder(PackName::Starter, "2026-12-01");
    let sign = |offer: &Offer| {
        let key = PrivatePkcs8KeyDer::from_pem_slice(KEY.as_bytes()).unwrap();
        let key = SigningKey::from_pkcs8(key.secret_pkcs8_der()).unwrap();
        chesson_puzzles::sign(std::slice::from_ref(offer), &key)
    };
    let other = Offer {
        sha256: "00".to_owned(),
        ..offer.clone()
    };
    let error = signed(dir.path(), Some(sign(&other).as_bytes())).unwrap_err();
    assert!(matches!(error, PublishError::Changed(_)), "{error}");

    // One in an older format stays for the versions of the app that know no other.
    let old = Offer { format: 0, ..other };
    let (list, offers) = signed(dir.path(), Some(sign(&old).as_bytes())).unwrap();
    assert_eq!(offers, std::slice::from_ref(&offer));
    assert_eq!(read_all(&list, &PUBLIC).unwrap(), [old, offer]);
}

// Verifies: NFR-SEC-06
#[test]
fn nothing_is_signed_that_the_app_would_refuse() {
    let (dir, offer) = folder(PackName::Starter, "2026-12-01");
    let (_, other) = key();
    let error = publish(dir.path(), None, KEY, &other).unwrap_err();
    assert!(matches!(error, PublishError::OtherKey), "{error}");
    let error = publish(dir.path(), None, "no key", &PUBLIC).unwrap_err();
    assert!(matches!(
        error,
        PublishError::Catalogue(CatalogueError::Key)
    ));
    let error = publish(dir.path(), Some(b"{}"), KEY, &PUBLIC).unwrap_err();
    assert!(matches!(
        error,
        PublishError::Catalogue(CatalogueError::Signature)
    ));

    fs::write(dir.path().join(&offer.file), "another file").unwrap();
    let error = publish(dir.path(), None, KEY, &PUBLIC).unwrap_err();
    assert!(matches!(error, PublishError::Pack(_)), "{error}");
    fs::remove_file(dir.path().join("pack.json")).unwrap();
    let error = publish(dir.path(), None, KEY, &PUBLIC).unwrap_err();
    assert!(matches!(error, PublishError::Manifest(_)), "{error}");
    assert!(!dir.path().join(CATALOGUE).exists());
}

#[test]
fn the_program_only_takes_the_key_of_the_app() {
    let (dir, _) = folder(PackName::Starter, "2026-12-01");
    let run = |key: Option<&str>, arguments: &[&str]| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_publish-puzzle-pack"));
        command.current_dir(&dir).args(arguments);
        command.env_remove("PUZZLE_PACK_KEY");
        if let Some(key) = key {
            command.env("PUZZLE_PACK_KEY", key);
        }
        let done = command.output().unwrap();
        (done.status.code(), String::from_utf8(done.stderr).unwrap())
    };
    let (code, message) = run(Some(KEY), &["."]);
    assert_eq!(code, Some(1));
    assert_eq!(message, "the app doesn't take what this key signs\n");
    let (code, message) = run(None, &["."]);
    assert_eq!((code, &*message), (Some(1), "PUZZLE_PACK_KEY is not set\n"));
    assert_eq!(run(Some(KEY), &[".", "nothing.json"]).0, Some(1));
    assert_eq!(run(Some(KEY), &[]).0, Some(2));
}
