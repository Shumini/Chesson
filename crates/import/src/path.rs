//! Writes a path so that it can be read back even when it isn't valid Unicode.

use std::{
    ffi::OsString,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum Written {
    Text(String),
    Raw(OsString),
}

pub(crate) fn serialize<S: Serializer>(path: &Path, serializer: S) -> Result<S::Ok, S::Error> {
    let raw = path.as_os_str();
    raw.to_str()
        .map_or_else(
            || Written::Raw(raw.to_owned()),
            |text| Written::Text(text.to_owned()),
        )
        .serialize(serializer)
}

pub(crate) fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<PathBuf, D::Error> {
    Ok(match Written::deserialize(deserializer)? {
        Written::Text(text) => text.into(),
        Written::Raw(raw) => raw.into(),
    })
}

#[cfg(test)]
mod tests {
    use crate::Source;

    #[test]
    fn paths_are_read_back() {
        let paths = [
            "/games/Müller.pgn".into(),
            #[cfg(unix)]
            {
                use std::os::unix::ffi::OsStringExt;
                std::ffi::OsString::from_vec(vec![b'a', 0xff]).into()
            },
        ];
        for path in paths {
            let source = Source::File(path);
            let json = serde_json::to_string(&source).unwrap();
            assert_eq!(serde_json::from_str::<Source>(&json).unwrap(), source);
        }
    }
}
