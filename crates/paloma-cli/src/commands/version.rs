//! `paloma version` and `paloma completion`: commands about the tool itself.
//!
//! The version carries the git commit the binary was built from (`build.rs`), because a
//! build of `main` with unreleased changes shares its crate version with the release.

use std::sync::LazyLock;

use clap::{Args, CommandFactory};
use clap_complete::Shell;
use serde_json::json;

use crate::app::App;
use crate::cli::Cli;
use crate::output::Output;

/// The commit this binary was built from, or empty when it wasn't built from a git checkout.
const COMMIT: &str = env!("PALOMA_COMMIT");

/// What `paloma --version` prints after the name: `0.1.1 (bdcb000)`.
pub(crate) static VERSION_LINE: LazyLock<String> =
    LazyLock::new(|| version_line(env!("CARGO_PKG_VERSION"), COMMIT));

fn version_line(version: &str, commit: &str) -> String {
    if commit.is_empty() {
        version.to_owned()
    } else {
        format!("{version} ({commit})")
    }
}

pub fn version(app: &App) {
    let mut body = json!({
        "paloma": env!("CARGO_PKG_VERSION"),
        "api_version_default": paloma_graph::DEFAULT_API_VERSION,
    });
    if !COMMIT.is_empty() {
        body["commit"] = json!(COMMIT);
    }
    // `-q` prints the bare crate version, so scripts that compare versions keep working.
    app.out
        .emit(&Output::new(body).id(Some(env!("CARGO_PKG_VERSION").to_owned())));
}

#[derive(Debug, Args)]
pub struct Completion {
    /// Target shell.
    #[arg(value_enum)]
    shell: Shell,
}

impl Completion {
    pub fn run(&self, app: &App) {
        let mut buf = Vec::new();
        clap_complete::generate(self.shell, &mut Cli::command(), "paloma", &mut buf);
        app.out.stdout(&String::from_utf8_lossy(&buf));
    }
}

#[cfg(test)]
mod tests {
    use super::version_line;

    #[test]
    fn the_version_line_names_the_commit_when_known() {
        assert_eq!(version_line("0.1.1", "bdcb000"), "0.1.1 (bdcb000)");
        assert_eq!(
            version_line("0.1.1", "bdcb000-dirty"),
            "0.1.1 (bdcb000-dirty)"
        );
    }

    #[test]
    fn the_version_line_is_the_bare_version_without_a_commit() {
        assert_eq!(version_line("0.1.1", ""), "0.1.1");
    }
}
