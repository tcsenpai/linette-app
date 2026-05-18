use anyhow::{Context, Result};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum NotifMode {
    Off,
    Pulse,
    Notif,
    Both,
}

impl Default for NotifMode {
    fn default() -> Self {
        NotifMode::Both
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Preferences {
    #[serde(default)]
    pub notif_mode: NotifMode,
    #[serde(default)]
    pub dock_hidden: bool,
    #[serde(default)]
    pub chat_id: Option<String>,
}

fn ensure_dir(p: &Path) -> Result<()> {
    if let Some(parent) = p.parent() {
        fs::create_dir_all(parent).with_context(|| format!("mkdir -p {parent:?}"))?;
    }
    Ok(())
}

#[cfg(unix)]
fn write_secret(path: &Path, content: &str) -> Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    ensure_dir(path)?;
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)
        .with_context(|| format!("open {path:?}"))?;
    f.write_all(content.as_bytes())?;
    Ok(())
}

#[cfg(not(unix))]
fn write_secret(path: &Path, content: &str) -> Result<()> {
    ensure_dir(path)?;
    fs::write(path, content)?;
    Ok(())
}

pub fn get_or_create_db_key(data_dir: &Path) -> Result<String> {
    let path = data_dir.join("db.key");
    if path.exists() {
        return Ok(fs::read_to_string(&path)?.trim().to_string());
    }
    let mut buf = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut buf);
    let hex: String = buf.iter().map(|b| format!("{:02x}", b)).collect();
    write_secret(&path, &hex)?;
    Ok(hex)
}

pub fn prefs_path(data_dir: &Path) -> PathBuf {
    data_dir.join("prefs.json")
}

pub fn get_preferences(data_dir: &Path) -> Result<Preferences> {
    let path = prefs_path(data_dir);
    if !path.exists() {
        return Ok(Preferences::default());
    }
    let json = fs::read_to_string(&path)?;
    Ok(serde_json::from_str(&json).unwrap_or_default())
}

pub fn set_preferences(data_dir: &Path, p: &Preferences) -> Result<()> {
    let path = prefs_path(data_dir);
    let json = serde_json::to_string_pretty(p)?;
    write_secret(&path, &json)?;
    Ok(())
}

pub fn get_chat_id(data_dir: &Path) -> Result<Option<String>> {
    Ok(get_preferences(data_dir)?.chat_id)
}

pub fn set_chat_id(data_dir: &Path, chat_id: &str) -> Result<()> {
    let mut p = get_preferences(data_dir)?;
    p.chat_id = Some(chat_id.to_string());
    set_preferences(data_dir, &p)
}

pub fn clear_all(data_dir: &Path) -> Result<()> {
    let _ = fs::remove_file(data_dir.join("db.key"));
    let _ = fs::remove_file(prefs_path(data_dir));
    let _ = fs::remove_file(data_dir.join("linette.db"));
    let _ = fs::remove_file(data_dir.join("linette.db-shm"));
    let _ = fs::remove_file(data_dir.join("linette.db-wal"));
    let _ = fs::remove_file(data_dir.join("tg.session"));
    Ok(())
}
