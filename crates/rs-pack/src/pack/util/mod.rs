#[cfg(since_530)]
use crate::pack::config::param::type_name_to_char;
use crate::pack::pack_registry::{PackFile, PackId, PackRegistry};
#[cfg(since_289)]
use crate::pack::packed_data::PackedData;
use crate::pack::util::colour::RecolType;
#[cfg(before_530)]
use crate::types::ScriptVarType;
#[cfg(since_289)]
use anyhow::{Context, Result, bail};
use rs_io::crc;
use rs_ver::TypeId;
#[cfg(since_530)]
use std::array::from_fn;
#[cfg(since_289)]
use std::collections::BTreeMap;
use std::fmt::Display;
use std::fs;
use std::path::{Path, PathBuf};
use std::str::FromStr;

pub mod colour;
pub mod media;
pub mod palette;

pub fn parse_number<T, F>(value: &str, callback: F)
where
    T: FromStr + Into<T> + Copy,
    <T as FromStr>::Err: Display,
    F: FnOnce(T),
{
    match value.parse::<T>() {
        Ok(val) => {
            callback(val);
        }
        Err(e) => panic!("Invalid numeric value '{value}': {e}"),
    }
}

pub fn parse_hex<F>(value: &str, callback: F)
where
    F: FnOnce(i32),
{
    let hex_str = value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
        .unwrap_or(value);

    match i32::from_str_radix(hex_str, 16) {
        Ok(val) => callback(val),
        Err(e) => panic!("Invalid hex value '{value}': {e}"),
    }
}

pub fn parse_bool<F>(value: &str, callback: F)
where
    F: FnOnce(bool),
{
    callback(match value {
        "true" | "yes" | "1" => true,
        "false" | "no" | "0" => false,
        _ => panic!("Invalid boolean value '{value}'"),
    });
}

/// What the dumps call an unnamed config of a table.
pub fn placeholder_prefix(kind: &str) -> &str {
    match kind {
        "flo" => "overlay",
        "flu" => "underlay",
        "idk" => "idkit",
        "mel" => "mapelement",
        "particleeffector" => "pef",
        "particleemitter" => "pem",
        "quickchatcat" => "chatcat",
        "quickchatphrase" => "chatphrase",
        "sprites" => "graphic",
        "texture" => "material",
        "varpbit" => "varplayerbit",
        "varc" | "varcstr" => "varclient",
        "varcon" => "config43",
        "varn" => "varnpc",
        "varnbit" => "varnpcbit",
        "varobj" => "varobject",
        "varp" | "varpstr" => "varplayer",
        "vars" | "varsstr" => "varworld",
        _ => kind,
    }
}

/// Content names what it refers to: a number (or `-1` for `null`) where a
/// `kind` belongs is an error.
pub fn raw_id_error(kind: &str, value: &str) -> Option<String> {
    if value == "-1" {
        Some(format!("`-1` for a {kind}: use `null`"))
    } else if value.parse::<i64>().is_ok() {
        Some(format!("`{value}` is a raw {kind} id: use its name"))
    } else {
        None
    }
}

pub fn parse_ref(pack: &PackFile, kind: &str, value: &str, callback: impl FnOnce(u16)) {
    let id = match lookup_ref(pack, kind, value) {
        None => u16::MAX,
        #[cfg(before_530)]
        Some(id) => id,
        #[cfg(since_530)]
        Some(id) => {
            u16::try_from(id).unwrap_or_else(|_| panic!("{kind} reference exceeds 65535: {value}"))
        }
    };
    callback(id);
}

/// Parses a reference the client reads as a big smart from 742 on.
pub fn parse_bigid(pack: &PackFile, kind: &str, value: &str, callback: impl FnOnce(TypeId)) {
    #[cfg(before_742)]
    parse_ref(pack, kind, value, |id| callback(TypeId::new(id)));
    #[cfg(since_742)]
    callback(lookup_ref(pack, kind, value).map_or(TypeId::NULL, |id| {
        TypeId::try_from(id).unwrap_or_else(|_| panic!("{kind} reference out of range: {value}"))
    }));
}

pub(crate) fn lookup_ref(pack: &PackFile, kind: &str, value: &str) -> Option<PackId> {
    #[cfg(since_530)]
    let value = value
        .strip_prefix('"')
        .and_then(|value| value.strip_suffix('"'))
        .unwrap_or(value);
    if value == "null" {
        return None;
    }
    if let Some(id) = pack.get_by_debugname(value) {
        return Some(id);
    }
    if let Some(error) = raw_id_error(kind, value) {
        panic!("{error}");
    }
    #[cfg(since_530)]
    if kind == "texture"
        && let Some(suffix) = value.strip_prefix("material_")
        && let Some(id) = pack.get_by_debugname(&format!("texture_{suffix}"))
    {
        return Some(id);
    }
    panic!("{kind}.pack: unregistered name '{value}'")
}

pub fn parse_model_kind<F>(registry: &PackRegistry, kind: &str, key: &str, value: &str, callback: F)
where
    F: FnOnce((usize, TypeId)),
{
    if let Some(rest) = key.strip_prefix(kind)
        && let Ok(idx) = rest.parse::<usize>()
    {
        parse_bigid(&registry.model, "model", value, |v| {
            callback((idx, v));
        });
        return;
    }
    panic!("Invalid model format for key: '{key}' with value: '{value}'");
}

pub fn parse_recol<F>(key: &str, value: &str, callback: F)
where
    F: FnOnce(RecolType),
{
    #[cfg(since_530)]
    if let Some(rest) = key.strip_prefix("recolhsl") {
        let (num_part, suffix) = rest.split_at(rest.len().saturating_sub(1));
        if let (Ok(idx), Ok(val)) = (num_part.parse::<usize>(), value.parse::<u16>()) {
            match suffix {
                "s" => return callback(RecolType::S(idx, val)),
                "d" => return callback(RecolType::D(idx, val)),
                _ => {}
            }
        }
        panic!("Invalid recol format for key: '{key}' with value: '{value}'");
    }
    #[cfg(since_530)]
    if let Some(rest) = key.strip_prefix("recol") {
        let (num_part, suffix) = rest.split_at(rest.len().saturating_sub(1));
        if let (Ok(idx), Ok(val)) = (num_part.parse::<usize>(), value.parse::<u16>()) {
            let val = colour::rgb15_to_hsl16(val);
            match suffix {
                "s" => return callback(RecolType::S(idx, val)),
                "d" => return callback(RecolType::D(idx, val)),
                _ => {}
            }
        }
    }
    #[cfg(before_530)]
    if let Some(rest) = key.strip_prefix("recol") {
        let (num_part, suffix) = rest.split_at(rest.len().saturating_sub(1));
        if let (Ok(idx), Ok(val)) = (num_part.parse::<usize>(), value.parse::<u16>()) {
            match suffix {
                "s" => return callback(RecolType::S(idx, val)),
                "d" => return callback(RecolType::D(idx, val)),
                _ => {}
            }
        }
    }
    panic!("Invalid recol format for key: '{key}' with value: '{value}'");
}

pub fn parse_retex<F>(registry: &PackRegistry, key: &str, value: &str, callback: F)
where
    F: FnOnce(RecolType),
{
    if let Some(rest) = key.strip_prefix("retex") {
        let (num_part, suffix) = rest.split_at(rest.len().saturating_sub(1));
        // The all-ones retexture value has no texture file.
        #[cfg(since_530)]
        let value = if value == "material_65535" {
            "null"
        } else {
            value
        };
        parse_ref(&registry.texture, "texture", value, |v| {
            if let Ok(idx) = num_part.parse::<usize>() {
                match suffix {
                    "s" => callback(RecolType::S(idx, v)),
                    "d" => callback(RecolType::D(idx, v)),
                    _ => {}
                }
            }
        });
        return;
    }
    panic!("Invalid retex format for key: '{key}' with value: '{value}'");
}

pub fn parse_script_var_type<F>(value: &str, callback: F)
where
    F: FnOnce(char),
{
    #[cfg(before_530)]
    callback(ScriptVarType::from_type_name(value).to_char());
    #[cfg(since_530)]
    callback(type_name_to_char(value));
}

pub fn parse_coord(value: &str) -> Option<i32> {
    let parts: Vec<&str> = value.split('_').collect();
    if parts.len() != 5 {
        return None;
    }
    let y: i32 = parts[0].parse().ok()?;
    let mx: i32 = parts[1].parse().ok()?;
    let mz: i32 = parts[2].parse().ok()?;
    let lx: i32 = parts[3].parse().ok()?;
    let lz: i32 = parts[4].parse().ok()?;

    if lz < 0 || lx < 0 || mz < 0 || mx < 0 || y < 0 {
        return None;
    }
    if lz > 63 || lx > 63 || mz > 255 || mx > 255 || y > 3 {
        return None;
    }

    let x = (mx << 6) + lx;
    let z = (mz << 6) + lz;
    Some(z | (x << 14) | (y << 28))
}

pub fn walk(path: &Path) -> Vec<PathBuf> {
    let mut results = Vec::new();
    let Ok(entries) = fs::read_dir(path) else {
        return results;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if entry
            .file_type()
            .is_ok_and(|kind| kind.is_dir() || kind.is_symlink() && path.is_dir())
        {
            results.extend(walk(&path));
        } else {
            results.push(path);
        }
    }
    results
}

pub fn load_order(path: &Path) -> Vec<u16> {
    let Ok(text) = fs::read_to_string(path) else {
        return Vec::new();
    };
    text.lines()
        .filter_map(|l| l.trim().parse::<u16>().ok())
        .collect()
}

pub fn parse_csv_values(s: &str) -> Vec<String> {
    let mut vals = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    for ch in s.chars() {
        if ch == '"' {
            in_quotes = !in_quotes;
        } else if ch == ',' && !in_quotes {
            vals.push(current.trim().to_string());
            current = String::new();
        } else {
            current.push(ch);
        }
    }
    vals.push(current.trim().to_string());
    vals
}

#[cfg(since_530)]
pub fn pack_pairs(
    packed: &mut PackedData,
    code: u8,
    source: &[(usize, u16)],
    dest: &[(usize, u16)],
) {
    if source.is_empty() {
        return;
    }
    assert_eq!(
        source.len(),
        dest.len(),
        "Mismatched recolour or retexture pairs"
    );
    packed.p1(code);
    packed.p1(u8::try_from(source.len()).expect("Too many recolour or retexture pairs"));
    for ((_, source), (_, dest)) in source.iter().zip(dest) {
        packed.p2(*source);
        packed.p2(*dest);
    }
}

#[cfg(since_530)]
pub fn config_key_index(key: &str, prefix: &str) -> Option<usize> {
    key.strip_prefix(prefix)?.parse().ok()
}

/// A recol/retex index mask from its comma-separated bit indices.
#[cfg(since_742)]
pub fn parse_mask_indices(value: &str) -> u16 {
    value.split(',').fold(0, |mask, index| {
        let index: u16 = index
            .trim()
            .parse()
            .unwrap_or_else(|_| panic!("Invalid index list: {value}"));
        mask | 1 << index
    })
}

#[cfg(since_530)]
/// A colour as `0xRRGGBB` or `0xAARRGGBB`.
#[cfg(since_530)]
pub fn parse_colour(value: &str) -> i32 {
    let hex = value
        .strip_prefix("0x")
        .unwrap_or_else(|| panic!("Invalid colour: {value}"));
    u32::from_str_radix(hex, 16).unwrap_or_else(|_| panic!("Invalid colour: {value}")) as i32
}

#[cfg(since_530)]
pub fn parse_numbers<T: FromStr, const N: usize>(value: &str) -> [T; N] {
    let mut values = value.split(',');
    let result = from_fn(|_| {
        values
            .next()
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or_else(|| panic!("Invalid numeric tuple: {value}"))
    });
    assert!(values.next().is_none(), "Too many values: {value}");
    result
}

#[cfg(since_530)]
/// The recolours of a record, in one opcode 40.
#[cfg(since_530)]
pub fn pack_recol_pairs(packed: &mut PackedData, props: &[(String, String)]) {
    let mut pairs = BTreeMap::new();
    for (key, value) in props {
        parse_recol(key, value, |v| match v {
            RecolType::S(index, v) => pairs.entry(index).or_insert([0u16; 2])[0] = v,
            RecolType::D(index, v) => pairs.entry(index).or_insert([0u16; 2])[1] = v,
        });
    }
    write_pairs(packed, 40, &pairs);
}

/// The retextures of a record, in one opcode 41.
#[cfg(since_530)]
pub fn pack_retex_pairs(
    packed: &mut PackedData,
    props: &[(String, String)],
    registry: &PackRegistry,
) {
    let mut pairs = BTreeMap::new();
    for (key, value) in props {
        parse_retex(registry, key, value, |v| match v {
            RecolType::S(index, v) => pairs.entry(index).or_insert([0u16; 2])[0] = v,
            RecolType::D(index, v) => pairs.entry(index).or_insert([0u16; 2])[1] = v,
        });
    }
    write_pairs(packed, 41, &pairs);
}

#[cfg(since_530)]
fn write_pairs(packed: &mut PackedData, code: u8, pairs: &BTreeMap<usize, [u16; 2]>) {
    if let Some((&count, _)) = pairs.last_key_value() {
        packed.p1(code);
        packed.p1(u8::try_from(count).expect("Too many pairs"));
        for index in 1..=count {
            for value in pairs.get(&index).copied().unwrap_or_default() {
                packed.p2(value);
            }
        }
    }
}

/// A sound by name, and whether it is a vorbis file rather than a synth.
#[cfg(since_530)]
pub fn parse_sound(registry: &PackRegistry, value: &str) -> (u16, bool) {
    if let Some(id) = registry.vorbis.get_by_debugname(value) {
        return (u16::try_from(id).expect("Vorbis id exceeds 65535"), true);
    }
    let mut id = u16::MAX;
    parse_ref(&registry.synth, "synth", value, |v| id = v);
    (id, false)
}

/// `op,cursor`, with the op counted from one.
#[cfg(since_530)]
pub fn pack_cursor(packed: &mut PackedData, code: u8, value: &str, registry: &PackRegistry) {
    let (op, cursor) = value
        .split_once(',')
        .unwrap_or_else(|| panic!("Invalid cursor: {value}"));
    let op = op
        .trim()
        .parse::<u8>()
        .unwrap_or_else(|_| panic!("Invalid cursor op: {value}"));
    packed.p1(code);
    packed.p1(op - 1);
    parse_cursor(registry, cursor.trim(), |v| packed.p2(v));
}

/// A cursor by name, or by id before 647, whose caches have no cursor table.
#[cfg(since_530)]
pub fn parse_cursor(registry: &PackRegistry, value: &str, callback: impl FnOnce(u16)) {
    #[cfg(all(since_530, before_647))]
    {
        let _ = registry;
        if let Some(error) = raw_id_error("cursor", value) {
            panic!("{error}");
        }
        let id = value
            .strip_prefix("cursor_")
            .unwrap_or_else(|| panic!("Unknown cursor: {value}"));
        parse_number(id, callback);
    }
    #[cfg(since_647)]
    parse_ref(&registry.cursor, "cursor", value, callback);
}

/// A record's `multivar` and target lines as one opcode: `codes.0`, or
/// `codes.1` when one of the lines is the default.
#[cfg(since_289)]
pub fn pack_multi(
    packed: &mut PackedData,
    codes: (u8, u8),
    props: &[(String, String)],
    (kind, pack): (&str, &PackFile),
    write: fn(&mut PackedData, i32),
    registry: &PackRegistry,
    name: &str,
) -> Result<()> {
    #[cfg(before_530)]
    let lookup = |pack: &PackFile, name: &str| pack.get_by_debugname(name).map(u32::from);
    #[cfg(since_530)]
    let lookup = PackFile::get_by_debugname;
    let mut varpbit = u16::MAX;
    let mut varp = u16::MAX;
    let mut default = None;
    let mut targets = BTreeMap::new();
    for (key, value) in props {
        if key == "multivar" {
            let bit = lookup(&registry.varpbit, value);
            let var = lookup(&registry.varp, value);
            match (bit, var) {
                (Some(id), None) => varpbit = u16::try_from(id)?,
                (None, Some(id)) => varp = u16::try_from(id)?,
                (Some(_), Some(_)) => bail!("{name}: ambiguous multivar '{value}'"),
                (None, None) => bail!("{name}: unknown multivar '{value}'"),
            }
        } else {
            let (index, target) = value
                .split_once(',')
                .with_context(|| format!("{name}: invalid {key} '{value}'"))?;
            let target = target.trim();
            let id =
                if target == "null" {
                    -1
                } else {
                    i32::try_from(lookup(pack, target).with_context(|| {
                        format!("{name}: unknown {key} '{target}' in {kind}.pack")
                    })?)?
                };
            if index.trim() == "default" {
                if cfg!(before_530) {
                    bail!("{name}: {key} has no default in this revision");
                }
                default = Some(id);
            } else {
                targets.insert(index.trim().parse::<u8>()?, id);
            }
        }
    }
    packed.p1(if default.is_some() { codes.1 } else { codes.0 });
    packed.p2(varpbit);
    // Revision 289 only has a varpbit selector. From 291 either selector can be used.
    #[cfg(before_291)]
    if varp != u16::MAX {
        bail!("{name}: multivar requires a varpbit in this revision");
    }
    #[cfg(since_291)]
    packed.p2(varp);
    if let Some(default) = default {
        write(packed, default);
    }
    let count = targets.last_key_value().map_or(0, |(&index, _)| index);
    packed.p1(count);
    for index in 0..=count {
        write(packed, targets.get(&index).copied().unwrap_or(-1));
    }
    Ok(())
}

#[cfg(since_530)]
pub fn pack_indexed_pairs(
    packed: &mut PackedData,
    code: u8,
    props: &[(String, String)],
    first: char,
) {
    let mut pairs = BTreeMap::new();
    for (key, value) in props {
        let index: u8 = key[5..key.len() - 1].parse().expect("Invalid pair index");
        assert!(index > 0, "Pair index starts at 1: {key}");
        let pair = pairs.entry(index).or_insert([0u16; 2]);
        pair[usize::from(!key.ends_with(first))] =
            value.trim().parse().expect("Invalid pair value");
    }
    if let Some((&count, _)) = pairs.last_key_value() {
        packed.p1(code);
        packed.p1(count);
        for index in 1..=count {
            for value in pairs.get(&index).copied().unwrap_or_default() {
                packed.p2(value);
            }
        }
    }
}

#[cfg(since_530)]
pub fn pack_indexed_values<F: Fn(&mut PackedData, &str)>(
    packed: &mut PackedData,
    code: u8,
    props: &[(String, String)],
    prefix: &str,
    write: F,
) {
    let values: BTreeMap<_, _> = props
        .iter()
        .map(|(key, value)| {
            let index = u8::try_from(config_key_index(key, prefix).expect("Invalid value index"))
                .expect("Too many values");
            assert!(index > 0, "Value index starts at 1: {key}");
            (index, value.as_str())
        })
        .collect();
    if let Some((&count, _)) = values.last_key_value() {
        packed.p1(code);
        packed.p1(count);
        for index in 1..=count {
            write(packed, values.get(&index).copied().unwrap_or("0"));
        }
    }
}

pub fn verify_crc(name: &str, data: &[u8], expected: i32) {
    let actual = crc::getcrc(data, 0, data.len());
    assert_eq!(
        actual, expected,
        "CRC mismatch ['{name}']: Got: {actual}, Expected: {expected}"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reference_is_a_name() {
        let objs = PackFile::parse("995=coins\n");
        let mut id = 0;
        parse_ref(&objs, "obj", "coins", |v| id = v);
        assert_eq!(id, 995);
        parse_ref(&objs, "obj", "null", |v| id = v);
        assert_eq!(id, u16::MAX);
        assert_eq!(raw_id_error("obj", "coins"), None);
        assert_eq!(
            raw_id_error("obj", "-1").as_deref(),
            Some("`-1` for a obj: use `null`")
        );
    }

    #[test]
    #[should_panic(expected = "`995` is a raw obj id: use its name")]
    fn a_raw_id_is_an_error() {
        parse_ref(&PackFile::parse("995=coins\n"), "obj", "995", |_| {});
    }

    #[test]
    #[should_panic(expected = "obj.pack: unregistered name 'obj_995'")]
    fn a_placeholder_must_be_registered() {
        parse_ref(&PackFile::parse("995=coins\n"), "obj", "obj_995", |_| {});
    }
}
