//! Downloads a pack and installs it. Until its last step, which is one rename, nothing that looks for packs sees it
//! (FR-DAT-01).

use std::{
    fs::{self, File, OpenOptions},
    io::{self, BufReader, Read, Seek, SeekFrom, Write},
    path::Path,
    thread,
    time::{Duration, Instant},
};

use aws_lc_rs::digest::{Context, SHA256};
use chesson_net::{Client, NetError};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use tracing::{info, warn};

use crate::{
    catalogue::{Offer, to_hex},
    format::PackName,
    packs::{Installed, PackError, Packs, in_release},
};

/// After this many failures in a row, none of which brought anything, the download gives up. The waits between them add
/// up to about half an hour.
const TRIES: u32 = 14;
/// How often a wait looks whether it should end.
const TICK: Duration = Duration::from_millis(100);
const CHUNK: usize = 256 * 1024;

/// How far a download is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Download {
    /// The bytes that are here.
    pub done: u64,
    /// All of them. 0 until that is known.
    pub of: u64,
    /// When GitHub is asked again, in Unix time in milliseconds, while the download waits for that.
    pub waiting_until: Option<i64>,
}

/// One run of a download.
struct Run<'a> {
    packs: &'a Packs,
    client: &'a Client,
    report: &'a mut Download,
    stop: &'a dyn Fn() -> bool,
    on_progress: &'a mut dyn FnMut(&Download),
    /// Failures since something came last.
    failures: u32,
}

impl Packs {
    /// Downloads the newest version of a pack, checks it and installs it in the place of an older one. Goes on with what
    /// an earlier run left. While GitHub can't be reached it waits and tries again.
    ///
    /// # Errors
    /// Fails if the pack isn't installed. The one from before stays then.
    pub fn install(
        &self,
        pack: PackName,
        client: &Client,
        report: &mut Download,
        stop: &dyn Fn() -> bool,
        on_progress: &mut dyn FnMut(&Download),
    ) -> Result<(), PackError> {
        let _changing = self.lock();
        *report = Download::default();
        let mut run = Run {
            packs: self,
            client,
            report,
            stop,
            on_progress,
            failures: 0,
        };
        let offers = run.again(|run| run.packs.offers(run.client, run.stop))?;
        let offer = offers
            .into_iter()
            .filter(|offer| offer.pack == pack)
            .max_by(|a, b| a.version.cmp(&b.version))
            .ok_or(PackError::NotOffered)?;
        let is_here =
            |installed: &Installed| installed.pack == pack && installed.version >= offer.version;
        if self.installed().iter().any(is_here) {
            return Ok(());
        }
        run.install(&offer)
    }
}

impl Run<'_> {
    fn install(&mut self, offer: &Offer) -> Result<(), PackError> {
        let name = format!("{}-{}", offer.pack, offer.version);
        let folder = &self.packs.0.folder;
        fs::create_dir_all(folder)?;
        let place = |end: &str| folder.join(format!("{name}.{end}"));
        let (packed, unpacked, installed) = (place("download"), place("unpacked"), place("sqlite"));
        // The version in use stays until the new one is there. What is left of other downloads is of no use any more.
        let current = self.packs.installed();
        let mut kept: Vec<&Path> = current.iter().map(|i| i.path.as_path()).collect();
        kept.push(&packed);
        self.packs.remove_except(offer.pack, &kept)?;

        let here = fs::metadata(&packed).map_or(0, |file| file.len());
        let missing = offer.size.saturating_sub(here);
        self.packs
            .check_room(missing.saturating_add(offer.unpacked_size))?;

        self.download(offer, &packed)?;
        if !self.is_whole(offer, &packed)? {
            warn!("{name} arrived damaged");
            fs::remove_file(&packed)?;
            self.download(offer, &packed)?;
            if !self.is_whole(offer, &packed)? {
                fs::remove_file(&packed)?;
                return Err(PackError::Damaged);
            }
        }
        self.unpack(offer, &packed, &unpacked)?;
        if Installed::open(offer.pack, offer.version.clone(), unpacked.clone()).is_none() {
            // It is signed, so whoever made it made a mistake.
            self.packs
                .remove_except(offer.pack, &kept[..kept.len() - 1])?;
            return Err(PackError::Damaged);
        }
        fs::rename(&unpacked, &installed)?;
        info!("{name} is installed");
        // If the older one is in use, Windows keeps it. The next change removes it, and until then the newest counts.
        let _ = self.packs.remove_except(offer.pack, &[&installed]);
        Ok(())
    }

    /// Brings the rest of the file.
    fn download(&mut self, offer: &Offer, to: &Path) -> Result<(), PackError> {
        let mut file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(to)?;
        self.report.done = file.seek(SeekFrom::End(0))?;
        self.report.of = offer.size;
        if self.report.done > offer.size {
            file.set_len(0)?;
            file.rewind()?;
            self.report.done = 0;
        }
        self.tell();
        while self.report.done < offer.size {
            self.again(|run| run.fetch(offer, &mut file))?;
        }
        file.sync_all()?;
        Ok(())
    }

    /// Fetches what is missing, in one request.
    fn fetch(&mut self, offer: &Offer, file: &mut File) -> Result<(), PackError> {
        let from = self.report.done;
        let mut failure = None;
        let mut write = |report: &mut Download, at: u64, bytes: &[u8]| {
            if at != report.done {
                // The server starts from the beginning.
                file.set_len(at)?;
                file.seek(SeekFrom::Start(at))?;
                report.done = at;
            }
            // More than was promised is damage, which the hash tells later.
            let room = usize::try_from(offer.size - at).unwrap_or(usize::MAX);
            let bytes = &bytes[..bytes.len().min(room)];
            file.write_all(bytes)?;
            report.done += bytes.len() as u64;
            Ok::<_, io::Error>(report.done < offer.size)
        };
        let (client, stop) = (self.client, self.stop);
        let result =
            client.download(
                in_release(&offer.file),
                from,
                stop,
                &mut |at, bytes| match write(self.report, at, bytes) {
                    Ok(goes_on) => {
                        self.failures = 0;
                        self.tell();
                        goes_on
                    }
                    Err(e) => {
                        failure = Some(e);
                        false
                    }
                },
            );
        if let Some(e) = failure {
            return Err(e.into());
        }
        if self.report.done == offer.size {
            return Ok(());
        }
        match result {
            Err(NetError::Offline) => Err(PackError::Offline),
            Err(e) => Err(e.into()),
            // It ended early, and says nothing about it.
            Ok(answer) if matches!(answer.status, 200 | 206) => Err(PackError::Unreachable(
                "the connection broke off".to_owned(),
            )),
            Ok(answer) => Err(PackError::Unreachable(format!(
                "GitHub answered with error {}",
                answer.status
            ))),
        }
    }

    /// Does something that needs GitHub, again and again while that can't be reached.
    fn again<T>(
        &mut self,
        mut ask: impl FnMut(&mut Self) -> Result<T, PackError>,
    ) -> Result<T, PackError> {
        loop {
            let error = match ask(self) {
                Err(e @ PackError::Unreachable(_)) => e,
                result => return result,
            };
            self.failures += 1;
            if self.failures == TRIES {
                return Err(error);
            }
            let pause = (self.packs.0.pause)(self.failures);
            let until = OffsetDateTime::now_utc() + pause;
            let until = until.unix_timestamp_nanos() / 1_000_000;
            self.report.waiting_until = i64::try_from(until).ok();
            self.tell();
            let started = Instant::now();
            while let Some(left) = pause.checked_sub(started.elapsed())
                && !(self.stop)()
                && !self.client.is_offline()
            {
                thread::sleep(left.min(TICK));
            }
            self.report.waiting_until = None;
            self.tell();
        }
    }

    /// Whether the file has the size and the hash that were promised.
    fn is_whole(&self, offer: &Offer, path: &Path) -> Result<bool, PackError> {
        let mut file = File::open(path)?;
        let mut hash = Context::new(&SHA256);
        let mut size = 0;
        self.each_chunk(&mut file, &mut |bytes| {
            hash.update(bytes);
            size += bytes.len() as u64;
            Ok(())
        })?;
        Ok(size == offer.size && to_hex(hash.finish().as_ref()) == offer.sha256)
    }

    fn unpack(&self, offer: &Offer, from: &Path, to: &Path) -> Result<(), PackError> {
        // One byte more than was promised is enough to see that there are too many.
        let mut packed = zstd::Decoder::with_buffer(BufReader::new(File::open(from)?))?
            .take(offer.unpacked_size + 1);
        let mut file = File::create(to)?;
        self.each_chunk(&mut packed, &mut |bytes| file.write_all(bytes))?;
        file.sync_all()?;
        if file.metadata()?.len() != offer.unpacked_size {
            fs::remove_file(to)?;
            return Err(PackError::Damaged);
        }
        Ok(())
    }

    fn each_chunk(
        &self,
        from: &mut dyn Read,
        work: &mut dyn FnMut(&[u8]) -> io::Result<()>,
    ) -> Result<(), PackError> {
        let mut buffer = vec![0; CHUNK];
        loop {
            if (self.stop)() {
                return Err(PackError::Stopped);
            }
            match from.read(&mut buffer)? {
                0 => return Ok(()),
                n => work(&buffer[..n])?,
            }
        }
    }

    fn tell(&mut self) {
        (self.on_progress)(self.report);
    }
}

#[cfg(test)]
mod tests;
