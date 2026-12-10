//! #6360: the README and the install page lead a new user who is not a
//! developer to the one file for their system. Provenance: our own docs
//! convention; file names come from scripts/package-*.sh.
//!
//! Gate map (#6360): covers README.md and
//! site/content/guide/getting-started/install.md.

use std::fs;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(rel: &str) -> String {
    let text = fs::read_to_string(root().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"));
    text.replace("\r\n", "\n")
}

/// The text with every run of white space (a wrapped line included) as one space.
fn flat(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn pos(text: &str, needle: &str) -> usize {
    text.find(needle)
        .unwrap_or_else(|| panic!("missing text: {needle}"))
}

const INSTALL: &str = "site/content/guide/getting-started/install.md";

#[test]
fn install_page_starts_with_which_file_and_ends_with_next_step() {
    let t = read(INSTALL);
    let which = pos(&t, "## Which file do I download");
    assert!(which < pos(&t, "\n## Windows"));
    assert!(which < pos(&t, "\n## Linux"));
    let last = t.trim_end().lines().last().unwrap_or("");
    assert!(last.contains("Next: your first part"), "last line: {last}");
    assert!(last.contains("@/guide/getting-started/first-run.md"));
}

#[test]
fn install_page_has_per_system_warnings_and_every_old_format() {
    let t = flat(&read(INSTALL));
    for item in [
        "SmartScreen",
        "More info",
        "Run anyway",
        "Open Anyway",
        "You do not need a GitHub account",
        "Apple Silicon",
        "Properties",
        "snap install --dangerous",
        "flatpak install --user",
        "makepkg -si",
        "TESTING.md",
    ] {
        assert!(t.contains(item), "install page lacks: {item}");
    }
}

#[test]
fn readme_download_block_is_above_what_it_does() {
    let t = flat(&read("README.md"));
    let what = pos(&t, "## What it does");
    for item in [
        "releases/latest",
        "-setup.exe",
        "macos-arm64.dmg",
        ".AppImage",
        "pre-1.0",
        "dry-run",
        "## Download",
    ] {
        assert!(pos(&t, item) < what, "README: {item} must be above the features");
    }
    assert!(pos(&t, "## For developers") < pos(&t, "cargo build --release -p camcraft-ui"));
}
