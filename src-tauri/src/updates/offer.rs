//! What the window shows of an update.

use serde::Serialize;

/// The update the window offers, or the one on its way.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
pub struct UpdateOffer {
    pub version: String,
    /// The release on GitHub, with every change it brings.
    pub notes_url: String,
    pub stage: UpdateStage,
}

#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum UpdateStage {
    /// Nothing starts until the user asks. `failure` is why the last attempt did not work.
    Available {
        failure: Option<String>,
    },
    Downloading(DownloadProgress),
    Installing,
}

/// In bytes. The total is unknown when the server does not tell it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, specta::Type)]
pub struct DownloadProgress {
    pub downloaded: u32,
    pub total: Option<u32>,
}

impl DownloadProgress {
    pub fn new(downloaded: u64, total: Option<u64>) -> Self {
        let clamped = |bytes| u32::try_from(bytes).unwrap_or(u32::MAX);
        Self {
            downloaded: clamped(downloaded),
            total: total.map(clamped),
        }
    }
}

impl UpdateOffer {
    pub fn new(version: &str, stage: UpdateStage) -> Self {
        Self {
            version: version.to_owned(),
            notes_url: format!("{}/releases/tag/v{version}", env!("CARGO_PKG_REPOSITORY")),
            stage,
        }
    }
}
