//! Derives the next FerritePLC release version from conventional commits.
//!
//! Kept free of dependencies and of git library bindings: the binary only shells out
//! to `git` and everything testable lives in [`evaluate`], which takes plain strings.

use std::fmt;

/// Bump kind chosen for a release.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bump {
    None,
    Patch,
    Minor,
    Major,
}

impl Bump {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Patch => "patch",
            Self::Minor => "minor",
            Self::Major => "major",
        }
    }

    fn parse_kind(text: &str) -> Option<Self> {
        match text {
            "none" | "skip" => Some(Self::None),
            "patch" => Some(Self::Patch),
            "minor" => Some(Self::Minor),
            "major" => Some(Self::Major),
            _ => None,
        }
    }

    fn apply(self, version: Version) -> Version {
        match self {
            Self::None => version,
            Self::Patch => version.bump_patch(),
            Self::Minor => version.bump_minor(),
            Self::Major => version.bump_major(),
        }
    }

    /// Ranks used to keep "at least this bump" semantics between overrides and commits.
    fn rank(self) -> u8 {
        match self {
            Self::None => 0,
            Self::Patch => 1,
            Self::Minor => 2,
            Self::Major => 3,
        }
    }
}

/// `MAJOR.MINOR.PATCH`, no pre-release or build metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
}

impl Version {
    pub const ZERO: Self = Self {
        major: 0,
        minor: 0,
        patch: 0,
    };

    /// Parses `0.2.0`, `v0.2.0`, and the shorthand tag `v0.1` (read as `0.1.0`).
    /// Pre-release/build suffixes are dropped from the numeric part.
    pub fn parse(raw: &str) -> Option<Self> {
        let text = raw.trim();
        let text = text.strip_prefix('v').unwrap_or(text);
        let numeric = text
            .split(['-', '+'])
            .next()
            .filter(|part| !part.is_empty())?;
        let mut parts = numeric.split('.');
        let major = parts.next()?.parse().ok()?;
        let minor = parts.next().map_or(Some(0), |p| p.parse().ok())?;
        let patch = parts.next().map_or(Some(0), |p| p.parse().ok())?;
        if parts.next().is_some() {
            return None;
        }
        Some(Self {
            major,
            minor,
            patch,
        })
    }

    pub fn bump_patch(self) -> Self {
        Self {
            patch: self.patch.saturating_add(1),
            ..self
        }
    }

    pub fn bump_minor(self) -> Self {
        Self {
            minor: self.minor.saturating_add(1),
            patch: 0,
            ..self
        }
    }

    pub fn bump_major(self) -> Self {
        Self {
            major: self.major.saturating_add(1),
            minor: 0,
            patch: 0,
        }
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// Outcome of evaluating a release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    /// Step actually applied. `None` means "hold": no tag, no build.
    pub bump: Bump,
    pub version: Version,
}

impl Release {
    pub fn tag(&self) -> String {
        format!("v{}", self.version)
    }

    /// One-line JSON, hand-rolled so the binary needs no dependencies.
    pub fn to_json(&self) -> String {
        format!(
            "{{\"bump\":\"{}\",\"version\":\"{}\",\"tag\":\"{}\"}}",
            self.bump.as_str(),
            self.version,
            self.tag()
        )
    }
}

/// Everything [`evaluate`] needs to know, already extracted from git.
#[derive(Debug, Default, Clone)]
pub struct ReleaseInputs {
    /// Commit messages in `<baseline tag>..<release commit>`, newest first. The first
    /// entry is the release commit itself and is where skip/override footers are read.
    pub commits: Vec<String>,
    /// All tag names (`git tag --merged <ref>`); unparseable ones are ignored.
    pub tags: Vec<String>,
}

const SKIP_MARKER: &str = "[skip release]";
const OVERRIDE_PREFIX: &str = "release:";

/// Highest version among `tags`, or `Version::ZERO` when none parse.
pub fn baseline(tags: &[String]) -> Version {
    tags.iter()
        .filter_map(|tag| Version::parse(tag))
        .max()
        .unwrap_or(Version::ZERO)
}

/// Reads `release:...` footers from `message`, last one wins.
pub fn override_from(message: &str) -> Option<String> {
    message
        .lines()
        .filter_map(|line| line.trim().strip_prefix(OVERRIDE_PREFIX))
        .filter(|rest| !rest.trim().is_empty())
        .map(|rest| rest.trim().trim_end_matches('.').to_string())
        .next_back()
}

/// Conventional commit type of `message` (`feat`, `fix`, `chore`, ...), if any.
fn conventional_type(message: &str) -> Option<&str> {
    let subject = message.lines().next()?.trim();
    let (header, _) = subject.split_once(':')?;
    let kind = header.trim_end_matches('!');
    let valid = !kind.is_empty()
        && kind
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '(' || c == ')' || c == '-');
    valid.then_some(kind.split('(').next().unwrap_or(kind))
}

fn is_breaking(message: &str) -> bool {
    let subject = message.lines().next().unwrap_or("").trim();
    let bang = subject
        .split_once(':')
        .map(|(header, _)| header.ends_with('!'))
        .unwrap_or(false);
    bang || message.contains("BREAKING CHANGE") || message.contains("BREAKING-CHANGE")
}

/// Bump requested by one commit message, before the pre-1.0 rules are applied.
pub fn bump_for_commit(message: &str) -> Bump {
    match (conventional_type(message), is_breaking(message)) {
        // A breaking change asks for a major; below 1.0 it takes the minor step.
        (_, true) => Bump::Major,
        (Some("feat"), false) => Bump::Minor,
        // Non-conventional merges (GitHub's default "Merge pull request ...") still
        // ship binaries, so everything else counts as a patch.
        _ => Bump::Patch,
    }
}

/// Folds a requested bump through the pre-1.0 rule: below 1.0 a feature or breaking
/// release advances the minor line, past 1.0 a feature is a major.
fn resolve_bump(base: Version, bump: Bump) -> Bump {
    match (bump, base.major) {
        (Bump::Minor | Bump::Major, 0) => Bump::Minor,
        (Bump::Minor, _) => Bump::Major,
        (other, _) => other,
    }
}

/// Step between two versions, for describing an explicit override.
fn bump_between(base: Version, version: Version) -> Bump {
    if version.major > base.major {
        Bump::Major
    } else if version.minor > base.minor {
        Bump::Minor
    } else if version.patch > base.patch {
        Bump::Patch
    } else {
        Bump::None
    }
}

/// `true` when the commit asks to hold the release: the subject ends with the
/// marker, or a line is exactly the marker (a footer). Prose that merely mentions
/// it inside a body must not suppress a release.
fn has_skip_marker(message: &str) -> bool {
    let mut lines = message.lines();
    if let Some(subject) = lines.next() {
        if subject.trim().ends_with(SKIP_MARKER) {
            return true;
        }
    }
    lines.any(|line| line.trim() == SKIP_MARKER)
}

/// Computes the release for the given inputs.
pub fn evaluate(inputs: &ReleaseInputs) -> Release {
    let base = baseline(&inputs.tags);
    let release_message = inputs.commits.first().map(String::as_str).unwrap_or("");

    if has_skip_marker(release_message) {
        return Release {
            bump: Bump::None,
            version: base,
        };
    }

    // Explicit overrides are taken literally: the human asked for exactly this.
    if let Some(forced) = override_from(release_message) {
        if let Some(version) = Version::parse(&forced) {
            // Never downgrade: a stale or mistyped version still ships a patch.
            let version = version.max(base.bump_patch());
            return Release {
                bump: bump_between(base, version),
                version,
            };
        }
        if let Some(kind) = Bump::parse_kind(&forced) {
            return Release {
                bump: kind,
                version: kind.apply(base),
            };
        }
    }

    let requested = inputs
        .commits
        .iter()
        .map(|message| bump_for_commit(message))
        .fold(Bump::None, |acc, next| {
            if next.rank() > acc.rank() {
                next
            } else {
                acc
            }
        });
    // A merge with nothing conventional in it still ships binaries.
    let requested = if requested == Bump::None {
        Bump::Patch
    } else {
        requested
    };

    let bump = resolve_bump(base, requested);
    Release {
        bump,
        version: bump.apply(base),
    }
}

/// Rewrites `[workspace.package] version = "..."` in a `Cargo.toml`, preserving every
/// other byte.
pub fn rewrite_workspace_version(manifest: &str, version: &Version) -> Option<String> {
    let mut out = String::with_capacity(manifest.len() + 8);
    let mut in_section = false;
    let mut replaced = false;

    for line in manifest.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            in_section = trimmed == "[workspace.package]";
            out.push_str(line);
            out.push('\n');
            continue;
        }
        if in_section && !replaced && trimmed.starts_with("version") {
            if let Some(eq) = line.find('=') {
                out.push_str(&line[..=eq]);
                out.push_str(&format!(" \"{version}\""));
                out.push('\n');
                replaced = true;
                continue;
            }
        }
        out.push_str(line);
        out.push('\n');
    }

    replaced.then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tags(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_string()).collect()
    }

    fn input(commits: &[&str], tag_names: &[&str]) -> ReleaseInputs {
        ReleaseInputs {
            commits: commits.iter().map(|c| (*c).to_string()).collect(),
            tags: tags(tag_names),
        }
    }

    #[test]
    fn parses_shorthand_and_prefixed_versions() {
        assert_eq!(
            Version::parse("v0.1"),
            Some(Version {
                major: 0,
                minor: 1,
                patch: 0
            })
        );
        assert_eq!(
            Version::parse("0.2.0"),
            Some(Version {
                major: 0,
                minor: 2,
                patch: 0
            })
        );
        assert_eq!(
            Version::parse("v1.2.3-rc.1"),
            Some(Version {
                major: 1,
                minor: 2,
                patch: 3
            })
        );
        assert_eq!(Version::parse("nightly"), None);
        assert_eq!(Version::parse("1.2.3.4"), None);
    }

    #[test]
    fn baseline_ignores_unparseable_tags() {
        assert_eq!(
            baseline(&tags(&["v0.1", "nightly", "v0.3.1"])),
            Version {
                major: 0,
                minor: 3,
                patch: 1
            }
        );
        assert_eq!(baseline(&tags(&[])), Version::ZERO);
    }

    #[test]
    fn first_release_without_reachable_tag_is_0_1_0() {
        // Current repo state before the first devel -> main merge.
        let release = evaluate(&input(&["feat(studio): first merge"], &[]));
        assert_eq!(
            release.version,
            Version {
                major: 0,
                minor: 1,
                patch: 0
            }
        );
        assert_eq!(release.tag(), "v0.1.0");
    }

    #[test]
    fn first_release_with_v0_1_reachable_is_0_2_0() {
        // After the first merge, v0.1 becomes an ancestor of main.
        let release = evaluate(&input(&["feat(studio): first merge"], &["v0.1"]));
        assert_eq!(release.bump, Bump::Minor);
        assert_eq!(release.tag(), "v0.2.0");
    }

    #[test]
    fn fix_only_merge_is_a_patch() {
        let release = evaluate(&input(
            &[
                "Merge branch 'devel' into main",
                "fix(core): bound the queue",
            ],
            &["v0.2.0"],
        ));
        assert_eq!(release.tag(), "v0.2.1");
    }

    #[test]
    fn merge_commit_without_conventional_commits_still_releases_a_patch() {
        let release = evaluate(&input(
            &["Merge pull request #42 from zizeo/devel", "chore: tidy"],
            &["v0.2.0"],
        ));
        assert_eq!(release.tag(), "v0.2.1");
    }

    #[test]
    fn skip_marker_holds_the_release() {
        let release = evaluate(&input(
            &["chore(release): v0.3.0 [skip release]", "feat: big thing"],
            &["v0.2.0"],
        ));
        assert_eq!(release.bump, Bump::None);
        assert_eq!(release.tag(), "v0.2.0");
    }

    #[test]
    fn skip_marker_as_its_own_footer_holds_the_release() {
        let release = evaluate(&input(
            &["docs: describe the release workflow\n\n[skip release]\n"],
            &["v0.2.0"],
        ));
        assert_eq!(release.bump, Bump::None);
    }

    #[test]
    fn mentioning_the_skip_marker_in_prose_does_not_hold() {
        // Commit bodies that document `[skip release]` must not suppress releases.
        let release = evaluate(&input(
            &[
                "feat(ci): release on merge\n\n  `[skip release]` holds a release.\n",
                "fix: something",
            ],
            &["v0.2.0"],
        ));
        assert_eq!(release.bump, Bump::Minor);
        assert_eq!(release.tag(), "v0.3.0");
    }

    #[test]
    fn explicit_version_overrides_commits() {
        let release = evaluate(&input(
            &[
                "Merge branch 'devel' into main\n\nrelease:v0.9.0\n",
                "feat: big thing",
            ],
            &["v0.2.0"],
        ));
        assert_eq!(release.tag(), "v0.9.0");
    }

    #[test]
    fn explicit_bump_kind_is_honoured() {
        let minor = evaluate(&input(
            &["Merge branch 'devel'\n\nrelease:minor", "fix: only a fix"],
            &["v1.0.0"],
        ));
        assert_eq!(minor.tag(), "v1.1.0");

        let patch = evaluate(&input(
            &["Merge branch 'devel'\n\nrelease:patch", "feat: new thing"],
            &["v1.0.0"],
        ));
        assert_eq!(patch.tag(), "v1.0.1");
    }

    #[test]
    fn feat_is_major_once_1_0_is_reached() {
        let release = evaluate(&input(&["feat: new thing"], &["v1.2.3"]));
        assert_eq!(release.bump, Bump::Major);
        assert_eq!(release.tag(), "v2.0.0");
    }

    #[test]
    fn breaking_change_headline_steps_the_minor_before_1_0() {
        let release = evaluate(&input(&["feat(core)!: drop old API"], &["v0.2.0"]));
        assert_eq!(release.bump, Bump::Minor);
        assert_eq!(release.tag(), "v0.3.0");
    }

    #[test]
    fn json_is_single_line() {
        let release = evaluate(&input(&["feat: x"], &["v0.1"]));
        assert_eq!(
            release.to_json(),
            "{\"bump\":\"minor\",\"version\":\"0.2.0\",\"tag\":\"v0.2.0\"}"
        );
    }

    #[test]
    fn rewrites_only_the_workspace_version_line() {
        let manifest = "[workspace.package]\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[profile.release]\nversion = \"ignored\"\n";
        let out = rewrite_workspace_version(
            manifest,
            &Version {
                major: 0,
                minor: 2,
                patch: 0,
            },
        )
        .expect("section present");
        assert!(out.contains("version = \"0.2.0\""));
        assert!(out.contains("version = \"ignored\""));
        assert!(out.contains("edition = \"2024\""));
    }

    #[test]
    fn missing_workspace_section_is_reported() {
        assert_eq!(
            rewrite_workspace_version("[package]\nversion = \"1.0.0\"\n", &Version::ZERO),
            None
        );
    }
}
