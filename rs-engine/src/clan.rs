//! A clan's settings as the 647 client takes them (rev 647 only).
//!
//! The client keeps the clan it belongs to (its "affined" clan) and the one it
//! visits as a guest (its "listened" clan) as two `ClanSettings` tables, filled
//! whole by CLANSETTINGS_FULL (`MapAreaConfig`, `Class169.method1134`). The
//! chat tab's clan list, the Clan Settings interface and the clan setup read
//! them through the `activeclansettings_*` clientscript commands
//! (`Class47`, 3702-3718). The server never sends CLANSETTINGS_DELTA: a delta
//! must name the table's update number, and a full table is always accepted.

use rs_db::{ClanRecord, ClanVar};
use rs_protocol::network::game::server::clansettings_full::ClansettingsFull;

/// The newest format the 647 client reads is 4. Version 3 has everything the
/// scripts use: version 4 adds one int `method1134` reads and drops, and
/// versions 1 and 2 lack the members' info and the settings table.
const VERSION: u8 = 3;

/// "useDisplayNames": members and bans are named, not hashed.
const DISPLAY_NAMES: u8 = 0x2;

/// The bit of a member's info the clan list reads as "Rated Clan Wars
/// Leader" (`clansettings_list_build`: `getaffinedextrainfo(slot, 30, 30)`).
const RCW_LEADER: i32 = 1 << 30;

/// The tag of each setting's type in the table (`method1134`: the high two
/// bits of the key).
const INT: i32 = 0;
const LONG: i32 = 1;
const TEXT: i32 = 2;

/// The table that tells the client its clan settings are gone.
pub fn cleared(affined: bool) -> ClansettingsFull {
    ClansettingsFull {
        affined,
        data: Vec::new(),
    }
}

/// The full table of `clan`'s settings, for the client of one of its members.
pub fn settings_full(affined: bool, clan: &ClanRecord) -> ClansettingsFull {
    ClansettingsFull {
        affined,
        data: settings_data(clan),
    }
}

/// `Class169.method1134`'s table.
pub fn settings_data(clan: &ClanRecord) -> Vec<u8> {
    let mut out = Vec::new();
    out.push(VERSION);
    out.push(DISPLAY_NAMES);
    // The update number: nothing here ever sends a delta.
    out.extend(0i32.to_be_bytes());
    // "anInt1447", which nothing reads.
    out.extend(0i32.to_be_bytes());
    out.extend((clan.members.len() as u16).to_be_bytes());
    out.push(clan.banned.len().min(255) as u8);
    string(&mut out, &clan.name);
    out.push(clan.allow_guests as u8);
    // The talk and kick ranks, then the two the client keeps for lootshare
    // and coinshare, which no 647 clientscript reads.
    out.push(clan.rank_talk as i8 as u8);
    out.push(clan.rank_kick as i8 as u8);
    out.push(0);
    out.push(0);
    for member in &clan.members {
        string(&mut out, &member.display_name);
        out.push(member.rank as i8 as u8);
        let info = if member.rcw_leader { RCW_LEADER } else { 0 };
        out.extend(info.to_be_bytes());
    }
    for name in clan.banned.iter().take(255) {
        string(&mut out, name);
    }
    out.extend((clan.vars.len() as u16).to_be_bytes());
    for (key, value) in &clan.vars {
        let tag = match value {
            ClanVar::Int(_) => INT,
            ClanVar::Long(_) => LONG,
            ClanVar::Text(_) => TEXT,
        };
        out.extend((key | tag << 30).to_be_bytes());
        match value {
            ClanVar::Int(v) => out.extend(v.to_be_bytes()),
            ClanVar::Long(v) => out.extend(v.to_be_bytes()),
            ClanVar::Text(v) => string(&mut out, v),
        }
    }
    out
}

/// A string, ended by 0. The client reads members' names with `fastgjstr`,
/// which takes an empty one as null: names are never empty.
fn string(out: &mut Vec<u8>, text: &str) {
    out.extend(text.bytes().filter(|&b| b != 0));
    out.push(0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use rs_db::ClanMember;

    /// `Class169.method1134`, as the client reads the table.
    #[derive(Debug, PartialEq)]
    struct Decoded {
        name: String,
        allow_guests: bool,
        ranks: [i8; 4],
        members: Vec<(String, i8, i32)>,
        banned: Vec<String>,
        vars: Vec<(i32, ClanVar)>,
    }

    struct Reader<'a>(&'a [u8]);

    impl Reader<'_> {
        fn g1(&mut self) -> u8 {
            let v = self.0[0];
            self.0 = &self.0[1..];
            v
        }
        fn g2(&mut self) -> u16 {
            u16::from(self.g1()) << 8 | u16::from(self.g1())
        }
        fn g4(&mut self) -> i32 {
            i32::from(self.g2()) << 16 | i32::from(self.g2())
        }
        fn g8(&mut self) -> i64 {
            i64::from(self.g4()) << 32 | i64::from(self.g4() as u32)
        }
        fn gjstr(&mut self) -> String {
            let end = self.0.iter().position(|&b| b == 0).unwrap();
            let text = String::from_utf8(self.0[..end].to_vec()).unwrap();
            self.0 = &self.0[end + 1..];
            text
        }
    }

    fn decode(data: &[u8]) -> Decoded {
        let mut r = Reader(data);
        let version = r.g1();
        assert!((1..=4).contains(&version), "version {version}");
        let flags = r.g1();
        assert_eq!(flags, 2, "display names only");
        let _update_num = r.g4();
        let _unread = r.g4();
        let member_count = r.g2();
        let banned_count = r.g1();
        let name = r.gjstr();
        if version >= 4 {
            r.g4();
        }
        let allow_guests = r.g1() == 1;
        let ranks = [r.g1() as i8, r.g1() as i8, r.g1() as i8, r.g1() as i8];
        let mut members = Vec::new();
        for _ in 0..member_count {
            let name = r.gjstr();
            let rank = r.g1() as i8;
            let info = if version >= 2 { r.g4() } else { 0 };
            members.push((name, rank, info));
        }
        let banned = (0..banned_count).map(|_| r.gjstr()).collect();
        let mut vars = Vec::new();
        if version >= 3 {
            for _ in 0..r.g2() {
                let key = r.g4();
                let value = match key >> 30 & 3 {
                    0 => ClanVar::Int(r.g4()),
                    1 => ClanVar::Long(r.g8()),
                    2 => ClanVar::Text(r.gjstr()),
                    tag => panic!("tag {tag}"),
                };
                vars.push((key & 0x3FFF_FFFF, value));
            }
        }
        assert!(r.0.is_empty(), "{} bytes left", r.0.len());
        Decoded {
            name,
            allow_guests,
            ranks,
            members,
            banned,
            vars,
        }
    }

    fn member(name: &str, rank: i16, rcw_leader: bool) -> ClanMember {
        ClanMember {
            name_hash: 1,
            display_name: name.into(),
            rank,
            recruiter: false,
            rcw_leader,
            job: String::new(),
        }
    }

    #[test]
    fn the_client_reads_the_table_back() {
        let clan = ClanRecord {
            id: 7,
            name: "The Spoons".into(),
            allow_guests: true,
            rank_talk: -1,
            rank_kick: 100,
            members: vec![
                member("Owner One", 126, false),
                member("Rec Ruit", 0, false),
                member("War Leader", 3, true),
            ],
            banned: vec!["Bad Guest".into()],
            vars: vec![
                (1, ClanVar::Text("Eat soup".into())),
                (3, ClanVar::Int(-5)),
                (16, ClanVar::Long(1 << 40)),
            ],
        };
        let full = settings_full(true, &clan);
        assert!(full.affined);
        assert_eq!(
            decode(&full.data),
            Decoded {
                name: "The Spoons".into(),
                allow_guests: true,
                ranks: [-1, 100, 0, 0],
                members: vec![
                    ("Owner One".into(), 126u8 as i8, 0),
                    ("Rec Ruit".into(), 0, 0),
                    ("War Leader".into(), 3, 1 << 30),
                ],
                banned: vec!["Bad Guest".into()],
                vars: clan.vars.clone(),
            }
        );
    }

    #[test]
    fn a_cleared_table_is_the_flag_alone() {
        assert!(cleared(false).data.is_empty());
    }
}
