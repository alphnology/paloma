//! Embeds the git commit a binary was built from, so `paloma version` can tell a build of
//! `main` with unreleased changes from the release that shares its crate version.
//!
//! Sets `PALOMA_COMMIT` to the short sha, with `-dirty` when tracked files differ from
//! `HEAD`, or to an empty string when there is no git checkout (a source archive) or git
//! fails. A packager can pin the value by setting `PALOMA_COMMIT` in the environment.

use std::path::Path;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-env-changed=PALOMA_COMMIT");
    let commit = match std::env::var("PALOMA_COMMIT") {
        Ok(pinned) => pinned,
        Err(_) => {
            watch_head();
            git_commit().unwrap_or_default()
        }
    };
    println!("cargo:rustc-env=PALOMA_COMMIT={commit}");
}

/// The short sha of `HEAD`, with `-dirty` when tracked files have changes.
fn git_commit() -> Option<String> {
    let sha = git(&["rev-parse", "--short", "HEAD"])?;
    let clean = Command::new("git")
        .args(["diff", "--quiet", "HEAD"])
        .status()
        .ok()?
        .success();
    Some(if clean { sha } else { format!("{sha}-dirty") })
}

/// Reruns this script after a commit, a checkout, or a change git records in its index
/// (`git add`, a stash, a checkout of files), not on every build. An edit git hasn't seen yet
/// shows up as `-dirty` on the next of those. Paths come from git because a linked worktree
/// keeps its `HEAD` outside `<repo>/.git`.
fn watch_head() {
    let mut paths = vec![
        "HEAD".to_owned(),
        "index".to_owned(),
        "packed-refs".to_owned(),
    ];
    // Detached, HEAD holds the sha itself; otherwise the branch's ref moves on a commit.
    paths.extend(git(&["symbolic-ref", "-q", "HEAD"]));
    for name in paths {
        // A missing path would make cargo rerun this on every build.
        if let Some(path) = git(&["rev-parse", "--git-path", &name])
            && Path::new(&path).exists()
        {
            println!("cargo:rerun-if-changed={path}");
        }
    }
}

/// Runs git and returns its trimmed stdout, or `None` when git is missing or fails.
fn git(args: &[&str]) -> Option<String> {
    let out = Command::new("git").args(args).output().ok()?;
    let text = String::from_utf8(out.stdout).ok()?;
    let text = text.trim();
    (out.status.success() && !text.is_empty()).then(|| text.to_owned())
}
