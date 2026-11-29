use crate::models::HostProfile;
use clap::ValueEnum;
use color_eyre::eyre::{Result, ensure};
use tokio::process::Command;

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum SharedService {
    Postgres,
    Valkey,
}

pub async fn deploy_service(host: &HostProfile, service: SharedService) -> Result<()> {
    deploy(host, service, false).await
}

pub async fn deploy(host: &HostProfile, service: SharedService, public: bool) -> Result<()> {
    let name = match service {
        SharedService::Postgres => "postgres",
        SharedService::Valkey => "valkey",
    };
    let script = format!(
        "python3 -c {} {name} {}",
        crate::build::shell_quote(include_str!("service.py")),
        if public { "0.0.0.0" } else { "127.0.0.1" }
    );
    let output = Command::new("ssh")
        .args(["--", &host.ssh_alias, &script])
        .output()
        .await?;
    ensure!(
        output.status.success(),
        "failed to deploy {name} on {}: {}",
        host.name,
        String::from_utf8_lossy(&output.stderr).trim()
    );
    Ok(())
}
