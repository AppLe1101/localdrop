use ld_core::Visibility;
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

#[derive(Serialize, Deserialize, Clone, Copy, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Discoverable {
    #[default]
    Everyone,
    TrustedOnly,
    Nobody,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct ManualPeer {
    pub addr: String,
    pub name: String,
}

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub device_name: Option<String>,
    pub download_dir: Option<String>,
    pub visibility: Visibility,
    pub quit_on_close: bool,
    pub dropzone_hotkey: Option<String>,
    pub discoverable: Discoverable,
    pub manual_peers: Vec<ManualPeer>,
    pub dz_pos: Option<(i32, i32)>,
}

impl Settings {
    pub fn load(path: &Path) -> Self {
        fs::read(path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> anyhow::Result<()> {
        fs::write(path, serde_json::to_vec_pretty(self)?)?;
        Ok(())
    }
}