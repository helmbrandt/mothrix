// SPDX-License-Identifier: MPL-2.0

//! What each release brought: `CHANGELOG.md`, built into the program, as
//! the app's and the desktop GUI's "What's new" shows it. The file is
//! written for the releases' pages on GitHub, so the page's first
//! paragraph (which files the release has) is left out here.

/// The file as it was when this was built.
pub const TEXT: &str = include_str!("../../../CHANGELOG.md");

/// One release: its version and what it says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub version: String,
    pub lines: Vec<Line>,
}

/// A heading ("New", "Fixed"), a paragraph or an item of a list, its
/// Markdown inline (bold, code, links) as written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Line {
    Heading(String),
    Text(String),
    /// `depth`: 0 for an item of the list, 1 for one under it.
    Item {
        depth: u8,
        text: String,
    },
}

/// The releases of `text` (a CHANGELOG.md), newest first as written.
pub fn releases(text: &str) -> Vec<Release> {
    let mut all: Vec<Release> = Vec::new();
    // Whether a paragraph or item is open, which the next indented or
    // plain line goes on.
    let mut open = false;
    for raw in text.lines() {
        let line = raw.trim_end();
        if let Some(version) = line.strip_prefix("## ") {
            all.push(Release {
                version: version.trim().to_owned(),
                lines: Vec::new(),
            });
            open = false;
            continue;
        }
        // What comes before the first version is the file's own preface.
        let Some(release) = all.last_mut() else {
            continue;
        };
        let trimmed = line.trim_start();
        if trimmed.is_empty() {
            open = false;
        } else if let Some(heading) = line.strip_prefix("### ") {
            release.lines.push(Line::Heading(heading.trim().to_owned()));
            open = false;
        } else if let Some(text) = trimmed.strip_prefix("- ") {
            let indent = line.len() - trimmed.len();
            release.lines.push(Line::Item {
                depth: u8::from(indent >= 2),
                text: text.trim().to_owned(),
            });
            open = true;
        } else if open {
            if let Some(Line::Text(text) | Line::Item { text, .. }) = release.lines.last_mut() {
                text.push(' ');
                text.push_str(trimmed);
            }
        } else {
            release.lines.push(Line::Text(trimmed.to_owned()));
            open = true;
        }
    }
    for release in &mut all {
        // The page's first paragraph says which files the release has;
        // a release with nothing else keeps it.
        if matches!(release.lines.first(), Some(Line::Text(_))) && release.lines.len() > 1 {
            release.lines.remove(0);
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_release_is_its_lines_without_the_files_it_has() {
        let text = "# Changes\n\nPreface.\n\n## 0.2.1\n\nThe files: Linux\nand Windows.\n\n\
                    (0.2.0 was never released.)\n\n### Fixed\n\n- **One** thing,\n  wrapped.\n- Another:\n  - under it\n\n\
                    ## 0.1.0\n\nThe first release.\n";
        assert_eq!(
            releases(text),
            [
                Release {
                    version: "0.2.1".into(),
                    lines: vec![
                        Line::Text("(0.2.0 was never released.)".into()),
                        Line::Heading("Fixed".into()),
                        Line::Item {
                            depth: 0,
                            text: "**One** thing, wrapped.".into()
                        },
                        Line::Item {
                            depth: 0,
                            text: "Another:".into()
                        },
                        Line::Item {
                            depth: 1,
                            text: "under it".into()
                        },
                    ],
                },
                Release {
                    version: "0.1.0".into(),
                    lines: vec![Line::Text("The first release.".into())],
                },
            ]
        );
    }

    #[test]
    fn the_built_in_file_starts_with_this_version() {
        let all = releases(TEXT);
        assert_eq!(all[0].version, env!("CARGO_PKG_VERSION"));
        assert!(
            all.iter().all(|release| !release.lines.is_empty()),
            "{all:?}"
        );
    }
}
