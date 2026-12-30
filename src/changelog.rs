//! Finds what is new in a Markdown changelog. Pure text, no Git and no output.

use std::collections::HashSet;

struct Section<'a> {
    version: &'a str,
    lines: Vec<&'a str>,
}

/// Whether a file at the root of a repository is its changelog.
pub fn is_changelog(file: &str) -> bool {
    let name = file.to_lowercase();
    let name = name.strip_suffix(".md").unwrap_or(&name).replace(['-', '_'], "");
    ["changelog", "changes", "history"].contains(&name.as_str())
}

/// The release sections of `remote` whose version is not in `local`, as written there.
/// Without a local changelog to compare with, only the latest release.
pub fn new_sections(local: Option<&str>, remote: &str) -> String {
    let known = local.map(|text| sections(text).iter().map(|s| s.version).collect::<HashSet<_>>());
    let mut lines = Vec::new();
    for section in sections(remote) {
        if known.as_ref().is_some_and(|versions| versions.contains(section.version)) {
            continue;
        }
        lines.extend(section.lines);
        if known.is_none() {
            break;
        }
    }
    lines.join("\n").trim_end().to_string()
}

/// Every release: a heading with a version number, up to the next heading of its level or above.
/// The first such heading sets the level of all, so "### Needs Node 20.1" is not a release.
fn sections(text: &str) -> Vec<Section<'_>> {
    let mut found: Vec<Section> = Vec::new();
    let mut release_level = None;
    let mut inside = false;
    let mut fenced = false;
    for line in text.lines().map(str::trim_end) {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        }
        if let Some(level) = heading_level(line).filter(|_| !fenced) {
            let version = version_in(line).filter(|_| release_level.is_none_or(|release| release == level));
            if let Some(version) = version {
                release_level = Some(level);
                inside = true;
                found.push(Section { version, lines: Vec::new() });
            } else if release_level.is_some_and(|release| level <= release) {
                inside = false;
            }
        }
        if let Some(section) = found.last_mut().filter(|_| inside) {
            section.lines.push(line);
        }
    }
    found
}

fn heading_level(line: &str) -> Option<usize> {
    let level = line.bytes().take_while(|b| *b == b'#').count();
    (level > 0 && line[level..].starts_with(' ')).then_some(level)
}

/// The first "1.2" or longer in a heading, with any suffix ("1.2.0-beta.1") and without a "v".
fn version_in(heading: &str) -> Option<&str> {
    heading.split(|c: char| !(c.is_ascii_alphanumeric() || ".+-".contains(c))).find_map(|word| {
        let word = word.strip_prefix(['v', 'V']).unwrap_or(word).trim_end_matches('.');
        let mut parts = word.split('.');
        let is_number = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
        let major = parts.next().is_some_and(is_number);
        let minor = parts.next().is_some_and(|part| part.starts_with(|c: char| c.is_ascii_digit()));
        (major && minor).then_some(word)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_versions_from_headings() {
        let cases = [
            ("## [v3.51.2] - 2026-12-27", Some("3.51.2")),
            ("## 0.24.0 (2026-12-21)", Some("0.24.0")),
            ("### Version 1.9.0", Some("1.9.0")),
            ("## 2.0.0-beta.1", Some("2.0.0-beta.1")),
            ("## [Unreleased]", None),
            ("## 2026-12-27", None),
        ];
        for (heading, version) in cases {
            assert_eq!(version_in(heading), version, "{heading}");
        }
    }

    #[test]
    fn returns_only_the_missing_releases() {
        let local = "# Changelog\n\n## [Unreleased]\n\n## [1.0.0]\n- first\n";
        let remote = "# Changelog\n\n## [Unreleased]\n- soon\n\n## [1.2.0]\n\n### Needs Node 20.1\n- c\n\n\
                      ## [1.1.0]\n```\n# 9.9 comment\n```\n\n## [1.0.0]\n- first\n\n## Links\nx\n";
        let expected = "## [1.2.0]\n\n### Needs Node 20.1\n- c\n\n## [1.1.0]\n```\n# 9.9 comment\n```";
        assert_eq!(new_sections(Some(local), remote), expected);
        assert_eq!(new_sections(Some(remote), remote), "");
        assert_eq!(new_sections(None, remote), "## [1.2.0]\n\n### Needs Node 20.1\n- c");
    }

    #[test]
    fn recognizes_changelog_files() {
        for file in ["CHANGELOG.md", "change_log.md", "Changes", "HISTORY.md"] {
            assert!(is_changelog(file), "{file}");
        }
        assert!(!is_changelog("changelog.py"));
    }
}
