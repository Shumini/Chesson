//! What kind of folder the player chose for the library (FR-DAT-09).

#[cfg(any(not(any(target_os = "linux", target_os = "macos")), test))]
use std::path::{Component, Prefix};
use std::{fs, io, path::Path};

/// What the folders of services that copy files between computers are called. Some add the name of an account. Google Drive
/// has a drive of its own on Windows, with a folder that is named in the language of the system.
const SYNCED: [&str; 27] = [
    "Box",
    "CloudStorage",
    "Drive condivisi",
    "Dropbox",
    "Geteilte Ablagen",
    "Google Drive",
    "GoogleDrive",
    "iCloud Drive",
    "iCloudDrive",
    "Il mio Drive",
    "MEGA",
    "Meine Ablage",
    "Meu Drive",
    "Mi unidad",
    "Mijn Drive",
    "Mobile Documents",
    "Mon Drive",
    "My Drive",
    "Nextcloud",
    "OneDrive",
    "ownCloud",
    "pCloud Drive",
    "Proton Drive",
    "Shared drives",
    "Unidades compartidas",
    "Мой диск",
    "マイドライブ",
];

/// Whether the folder looks like one that is copied to other computers.
pub(crate) fn is_synced(folder: &Path) -> bool {
    folder.components().any(|part| {
        let name = part.as_os_str().to_string_lossy().to_lowercase();
        SYNCED.iter().any(|synced| {
            let rest = name.strip_prefix(&synced.to_lowercase());
            rest.is_some_and(|rest| !rest.starts_with(char::is_alphanumeric))
        })
    })
}

/// Whether the folder, or the one that a link leads to, is on another computer.
///
/// # Errors
/// Fails if the folder isn't there, or if the system doesn't tell.
pub(crate) fn is_remote(folder: &Path) -> io::Result<bool> {
    let real = fs::canonicalize(folder)?;
    #[cfg(target_os = "linux")]
    let is_remote = is_remote_mount(&fs::read_to_string("/proc/self/mountinfo")?, &real);
    #[cfg(target_os = "macos")]
    let is_remote = {
        let mounts = std::process::Command::new("/sbin/mount").output()?;
        is_remote_volume(&String::from_utf8_lossy(&mounts.stdout), &real)
    };
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    let is_remote = is_share(&real);
    Ok(is_remote)
}

/// Whether the path starts with the name of another computer, which only paths of Windows do. A drive letter that stands
/// for a folder there has such a real path.
#[cfg(any(not(any(target_os = "linux", target_os = "macos")), test))]
fn is_share(real: &Path) -> bool {
    matches!(
        real.components().next(),
        Some(Component::Prefix(prefix))
            if matches!(prefix.kind(), Prefix::UNC(..) | Prefix::VerbatimUNC(..))
    )
}

/// The file systems of Linux whose files are on another computer.
#[cfg(any(target_os = "linux", test))]
const REMOTE: [&str; 19] = [
    "9p", "afs", "beegfs", "ceph", "cifs", "coda", "davfs", "gpfs", "lustre", "ncpfs", "nfs",
    "nfs4", "ocfs2", "orangefs", "prl_fs", "pvfs2", "smb3", "smbfs", "vboxsf",
];

/// Programs that show files of this computer in another way. All others that Linux calls `fuse` may fetch them from
/// anywhere, and new ones come out every year.
#[cfg(any(target_os = "linux", test))]
const LOCAL_FUSE: [&str; 11] = [
    "fuse.bcachefs",
    "fuse.bindfs",
    "fuse.cryfs",
    "fuse.encfs",
    "fuse.exfat",
    "fuse.fuse-overlayfs",
    "fuse.gocryptfs",
    "fuse.mergerfs",
    "fuse.ntfs",
    "fuse.ntfs-3g",
    "fuse.portal",
];

/// The same from what Linux says about its file systems. Each line has the folder in its fifth field, and the kind after a
/// dash.
#[cfg(any(target_os = "linux", test))]
fn is_remote_mount(mounts: &str, folder: &Path) -> bool {
    let mounts = mounts.lines().filter_map(|line| {
        let (place, kind) = line.split_once(" - ")?;
        let place = place.split(' ').nth(4)?;
        // Linux writes some characters as numbers.
        let place = [
            ("\\040", " "),
            ("\\011", "\t"),
            ("\\012", "\n"),
            ("\\134", "\\"),
        ]
        .iter()
        .fold(place.to_owned(), |place, (number, c)| {
            place.replace(number, c)
        });
        Some((place, kind.split(' ').next()?))
    });
    deepest(mounts, folder).is_some_and(|kind| {
        let is_program = kind == "fuse" || kind.starts_with("fuse.");
        REMOTE.contains(&kind) || (is_program && !LOCAL_FUSE.contains(&kind))
    })
}

/// The same from what `mount` says on a Mac, such as `//ann@server/share on /Volumes/share (smbfs, nodev)`. Its own drives
/// are `local`.
#[cfg(any(target_os = "macos", test))]
fn is_remote_volume(mounts: &str, folder: &Path) -> bool {
    let mounts = mounts.lines().filter_map(|line| {
        let (place, kind) = line.rsplit_once(" (")?;
        let (_, place) = place.split_once(" on ")?;
        Some((place.to_owned(), kind.trim_end_matches(')')))
    });
    deepest(mounts, folder).is_some_and(|kind| !kind.split(", ").any(|word| word == "local"))
}

/// What is said about the place that the folder is in. Of two at the same place, the later one hides the other.
#[cfg(any(target_os = "linux", target_os = "macos", test))]
fn deepest<'a>(places: impl Iterator<Item = (String, &'a str)>, folder: &Path) -> Option<&'a str> {
    places
        .filter(|(place, _)| folder.starts_with(place))
        .max_by_key(|(place, _)| Path::new(place).components().count())
        .map(|(_, kind)| kind)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Verifies: FR-DAT-09
    #[test]
    fn a_folder_of_a_cloud_service_is_known_by_its_name() {
        for folder in [
            "/home/ann/Dropbox/chess",
            "/home/ann/Dropbox (Personal)",
            "/Users/ann/Library/CloudStorage/GoogleDrive-ann@example.org/My Drive",
            "/Users/ann/Library/Mobile Documents/com~apple~CloudDocs",
            "/home/ann/OneDrive - Example",
            "/home/ann/nextcloud",
            "G:/My Drive/Chess",
        ] {
            assert!(is_synced(Path::new(folder)), "{folder}");
        }
        for folder in ["/home/ann/chess", "/home/ann/Boxing", "/media/ann/USB"] {
            assert!(!is_synced(Path::new(folder)), "{folder}");
        }
    }

    // Verifies: FR-DAT-09
    #[test]
    fn linux_says_which_folders_are_on_another_computer() {
        let mounts = "22 1 259:2 / / rw,relatime shared:1 - ext4 /dev/nvme0n1p2 rw\n\
            40 22 0:35 / /mnt/big\\040share rw - cifs //server/share rw\n\
            41 40 8:1 / /mnt/big\\040share/usb rw - vfat /dev/sda1 rw\n\
            42 22 0:36 / /home/ann/far rw - fuse.sshfs ann@server: rw\n\
            43 22 0:37 / /run/user/1000/kio-fuse-x rw - fuse.kio-fuse kio-fuse rw\n\
            44 22 8:17 / /media/ann/disk rw - fuseblk /dev/sdb1 rw\n\
            45 22 0:38 / /home/ann/private rw - fuse.gocryptfs /home/ann/.private rw\n";
        for (folder, remote) in [
            ("/home/ann", false),
            ("/home/ann/far/chess", true),
            ("/home/ann/farther", false),
            ("/home/ann/private", false),
            ("/media/ann/disk", false),
            ("/run/user/1000/kio-fuse-x/smb/server", true),
            ("/mnt/big share", true),
            ("/mnt/big share/usb/chess", false),
        ] {
            assert_eq!(
                is_remote_mount(mounts, Path::new(folder)),
                remote,
                "{folder}"
            );
        }
    }

    // Verifies: FR-DAT-09
    #[test]
    fn a_mac_says_which_volumes_are_on_another_computer() {
        let mounts = "/dev/disk3s1s1 on / (apfs, sealed, local, read-only, journaled)\n\
            /dev/disk3s5 on /System/Volumes/Data (apfs, local, journaled, nobrowse)\n\
            /dev/disk4s1 on /Volumes/USB (old) (msdos, local, nodev, nosuid)\n\
            //ann@server/share on /Volumes/share (smbfs, nodev, nosuid, mounted by ann)\n";
        for (folder, remote) in [
            ("/Users/ann", false),
            ("/Volumes/USB (old)/chess", false),
            ("/Volumes/share/chess", true),
        ] {
            assert_eq!(
                is_remote_volume(mounts, Path::new(folder)),
                remote,
                "{folder}"
            );
        }
    }

    #[test]
    fn a_folder_for_temporary_files_is_on_this_computer() {
        assert!(!is_remote(&std::env::temp_dir()).unwrap());
    }

    // Verifies: FR-DAT-09
    #[test]
    fn windows_says_it_in_the_path() {
        for (folder, remote) in [
            (r"\\?\UNC\server\share\chess", cfg!(windows)),
            (r"\\server\share\chess", cfg!(windows)),
            (r"\\?\C:\Users\ann", false),
            (r"C:\Users\ann", false),
        ] {
            assert_eq!(is_share(Path::new(folder)), remote, "{folder}");
        }
    }
}
