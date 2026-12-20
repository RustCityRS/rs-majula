use crate::pack::incremental::{Hash, remember};
use crate::pack::other::map::encode_jm2;
use crate::pack::pack_registry::PackFile;
use crate::pack::util::walk;
use crate::pack::versionlist::build_version_list;
use crate::types::OndemandBlobs;
use crate::versionlist::VersionListMeta;
use rs_io::gz::gz_compress;
#[cfg(before_274)]
use rs_io::zip::fflate;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use tracing::{debug, warn};

pub struct OndemandArtifacts {
    pub version_list: Vec<u8>,
    #[cfg(before_274)]
    pub zip: Vec<u8>,
    pub blobs: OndemandBlobs,
}

fn asset_paths(dir: &Path, ext: &str, pack: &PackFile, kind: &str) -> HashMap<u16, PathBuf> {
    let mut map = HashMap::new();
    for path in walk(dir) {
        if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case(ext))
            && let Some(stem) = path.file_stem().and_then(|s| s.to_str())
        {
            let id = pack
                .get_by_debugname(stem)
                .unwrap_or_else(|| panic!("{} is not registered in {kind}.pack", path.display()));
            assert!(map.insert(id, path).is_none(), "duplicate {kind} id {id}");
        }
    }
    map
}

fn warn_missing_referenced_models(model_names: &PackFile, ob2: &HashMap<u16, PathBuf>) {
    let mut missing: Vec<(u16, &str)> = model_names
        .id_to_debugname
        .iter()
        .filter(|&(&id, name)| *name != format!("model_{id}") && !ob2.contains_key(&id))
        .map(|(&id, name)| (id, name.as_str()))
        .collect();
    missing.sort_unstable();
    for (_, name) in &missing {
        warn!(
            "packing: \"{name}\" is referenced by a config but has no .ob2 in content; cache will omit it"
        );
    }
}

fn stage(
    versions: &[u16],
    absent: &[i32],
    label: &str,
    warn_missing: bool,
    mut resolve: impl FnMut(usize) -> Option<Vec<u8>>,
) -> Vec<Box<[u8]>> {
    versions.iter().enumerate().map(|(id, &version)| {
        if absent.get(id).copied().unwrap_or(0) != 0 {
            return Box::default();
        }
        let Some(data) = resolve(id) else {
            if warn_missing && version != 0 {
                warn!("packing: {label} {id} is in the version list but missing from content; cache will omit it");
            }
            return Box::default();
        };
        let mut blob = remember(Hash::new("gz").bytes(&data).key(), || gz_compress(&data));
        if version != 0 {
            blob.extend_from_slice(&version.to_be_bytes());
        }
        blob.into_boxed_slice()
    }).collect()
}

fn stage_bulk(
    content_dir: &Path,
    pack_dir: &Path,
    meta: &VersionListMeta,
) -> (OndemandBlobs, Vec<bool>) {
    // idx1: models (.ob2), resolved through their pack name.
    let model_names = PackFile::load(&pack_dir.join("model.pack")).unwrap();
    let ob2 = asset_paths(&content_dir.join("models"), "ob2", &model_names, "model");
    let models = stage(&meta.model_version, &meta.model_crc, "model", false, |id| {
        fs::read(ob2.get(&(id as u16))?).ok()
    });
    warn_missing_referenced_models(&model_names, &ob2);

    // idx2: animation sets (.anim).
    let anim_dir = content_dir.join("models").join("anim");
    let sets = PackFile::load(&pack_dir.join("animset.pack")).unwrap();
    let anim_files = asset_paths(&anim_dir, "anim", &sets, "animset");
    let anims = stage(&meta.anim_version, &meta.anim_crc, "anim", true, |id| {
        fs::read(anim_files.get(&(id as u16))?).ok()
    });

    // idx3: midi (.mid under songs/ or jingles/); record which ids are jingles.
    let midi_names = PackFile::load(&pack_dir.join("midi.pack")).unwrap();
    let songs = asset_paths(&content_dir.join("songs"), "mid", &midi_names, "midi");
    let jingles = asset_paths(&content_dir.join("jingles"), "mid", &midi_names, "midi");
    let mut midi_jingles = vec![false; meta.midi_version.len()];
    let midi = stage(&meta.midi_version, &meta.midi_crc, "midi", true, |id| {
        let jingle = jingles.get(&(id as u16));
        midi_jingles[id] = jingle.is_some();
        fs::read(songs.get(&(id as u16)).or(jingle)?).ok()
    });

    // idx4: maps. Each .jm2 square encodes to a land + loc blob, placed at its
    // land_file / loc_file ids so the dat lands in ascending file-id order.
    let maps_dir = content_dir.join("maps");
    let map_names = PackFile::load(&pack_dir.join("map.pack")).unwrap();
    let mut maps: Vec<Option<Vec<u8>>> = vec![None; meta.map_version.len()];
    for entry in &meta.maps {
        let files = entry.files();
        for (id, name) in &files {
            assert_eq!(
                map_names.get_by_id(*id),
                Some(name.as_str()),
                "map.pack must contain {id}={name}"
            );
        }
        let path = maps_dir.join(format!("{}.jm2", files[0].1));
        let Ok(jm2) = fs::read(&path) else {
            warn!(
                "packing: map m{}_{} is in the version list but missing from content; cache will omit it",
                entry.map_x(),
                entry.map_z()
            );
            continue;
        };
        let (land, loc) = encode_jm2(&jm2);
        if meta
            .map_crc
            .get(entry.land_file as usize)
            .copied()
            .unwrap_or(0)
            == 0
            && let Some(slot) = maps.get_mut(entry.land_file as usize)
        {
            *slot = Some(land);
        }
        if meta
            .map_crc
            .get(entry.loc_file as usize)
            .copied()
            .unwrap_or(0)
            == 0
            && let Some(slot) = maps.get_mut(entry.loc_file as usize)
        {
            *slot = Some(loc);
        }
    }
    let maps = stage(&meta.map_version, &meta.map_crc, "map", false, |id| {
        maps[id].take()
    });
    debug!("  idx4: {} map squares", meta.maps.len());
    (vec![models, anims, midi, maps], midi_jingles)
}

pub fn build_ondemand_artifacts(content_dir: &Path, pack_dir: &Path) -> OndemandArtifacts {
    let meta = VersionListMeta::read(&pack_dir.join("version_list"));
    let (blobs, midi_jingles) = stage_bulk(content_dir, pack_dir, &meta);

    OndemandArtifacts {
        version_list: build_version_list(&blobs, &meta, &midi_jingles),
        #[cfg(before_274)]
        zip: build_zip(&blobs),
        blobs,
    }
}

#[cfg(before_274)]
fn build_zip(blobs: &OndemandBlobs) -> Vec<u8> {
    fflate(blobs.iter().enumerate().flat_map(|(archive, groups)| {
        groups
            .iter()
            .enumerate()
            .filter(|(_, data)| !data.is_empty())
            .map(move |(id, data)| (format!("{}.{id}", archive + 1), data.as_ref()))
    }))
}
