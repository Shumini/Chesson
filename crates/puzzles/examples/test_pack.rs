//! Writes a pack of four puzzles into a folder, as it is once it is installed: `test_pack <folder>`. The end-to-end
//! tests start the app with it.

use std::{env, error::Error, fs, path::PathBuf};

use chesson_puzzles::{
    PackName,
    testing::{PUZZLES, VERSION, write_pack},
};

fn main() -> Result<(), Box<dyn Error>> {
    let folder = env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .ok_or("the folder is missing")?;
    fs::create_dir_all(&folder)?;
    let pack = PackName::Starter;
    let path = folder.join(format!("{pack}-{VERSION}.sqlite"));
    if path.exists() {
        fs::remove_file(&path)?;
    }
    write_pack(&path, pack, VERSION, &PUZZLES);
    Ok(())
}
