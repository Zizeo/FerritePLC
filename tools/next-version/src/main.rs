//! CLI wrapper: reads release inputs from git and prints the derived release.

use std::process::Command;

use ferrite_next_version::{baseline, evaluate, rewrite_workspace_version, ReleaseInputs, Version};

fn git(args: &[&str]) -> Option<String> {
    let output = Command::new("git").args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&output.stdout).to_string())
}

fn collect_inputs(reference: &str) -> ReleaseInputs {
    let tags: Vec<String> = git(&["tag", "--merged", reference])
        .unwrap_or_default()
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(str::to_string)
        .collect();

    let base = baseline(&tags);
    let has_base_tag =
        base != Version::ZERO && tags.iter().any(|tag| Version::parse(tag) == Some(base));
    let range = if has_base_tag {
        format!("v{base}..{reference}")
    } else {
        reference.to_string()
    };

    // Bodies, separated by NUL so multi-line messages survive; `--reverse` gives
    // oldest-first, then we flip so index 0 is the release commit.
    let log = git(&["log", "--format=%B%x00", "--reverse", &range])
        .or_else(|| git(&["log", "--format=%B%x00", "--reverse", reference]))
        .unwrap_or_default();

    let mut commits: Vec<String> = log
        .split('\0')
        .map(|chunk| chunk.trim_matches('\n').to_string())
        .filter(|chunk| !chunk.is_empty())
        .collect();
    commits.reverse();

    // The pushed commit is always the one whose footer decides skip/override, and it
    // is missing from the range when it already carries the baseline tag (the bump
    // commit from a previous run). That case must yield `none`, not one patch higher.
    if let Some(head) = git(&["log", "-1", "--format=%B", reference]) {
        let head = head.trim_matches('\n').to_string();
        if head.is_empty() {
            commits.clear();
        } else if commits.first() != Some(&head) {
            commits.insert(0, head);
        }
    }

    ReleaseInputs { commits, tags }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let mut reference = String::from("HEAD");
    let mut write_manifest: Option<String> = None;

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--from-ref" => {
                if let Some(value) = args.next() {
                    reference = value;
                }
            }
            "--write" => write_manifest = args.next(),
            _ => {}
        }
    }

    let release = evaluate(&collect_inputs(&reference));

    if let Some(path) = write_manifest {
        let manifest = std::fs::read_to_string(&path).unwrap_or_default();
        let written = rewrite_workspace_version(&manifest, &release.version)
            .map(|updated| std::fs::write(&path, updated).is_ok())
            .unwrap_or(false);
        if !written {
            eprintln!("ferrite-next-version: could not rewrite {path}");
            std::process::exit(1);
        }
    }

    println!("{}", release.to_json());
}
