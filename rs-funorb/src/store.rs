use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::{fs, io};

/// One game's update-server files, keyed by (archive, group).
///
/// Each file holds a group's container exactly as the server sends it:
/// compression byte, length, then the (compressed) data. The reference
/// tables are archive 255, group = archive; the master table is 255/255.
#[derive(Debug, Default)]
pub struct Game {
    /// The CRC the client sends after `0x0f`; FunOrb's `gamecrc` applet parameter.
    pub crc: i32,
    files: HashMap<(u8, u32), Arc<[u8]>>,
}

impl Game {
    pub fn new(crc: i32) -> Self {
        Self {
            crc,
            files: HashMap::new(),
        }
    }

    pub fn insert(&mut self, archive: u8, group: u32, container: Vec<u8>) {
        self.files.insert((archive, group), container.into());
    }

    pub fn get(&self, archive: u8, group: u32) -> Option<&Arc<[u8]>> {
        self.files.get(&(archive, group))
    }

    pub fn len(&self) -> usize {
        self.files.len()
    }

    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    /// Reads `<archive>-<group>.dat` files and the decimal `crc` file from `dir`.
    pub fn load(dir: &Path) -> io::Result<Self> {
        let crc = fs::read_to_string(dir.join("crc"))?;
        let crc = crc
            .trim()
            .parse()
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("crc: {e}")))?;
        let mut game = Self::new(crc);
        for entry in fs::read_dir(dir)? {
            let path = entry?.path();
            let Some(stem) = path
                .extension()
                .filter(|e| *e == "dat")
                .and(path.file_stem())
            else {
                continue;
            };
            let Some((a, g)) = stem.to_str().and_then(|s| s.split_once('-')) else {
                continue;
            };
            let (Ok(a), Ok(g)) = (a.parse(), g.parse()) else {
                continue;
            };
            game.insert(a, g, fs::read(&path)?);
        }
        Ok(game)
    }
}

/// The games the server knows, keyed by the game id in the handshake.
#[derive(Debug, Default)]
pub struct Games {
    games: HashMap<u16, Game>,
}

impl Games {
    pub fn insert(&mut self, id: u16, game: Game) {
        self.games.insert(id, game);
    }

    pub fn get(&self, id: u16) -> Option<&Game> {
        self.games.get(&id)
    }

    pub fn len(&self) -> usize {
        self.games.len()
    }

    pub fn is_empty(&self) -> bool {
        self.games.is_empty()
    }

    /// Loads every `<dir>/<game id>/` folder, as [`Game::load`] reads it.
    pub fn load(dir: &Path) -> io::Result<Self> {
        let mut games = Self::default();
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let Some(id) = entry.file_name().to_str().and_then(|n| n.parse().ok()) else {
                continue;
            };
            // `is_dir` follows links, so a game folder can live elsewhere.
            if entry.path().is_dir() {
                games.insert(id, Game::load(&entry.path())?);
            }
        }
        Ok(games)
    }
}
