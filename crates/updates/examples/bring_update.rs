//! Brings an installed copy of the app the update that a release has for it, from a server on this computer instead of
//! GitHub: `bring_update <folder of the release> <folder updates of the app> <target> <version of the app> <public key>`.
//! The next start of the app installs it. `tools/installers` tests updates with this.

use std::{env, error::Error, fs, path::Path};

use chesson_updates::{Asked, Key, ThisCopy, Updates, Version, testing::Shop};

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let [release, folder, target, version, key] = &arguments[..] else {
        return Err("five arguments are needed".into());
    };
    let copy = ThisCopy {
        version: Version::parse(version)?,
        target: Some(target.clone()),
        key: Key::new(key),
        needs_permission: false,
    };

    let shop = Shop::new();
    let offer = fs::read(Path::new(release).join("update.json"))?;
    let manifest: serde_json::Value = serde_json::from_slice(&offer)?;
    let url = manifest["platforms"][target]["url"].as_str();
    let file = url
        .and_then(|url| url.split_once("/releases/download/"))
        .ok_or("the release has nothing for this copy")?
        .1;
    let name = file.rsplit('/').next().unwrap_or_default();
    shop.put(file, &fs::read(Path::new(release).join(name))?);
    shop.put("updates/beta.json", &offer);

    let updates = Updates::new(folder.into(), copy);
    if updates.start().is_some() {
        return Err("an update waits already".into());
    }
    let client = shop.server.client_for_files();
    updates.look(Asked::ToDownload, &client, 0, &|| {});
    let state = updates.state();
    println!("{:?}", state.stage);
    match state.problem {
        Some(problem) => Err(problem.into()),
        None => Ok(()),
    }
}
