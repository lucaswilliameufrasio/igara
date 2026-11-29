use crate::{
    build::{self, BuildOptions},
    models::HostProfile,
    repo::HostRepository,
};
use color_eyre::eyre::{Result, ensure};
use rusqlite::params;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

#[derive(Debug, Clone)]
pub struct Journal {
    pub(crate) id: String,
    repo: Arc<HostRepository>,
}

impl Journal {
    pub fn begin(
        repo: Arc<HostRepository>,
        host: &HostProfile,
        options: &BuildOptions,
    ) -> Result<Self> {
        options.validate()?;
        let id = uuid7::uuid7().to_string();
        let config = options
            .ssh_config
            .as_ref()
            .map(std::path::absolute)
            .transpose()?;
        let output = std::path::absolute(&options.output)?;
        repo.conn.lock().execute(
            "INSERT INTO builds(id,host_id,host,config,output,artifacts,byte_limit)
             VALUES(?,?,?,?,?,?,?)",
            params![
                id,
                host.id.0,
                host.name,
                serde_json::to_string(&config)?,
                serde_json::to_string(&output)?,
                serde_json::to_string(&options.artifacts)?,
                options.max_artifact_bytes.to_string()
            ],
        )?;
        Ok(Self { id, repo })
    }

    pub(crate) fn state(&self, phase: &str, workspace: &str) -> Result<()> {
        self.repo.conn.lock().execute(
            "UPDATE builds SET phase=?,workspace=? WHERE id=?",
            params![phase, workspace, self.id],
        )?;
        Ok(())
    }

    pub(crate) fn published(&self, artifact: &str, bytes: u64) -> Result<()> {
        self.repo.conn.lock().execute(
            "INSERT INTO published_artifacts VALUES(?,?,?)",
            params![self.id, artifact, i64::try_from(bytes)?],
        )?;
        Ok(())
    }

    pub(crate) fn finish(&self) -> Result<()> {
        self.repo.conn.lock().execute(
            "UPDATE builds SET finished=unixepoch() WHERE id=?",
            [&self.id],
        )?;
        Ok(())
    }
}

pub fn list(repo: &HostRepository) -> Result<()> {
    let conn = repo.conn.lock();
    let mut stmt = conn.prepare("SELECT id,host,datetime(started,'unixepoch'),finished-started,phase,workspace FROM builds ORDER BY started DESC,id DESC")?;
    let mut rows = stmt.query([])?;
    println!("ID\tHOST\tSTART (UTC)\tSECONDS\tPHASE\tWORKSPACE");
    while let Some(row) = rows.next()? {
        println!(
            "{}\t{}\t{}\t{}\t{}\t{}",
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, Option<i64>>(3)?
                .map_or_else(|| "-".into(), |s| s.to_string()),
            row.get::<_, String>(4)?,
            row.get::<_, String>(5)?
        );
    }
    Ok(())
}

pub fn retained(repo: &HostRepository) -> Result<Vec<String>> {
    let conn = repo.conn.lock();
    let mut stmt = conn.prepare("SELECT id FROM builds WHERE workspace='retained' AND finished IS NOT NULL ORDER BY started")?;
    Ok(stmt
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

pub async fn manage(
    repo: Arc<HostRepository>,
    db: &Path,
    id: &str,
    clean: Option<bool>,
) -> Result<()> {
    let locks = db.with_extension("locks");
    std::fs::create_dir_all(&locks)?;
    // Only generated IDs may be used as local lock names or remote workspace names.
    ensure!(
        id.len() == 36 && id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-'),
        "invalid build id"
    );
    let lock = std::fs::File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(locks.join(id))?;
    lock.try_lock()?;
    let [
        host_id,
        name,
        phase,
        workspace,
        config,
        output,
        artifacts,
        limit,
    ] = repo.conn.lock().query_row(
        "SELECT host_id,host,phase,workspace,config,output,artifacts,byte_limit
         FROM builds WHERE id=? AND finished IS NOT NULL",
        [id],
        |r| -> rusqlite::Result<[String; 8]> {
            Ok([
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
                r.get(7)?,
            ])
        },
    )?;
    ensure!(
        workspace == "retained",
        "workspace is not confirmed retained"
    );
    let host = repo.get_host_by_name(&name)?;
    ensure!(host.id.0 == host_id, "host registration changed");
    let journal = Journal {
        id: id.into(),
        repo: repo.clone(),
    };
    let mut options = BuildOptions {
        output: serde_json::from_str::<PathBuf>(&output)?,
        ssh_config: serde_json::from_str(&config)?,
        artifacts: serde_json::from_str(&artifacts)?,
        max_artifact_bytes: limit.parse()?,
        journal: Some(journal.clone()),
        ..Default::default()
    };
    options.validate()?;
    if let Some(apply) = clean {
        build::inspect_workspace(&host.ssh_alias, id, &options, apply).await?;
        if apply {
            journal.state(&phase, "removed")?;
        }
        return Ok(());
    }
    ensure!(
        phase == "artifacts" || phase == "complete",
        "build did not finish execution"
    );
    let published = {
        let conn = repo.conn.lock();
        let mut stmt =
            conn.prepare("SELECT artifact,bytes FROM published_artifacts WHERE build=?")?;
        stmt.query_map([id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?
    };
    for (artifact, bytes) in published {
        options.artifacts.retain(|a| a != &artifact);
        options.max_artifact_bytes = options
            .max_artifact_bytes
            .checked_sub(u64::try_from(bytes)?)
            .ok_or_else(|| color_eyre::eyre::eyre!("invalid remaining byte budget"))?;
    }
    build::fetch(&host.ssh_alias, id, &options).await?;
    println!("Artifacts available in {}", options.output.display());
    Ok(())
}
