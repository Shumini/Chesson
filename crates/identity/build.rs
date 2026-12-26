//! Hands the name and the identifier of the app from the configuration of its installers to the code.

use std::{error::Error, fs};

const CONFIG: &str = "../../apps/desktop/tauri.conf.json";

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo::rerun-if-changed={CONFIG}");
    let config: serde_json::Value = serde_json::from_slice(&fs::read(CONFIG)?)?;
    for (key, variable) in [
        ("productName", "APP_NAME"),
        ("identifier", "APP_IDENTIFIER"),
    ] {
        let value = config[key]
            .as_str()
            .ok_or_else(|| format!("{CONFIG} has no {key}"))?;
        println!("cargo::rustc-env={variable}={value}");
    }
    Ok(())
}
