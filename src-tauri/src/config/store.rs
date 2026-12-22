use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::PathBuf;

use log::warn;

use super::assets::AssetStore;
use serde::Serialize;
use serde::de::DeserializeOwned;

use super::model::{Config, SCHEMA_VERSION};
use super::navigation::Navigation;
use super::{devices, integrations};

const CONFIG_FILE: &str = "config.json";
const NAVIGATION_FILE: &str = "navigation.json";
const COUNTERS_FILE: &str = "counters.json";
const ASSETS_DIR: &str = "assets";

pub struct Store {
    root: PathBuf,
    pub assets: AssetStore,
}

impl Store {
    pub fn open(root: PathBuf) -> io::Result<Self> {
        fs::create_dir_all(&root)?;
        let assets = AssetStore::open(root.join(ASSETS_DIR))?;
        Ok(Self { root, assets })
    }

    /// Older schemas are read as the current one; the next save writes them in the new format.
    pub fn load(&self) -> io::Result<Option<Config>> {
        let Some(mut raw) = self.read::<serde_json::Value>(CONFIG_FILE)? else {
            return Ok(None);
        };
        if let Some(older) = raw["schema"]
            .as_u64()
            .filter(|&s| s < u64::from(SCHEMA_VERSION))
        {
            self.keep_before_migrating(older);
        }
        let legacy_obs = serde_json::from_value(raw["preferences"]["obs"].clone()).ok();
        devices::migrate(&mut raw);
        let mut config: Config = serde_json::from_value(raw).map_err(io::Error::other)?;
        config.schema = config.schema.max(SCHEMA_VERSION);
        integrations::migrate(&mut config, legacy_obs);
        Ok(Some(config))
    }

    /// Bumps the revision and writes atomically, so a crash never leaves a half-written file.
    pub fn save(&self, config: &mut Config) -> io::Result<()> {
        config.revision += 1;
        self.write(CONFIG_FILE, config)
    }

    /// Starts empty when the file is missing or unreadable: losing it only means starting at
    /// each profile's home page.
    pub fn load_navigation(&self) -> Navigation {
        self.read(NAVIGATION_FILE)
            .ok()
            .flatten()
            .unwrap_or_default()
    }

    pub fn save_navigation(&self, navigation: &Navigation) -> io::Result<()> {
        self.write(NAVIGATION_FILE, navigation)
    }

    /// Counters of keys, by `page:index`; state like the navigation, not configuration.
    pub fn load_counters(&self) -> BTreeMap<String, i64> {
        self.read(COUNTERS_FILE).ok().flatten().unwrap_or_default()
    }

    pub fn save_counters(&self, counters: &BTreeMap<String, i64>) -> io::Result<()> {
        self.write(COUNTERS_FILE, counters)
    }

    /// A copy of the file as an older version wrote it, which the next save replaces with the new
    /// format: whatever the migration gets wrong can still be found there. The first copy of each
    /// schema is kept.
    fn keep_before_migrating(&self, schema: u64) {
        let copy = self.root.join(format!("config.schema-{schema}.json"));
        if copy.exists() {
            return;
        }
        if let Err(err) = fs::copy(self.root.join(CONFIG_FILE), &copy) {
            warn!("could not keep a copy of the configuration before migrating it: {err}");
        }
    }

    fn read<T: DeserializeOwned>(&self, name: &str) -> io::Result<Option<T>> {
        match fs::read(self.root.join(name)) {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .map(Some)
                .map_err(io::Error::other),
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(err) => Err(err),
        }
    }

    fn write(&self, name: &str, value: &impl Serialize) -> io::Result<()> {
        let json = serde_json::to_vec_pretty(value).map_err(io::Error::other)?;
        let tmp = self.root.join(format!(".{name}.tmp"));
        fs::write(&tmp, json)?;
        fs::rename(tmp, self.root.join(name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::defaults;

    #[test]
    fn missing_config_loads_as_none() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path().to_path_buf()).unwrap();
        assert!(store.load().unwrap().is_none());
    }

    #[test]
    fn an_older_configuration_is_kept_as_it_was_before_migrating() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path().to_path_buf()).unwrap();
        let mut config = defaults::first_run(&store.assets).unwrap();
        store.save(&mut config).unwrap();
        let path = dir.path().join(CONFIG_FILE);
        let mut older: serde_json::Value =
            serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        older["schema"] = 2.into();
        let written = serde_json::to_vec(&older).unwrap();
        fs::write(&path, &written).unwrap();

        store.load().unwrap().unwrap();
        let copy = dir.path().join("config.schema-2.json");
        assert_eq!(fs::read(&copy).unwrap(), written);

        fs::write(&path, b"{\"schema\": 2}").unwrap();
        let _ = store.load();
        assert_eq!(fs::read(&copy).unwrap(), written, "the first copy stays");
    }

    #[test]
    fn saved_config_loads_back_with_new_revision() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path().to_path_buf()).unwrap();
        let mut config = defaults::first_run(&store.assets).unwrap();
        let before = config.revision;
        store.save(&mut config).unwrap();
        let loaded = store.load().unwrap().unwrap();
        assert_eq!(loaded, config);
        assert_eq!(loaded.revision, before + 1);
    }
}
