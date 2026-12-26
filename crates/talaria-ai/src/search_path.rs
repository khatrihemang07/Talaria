//! Where the tools are. An app opened from the Dock does not have the shell's `PATH`, so it is
//! asked from the login shell, once.

use std::ffi::OsStr;
use std::path::PathBuf;
use std::time::Instant;

use talaria_core::AiStop;

use crate::Config;
use crate::process::{self, Lines, Spec};

/// Printed around the variables, to skip whatever startup files print.
const MARK: &str = "__talaria_environment__";
/// The same words work in zsh, bash and fish, and `env` joins `PATH` with colons in all three.
const SCRIPT: &str = "echo __talaria_environment__; /usr/bin/env; echo __talaria_environment__";

#[derive(Default)]
struct Printed {
    inside: bool,
    path: Option<String>,
}

impl Lines for Printed {
    fn line(&mut self, line: &str) {
        // Startup files may leave text without a newline before the first mark.
        if line.ends_with(MARK) {
            self.inside = !self.inside;
        } else if self.inside
            && let Some(path) = line.strip_prefix("PATH=")
        {
            self.path = Some(path.to_owned());
        }
    }
}

pub(crate) fn search_path(config: &Config) -> Vec<PathBuf> {
    if let Some(folders) = &config.search_path {
        return folders.clone();
    }
    let inherited = config
        .environment
        .iter()
        .find(|(name, _)| name == "PATH")
        .map(|(_, value)| value.clone())
        .unwrap_or_default();
    let shell = from_shell(config).unwrap_or_default();
    let mut folders: Vec<PathBuf> = Vec::new();
    let usual = [
        config.home.join(".local/bin"),
        "/opt/homebrew/bin".into(),
        "/usr/local/bin".into(),
    ];
    for folder in std::env::split_paths(OsStr::new(&shell))
        .chain(std::env::split_paths(&inherited))
        .chain(usual)
    {
        if folder.is_absolute() && !folders.contains(&folder) {
            folders.push(folder);
        }
    }
    folders
}

fn from_shell(config: &Config) -> Option<String> {
    let shell = config
        .login_shell
        .clone()
        .or_else(|| {
            config
                .environment
                .iter()
                .find(|(name, value)| name == "SHELL" && !value.is_empty())
                .map(|(_, value)| PathBuf::from(value))
        })
        .or_else(|| {
            nix::unistd::User::from_uid(nix::unistd::Uid::current())
                .ok()
                .flatten()
                .map(|user| user.shell)
        })?;
    // Interactive first, since many set the PATH there; then without, if that gives nothing.
    ["-ilc", "-lc"].into_iter().find_map(|flags| {
        let spec = Spec {
            program: shell.clone(),
            args: vec![flags.into(), SCRIPT.into()],
            env: &config.environment,
            folder: Some(config.home.clone()).filter(|home| home.is_dir()),
            input: String::new(),
        };
        let deadline = Instant::now() + config.probe_timeout;
        let grace = config.kill_grace.min(std::time::Duration::from_millis(200));
        process::run(
            spec,
            Printed::default(),
            deadline,
            &AiStop::default(),
            grace,
        )
        .ok()?
        .out
        .path
    })
}
