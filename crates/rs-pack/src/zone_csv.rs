//! The zone lists in `content/<rev>/maps` (`free2play.csv`, `multiway.csv`,
//! `ignore.csv`): one zone per line, `level_mx_mz_lx_lz`, the zone's origin
//! tile in its map square.

use crate::types::MapSquareCsv;
use std::collections::HashSet;
use std::fs;
use std::path::Path;
use tracing::warn;

/// The key a zone (8x8 tiles) has in a `MapSquareCsv`.
pub fn zone_key(y: u8, x: u16, z: u16) -> u32 {
    ((x >> 3) & 0x7FF) as u32 | ((((z >> 3) & 0x7FF) as u32) << 11) | (((y & 0x3) as u32) << 22)
}

pub fn load_csv_zones(path: &Path) -> MapSquareCsv {
    let mut set = HashSet::default();
    let Ok(content) = fs::read_to_string(path) else {
        return set;
    };
    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with("//") {
            continue;
        }
        let parts: Vec<&str> = line.split('_').collect();
        if parts.len() != 5 {
            continue;
        }
        let Ok(y) = parts[0].parse::<u8>() else {
            continue;
        };
        let Ok(mx) = parts[1].parse::<u16>() else {
            continue;
        };
        let Ok(mz) = parts[2].parse::<u16>() else {
            continue;
        };
        let Ok(lx) = parts[3].parse::<u16>() else {
            continue;
        };
        let Ok(lz) = parts[4].parse::<u16>() else {
            continue;
        };
        if lx % 8 != 0 || lz % 8 != 0 {
            warn!("CSV map line not aligned to zone: {}", line);
        }
        set.insert(zone_key(y, (mx << 6) + lx, (mz << 6) + lz));
    }
    set
}

/// Every zone of each map square in `path`, one `mx_mz` per line, as level-0 keys (the engine
/// flags a free zone on every level). A missing file lists none.
pub fn load_csv_squares(path: &Path) -> MapSquareCsv {
    let mut set = HashSet::default();
    let Ok(content) = fs::read_to_string(path) else {
        return set;
    };
    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with("//") {
            continue;
        }
        let square = line
            .split_once('_')
            .and_then(|(mx, mz)| Some((mx.parse::<u16>().ok()?, mz.parse::<u16>().ok()?)));
        let Some((mx, mz)) = square else {
            warn!("CSV square line not mx_mz: {}", line);
            continue;
        };
        for lx in (0..64).step_by(8) {
            for lz in (0..64).step_by(8) {
                set.insert(zone_key(0, (mx << 6) + lx, (mz << 6) + lz));
            }
        }
    }
    set
}

/// The zones a free-to-play world loads and lets its players stand in: `free2play.csv`'s, and
/// every zone of the squares in `free2play_server.csv`. That second list is the server's alone:
/// places off the world map that free players were put in (a tutorial's region copy, a random
/// event's arena), kept out of `free2play.csv`, which before rev 530 also draws the client's
/// world map.
pub fn load_free_zones(maps_dir: &Path) -> MapSquareCsv {
    let mut zones = load_csv_zones(&maps_dir.join("free2play.csv"));
    zones.extend(load_csv_squares(&maps_dir.join("free2play_server.csv")));
    zones
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_square_line_lists_its_64_zones() {
        let dir = std::env::temp_dir().join(format!("zone_csv_squares_{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("free2play_server.csv");
        fs::write(&path, "// the cellar\n57_77\n\nnot a square\n").unwrap();
        let zones = load_csv_squares(&path);
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(zones.len(), 64);
        assert!(zones.contains(&zone_key(0, 57 * 64, 77 * 64)));
        assert!(zones.contains(&zone_key(0, 57 * 64 + 63, 77 * 64 + 63)));
        assert!(!zones.contains(&zone_key(0, 58 * 64, 77 * 64)));
    }
}
