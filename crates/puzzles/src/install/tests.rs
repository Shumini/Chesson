use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
};

use chesson_net::testing::Reply;
use tempfile::TempDir;

use super::*;
use crate::{
    CatalogueError, PublicKey, Version,
    testing::{Shop, VERSION, published, write_pack},
};

const NEWER: &str = "2027-01-01";
const STARTER: PackName = PackName::Starter;

fn never() -> bool {
    false
}

fn install(packs: &Packs, shop: &Shop) -> Result<Download, PackError> {
    let mut report = Download::default();
    let client = shop.server.client_for_files();
    packs.install(STARTER, &client, &mut report, &never, &mut |_| {})?;
    Ok(report)
}

/// The versions of the starter pack that are ready for use, and the names of all files.
fn contents(packs: &Packs) -> (Vec<String>, Vec<String>) {
    let installed = packs.installed();
    let versions = installed.into_iter().map(|i| i.version.to_string());
    let files = fs::read_dir(&packs.0.folder).into_iter().flatten();
    let files = files.map(|file| file.unwrap().file_name().into_string().unwrap());
    (versions.collect(), files.collect())
}

/// How many requests there were for the pack, and from which byte on.
fn asked(shop: &Shop) -> Vec<Option<String>> {
    let received = shop.server.received();
    let packs = received.iter().filter(|r| r.path.contains(".zst"));
    packs
        .map(|r| r.header("range").map(str::to_owned))
        .collect()
}

// Verifies: FR-DAT-01, NFR-SEC-06
#[test]
fn a_pack_is_downloaded_checked_and_ready_for_use() {
    let dir = TempDir::new().unwrap();
    let shop = Shop::new();
    let offer = shop.offer(STARTER, VERSION);
    shop.offer(PackName::Full, VERSION);
    let packs = shop.packs(&dir.path().join("packs"));
    assert_eq!(packs.installed(), []);

    let client = shop.server.client_for_files();
    let mut reports = Vec::new();
    let on_progress = &mut |report: &Download| reports.push(*report);
    let mut report = Download::default();
    packs
        .install(STARTER, &client, &mut report, &never, on_progress)
        .unwrap();
    assert_eq!((report.done, report.of), (offer.size, offer.size));
    assert!(reports.is_sorted_by_key(|report| report.done));
    assert_eq!(reports[0].done, 0);

    let [installed] = &packs.installed()[..] else {
        panic!("{packs:?}")
    };
    assert_eq!(installed.version.as_str(), VERSION);
    assert_eq!(
        (installed.puzzles, installed.bytes),
        (4, offer.unpacked_size)
    );
    // Nothing else is left.
    assert_eq!(contents(&packs).1, ["puzzles-starter-2026-12-01.sqlite"]);

    // It is there already.
    install(&packs, &shop).unwrap();
    assert_eq!(asked(&shop).len(), 1);
}

// Verifies: FR-DAT-01, FR-APP-07
#[test]
fn a_download_that_breaks_off_goes_on_where_it_was() {
    let dir = TempDir::new().unwrap();
    let times = AtomicU32::new(0);
    // The first answers stop after a third of the file.
    let shop = Shop::with(move |request, mut reply| {
        if request.path.contains(".zst") && times.fetch_add(1, Ordering::Relaxed) < 2 {
            let promised = reply.body.len();
            reply.body.truncate(promised / 3);
            return reply.with("content-length", promised.to_string());
        }
        reply
    });
    let offer = shop.offer(STARTER, VERSION);
    let packs = shop.packs(dir.path());
    install(&packs, &shop).unwrap();
    assert_eq!(contents(&packs).0, [VERSION]);
    let first = offer.size / 3;
    let second = first + (offer.size - first) / 3;
    let expected = [None, Some(first), Some(second)];
    let expected = expected.map(|from| from.map(|from| format!("bytes={from}-")));
    assert_eq!(asked(&shop), expected);
}

// Verifies: FR-DAT-01, FR-APP-07
#[test]
fn a_download_that_was_stopped_goes_on_at_the_next_start() {
    let dir = TempDir::new().unwrap();
    let shop = Shop::new();
    let offer = shop.offer(STARTER, VERSION);
    let packs = shop.packs(dir.path());
    let client = shop.server.client_for_files();
    let is_stopped = AtomicBool::new(false);
    let result = packs.install(
        STARTER,
        &client,
        &mut Download::default(),
        &|| is_stopped.load(Ordering::Relaxed),
        &mut |report| is_stopped.store(report.done > 0, Ordering::Relaxed),
    );
    assert!(matches!(result, Err(PackError::Stopped)), "{result:?}");
    let (versions, files) = contents(&packs);
    assert_eq!(versions.len(), 0);
    assert_eq!(files, ["puzzles-starter-2026-12-01.download"]);

    // A player who doesn't want it any more gets the room back.
    let other = TempDir::new().unwrap();
    let left = other.path().join(&files[0]);
    fs::copy(dir.path().join(&files[0]), &left).unwrap();
    let installed = other.path().join("puzzles-starter-2026-11-01.sqlite");
    write_pack(&installed, STARTER, "2026-11-01", &[]);
    shop.packs(other.path()).delete_unfinished(STARTER).unwrap();
    assert!(!left.exists() && installed.exists());

    // Half of it is as good as gone.
    let half = File::options().write(true).open(dir.path().join(&files[0]));
    half.unwrap().set_len(offer.size / 2).unwrap();
    let packs = shop.packs(dir.path());
    install(&packs, &shop).unwrap();
    assert_eq!(contents(&packs).0, [VERSION]);
    let from = format!("bytes={}-", offer.size / 2);
    assert_eq!(asked(&shop), [None, Some(from)]);
}

// Verifies: FR-DAT-01
#[test]
fn a_damaged_download_is_thrown_away_and_tried_once_more() {
    for damaged in [1, 2] {
        let dir = TempDir::new().unwrap();
        let times = AtomicU32::new(0);
        let shop = Shop::with(move |request, mut reply| {
            if request.path.contains(".zst") && times.fetch_add(1, Ordering::Relaxed) < damaged {
                reply.body[100] ^= 1;
            }
            reply
        });
        shop.offer(STARTER, VERSION);
        let packs = shop.packs(dir.path());
        let result = install(&packs, &shop);
        assert_eq!(asked(&shop), [None, None]);
        if damaged == 1 {
            result.unwrap();
            assert_eq!(contents(&packs).0, [VERSION]);
        } else {
            assert!(matches!(result, Err(PackError::Damaged)), "{result:?}");
            assert_eq!(contents(&packs), (vec![], vec![]));
        }
    }
}

// Verifies: FR-DAT-01, NFR-SEC-06
#[test]
fn what_an_earlier_run_left_is_checked_too() {
    let dir = TempDir::new().unwrap();
    let shop = Shop::new();
    let offer = shop.offer(STARTER, VERSION);
    let left = dir.path().join("puzzles-starter-2026-12-01.download");
    for size in [offer.size, offer.size + 5, 7] {
        fs::write(&left, vec![0; usize::try_from(size).unwrap()]).unwrap();
        // Not of this download, so nobody needs it.
        let old = dir.path().join("puzzles-starter-2026-01-01.unpacked");
        fs::write(&old, "").unwrap();
        let packs = shop.packs(dir.path());
        install(&packs, &shop).unwrap();
        assert_eq!(contents(&packs).1, ["puzzles-starter-2026-12-01.sqlite"]);
        packs.delete(STARTER).unwrap();
    }
}

// Verifies: NFR-SEC-06
#[test]
fn nothing_is_downloaded_from_a_list_that_someone_else_signed() {
    let dir = TempDir::new().unwrap();
    let shop = Shop::new();
    shop.offer(STARTER, VERSION);
    let packs = Packs::new(dir.path().to_owned(), PublicKey::CHESSON);
    let result = install(&packs, &shop);
    let expected = PackError::Catalogue(CatalogueError::Signature);
    assert_eq!(result.unwrap_err().to_string(), expected.to_string());
    assert_eq!(asked(&shop).len(), 0);
}

// Verifies: NFR-SAFE-02
#[test]
fn a_gigabyte_stays_free() {
    const GIGABYTE: u64 = 1 << 30;
    let dir = TempDir::new().unwrap();
    let shop = Shop::new();
    let offer = shop.offer(STARTER, VERSION);
    let with_room = |room: fn(&Path) -> io::Result<u64>| {
        let pause = |_| Duration::ZERO;
        Packs::with(dir.path().to_owned(), shop.public(), room, pause)
    };
    let packs = with_room(|_| Ok(GIGABYTE));
    let result = install(&packs, &shop);
    let needed = offer.size + offer.unpacked_size;
    assert!(
        matches!(result, Err(PackError::NoRoom(missing)) if missing == needed),
        "{result:?}"
    );
    assert_eq!(asked(&shop).len(), 0);
    assert_eq!(contents(&packs).1.len(), 0);

    let packs = with_room(|_| Ok(2 * GIGABYTE));
    packs.check_room(GIGABYTE).unwrap();
    let missing = packs.check_room(GIGABYTE + 1);
    assert!(matches!(missing, Err(PackError::NoRoom(1))));
    install(&packs, &shop).unwrap();
    // The real disk is asked too.
    let real = Packs::new(dir.path().to_owned(), shop.public());
    real.check_room(0).unwrap();
    assert!(real.check_room(u64::MAX - 2 * GIGABYTE).is_err());
}

// Verifies: FR-DAT-02
#[test]
fn a_new_version_replaces_the_old_one_and_a_deleted_pack_is_gone() {
    let dir = TempDir::new().unwrap();
    let shop = Shop::new();
    shop.offer(STARTER, VERSION);
    let packs = shop.packs(dir.path());
    install(&packs, &shop).unwrap();
    // The full pack is another one.
    let full = dir.path().join("puzzles-full-2026-12-01.sqlite");
    write_pack(&full, PackName::Full, VERSION, &[]);
    shop.offer(STARTER, NEWER);
    install(&packs, &shop).unwrap();
    let names = |packs: &Packs| {
        let installed = packs.installed().into_iter();
        installed
            .map(|i| format!("{} {}", i.pack, i.version))
            .collect::<Vec<_>>()
    };
    let both = ["puzzles-starter 2027-01-01", "puzzles-full 2026-12-01"];
    assert_eq!(names(&packs), both);
    assert_eq!(contents(&packs).1.len(), 2);

    packs.delete(STARTER).unwrap();
    assert_eq!(names(&packs), both[1..]);
    assert_eq!(contents(&packs).1.len(), 1);
}

// Verifies: FR-DAT-01
#[test]
fn an_update_that_fails_leaves_the_pack_that_was_there() {
    let dir = TempDir::new().unwrap();
    let shop = Shop::new();
    shop.offer(STARTER, VERSION);
    let packs = shop.packs(dir.path());
    install(&packs, &shop).unwrap();
    // Signed, but another pack than it says, or larger.
    let (mut wrong, file) = published(PackName::Full, NEWER);
    wrong.pack = STARTER;
    shop.offer_as(wrong, file);
    assert!(matches!(install(&packs, &shop), Err(PackError::Damaged)));
    assert_eq!(contents(&packs).0, [VERSION]);

    let (mut larger, file) = published(STARTER, "2027-02-01");
    larger.unpacked_size -= 1;
    shop.offer_as(larger, file);
    assert!(matches!(install(&packs, &shop), Err(PackError::Damaged)));
    assert_eq!(contents(&packs).0, [VERSION]);
}

#[test]
fn a_file_that_is_no_pack_is_not_used() {
    let dir = TempDir::new().unwrap();
    let packs = Packs::new(dir.path().to_owned(), PublicKey::CHESSON);
    let file = |name: &str| -> PathBuf { dir.path().join(format!("puzzles-starter-{name}")) };
    fs::write(file("2026-12-01.sqlite"), "no database").unwrap();
    fs::write(file("latest.sqlite"), "").unwrap();
    assert_eq!(packs.installed(), []);
    // The version in the file counts.
    write_pack(&file("2026-12-02.sqlite"), STARTER, VERSION, &[]);
    assert_eq!(packs.installed(), []);
    assert_eq!(
        Installed::open(
            STARTER,
            Version::new(VERSION).unwrap(),
            file("2026-12-02.sqlite")
        )
        .unwrap()
        .puzzles,
        0
    );
}

// Verifies: FR-DAT-01, FR-APP-07
#[test]
fn a_download_waits_for_github_and_says_until_when() {
    let dir = TempDir::new().unwrap();
    let times = Arc::new(AtomicU32::new(0));
    let count = Arc::clone(&times);
    let shop = Shop::with(move |_, reply| {
        // One less than would be too many.
        if count.fetch_add(1, Ordering::Relaxed) < TRIES - 1 {
            return Reply::new(503, "");
        }
        reply
    });
    shop.offer(STARTER, VERSION);
    let packs = shop.packs(dir.path());
    let client = shop.server.client_for_files();
    let mut waits = 0;
    let mut report = Download::default();
    let on_progress = &mut |report: &Download| waits += u32::from(report.waiting_until.is_some());
    packs
        .install(STARTER, &client, &mut report, &never, on_progress)
        .unwrap();
    assert_eq!((waits, report.waiting_until), (TRIES - 1, None));

    // Without an end to it, the player is told.
    let gone = Shop::with(|_, _| Reply::new(404, ""));
    let result = install(&gone.packs(&dir.path().join("other")), &gone);
    let reason = result.unwrap_err().to_string();
    assert!(reason.contains("404"), "{reason}");
}

#[test]
fn a_refused_connection_is_not_tried_again() {
    let dir = TempDir::new().unwrap();
    let shop = Shop::with(|_, _| Reply::new(302, "").with("location", "https://example.org/pack"));
    let result = install(&shop.packs(dir.path()), &shop);
    assert!(matches!(result, Err(PackError::Refused(_))), "{result:?}");
    assert_eq!(shop.server.received().len(), 1);
}

// Verifies: FR-DAT-08
#[test]
fn a_download_that_waits_ends_when_the_player_goes_offline() {
    let dir = TempDir::new().unwrap();
    let shop = Shop::with(|_, _| Reply::default());
    let pause = |_| Duration::from_secs(60);
    let packs = Packs::with(
        dir.path().to_owned(),
        shop.public(),
        |_| Ok(u64::MAX),
        pause,
    );
    let client = shop.server.client_for_files();
    let started = Instant::now();
    let on_progress = &mut |report: &Download| {
        if report.waiting_until.is_some() {
            client.set_offline(true);
        }
    };
    let mut report = Download::default();
    let result = packs.install(STARTER, &client, &mut report, &never, on_progress);
    assert!(matches!(result, Err(PackError::Offline)), "{result:?}");
    assert!(started.elapsed() < Duration::from_secs(30));
}
