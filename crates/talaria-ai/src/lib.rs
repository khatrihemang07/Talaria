//! Reaches AI for the engine: command-line tools and `OpenAI`-compatible endpoints.
//!
//! [`Runner`] is the whole interface, used through [`talaria_core::AiRunner`].

mod address;
mod endpoint;
mod error;
mod keys;
mod prices;
mod process;
mod search_path;
mod tools;
mod transcript;

use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;

use talaria_core::{
    AiAnswer, AiFound, AiReport, AiRequest, AiRunner, AiStop, AiTarget, AiTool, AppError,
};

use crate::keys::Keys;

/// How the runner reaches the world. Only tests change the defaults.
struct Config {
    /// Where to look for tools, instead of the login shell's `PATH`.
    search_path: Option<Vec<PathBuf>>,
    home: PathBuf,
    /// The variables tools inherit, before cleaning.
    environment: Vec<(OsString, OsString)>,
    login_shell: Option<PathBuf>,
    kill_grace: Duration,
    probe_timeout: Duration,
    /// A certificate to trust instead of the built-in roots.
    trust: Option<Vec<u8>>,
}

/// Reaches AI and keeps the keys.
pub struct Runner {
    keys: Keys,
    tools: bool,
    config: Config,
    path: OnceLock<Vec<PathBuf>>,
}

impl Runner {
    /// For the Mac: command-line tools and endpoints. Keys are kept in `keys_dir`.
    pub fn new(keys_dir: PathBuf) -> Self {
        let environment: Vec<_> = std::env::vars_os().collect();
        Self {
            keys: Keys::new(keys_dir),
            tools: !cfg!(target_os = "android"),
            config: Config {
                search_path: None,
                home: std::env::var_os("HOME")
                    .map(PathBuf::from)
                    .unwrap_or_default(),
                environment,
                login_shell: None,
                // Less than the engine waits at quit, so nothing outlives Talaria.
                kill_grace: Duration::from_secs(3),
                // Once for the shell and once for the tools, within the ten seconds a paired device
                // waits for an answer.
                probe_timeout: Duration::from_secs(4),
                trust: None,
            },
            path: OnceLock::new(),
        }
    }

    /// For a phone, which cannot run command-line tools.
    pub fn endpoints_only(keys_dir: PathBuf) -> Self {
        Self {
            tools: false,
            ..Self::new(keys_dir)
        }
    }

    /// For tests: look for tools only in these folders.
    #[must_use]
    pub fn search_path(mut self, folders: Vec<PathBuf>) -> Self {
        self.config.search_path = Some(folders);
        self.path = OnceLock::new();
        self
    }

    /// For tests: the home folder `~` stands for.
    #[must_use]
    pub fn home(mut self, home: PathBuf) -> Self {
        self.config.home = home;
        self
    }

    /// For tests: the variables tools inherit, instead of this process's.
    #[must_use]
    pub fn environment(
        mut self,
        variables: impl IntoIterator<Item = (impl Into<OsString>, impl Into<OsString>)>,
    ) -> Self {
        self.config.environment = variables
            .into_iter()
            .map(|(name, value)| (name.into(), value.into()))
            .collect();
        self
    }

    /// For tests: the shell asked for the `PATH`.
    #[must_use]
    pub fn login_shell(mut self, shell: PathBuf) -> Self {
        self.config.login_shell = Some(shell);
        self
    }

    /// For tests: how long a tool has to leave before it is killed.
    #[must_use]
    pub fn kill_grace(mut self, grace: Duration) -> Self {
        self.config.kill_grace = grace;
        self
    }

    /// For tests: how long a status command or the shell may take.
    #[must_use]
    pub fn probe_timeout(mut self, limit: Duration) -> Self {
        self.config.probe_timeout = limit;
        self
    }

    /// For tests: trust only this certificate (DER) for `https`.
    #[must_use]
    pub fn trust(mut self, certificate: Vec<u8>) -> Self {
        self.config.trust = Some(certificate);
        self
    }

    fn path(&self) -> &[PathBuf] {
        self.path
            .get_or_init(|| search_path::search_path(&self.config))
    }

    fn check_tool(
        &self,
        tool: AiTool,
        model: Option<&str>,
        token_file: Option<&str>,
    ) -> Result<AiTarget, AppError> {
        if !self.tools {
            return Err(error::no_tools());
        }
        let token_file = token_file.map(str::trim).filter(|file| !file.is_empty());
        if let Some(file) = token_file {
            if tool != AiTool::Claude {
                return Err(AppError::validation(
                    "Only Claude can use a different account. Remove the token file.",
                ));
            }
            tools::read_token(file, &self.config.home).map_err(AppError::validation)?;
        }
        Ok(AiTarget::Tool {
            tool,
            model: tidy_model(model.unwrap_or_default())?,
            token_file: token_file.map(str::to_owned),
        })
    }
}

/// A model starting with `-` would be read by a tool as an option.
fn tidy_model(model: &str) -> Result<Option<String>, AppError> {
    let model = model.trim();
    if model.starts_with('-') {
        return Err(AppError::validation(
            "A model name cannot start with -. Change the model.",
        ));
    }
    Ok((!model.is_empty()).then(|| model.to_owned()))
}

impl AiRunner for Runner {
    fn tools(&self) -> bool {
        self.tools
    }

    fn found(&self) -> Vec<AiFound> {
        if !self.tools {
            return Vec::new();
        }
        tools::found(&self.config, self.path())
    }

    fn check(&self, target: &AiTarget) -> Result<AiTarget, AppError> {
        match target {
            AiTarget::Endpoint { address, model } => Ok(AiTarget::Endpoint {
                address: address::check(address)?,
                model: tidy_model(model)?
                    .ok_or_else(|| AppError::validation("Enter the model to ask."))?,
            }),
            AiTarget::Tool {
                tool,
                model,
                token_file,
            } => self.check_tool(*tool, model.as_deref(), token_file.as_deref()),
        }
    }

    fn models(&self, address: &str, key: Option<&str>) -> Result<Vec<String>, AppError> {
        let address = address::check(address)?;
        let key = keys::usable(key.unwrap_or_default())?;
        endpoint::models(&self.config, &address, key)
    }

    fn has_key(&self, connection: &str) -> bool {
        matches!(self.keys.get(connection), Ok(Some(_)))
    }

    fn key(&self, connection: &str) -> Result<Option<String>, AppError> {
        self.keys.get(connection)
    }

    fn set_key(&self, connection: &str, key: Option<&str>) -> Result<(), AppError> {
        self.keys.set(connection, key)
    }

    fn run(
        &self,
        connection: &str,
        target: &AiTarget,
        request: &AiRequest,
        stop: &AiStop,
    ) -> Result<AiAnswer, AppError> {
        self.run_reporting(connection, target, request, stop, &mut AiReport::default())
    }

    fn run_reporting(
        &self,
        connection: &str,
        target: &AiTarget,
        request: &AiRequest,
        stop: &AiStop,
        report: &mut AiReport,
    ) -> Result<AiAnswer, AppError> {
        match target {
            AiTarget::Endpoint { address, model } => {
                if request.bounds.is_some() {
                    let refusal = error::Failure::CannotBeBounded;
                    report.failure = Some(refusal.kind());
                    return Err(refusal.error("An endpoint", "", None));
                }
                let address = address::check(address)?;
                let key = self.keys.get(connection)?;
                let key = key.as_deref();
                endpoint::ask(&self.config, &address, model, key, request, stop, report)
            }
            AiTarget::Tool {
                tool,
                model,
                token_file,
            } => {
                if !self.tools {
                    return Err(error::no_tools());
                }
                let call = tools::Call {
                    tool: *tool,
                    model: tidy_model(model.as_deref().unwrap_or_default())?,
                    token_file: token_file.as_deref(),
                    request,
                    stop,
                };
                tools::run(&self.config, self.path(), &call, report)
            }
        }
    }
}
