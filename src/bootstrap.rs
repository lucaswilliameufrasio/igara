use crate::models::PlatformFamily;
use color_eyre::eyre::{Context, Result, bail};
use tokio::process::Command;

#[derive(Debug, Clone)]
pub struct InspectResult {
    pub platform_family: PlatformFamily,
    pub os_release: String,
    pub has_docker: bool,
    pub has_tailscale: bool,
    pub has_buildx: bool,
    pub uname_m: Option<String>,
}

pub async fn inspect(alias: &str) -> Result<InspectResult> {
    let os_release = run_ssh(alias, "cat /etc/os-release").await?;
    let platform_family = detect_platform_family(&os_release);
    let has_docker = run_ssh_status(alias, "command -v docker >/dev/null 2>&1").await?;
    let has_tailscale = run_ssh_status(alias, "command -v tailscale >/dev/null 2>&1").await?;
    let has_buildx = run_ssh_status(alias, "docker buildx version >/dev/null 2>&1").await?;
    let uname_m = Some(run_ssh(alias, "uname -m").await?.trim().to_string());

    Ok(InspectResult {
        platform_family,
        os_release,
        has_docker,
        has_tailscale,
        has_buildx,
        uname_m,
    })
}

pub async fn apply(alias: &str, family: PlatformFamily) -> Result<()> {
    for (description, command) in plan(alias, family).await? {
        let status = Command::new("ssh")
            .arg(alias)
            .arg(&command)
            .status()
            .await
            .with_context(|| format!("failed to {description}"))?;
        if !status.success() {
            bail!("remote bootstrap failed: {description}");
        }
    }

    Ok(())
}

pub async fn plan(alias: &str, family: PlatformFamily) -> Result<Vec<(String, String)>> {
    let (install, docker) = match family {
        PlatformFamily::Arch => ("sudo pacman -S --needed --noconfirm", "docker"),
        PlatformFamily::Debian => (
            "sudo apt-get update && sudo apt-get install -y",
            "docker.io",
        ),
        PlatformFamily::Fedora => ("sudo dnf install -y", "docker"),
        PlatformFamily::Unknown => bail!("unsupported remote platform family"),
    };
    let change = run_ssh(alias, &config_command("plan")).await?;
    let mut steps = Vec::new();
    for (tool, package) in [("docker", docker), ("tailscale", "tailscale")] {
        if !run_ssh_status(alias, &format!("command -v {tool} >/dev/null")).await? {
            steps.push((format!("install {package}"), format!("{install} {package}")));
        }
    }
    for unit in ["docker", "tailscaled"] {
        if !run_ssh_status(
            alias,
            &format!("systemctl is-enabled --quiet {unit} && systemctl is-active --quiet {unit}"),
        )
        .await?
        {
            steps.push((
                format!("enable/start {unit}"),
                format!("sudo systemctl enable --now {unit}"),
            ));
        }
    }
    if !run_ssh_status(alias, "id -nG | tr ' ' '\\n' | grep -qx docker").await? {
        steps.push((
            "add user to docker group".into(),
            "sudo usermod -aG docker \"$(whoami)\"".into(),
        ));
    }
    if change.trim() == "change" {
        steps.push(("enable BuildKit in /etc/docker/daemon.json and restart docker".into(), format!("change=$({}) && if [ \"$change\" = change ]; then sudo systemctl restart docker; fi", config_command("apply"))));
    }
    Ok(steps)
}

fn config_command(mode: &str) -> String {
    format!(
        "sudo python3 -c {} {mode}",
        crate::build::shell_quote(include_str!("docker_config.py"))
    )
}

async fn run_ssh(alias: &str, command: &str) -> Result<String> {
    let output = Command::new("ssh")
        .arg(alias)
        .arg(command)
        .output()
        .await
        .with_context(|| format!("failed to run remote command: {command}"))?;

    if !output.status.success() {
        bail!("remote command failed: {command}");
    }

    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

async fn run_ssh_status(alias: &str, command: &str) -> Result<bool> {
    let status = Command::new("ssh")
        .arg(alias)
        .arg(command)
        .status()
        .await
        .with_context(|| format!("failed to run remote status command: {command}"))?;
    if status.code() == Some(255) {
        bail!("SSH inspection failed");
    }
    Ok(status.success())
}

fn detect_platform_family(os_release: &str) -> PlatformFamily {
    let normalized = os_release.to_ascii_lowercase();
    if normalized.contains("cachyos") || normalized.contains("arch") {
        PlatformFamily::Arch
    } else if normalized.contains("ubuntu") || normalized.contains("debian") {
        PlatformFamily::Debian
    } else if normalized.contains("fedora") {
        PlatformFamily::Fedora
    } else {
        PlatformFamily::Unknown
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_detect_platform_family() {
        assert_eq!(detect_platform_family("ID=arch\n"), PlatformFamily::Arch);
        assert_eq!(detect_platform_family("ID=cachyos\n"), PlatformFamily::Arch);
        assert_eq!(
            detect_platform_family("ID=ubuntu\n"),
            PlatformFamily::Debian
        );
        assert_eq!(
            detect_platform_family("ID=debian\n"),
            PlatformFamily::Debian
        );
        assert_eq!(
            detect_platform_family("ID=fedora\n"),
            PlatformFamily::Fedora
        );
        assert_eq!(
            detect_platform_family("ID=gentoo\n"),
            PlatformFamily::Unknown
        );
    }
}
