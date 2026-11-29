use clap::{Args, Parser, Subcommand};
use std::path::PathBuf;

#[derive(Debug, Parser)]
#[command(name = "igara")]
#[command(version)]
#[command(about = "Remote host, build, and docker context manager")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Commands>,
}

#[derive(Debug, Subcommand)]
pub enum Commands {
    Host {
        #[command(subcommand)]
        command: HostCommands,
    },
    Ssh {
        #[command(subcommand)]
        command: SshCommands,
    },
    Docker {
        #[command(subcommand)]
        command: DockerCommands,
    },
    Bootstrap {
        #[command(subcommand)]
        command: BootstrapCommands,
    },
    Build(BuildArgs),
    /// Inspect build history and manage retained workspaces.
    Builds {
        #[command(subcommand)]
        command: BuildManagement,
    },
    /// Inspect prerequisites without modifying configuration or contacting unselected hosts.
    Doctor(DoctorArgs),
    Mcp {
        #[command(subcommand)]
        command: McpCommands,
    },
    Tui,
}

#[derive(Debug, Subcommand)]
pub enum BuildManagement {
    History,
    Fetch {
        id: String,
    },
    /// Preview retained workspace sizes, or remove one explicitly by ID.
    Clean {
        id: Option<String>,
        #[arg(long, requires = "id")]
        apply: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum McpCommands {
    Serve,
}

#[derive(Debug, Args)]
pub struct BuildArgs {
    #[arg(value_name = "HOST")]
    pub host: String,
    /// Select a profile in SOURCE/igara-build.json.
    #[arg(long)]
    pub profile: Option<String>,
    #[arg(long, default_value = ".")]
    pub source: PathBuf,
    #[arg(long = "exclude", value_name = "PATTERN")]
    pub excludes: Vec<String>,
    #[arg(long)]
    pub keep: bool,
    /// Show archive contents, exclusions and archive size without connecting.
    #[arg(long)]
    pub dry_run: bool,
    /// Workspace-relative regular file to download (repeatable; no globs).
    #[arg(long = "artifact")]
    pub artifacts: Vec<String>,
    /// Destination directory. Artifact basenames must be unique; files are never overwritten.
    #[arg(long, default_value = "dist")]
    pub output: PathBuf,
    #[arg(long, value_parser = clap::value_parser!(u64).range(1..=604800))]
    pub connect_timeout: Option<u64>,
    #[arg(long, value_parser = clap::value_parser!(u64).range(1..=604800))]
    pub transfer_timeout: Option<u64>,
    #[arg(long, value_parser = clap::value_parser!(u64).range(1..=604800))]
    pub execution_timeout: Option<u64>,
    #[arg(long, default_value_t = 536870912, value_parser = clap::value_parser!(u64).range(1..))]
    pub max_artifact_bytes: u64,
    /// Use a dedicated OpenSSH config instead of the default user config.
    #[arg(long)]
    pub ssh_config: Option<PathBuf>,
    #[arg(
        last = true,
        required_unless_present = "profile",
        value_name = "COMMAND"
    )]
    pub command: Vec<String>,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct BuildProfile {
    command: Vec<String>,
    #[serde(default)]
    excludes: Vec<String>,
    #[serde(default)]
    artifacts: Vec<String>,
    connect_timeout: Option<u64>,
    transfer_timeout: Option<u64>,
    execution_timeout: Option<u64>,
}

impl BuildArgs {
    pub fn options(&self) -> crate::build::BuildOptions {
        use std::time::Duration;
        crate::build::BuildOptions {
            artifacts: self.artifacts.clone(),
            output: self.output.clone(),
            ssh_config: self.ssh_config.clone(),
            max_artifact_bytes: self.max_artifact_bytes,
            connect_timeout: Duration::from_secs(self.connect_timeout.unwrap_or(10)),
            transfer_timeout: Duration::from_secs(self.transfer_timeout.unwrap_or(300)),
            execution_timeout: Duration::from_secs(self.execution_timeout.unwrap_or(3600)),
            ..Default::default()
        }
    }
    pub fn resolve_profile(&mut self) -> color_eyre::Result<()> {
        if let Some(name) = &self.profile {
            let path = self.source.join("igara-build.json");
            let mut profiles: std::collections::BTreeMap<String, BuildProfile> =
                serde_json::from_reader(std::fs::File::open(path)?)?;
            let profile = profiles
                .remove(name)
                .ok_or_else(|| color_eyre::eyre::eyre!("unknown build profile {name:?}"))?;
            if self.command.is_empty() {
                self.command = profile.command;
            }
            self.artifacts.extend(profile.artifacts);
            self.excludes.extend(profile.excludes);
            self.connect_timeout = self.connect_timeout.or(profile.connect_timeout);
            self.transfer_timeout = self.transfer_timeout.or(profile.transfer_timeout);
            self.execution_timeout = self.execution_timeout.or(profile.execution_timeout);
        }
        color_eyre::eyre::ensure!(
            self.command.first().is_some_and(|s| !s.is_empty())
                && !self
                    .command
                    .iter()
                    .chain(&self.excludes)
                    .any(|s| s.contains('\0')),
            "invalid command or exclusion"
        );
        Ok(())
    }
}

#[derive(Debug, Args)]
pub struct DoctorArgs {
    /// Only this registered host is contacted. Omit for local-only checks.
    #[arg(long)]
    pub host: Option<String>,
    #[arg(long)]
    pub json: bool,
    #[arg(long, default_value_t = 10, value_parser = clap::value_parser!(u64).range(1..=604800))]
    pub connect_timeout: u64,
    #[arg(long)]
    pub ssh_config: Option<PathBuf>,
}

#[derive(Debug, Subcommand)]
pub enum HostCommands {
    Add(AddHostArgs),
    List,
    Show { name: String },
    Remove { name: String },
    Use { name: String },
    BootstrapAll,
    HealthAll,
}

#[derive(Debug, Args)]
pub struct AddHostArgs {
    #[arg(long)]
    pub name: String,
    #[arg(long)]
    pub hostname: String,
    #[arg(long)]
    pub user: String,
    #[arg(long, default_value_t = 22)]
    pub port: u16,
    #[arg(long, default_value = "tailscale")]
    pub mode: String,
    #[arg(long)]
    pub proxy_jump: Option<String>,
    #[arg(long, value_delimiter = ',', default_value = "")]
    pub tags: Vec<String>,
    #[arg(long, default_value_t = false)]
    pub install_key: bool,
    #[arg(long, default_value_t = false)]
    pub create_docker_context: bool,
}

#[derive(Debug, Subcommand)]
pub enum SshCommands {
    Test { alias: String },
    InstallKey { alias: String },
    RenderConfig { alias: String },
}

#[derive(Debug, Subcommand)]
pub enum DockerCommands {
    Deploy {
        name: String,
        service: crate::services::SharedService,
        /// Publish on all IPv4 interfaces instead of remote loopback.
        #[arg(long)]
        public: bool,
    },
    CreateContext {
        name: String,
    },
    Use {
        name: String,
    },
    RemoveContext {
        name: String,
    },
    Info {
        name: String,
    },
    Ps {
        name: String,
    },
}

#[derive(Debug, Subcommand)]
pub enum BootstrapCommands {
    Plan { name: String },
    Inspect { name: String },
    Apply { name: String },
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    #[test]
    fn build_command_accepts_explicit_source_options_and_command_arguments() {
        let cli = Cli::try_parse_from([
            "igara",
            "build",
            "beefy",
            "--source",
            "./my-project",
            "--keep",
            "--exclude",
            "generated",
            "--",
            "cargo",
            "build",
            "--release",
        ])
        .unwrap();

        let Some(Commands::Build(args)) = cli.command else {
            panic!("expected build command");
        };

        assert_eq!(args.host, "beefy");
        assert_eq!(args.source, PathBuf::from("./my-project"));
        assert_eq!(args.excludes, vec!["generated"]);
        assert!(args.keep);
        assert_eq!(args.command, vec!["cargo", "build", "--release"]);
    }

    #[test]
    fn build_command_requires_a_command_after_separator() {
        let result = Cli::try_parse_from(["igara", "build", "beefy"]);

        assert!(result.is_err());
    }

    #[test]
    fn mcp_serve_command_is_available() {
        let cli = Cli::try_parse_from(["igara", "mcp", "serve"]).unwrap();

        assert!(matches!(
            cli.command,
            Some(Commands::Mcp {
                command: McpCommands::Serve
            })
        ));
    }

    #[test]
    fn build_artifacts_and_budgets_are_explicit_and_validated() {
        let cli = Cli::try_parse_from([
            "igara",
            "build",
            "fixture",
            "--artifact",
            "target/app",
            "--output",
            "./results",
            "--execution-timeout",
            "30",
            "--",
            "true",
        ])
        .unwrap();
        let Some(Commands::Build(args)) = cli.command else {
            panic!("expected build");
        };
        assert_eq!(args.artifacts, vec!["target/app"]);
        assert_eq!(args.execution_timeout, Some(30));
        assert!(
            Cli::try_parse_from([
                "igara",
                "build",
                "fixture",
                "--connect-timeout",
                "0",
                "--",
                "true"
            ])
            .is_err()
        );
        let cli = Cli::try_parse_from(["igara", "doctor", "--host", "fixture", "--json"]).unwrap();
        assert!(matches!(
            cli.command,
            Some(Commands::Doctor(DoctorArgs { json: true, .. }))
        ));
    }
}
