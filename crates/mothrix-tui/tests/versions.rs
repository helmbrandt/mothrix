// SPDX-License-Identifier: MPL-2.0

//! The release's version and the nsh version are written by hand in
//! several files. A release raises the one in `Cargo.toml`; this fails
//! until the others say the same.

use std::path::Path;

fn read(file: &str) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    std::fs::read_to_string(root.join(file)).unwrap_or_else(|error| panic!("{file}: {error}"))
}

#[test]
fn every_file_that_names_the_version_names_this_one() {
    let version = env!("CARGO_PKG_VERSION");
    for (file, line) in [
        ("docs/mothrix.1", format!("\"mothrix {version}\"")),
        ("packaging/arch/PKGBUILD", format!("pkgver={version}\n")),
        ("desktop/nsh.json", format!("\"version\": \"{version}\"")),
        ("ui/nsh.json", format!("\"version\": \"{version}\"")),
        ("CHANGELOG.md", format!("## {version}\n")),
    ] {
        assert!(
            read(file).contains(&line),
            "{file} does not say {line:?}: Cargo.toml's version is {version}"
        );
    }
}

#[test]
fn the_scripts_that_fetch_nsh_fetch_the_same_one() {
    let named = |file: &str| -> String {
        read(file)
            .lines()
            .find_map(|line| line.strip_prefix("version=v"))
            .unwrap_or_else(|| panic!("{file} names no nsh version"))
            .to_owned()
    };
    let nsh = named("dev/fetch-nsh.sh");
    assert_eq!(named("ios/fetch-nsh.sh"), nsh, "ios/fetch-nsh.sh");
    // The Mac's copy is started from the folder ios/fetch-nsh.sh
    // fetched into: dev/nsh-sync.sh names no version of its own, it
    // reads that script's.
    let sync = read("dev/nsh-sync.sh");
    assert!(
        sync.contains("nsh=$(sed -n 's/^version=v//p' ios/fetch-nsh.sh)"),
        "dev/nsh-sync.sh does not read the nsh version from ios/fetch-nsh.sh"
    );
    assert!(
        sync.contains("nsh-sdk/$nsh/"),
        "dev/nsh-sync.sh does not start the nsh of that version"
    );
    let own: Vec<&str> = sync
        .lines()
        .filter(|line| {
            let after = line.split("nsh-sdk/").skip(1);
            after
                .into_iter()
                .any(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))
        })
        .collect();
    assert!(
        own.is_empty(),
        "dev/nsh-sync.sh names an nsh itself: {own:?}"
    );
}
