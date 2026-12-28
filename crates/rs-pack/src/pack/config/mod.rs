#[cfg(since_530)]
use crate::archive::{self, ArchiveVersions};
#[cfg(since_530)]
use crate::cache::js5::PackedCache;
#[cfg(since_530)]
use crate::pack::js5::{PreparedGroup, insert_archive};
use crate::pack::pack::{ConfigProperties, ConfigSections};
#[cfg(since_530)]
use crate::pack::pack::{
    FileCache, collect_config_files, parse_config_sections, parse_config_sections_cached,
};
#[cfg(since_530)]
use crate::pack::pack_registry::PackedFile;
use crate::pack::pack_registry::{PackFile, PackId};
#[cfg(since_530)]
use crate::pack::packed_data::PackedData;
#[cfg(since_530)]
use anyhow::{Context, Result};
#[cfg(since_530)]
use rayon::prelude::*;
#[cfg(since_530)]
use rs_io::js5::{encode_group_entries, index::FileInfo};
#[cfg(since_530)]
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
#[cfg(since_530)]
use std::path::Path;

#[cfg(since_530)]
pub mod area;
#[cfg(since_530)]
pub mod bas;
#[cfg(since_647)]
pub mod billboard;
pub mod category;
#[cfg(since_647)]
pub mod controller;
#[cfg(since_647)]
pub mod cursor;
pub mod dbrow;
pub mod dbtable;
pub mod r#enum;
pub mod flo;
#[cfg(since_530)]
pub mod flu;
#[cfg(since_742)]
pub mod headbar;
#[cfg(since_647)]
pub mod hitmark;
pub mod hunt;
pub mod idk;
pub mod inv;
#[cfg(since_647)]
pub mod light;
pub mod loc;
#[cfg(since_647)]
pub mod mel;
#[cfg(all(since_274, before_530))]
pub mod mes;
pub mod mesanim;
#[cfg(since_530)]
pub mod msi;
pub mod npc;
pub mod obj;
pub mod param;
#[cfg(since_647)]
pub mod particleeffector;
#[cfg(since_647)]
pub mod particleemitter;
#[cfg(since_647)]
pub mod quest;
#[cfg(since_530)]
pub mod quickchatcat;
#[cfg(since_530)]
pub mod quickchatphrase;
pub mod seq;
#[cfg(since_742)]
pub mod skybox;
pub mod spotanim;
pub mod r#struct;
#[cfg(since_530)]
pub mod varc;
#[cfg(since_647)]
pub mod varclansetting;
#[cfg(since_647)]
pub mod varcon;
#[cfg(since_647)]
pub mod varconbit;
#[cfg(since_530)]
pub mod varobj;
pub mod varp;
#[cfg(since_254)]
pub mod varpbit;
pub mod vars;

#[cfg(since_530)]
pub(super) fn is_string_var(props: &ConfigProperties) -> bool {
    props
        .iter()
        .rev()
        .find(|(key, _)| key == "type")
        .is_some_and(|(_, value)| value == "string")
}

/// A table the cache holds empty, with section IDs from its pack registry.
#[cfg(since_530)]
pub fn pack_empty_table(source_dir: &Path, type_name: &str, pack: &PackFile) -> Result<PackedData> {
    let files = collect_config_files(source_dir, type_name);
    let sections = parse_config_sections(&files, &HashMap::new())?;
    let mut ids = BTreeSet::new();
    for name in sections.keys() {
        let id = pack
            .get_by_debugname(name)
            .with_context(|| format!("[{name}]: no {type_name}.pack id"))?;
        ids.insert(id);
    }
    let count = ids.last().map_or(0, |id| id + 1);
    let mut packed = PackedData::new(count);
    for id in 0..count {
        if ids.contains(&id) {
            packed.start_entry();
            packed.finish_entry();
        } else {
            packed.skip_entry();
        }
    }
    Ok(packed)
}

#[cfg(since_530)]
pub(super) const STRIDED_ARCHIVES: &[(u8, &str, u32)] = &[
    (archive::CONFIG_LOC, "loc", 256),
    (archive::CONFIG_ENUM, "enum", 256),
    (archive::CONFIG_NPC, "npc", 128),
    (archive::CONFIG_OBJ, "obj", 256),
    (archive::CONFIG_SEQ, "seq", 128),
    (archive::CONFIG_SPOTANIM, "spotanim", 256),
    (archive::CONFIG_VARPBIT, "varpbit", 1024),
];

#[cfg(since_530)]
pub fn pack_archives(
    store: &mut PackedCache,
    config: &HashMap<String, PackedFile>,
    versions: &HashMap<u8, ArchiveVersions>,
) -> Result<()> {
    let mut config_groups = BTreeMap::new();
    for &(name, gid) in archive::CONFIG_GROUPS {
        let entries = read_config_entries(config, name)?;
        if !entries.is_empty() {
            config_groups.insert(gid, entries);
        }
    }
    for &(name, gid, ..) in archive::CONFIG_EMPTY_TABLES {
        let entries = read_config_entries(config, name)?;
        if !entries.is_empty() {
            config_groups.insert(gid, entries);
        }
    }
    write_config_archive(store, archive::CONFIG, versions, config_groups)?;
    #[cfg(since_647)]
    write_config_archive(
        store,
        archive::BILLBOARDS,
        versions,
        BTreeMap::from([(0, read_config_entries(config, "billboard")?)]),
    )?;
    #[cfg(all(since_530, before_647))]
    write_config_archive(store, archive::PARTICLES, versions, BTreeMap::new())?;
    #[cfg(since_647)]
    write_config_archive(
        store,
        archive::PARTICLES,
        versions,
        BTreeMap::from([
            (0, read_config_entries(config, "particleemitter")?),
            (1, read_config_entries(config, "particleeffector")?),
        ]),
    )?;

    let mut quickchat = BTreeMap::new();
    let mut global = BTreeMap::new();
    for (gid, name) in [(0, "quickchatcat"), (1, "quickchatphrase")] {
        let (own, shared): (Vec<_>, Vec<_>) = read_config_entries(config, name)?
            .into_iter()
            .partition(|&(id, _)| id < archive::QUICKCHAT_GLOBAL_FIRST as u32);
        quickchat.insert(gid, own);
        global.insert(
            gid,
            shared
                .into_iter()
                .map(|(id, data)| (id - archive::QUICKCHAT_GLOBAL_FIRST as u32, data))
                .collect(),
        );
    }
    write_config_archive(store, archive::QUICKCHAT, versions, quickchat)?;
    write_config_archive(store, archive::QUICKCHAT_GLOBAL, versions, global)?;

    for &(aid, name, stride) in STRIDED_ARCHIVES {
        let entries = read_config_entries(config, name)?;
        if entries.is_empty() {
            continue;
        }
        let mut groups = BTreeMap::new();
        for (id, data) in entries {
            groups
                .entry(id / stride)
                .or_insert_with(Vec::new)
                .push((id % stride, data));
        }
        write_config_archive(store, aid, versions, groups)?;
    }
    Ok(())
}

#[cfg(since_530)]
fn read_config_entries<'a>(
    config: &'a HashMap<String, PackedFile>,
    name: &str,
) -> Result<Vec<(u32, &'a [u8])>> {
    let Some(client) = config.get(name).and_then(|file| file.client.as_ref()) else {
        return Ok(Vec::new());
    };
    Ok(PackedData::entries(&client.dat, &client.idx)
        .with_context(|| format!("Reading {name} configs"))?
        .filter(|(_, data)| !data.is_empty())
        .collect())
}

#[cfg(since_530)]
fn write_config_archive(
    store: &mut PackedCache,
    aid: u8,
    versions: &HashMap<u8, ArchiveVersions>,
    groups: BTreeMap<u32, Vec<(u32, &[u8])>>,
) -> Result<()> {
    let prepared = groups
        .into_par_iter()
        .map(|(gid, entries)| {
            let data = encode_group_entries(&entries);
            let mut group = PreparedGroup::new(aid, gid, &data, versions)?;
            group.files = entries
                .iter()
                .map(|&(id, _)| FileInfo {
                    id,
                    name_hash: None,
                })
                .collect();
            Ok(group)
        })
        .collect::<Result<Vec<_>>>()?;
    insert_archive(
        store,
        aid,
        archive::archive_format(aid).unwrap(),
        versions,
        prepared,
        "from configs",
    )
}

/// The sections of a kind's `_unpack/all.<kind>`: the configs the cache holds.
/// A section anywhere else is the server's own.
#[cfg(since_530)]
pub(super) fn cache_sections(file_cache: &FileCache, kind: &str) -> HashSet<String> {
    file_cache
        .collect(kind)
        .iter()
        .filter(|path| path.components().any(|part| part.as_os_str() == "_unpack"))
        .filter_map(|path| file_cache.read(path))
        .flat_map(str::lines)
        .filter_map(|line| {
            let line = line.split("//").next().unwrap_or(line).trim();
            line.strip_prefix('[')?.strip_suffix(']').map(str::to_owned)
        })
        .collect()
}

/// The cache's table for a type whose bodies only the server reads: an empty
/// entry per section.
#[cfg(since_530)]
pub(super) fn client_table(
    file_cache: &FileCache,
    kind: &str,
    pack: &PackFile,
    constants: &HashMap<String, String>,
) -> Result<PackedData> {
    client_table_with(file_cache, kind, pack, constants, |_, _, _| {})
}

/// The ids of the params the cache holds.
#[cfg(since_530)]
pub(super) fn cache_params(file_cache: &FileCache, param: &PackFile) -> HashSet<PackId> {
    cache_sections(file_cache, "param")
        .iter()
        .filter_map(|name| param.get_by_debugname(name))
        .collect()
}

/// A param the cache holds is written where it stands in the record, for both
/// sides. The server's own params stay on the server.
#[cfg(since_530)]
pub(super) fn mark_client_params(
    props: &[(String, String)],
    param: &PackFile,
    cache_params: &HashSet<PackId>,
) -> Vec<(String, String)> {
    props
        .iter()
        .map(|(key, value)| {
            let client = key == "param"
                && value
                    .split_once(',')
                    .and_then(|(name, _)| param.get_by_debugname(name.trim()))
                    .is_some_and(|id| cache_params.contains(&id));
            let key = if client { "clientparam" } else { key.as_str() };
            (key.to_owned(), value.clone())
        })
        .collect()
}

/// The cache's table, each `_unpack` section written by `write`. It ends at the
/// last of them. The server's own sections before that leave an empty entry and
/// any after it stay out.
#[cfg(since_530)]
pub(super) fn client_table_with(
    file_cache: &FileCache,
    kind: &str,
    pack: &PackFile,
    constants: &HashMap<String, String>,
    write: impl FnMut(&mut PackedData, &str, &ConfigProperties),
) -> Result<PackedData> {
    let configs = parse_config_sections_cached(file_cache, kind, constants)?;
    let cache = cache_sections(file_cache, kind);
    Ok(client_table_of(
        &configs,
        pack,
        |name, _| cache.contains(name),
        write,
    ))
}

/// [`client_table_with`] over parsed sections, with `client` telling which
/// sections the cache holds.
#[cfg(since_530)]
pub(super) fn client_table_of(
    configs: &ConfigSections,
    pack: &PackFile,
    client: impl Fn(&str, &ConfigProperties) -> bool,
    mut write: impl FnMut(&mut PackedData, &str, &ConfigProperties),
) -> PackedData {
    let sections: Vec<_> = (0..pack.max)
        .map(|id| {
            pack.get_by_id(id)
                .and_then(|name| configs.get(name).map(|props| (name, props)))
        })
        .collect();
    let count = sections
        .iter()
        .rposition(|section| section.is_some_and(|(name, props)| client(name, props)))
        .map_or(0, |last| last + 1);
    let mut table = PackedData::new(count as PackId);
    for section in &sections[..count] {
        match section {
            Some((name, props)) => {
                table.start_entry();
                if client(name, props) {
                    write(&mut table, name, props);
                }
                table.finish_entry();
            }
            None => table.skip_entry(),
        }
    }
    table
}

/// A table only the client reads: an entry per section, by registry id.
#[cfg(since_530)]
pub(super) fn client_config_table(
    file_cache: &FileCache,
    kind: &str,
    pack: &PackFile,
    constants: &HashMap<String, String>,
    mut write: impl FnMut(&mut PackedData, &str, &ConfigProperties),
) -> Result<PackedFile> {
    let configs = parse_config_sections_cached(file_cache, kind, constants)?;
    let mut client = PackedData::new(pack.max);
    for id in 0..pack.max {
        let section = pack
            .get_by_id(id)
            .and_then(|name| configs.get(name).map(|props| (name, props)));
        if let Some((name, props)) = section {
            client.start_entry();
            write(&mut client, name, props);
            client.finish_entry();
        } else {
            client.skip_entry();
        }
    }
    Ok(PackedFile {
        server: PackedData::default(),
        client: Some(client),
    })
}

pub(super) fn config_entry<'a>(
    kind: &str,
    pack: &'a PackFile,
    configs: &'a ConfigSections,
    id: PackId,
) -> Option<(&'a str, &'a ConfigProperties)> {
    let name = pack.get_by_id(id);
    if cfg!(before_530) && name.is_none() {
        panic!("Unknown {kind} id: {id}");
    }
    let name = name?;
    let props = configs.get(name);
    if cfg!(before_530) && props.is_none() {
        panic!("Unknown {kind} config: {name}");
    }
    Some((name, props?))
}
