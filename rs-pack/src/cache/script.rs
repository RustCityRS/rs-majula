use rs_io::Packet;
use runec::opcodes::{PUSH_CONSTANT_STRING, is_large_operand};
use rustc_hash::FxHashMap;
use std::borrow::Cow;
use std::fs;
use std::path::Path;
use std::sync::Arc;

pub struct ScriptProvider {
    pub names: FxHashMap<Box<str>, i32>,
    pub scripts: Box<[Option<Arc<Script>>]>,
    pub lookups: FxHashMap<i32, i32>,
    /// The type keys of scripts written for an interface component
    /// (`[if_button,trademain:accept_button]`), each with every such script under it, in load
    /// order ([`lookups`](Self::lookups) holds only the last). A type key keeps the low 22 bits of
    /// its type (rs-runec 0.7.6's `compute_lookup_key` hashes a component "into 32 bits"), and
    /// from 530 a component is its interface `<< 16`: the same component of interfaces 64 apart
    /// shares a key (`trademain:accept_button`, 335:16, and
    /// `lore_pouch_creation_combined:lore_pouch_layer`, 79:16). See
    /// [`get_by_type`](Self::get_by_type).
    pub components: FxHashMap<i32, Box<[i32]>>,
}

impl ScriptProvider {
    pub fn from_bytes(dat_bytes: &[u8], idx_bytes: &[u8]) -> ScriptProvider {
        let mut dat = Packet::from(dat_bytes.to_vec());
        let mut idx = Packet::from(idx_bytes.to_vec());

        let count = dat.g4s() as usize;
        idx.pos += 4;

        dat.g4s(); // compiled version

        let mut names: FxHashMap<Box<str>, i32> =
            FxHashMap::with_capacity_and_hasher(count, Default::default());
        let mut scripts = vec![None; count];
        let mut lookups: FxHashMap<i32, i32> =
            FxHashMap::with_capacity_and_hasher(count, Default::default());
        let mut components: FxHashMap<i32, Vec<i32>> = FxHashMap::default();

        for (index, slot) in scripts.iter_mut().enumerate() {
            let length = idx.g4s() as usize;
            if length == 0 {
                continue;
            }

            let id = index as i32;

            let start = dat.pos;
            let end = start + length;

            let script = Script::new(&mut dat, id, length);

            let info = &script.info;
            names.insert(info.name.clone(), id);
            if info.lookup != -1 {
                lookups.insert(info.lookup, id);
                if Self::is_type_key(info.lookup)
                    && info.subject().is_some_and(|subject| subject.contains(':'))
                {
                    components.entry(info.lookup).or_default().push(id);
                }
            }

            if dat.pos > end {
                panic!("Script {index} has read past end!");
            }

            dat.pos = end;

            *slot = Some(Arc::new(script));
        }

        ScriptProvider {
            names,
            scripts: Box::from(scripts),
            lookups,
            components: components
                .into_iter()
                .map(|(key, ids)| (key, ids.into_boxed_slice()))
                .collect(),
        }
    }

    pub fn io(&mut self, dat_path: &Path, idx_path: &Path) -> anyhow::Result<()> {
        let dat = fs::read(dat_path)?;
        let idx = fs::read(idx_path)?;
        *self = Self::from_bytes(&dat, &idx);
        Ok(())
    }

    #[inline]
    pub fn get_by_id(&self, id: i32) -> Option<&Arc<Script>> {
        self.scripts.get(id as usize).and_then(|s| s.as_ref())
    }

    #[inline]
    pub fn get_by_lookup(&self, key: i32) -> Option<&Arc<Script>> {
        self.lookups.get(&key).and_then(|&id| self.get_by_id(id))
    }

    /// The lookup key of trigger `trigger`'s script for type `t`. It widens
    /// through i64 before truncating, as the compiler does: from 647 an
    /// interface trigger keys by the 32-bit component hash.
    pub fn type_key(trigger: i32, t: i32) -> i32 {
        (((t as i64) << 10) | (0x2 << 8) | trigger as i64) as i32
    }

    /// The lookup key of trigger `trigger`'s script for category `c`.
    pub fn category_key(trigger: i32, c: i32) -> i32 {
        trigger | (0x1 << 8) | (c << 10)
    }

    /// Whether `key` is a [`type_key`](Self::type_key): tag 2 in bits 8-9.
    pub const fn is_type_key(key: i32) -> bool {
        (key >> 8) & 3 == 2
    }

    /// Trigger `trigger`'s script for type `t`, else for category `c` (-1 for
    /// none), else its default.
    pub fn get_by_trigger(
        &self,
        trigger: i32,
        t: Option<i32>,
        c: Option<i32>,
    ) -> Option<&Arc<Script>> {
        self.get_by_trigger_named(trigger, t, c, |_| None)
    }

    /// [`get_by_trigger`](Self::get_by_trigger), where `name` gives a component's name as
    /// scripts write it (`interface:component`) for [`get_by_type`](Self::get_by_type).
    pub fn get_by_trigger_named<'n>(
        &self,
        trigger: i32,
        t: Option<i32>,
        c: Option<i32>,
        name: impl FnOnce(i32) -> Option<Cow<'n, str>>,
    ) -> Option<&Arc<Script>> {
        t.and_then(|t| self.get_by_type(trigger, t, name))
            .or_else(|| {
                c.filter(|&c| c != -1)
                    .and_then(|c| self.get_by_lookup(Self::category_key(trigger, c)))
            })
            .or_else(|| self.get_by_lookup(trigger))
    }

    /// Trigger `trigger`'s script for type `t` itself, with no category or default. Under the key
    /// of a component's script (see [`components`](Self::components)) `t` is a component, and
    /// its script is the one written for it, `name(t)`, of every script under the key: none if
    /// no script is. Where `name` gives none (before 530, where a component is all of its key),
    /// the key alone decides.
    pub fn get_by_type<'n>(
        &self,
        trigger: i32,
        t: i32,
        name: impl FnOnce(i32) -> Option<Cow<'n, str>>,
    ) -> Option<&Arc<Script>> {
        let key = Self::type_key(trigger, t);
        let Some(ids) = self.components.get(&key) else {
            return self.get_by_lookup(key);
        };
        let Some(name) = name(t) else {
            return self.get_by_lookup(key);
        };
        ids.iter()
            .filter_map(|&id| self.get_by_id(id))
            .find(|script| {
                script
                    .info
                    .subject()
                    .is_some_and(|written| same_component(written, &name))
            })
    }

    pub fn get_by_name(&self, name: &str) -> Option<&Arc<Script>> {
        self.names.get(name).and_then(|&id| self.get_by_id(id))
    }

    pub fn count(&self) -> usize {
        self.scripts.iter().filter(|s| s.is_some()).count()
    }
}

/// Whether `written`, a component as a script names it, is `named`, as the server names it
/// (`interface:component`, the pack's names in identifier form). The compiler finds a script's
/// component with each `_` between a letter and a digit dropped (rs-runec `normalize_comp_name`),
/// so `com_14` and `com14` are one component.
fn same_component(written: &str, named: &str) -> bool {
    fn form(name: &str) -> impl Iterator<Item = u8> + '_ {
        let bytes = name.as_bytes();
        bytes.iter().enumerate().filter_map(move |(i, &b)| {
            let joins = b == b'_'
                && i > 0
                && bytes[i - 1].is_ascii_alphabetic()
                && bytes.get(i + 1).is_some_and(u8::is_ascii_digit);
            (!joins).then_some(b)
        })
    }
    match (written.split_once(':'), named.split_once(':')) {
        (Some((wi, wc)), Some((ni, nc))) => wi == ni && form(wc).eq(form(nc)),
        _ => false,
    }
}

#[derive(Debug, Clone)]
pub struct ScriptInfo {
    pub name: Box<str>,
    pub path: Box<str>,
    pub lookup: i32,
    pub params: Box<[u8]>,
    pub pcs: Box<[i32]>,
    pub lines: Box<[i32]>,
}

impl ScriptInfo {
    /// The subject the script was written for, from its name: `trademain:accept_button` for
    /// `[if_button,trademain:accept_button]`.
    pub fn subject(&self) -> Option<&str> {
        let (_, subject) = self
            .name
            .strip_prefix('[')?
            .strip_suffix(']')?
            .split_once(',')?;
        Some(subject)
    }

    pub fn line_number(&self, pc: i32) -> i32 {
        for (i, &pcs) in self.pcs.iter().enumerate() {
            if pcs > pc {
                return self.lines.get(i.wrapping_sub(1)).copied().unwrap_or(0);
            }
        }
        self.lines.last().copied().unwrap_or(0)
    }

    pub fn file_name(&self) -> &str {
        Path::new(&*self.path)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(&self.path)
    }
}

#[derive(Debug)]
pub struct Script {
    pub id: i32,
    pub int_arg_count: u16,
    pub string_arg_count: u16,
    pub int_local_count: u16,
    pub string_local_count: u16,
    pub opcodes: Box<[u16]>,
    pub int_operands: Box<[i32]>,
    pub strings: Box<[Box<str>]>,
    pub switch_tables: Box<[FxHashMap<i32, i32>]>,
    pub info: ScriptInfo,
}

impl Script {
    pub fn new(dat: &mut Packet, id: i32, length: usize) -> Self {
        let start = dat.pos;
        let end = start + length;

        if end < 16 {
            panic!("Invalid script file (minimum length) must be 16 bytes.");
        }

        dat.pos = end - 2;

        let trailer_len = dat.g2() as usize;
        let trailer_pos = end - trailer_len - 12 - 2;

        if trailer_pos >= end {
            panic!("Invalid script file (bad trailer pos).");
        }

        dat.pos = trailer_pos;

        let instructions = dat.g4s() as usize;
        let int_local_count = dat.g2();
        let string_local_count = dat.g2();
        let int_arg_count = dat.g2();
        let string_arg_count = dat.g2();
        let switch_count = dat.g1() as usize;

        let mut switch_tables: Vec<FxHashMap<i32, i32>> = Vec::with_capacity(switch_count);
        for _ in 0..switch_count {
            let count = dat.g2() as usize;
            let mut table: FxHashMap<i32, i32> =
                FxHashMap::with_capacity_and_hasher(count, Default::default());

            for _ in 0..count {
                table.insert(dat.g4s(), dat.g4s());
            }

            switch_tables.push(table);
        }

        dat.pos = start;
        let name = dat.gjstr(0);
        let path = dat.gjstr(0);
        let lookup = dat.g4s();

        let params_count = dat.g1() as usize;
        let mut params = vec![0; params_count];
        for param in params.iter_mut() {
            *param = dat.g1();
        }

        let lines_count = dat.g2() as usize;
        let mut pcs = vec![0; lines_count];
        let mut lines = vec![0; lines_count];
        for index in 0..lines_count {
            pcs[index] = dat.g4s();
            lines[index] = dat.g4s();
        }

        let info = ScriptInfo {
            name: name.into_boxed_str(),
            path: path.into_boxed_str(),
            lookup,
            params: params.into_boxed_slice(),
            pcs: pcs.into_boxed_slice(),
            lines: lines.into_boxed_slice(),
        };

        let mut opcodes: Vec<u16> = vec![0; instructions];
        let mut int_operands: Vec<i32> = vec![0; instructions];
        let mut strings: Vec<Box<str>> = Vec::new();

        let mut pc: usize = 0;
        while trailer_pos > dat.pos {
            let code = dat.g2();

            if code == PUSH_CONSTANT_STRING {
                int_operands[pc] = strings.len() as i32;
                strings.push(dat.gjstr(0).into_boxed_str());
            } else if is_large_operand(code) {
                int_operands[pc] = dat.g4s();
            } else {
                int_operands[pc] = dat.g1() as i32;
            }

            opcodes[pc] = code;
            pc += 1;
        }

        Script {
            id,
            int_arg_count,
            string_arg_count,
            int_local_count,
            string_local_count,
            opcodes: opcodes.into_boxed_slice(),
            int_operands: int_operands.into_boxed_slice(),
            strings: strings.into_boxed_slice(),
            switch_tables: switch_tables.into_boxed_slice(),
            info,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use runec::opcodes::PUSH_CONSTANT_INT;

    #[test]
    fn string_pushes_index_the_string_table() {
        let mut bytes = b"test\0test\0".to_vec();
        bytes.extend((-1i32).to_be_bytes()); // lookup
        bytes.push(0); // params
        bytes.extend(0u16.to_be_bytes()); // lines
        bytes.extend(PUSH_CONSTANT_STRING.to_be_bytes());
        bytes.extend(b"hi\0");
        bytes.extend(PUSH_CONSTANT_INT.to_be_bytes());
        bytes.extend(7i32.to_be_bytes());
        bytes.extend(PUSH_CONSTANT_STRING.to_be_bytes());
        bytes.extend(b"yo\0");
        bytes.extend(3i32.to_be_bytes()); // instructions
        bytes.extend([0; 8]); // locals and args
        bytes.push(0); // switches
        bytes.extend(1u16.to_be_bytes()); // trailer length
        let length = bytes.len();

        let script = Script::new(&mut Packet::from(bytes), 0, length);

        assert_eq!(*script.int_operands, [0, 7, 1]);
        assert_eq!(
            script.strings.iter().map(|s| &**s).collect::<Vec<_>>(),
            ["hi", "yo"]
        );
    }

    /// A compiled script with no instructions.
    fn compiled(name: &str, lookup: i32) -> Vec<u8> {
        let mut bytes = format!("{name}\0test\0").into_bytes();
        bytes.extend(lookup.to_be_bytes());
        bytes.push(0); // params
        bytes.extend(0u16.to_be_bytes()); // lines
        bytes.extend(0i32.to_be_bytes()); // instructions
        bytes.extend([0; 8]); // locals and args
        bytes.push(0); // switches
        bytes.extend(1u16.to_be_bytes()); // trailer length
        bytes
    }

    fn provider(scripts: &[(&str, i32)]) -> ScriptProvider {
        let (mut dat, mut idx) = (Vec::new(), Vec::new());
        dat.extend((scripts.len() as i32).to_be_bytes());
        dat.extend(0i32.to_be_bytes()); // compiled version
        idx.extend((scripts.len() as i32).to_be_bytes());
        for &(name, lookup) in scripts {
            let script = compiled(name, lookup);
            idx.extend((script.len() as i32).to_be_bytes());
            dat.extend(script);
        }
        ScriptProvider::from_bytes(&dat, &idx)
    }

    /// rs-vm's `ServerTriggerType::IfButton` and `InvButton1` (`if_button1`).
    const IF_BUTTON: i32 = 147;
    const IF_BUTTON1: i32 = 149;
    /// 647's trademain:accept_button and lore_pouch_creation_combined:lore_pouch_layer: one
    /// component of interfaces 256 apart.
    const ACCEPT: i32 = (335 << 16) | 16;
    const POUCHES: i32 = (79 << 16) | 16;
    const ACCEPT_NAME: &str = "trademain:accept_button";
    const POUCHES_NAME: &str = "lore_pouch_creation_combined:lore_pouch_layer";

    /// The engine's names for the test's components.
    fn named(com: i32) -> Option<Cow<'static, str>> {
        Some(Cow::Borrowed(match com {
            ACCEPT => ACCEPT_NAME,
            POUCHES => POUCHES_NAME,
            ACCEPT_BELOW => "accept_below:com_16",
            MAGIC => "magic:sb2",
            STATS => "stats:defence_button",
            _ => return None,
        }))
    }

    const ACCEPT_BELOW: i32 = (15 << 16) | 16;
    const MAGIC: i32 = (192 << 16) | 28;
    const STATS: i32 = (320 << 16) | 28;

    fn found(scripts: &ScriptProvider, trigger: i32, com: i32) -> Option<String> {
        scripts
            .get_by_trigger_named(trigger, Some(com), None, named)
            .map(|s| s.info.name.to_string())
    }

    /// One component's button script is not another's that its key cannot tell apart.
    #[test]
    fn a_component_takes_only_its_own_script() {
        assert_eq!(
            ScriptProvider::type_key(IF_BUTTON1, ACCEPT),
            ScriptProvider::type_key(IF_BUTTON1, POUCHES),
            "the key keeps 22 bits"
        );
        let scripts = provider(&[
            (
                "[if_button1,lore_pouch_creation_combined:lore_pouch_layer]",
                ScriptProvider::type_key(IF_BUTTON1, POUCHES),
            ),
            (
                "[if_button,trademain:accept_button]",
                ScriptProvider::type_key(IF_BUTTON, ACCEPT),
            ),
        ]);
        assert_eq!(
            found(&scripts, IF_BUTTON1, ACCEPT),
            None,
            "Accept has no if_button1 script of its own"
        );
        assert_eq!(
            found(&scripts, IF_BUTTON1, ACCEPT_BELOW),
            None,
            "nor does the same component of an interface under 64, whose id the key holds"
        );
        assert_eq!(
            found(&scripts, IF_BUTTON, ACCEPT).as_deref(),
            Some("[if_button,trademain:accept_button]")
        );
        assert_eq!(
            found(&scripts, IF_BUTTON1, POUCHES).as_deref(),
            Some("[if_button1,lore_pouch_creation_combined:lore_pouch_layer]")
        );
        assert!(
            scripts
                .get_by_trigger(IF_BUTTON1, Some(ACCEPT), None)
                .is_some(),
            "with no names (before 530), the key alone, as before"
        );
    }

    /// Two scripts compiled to one key both stay reachable, each from its own component.
    #[test]
    fn scripts_sharing_a_key_are_each_found_by_their_component() {
        let key = ScriptProvider::type_key(IF_BUTTON, MAGIC);
        assert_eq!(key, ScriptProvider::type_key(IF_BUTTON, STATS));
        let scripts = provider(&[
            ("[if_button,magic:sb2]", key),
            ("[if_button,stats:defence_button]", key),
        ]);
        assert_eq!(scripts.components.get(&key).map(|ids| ids.len()), Some(2));
        assert_eq!(
            found(&scripts, IF_BUTTON, MAGIC).as_deref(),
            Some("[if_button,magic:sb2]")
        );
        assert_eq!(
            found(&scripts, IF_BUTTON, STATS).as_deref(),
            Some("[if_button,stats:defence_button]")
        );
    }

    /// A script for an npc, obj or loc keeps its plain key: nothing asks for a name.
    #[test]
    fn a_type_that_is_not_a_component_is_found_by_its_key() {
        const OPNPC1: i32 = 1;
        let key = ScriptProvider::type_key(OPNPC1, 2010);
        let scripts = provider(&[("[opnpc1,hans]", key)]);
        assert!(scripts.components.is_empty());
        let found = scripts.get_by_trigger_named(OPNPC1, Some(2010), None, |_| {
            panic!("an npc has no component name")
        });
        assert_eq!(found.map(|s| &*s.info.name), Some("[opnpc1,hans]"));
    }

    /// The compiler drops a `_` between a letter and a digit to find a component, so a script
    /// may write `com_14` for the pack's `com14`, and the other way round.
    #[test]
    fn a_component_matches_as_the_compiler_finds_it() {
        assert!(same_component("options:com_14", "options:com14"));
        assert!(same_component("options:com14", "options:com_14"));
        assert!(same_component(ACCEPT_NAME, ACCEPT_NAME));
        assert!(!same_component(
            "trademain:accept_button",
            "tradeconfirm:accept_button"
        ));
        assert!(!same_component("options:com_14", "options:com_15"));
        assert!(
            !same_component("options:_14", "options:14"),
            "no letter before the _"
        );
    }
}
