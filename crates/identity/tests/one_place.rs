//! The name of the app can only be changed in one place if the texts in the code don't have it.

#![allow(clippy::unwrap_used)]

use std::{fs, path::Path};

use chesson_identity::{IDENTIFIER, NAME, REPOSITORY};

/// Not the name of the app, whatever that will be.
const OTHER_THINGS: [&str; 3] = [
    // Part of what the signature of the list of puzzle packs is made from.
    "Chesson puzzle packs\\n",
    // Marks the analysis in an exported PGN file, so that importing the file finds it again.
    "ChessonAnalysis",
    // The author of the engine that tests play against.
    "id author Chesson tests",
];

/// The lines of a file that have one of the texts, without comments and tests.
fn lines_with<'a>(code: &'a str, texts: &[&str]) -> Vec<&'a str> {
    let shipped = code
        .split("#[cfg(test)]\nmod tests {")
        .next()
        .unwrap_or_default();
    let mut lines: Vec<&str> = shipped
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect();
    lines.retain(|line| {
        texts.iter().any(|text| line.contains(text))
            && !OTHER_THINGS.iter().any(|other| line.contains(other))
    });
    lines
}

fn search(folder: &Path, texts: &[&str], found: &mut Vec<String>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            search(&path, texts, found);
        } else if path.extension().is_some_and(|ending| ending == "rs")
            && path.file_name().is_some_and(|name| name != "tests.rs")
        {
            let code = fs::read_to_string(&path).unwrap();
            let lines = lines_with(&code, texts);
            found.extend(
                lines
                    .iter()
                    .map(|line| format!("{}: {line}", path.display())),
            );
        }
    }
}

#[test]
fn no_text_in_the_code_has_the_name_or_the_address() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let address = REPOSITORY.trim_start_matches("https://github.com/");
    let texts = [NAME, IDENTIFIER, address];
    let mut found = Vec::new();
    for entry in fs::read_dir(root.join("crates")).unwrap() {
        search(&entry.unwrap().path().join("src"), &texts, &mut found);
    }
    search(&root.join("apps/desktop/src"), &texts, &mut found);
    assert!(
        found.is_empty(),
        "use chesson_identity:\n{}",
        found.join("\n")
    );
}

#[test]
fn a_text_with_the_name_is_found() {
    let code = "// Chesson\nlet a = \"Chesson is open\";\nlet b = \"id author Chesson tests\";\n";
    assert_eq!(
        lines_with(code, &["Chesson"]),
        ["let a = \"Chesson is open\";"]
    );
}
