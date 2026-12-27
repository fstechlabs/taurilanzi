use std::collections::BTreeMap;
use std::io::{Cursor, Write};

use serde_json::{Map, Value, json};
use zip::CompressionMethod;
use zip::write::{SimpleFileOptions, ZipWriter};

use super::{COLUMNS, KEY_COUNT, WIDE_KEY};

#[derive(Debug, thiserror::Error)]
pub enum ArchiveError {
    #[error("zip: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
}

/// Which keys an archive covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// Every key; keys without an image are cleared.
    Full,
    /// Only the keys present; the rest keep what the dock already shows.
    Partial,
}

pub fn key_id(index: u8) -> String {
    format!("{}_{}", index % COLUMNS, index / COLUMNS)
}

/// Builds the page ZIP from PNG images keyed by key index (`WIDE_KEY` for the wide key).
///
/// File names change on every call (`upload_id`) so the dock never reuses a stale image.
pub fn build(
    images: &BTreeMap<u8, Vec<u8>>,
    scope: Scope,
    upload_id: u64,
) -> Result<Vec<u8>, ArchiveError> {
    let mut manifest = Map::new();
    let mut files = Vec::new();

    let indices: Vec<u8> = match scope {
        Scope::Full => (0..KEY_COUNT).chain([WIDE_KEY]).collect(),
        Scope::Partial => images.keys().copied().collect(),
    };
    for index in indices {
        let entry = match images.get(&index) {
            Some(png) => {
                let name = format!("Images/{upload_id}_{index}.png");
                files.push((name.clone(), png.as_slice()));
                json!({ "State": 0, "ViewParam": [{ "Icon": name }] })
            }
            None => json!({ "State": 0, "ViewParam": [{ "Font": "", "Text": "" }] }),
        };
        manifest.insert(key_id(index), entry);
    }
    let manifest = serde_json::to_vec(&Value::Object(manifest)).expect("manifest serializes");

    write_zip(&files, &manifest)
}

/// The screensaver ZIP: a single PNG of the whole panel, as the firmware expects.
pub fn screensaver(png: &[u8]) -> Result<Vec<u8>, ArchiveError> {
    let deflated = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("screensaver.png", deflated)?;
    zip.write_all(png)?;
    Ok(zip.finish()?.into_inner())
}

fn write_zip(files: &[(String, &[u8])], manifest: &[u8]) -> Result<Vec<u8>, ArchiveError> {
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    let deflated = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));

    zip.add_directory("Images/", stored)?;
    for (name, data) in files {
        zip.start_file(name.as_str(), deflated)?;
        zip.write_all(data)?;
    }
    zip.start_file("manifest.json", deflated)?;
    zip.write_all(manifest)?;
    // Public projects report the firmware may lose the last entry, so it is a throwaway.
    zip.start_file("end.txt", stored)?;

    Ok(zip.finish()?.into_inner())
}

#[cfg(test)]
mod tests {
    use std::io::Read;

    use super::*;

    fn noisy_png(seed: u8, len: usize) -> Vec<u8> {
        (0..len)
            .map(|i| (i as u8).wrapping_mul(31).wrapping_add(seed))
            .collect()
    }

    fn read_entries(zip: &[u8]) -> Vec<String> {
        let archive = zip::ZipArchive::new(Cursor::new(zip)).unwrap();
        (0..archive.len())
            .map(|i| archive.name_for_index(i).unwrap().unwrap().into_owned())
            .collect()
    }

    fn read_manifest(zip: &[u8]) -> Value {
        let mut archive = zip::ZipArchive::new(Cursor::new(zip)).unwrap();
        let mut text = String::new();
        archive
            .by_name("manifest.json")
            .unwrap()
            .read_to_string(&mut text)
            .unwrap();
        serde_json::from_str(&text).unwrap()
    }

    #[test]
    fn the_screensaver_is_one_entry() {
        let zip = screensaver(&noisy_png(1, 40_000)).unwrap();
        assert_eq!(read_entries(&zip), ["screensaver.png"]);
    }

    #[test]
    fn key_ids_follow_column_row() {
        assert_eq!(key_id(0), "0_0");
        assert_eq!(key_id(7), "2_1");
        assert_eq!(key_id(12), "2_2");
        assert_eq!(key_id(WIDE_KEY), "3_2");
    }

    #[test]
    fn full_page_lists_every_key_and_clears_missing_ones() {
        let images = BTreeMap::from([(0, noisy_png(1, 900)), (WIDE_KEY, noisy_png(2, 1500))]);
        let zip = build(&images, Scope::Full, 7).unwrap();
        let manifest = read_manifest(&zip);
        assert_eq!(manifest.as_object().unwrap().len(), KEY_COUNT as usize + 1);
        assert_eq!(manifest["0_0"]["ViewParam"][0]["Icon"], "Images/7_0.png");
        assert_eq!(manifest["3_2"]["ViewParam"][0]["Icon"], "Images/7_13.png");
        assert_eq!(manifest["1_0"]["ViewParam"][0]["Text"], "");
    }

    #[test]
    fn partial_page_only_lists_given_keys() {
        let images = BTreeMap::from([(5, noisy_png(3, 800))]);
        let manifest = read_manifest(&build(&images, Scope::Partial, 1).unwrap());
        assert_eq!(
            manifest.as_object().unwrap().keys().collect::<Vec<_>>(),
            ["0_1"]
        );
    }

    #[test]
    fn the_throwaway_comes_last() {
        let images = BTreeMap::from([(3, noisy_png(4, 500))]);
        let entries = read_entries(&build(&images, Scope::Partial, 1).unwrap());
        assert_eq!(entries.last().unwrap(), "end.txt");
    }
}
