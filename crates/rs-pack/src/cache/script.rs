use rs_io::Packet;
use runec::opcodes::{PUSH_CONSTANT_STRING, is_large_operand, is_pair_operand};
use rustc_hash::{FxHashMap, FxHashSet};
use std::fs;
use std::path::Path;
use std::sync::Arc;

pub struct ScriptProvider {
    pub names: FxHashMap<Box<str>, i32>,
    pub scripts: Box<[Option<Arc<Script>>]>,
    pub lookups: FxHashMap<i32, i32>,
    /// Component scripts by trigger and full component id. A lookup key
    /// keeps only the low 22 bits of the type it is for, so components on
    /// interfaces 64 apart share one: `[if_button1,trademain:accept_button]`
    /// and `[if_button1,lore_pouch_creation_combined:lore_pouch_layer]` both
    /// key as 79:16. Filled by [`resolve_components`].
    ///
    /// [`resolve_components`]: Self::resolve_components
    pub components: FxHashMap<(i32, i32), i32>,
    /// The scripts in [`components`](Self::components): a truncated lookup
    /// key that finds one of them found another component's script.
    pub component_scripts: FxHashSet<i32>,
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
            components: FxHashMap::default(),
            component_scripts: FxHashSet::default(),
        }
    }

    /// Keys every script whose subject is a component, `[trigger,iface:com]`,
    /// by its full component id, as `com_id` names it, so that the
    /// truncated lookup key can't hand one component another's script. A
    /// script whose key isn't the one its id gives is left as it is.
    pub fn resolve_components(&mut self, com_id: impl Fn(&str, &str) -> Option<i32>) {
        self.components.clear();
        self.component_scripts.clear();
        for script in self.scripts.iter().flatten() {
            let info = &script.info;
            if info.lookup == -1 || (info.lookup >> 8) & 0x3 != 0x2 {
                continue;
            }
            let Some((iface, com)) = info
                .name
                .strip_prefix('[')
                .and_then(|n| n.strip_suffix(']'))
                .and_then(|n| n.split_once(','))
                .and_then(|(_, subject)| subject.split_once(':'))
            else {
                continue;
            };
            let trigger = info.lookup & 0xFF;
            let Some(id) = com_id(iface, com) else {
                continue;
            };
            if Self::type_key(trigger, id) != info.lookup {
                continue;
            }
            self.components.insert((trigger, id), script.id);
            self.component_scripts.insert(script.id);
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

    /// Trigger `trigger`'s script for type `t`, else for category `c` (-1 for
    /// none), else its default.
    pub fn get_by_trigger(
        &self,
        trigger: i32,
        t: Option<i32>,
        c: Option<i32>,
    ) -> Option<&Arc<Script>> {
        t.and_then(|t| self.get_by_type(trigger, t))
            .or_else(|| {
                c.filter(|&c| c != -1)
                    .and_then(|c| self.get_by_lookup(Self::category_key(trigger, c)))
            })
            .or_else(|| self.get_by_lookup(trigger))
    }

    /// Trigger `trigger`'s script for type `t` itself.
    pub fn get_by_type(&self, trigger: i32, t: i32) -> Option<&Arc<Script>> {
        if let Some(&id) = self.components.get(&(trigger, t)) {
            return self.get_by_id(id);
        }
        let id = *self.lookups.get(&Self::type_key(trigger, t))?;
        if self.component_scripts.contains(&id) {
            // Another component's script, keyed alike.
            return None;
        }
        self.get_by_id(id)
    }

    pub fn get_by_name(&self, name: &str) -> Option<&Arc<Script>> {
        self.names.get(name).and_then(|&id| self.get_by_id(id))
    }

    pub fn count(&self) -> usize {
        self.scripts.iter().filter(|s| s.is_some()).count()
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
    pub pairs: Box<[[i32; 2]]>,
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
        let mut pairs = Vec::new();
        let mut strings: Vec<Box<str>> = Vec::new();

        let mut pc: usize = 0;
        while trailer_pos > dat.pos {
            let code = dat.g2();

            if code == PUSH_CONSTANT_STRING {
                int_operands[pc] = strings.len() as i32;
                strings.push(dat.gjstr(0).into_boxed_str());
            } else if is_pair_operand(code) {
                int_operands[pc] = pairs.len() as i32;
                pairs.push([dat.g4s(), dat.g4s()]);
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
            pairs: pairs.into_boxed_slice(),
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

    /// A script with no code, named `name` and keyed by `lookup`.
    fn bare_script(name: &str, lookup: i32) -> Vec<u8> {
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

    fn provider(scripts: &[Vec<u8>]) -> ScriptProvider {
        let mut dat = (scripts.len() as i32).to_be_bytes().to_vec();
        dat.extend(0i32.to_be_bytes()); // compiled version
        let mut idx = (scripts.len() as i32).to_be_bytes().to_vec();
        for script in scripts {
            dat.extend(script);
            idx.extend((script.len() as i32).to_be_bytes());
        }
        ScriptProvider::from_bytes(&dat, &idx)
    }

    #[test]
    fn components_64_interfaces_apart_keep_their_own_scripts() {
        const IF_BUTTON1: i32 = 7;
        let trade = (335 << 16) | 16;
        let pouch = (79 << 16) | 16;
        let other = (335 << 16) | 17;
        let key = ScriptProvider::type_key(IF_BUTTON1, trade);
        assert_eq!(key, ScriptProvider::type_key(IF_BUTTON1, pouch));

        let mut scripts = provider(&[
            bare_script("[if_button1,trademain:accept_button]", key),
            bare_script("[if_button1,pouch:layer]", key),
            bare_script("[if_button1,_]", IF_BUTTON1),
        ]);
        scripts.resolve_components(|iface, com| match (iface, com) {
            ("trademain", "accept_button") => Some(trade),
            ("pouch", "layer") => Some(pouch),
            _ => None,
        });

        let id = |t| {
            scripts
                .get_by_trigger(IF_BUTTON1, Some(t), None)
                .map(|s| s.id)
        };
        assert_eq!(id(trade), Some(0));
        assert_eq!(id(pouch), Some(1));
        assert_eq!(id(other), Some(2));
        assert!(scripts.get_by_type(IF_BUTTON1, (143 << 16) | 16).is_none());
    }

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
}
