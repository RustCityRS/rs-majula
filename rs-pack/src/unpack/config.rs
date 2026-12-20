#[cfg(before_530)]
use super::model::load_existing_pack;
use super::report::RecordLeftover;
#[cfg(since_530)]
use super::report::{StepResult, step};
#[cfg(before_530)]
use super::texture::TEXTURE_NAMES;
#[cfg(before_530)]
use crate::PACK_DIR;
#[cfg(since_530)]
use crate::archive;
#[cfg(before_530)]
use crate::archive::config_jag_name;
#[cfg(since_530)]
use crate::cache::bas::BasType;
#[cfg(since_647)]
use crate::cache::billboard::BillboardType;
#[cfg(since_647)]
use crate::cache::cursor::CursorType;
#[cfg(since_530)]
use crate::cache::r#enum::EnumTypeRaw;
use crate::cache::flo::FloTypeRaw;
#[cfg(since_530)]
use crate::cache::flu::FluType;
#[cfg(since_742)]
use crate::cache::headbar::HeadbarType;
#[cfg(since_647)]
use crate::cache::hitmark::HitmarkType;
use crate::cache::idk::IdkTypeRaw;
#[cfg(since_530)]
use crate::cache::inv::InvTypeRaw;
#[cfg(since_647)]
use crate::cache::light::LightType;
use crate::cache::loc::LocTypeRaw;
#[cfg(since_647)]
use crate::cache::mel::MapElementType;
#[cfg(since_530)]
use crate::cache::msi::MsiType;
use crate::cache::npc::NpcTypeRaw;
use crate::cache::obj::ObjTypeRaw;
#[cfg(since_530)]
use crate::cache::param::{ParamType, ParamTypeRaw};
#[cfg(since_647)]
use crate::cache::particleeffector::ParticleEffectorType;
#[cfg(since_647)]
use crate::cache::particleemitter::ParticleEmitterType;
use crate::cache::provider::CacheType;
#[cfg(since_647)]
use crate::cache::quest::QuestType;
#[cfg(since_530)]
use crate::cache::quickchatcat::QuickChatCatType;
#[cfg(since_530)]
use crate::cache::quickchatphrase::QuickChatPhraseType;
use crate::cache::seq::SeqTypeRaw;
#[cfg(since_742)]
use crate::cache::skybox::SkyboxType;
use crate::cache::spotanim::SpotAnimTypeRaw;
#[cfg(since_530)]
use crate::cache::r#struct::StructTypeRaw;
use crate::cache::varp::VarPlayerTypeRaw;
use crate::pack::pack_registry::{PackFile, PackId};
#[cfg(before_530)]
use crate::pack::packed_data::PackedData;
use crate::pack::util::colour::rgb15_to_hsl16;
#[cfg(since_530)]
use crate::pack::util::placeholder_prefix;
#[cfg(before_530)]
use crate::types::LocShape;
#[cfg(since_530)]
use crate::types::ParamValue;
use rs_io::Packet;
#[cfg(before_530)]
use rs_io::jag::JagFile;
#[cfg(since_530)]
use rs_io::js5::Js5LocalCache;
use rs_ver::TypeId;
#[cfg(since_530)]
use runec::symbol::identifier_form;
#[cfg(before_530)]
use std::collections::hash_map::Entry;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs;
#[cfg(since_530)]
use std::fs::File;
#[cfg(since_530)]
use std::io::BufWriter;
use std::io::{self, Write};
use std::path::Path;
use std::rc::Rc;
#[cfg(before_530)]
use tracing::debug;

#[cfg(since_530)]
pub mod bas;
#[cfg(since_647)]
pub mod billboard;
#[cfg(since_647)]
pub mod cursor;
#[cfg(since_530)]
pub mod r#enum;
pub mod flo;
#[cfg(since_530)]
pub mod flu;
#[cfg(since_742)]
pub mod headbar;
#[cfg(since_647)]
pub mod hitmark;
pub mod idk;
#[cfg(since_530)]
pub mod inv;
#[cfg(since_647)]
pub mod light;
pub mod loc;
#[cfg(since_647)]
pub mod mel;
#[cfg(since_530)]
pub mod msi;
pub mod npc;
pub mod obj;
#[cfg(since_530)]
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
#[cfg(since_530)]
pub mod r#struct;
#[cfg(since_530)]
mod varc;
#[cfg(since_647)]
mod varclansetting;
pub mod varp;
#[cfg(since_254)]
pub mod varpbit;

#[cfg(before_530)]
type ConfigEntries = Vec<(u32, Vec<(String, String)>)>;
pub(crate) type ConfigDecoder =
    fn(&mut Packet, u32, &HashMap<u16, u16>, &mut UnpackedPacks) -> Vec<(String, String)>;

pub(crate) fn config_decoders() -> Vec<(&'static str, ConfigDecoder)> {
    vec![
        ("idk", |buf, id, hsl, packs| {
            decode_record::<IdkTypeRaw>(buf, id, hsl, packs, idk::emit_idk_props)
        }),
        ("obj", |buf, id, hsl, packs| {
            decode_record::<ObjTypeRaw>(buf, id, hsl, packs, obj::emit_obj_props)
        }),
        ("npc", |buf, id, hsl, packs| {
            decode_record::<NpcTypeRaw>(buf, id, hsl, packs, npc::emit_npc_props)
        }),
        ("spotanim", |buf, id, hsl, packs| {
            decode_record::<SpotAnimTypeRaw>(buf, id, hsl, packs, spotanim::emit_spotanim_props)
        }),
        ("flo", |buf, id, hsl, packs| {
            decode_record::<FloTypeRaw>(buf, id, hsl, packs, flo::emit_flo_props)
        }),
        ("seq", |buf, id, hsl, packs| {
            decode_record::<SeqTypeRaw>(buf, id, hsl, packs, seq::emit_seq_props)
        }),
        ("loc", |buf, id, hsl, packs| {
            decode_record::<LocTypeRaw>(buf, id, hsl, packs, loc::emit_loc_props)
        }),
        ("varp", |buf, id, hsl, packs| {
            let props =
                decode_record::<VarPlayerTypeRaw>(buf, id, hsl, packs, varp::emit_varp_props);
            #[cfg(since_530)]
            let props = {
                let mut props = props;
                if packs.transmit_varps.contains(&id)
                    && !props.iter().any(|(key, _)| key == "transmit")
                {
                    props.push(("transmit".into(), "yes".into()));
                }
                props
            };
            props
        }),
        #[cfg(since_530)]
        ("varpstr", |buf, _, _, _| {
            let mut props = decode_empty_record("varpstr", buf);
            props.push(("type".to_owned(), "string".to_owned()));
            props
        }),
        #[cfg(since_254)]
        ("varpbit", varpbit::decode_varpbit),
        #[cfg(since_530)]
        ("param", |buf, id, hsl, packs| {
            decode_record::<ParamTypeRaw>(buf, id, hsl, packs, param::emit_param_props)
        }),
        #[cfg(since_530)]
        ("enum", |buf, id, hsl, packs| {
            decode_record::<EnumTypeRaw>(buf, id, hsl, packs, r#enum::emit_enum_props)
        }),
        #[cfg(since_530)]
        ("inv", |buf, id, hsl, packs| {
            decode_record::<InvTypeRaw>(buf, id, hsl, packs, inv::emit_inv_props)
        }),
        #[cfg(since_530)]
        ("struct", |buf, id, hsl, packs| {
            decode_record::<StructTypeRaw>(buf, id, hsl, packs, r#struct::emit_struct_props)
        }),
        #[cfg(since_530)]
        ("flu", |buf, id, hsl, packs| {
            decode_record::<FluType>(buf, id, hsl, packs, flu::emit_flu_props)
        }),
        #[cfg(since_274)]
        ("mesanim", |buf, _, _, _| {
            decode_empty_record("mesanim", buf)
        }),
        #[cfg(all(since_274, before_530))]
        ("mes", |buf, _, _, _| decode_empty_record("mes", buf)),
        #[cfg(all(since_274, before_530))]
        ("param", |buf, _, _, _| decode_empty_record("param", buf)),
        #[cfg(since_274)]
        ("hunt", |buf, _, _, _| decode_empty_record("hunt", buf)),
        #[cfg(since_530)]
        ("area", |buf, _, _, _| decode_empty_record("area", buf)),
        #[cfg(since_530)]
        ("varobj", |buf, _, _, _| decode_empty_record("varobj", buf)),
        #[cfg(since_530)]
        ("vars", |buf, _, _, _| decode_empty_record("vars", buf)),
        #[cfg(since_530)]
        ("varsstr", |buf, _, _, _| {
            let mut props = decode_empty_record("varsstr", buf);
            props.push(("type".to_owned(), "string".to_owned()));
            props
        }),
        #[cfg(since_530)]
        ("varn", |buf, _, _, _| decode_empty_record("varn", buf)),
        #[cfg(since_647)]
        ("dbtable", |buf, _, _, _| {
            decode_empty_record("dbtable", buf)
        }),
        #[cfg(since_647)]
        ("dbrow", |buf, _, _, _| decode_empty_record("dbrow", buf)),
        #[cfg(since_530)]
        ("bas", |buf, id, hsl, packs| {
            decode_record::<BasType>(buf, id, hsl, packs, bas::emit_bas_props)
        }),
        #[cfg(since_647)]
        ("cursor", |buf, id, hsl, packs| {
            decode_record::<CursorType>(buf, id, hsl, packs, cursor::emit_cursor_props)
        }),
        #[cfg(since_647)]
        ("hitmark", |buf, id, hsl, packs| {
            decode_record::<HitmarkType>(buf, id, hsl, packs, hitmark::emit_hitmark_props)
        }),
        #[cfg(since_742)]
        ("skybox", |buf, id, hsl, packs| {
            decode_record::<SkyboxType>(buf, id, hsl, packs, skybox::emit_skybox_props)
        }),
        #[cfg(since_742)]
        ("headbar", |buf, id, hsl, packs| {
            decode_record::<HeadbarType>(buf, id, hsl, packs, headbar::emit_headbar_props)
        }),
        #[cfg(since_647)]
        ("billboard", |buf, id, hsl, packs| {
            decode_record::<BillboardType>(buf, id, hsl, packs, billboard::emit_billboard_props)
        }),
        #[cfg(since_530)]
        ("quickchatcat", |buf, id, hsl, packs| {
            decode_record::<QuickChatCatType>(
                buf,
                id,
                hsl,
                packs,
                quickchatcat::emit_quickchatcat_props,
            )
        }),
        #[cfg(since_530)]
        ("quickchatphrase", |buf, id, hsl, packs| {
            decode_record::<QuickChatPhraseType>(
                buf,
                id,
                hsl,
                packs,
                quickchatphrase::emit_quickchatphrase_props,
            )
        }),
        #[cfg(since_647)]
        ("particleeffector", |buf, id, hsl, packs| {
            decode_record::<ParticleEffectorType>(
                buf,
                id,
                hsl,
                packs,
                particleeffector::emit_particleeffector_props,
            )
        }),
        #[cfg(since_647)]
        ("particleemitter", |buf, id, hsl, packs| {
            decode_record::<ParticleEmitterType>(
                buf,
                id,
                hsl,
                packs,
                particleemitter::emit_particleemitter_props,
            )
        }),
        #[cfg(since_647)]
        ("light", |buf, id, hsl, packs| {
            decode_record::<LightType>(buf, id, hsl, packs, light::emit_light_props)
        }),
        #[cfg(since_647)]
        ("mel", |buf, id, hsl, packs| {
            decode_record::<MapElementType>(buf, id, hsl, packs, mel::emit_mel_props)
        }),
        #[cfg(since_530)]
        ("msi", |buf, id, hsl, packs| {
            decode_record::<MsiType>(buf, id, hsl, packs, msi::emit_msi_props)
        }),
        #[cfg(since_647)]
        ("quest", |buf, id, hsl, packs| {
            decode_record::<QuestType>(buf, id, hsl, packs, quest::emit_quest_props)
        }),
        #[cfg(since_530)]
        ("varc", |buf, _, _, _| varc::decode_varc(buf)),
        #[cfg(since_530)]
        ("varcstr", |buf, _, _, _| varc::decode_varc_string(buf)),
        #[cfg(since_647)]
        ("varclansetting", |buf, _, _, packs| {
            varclansetting::decode_clan_var(buf, packs, "varclansetting", 2)
        }),
        #[cfg(since_742)]
        ("varclan", |buf, _, _, packs| {
            varclansetting::decode_clan_var(buf, packs, "varclan", 3)
        }),
    ]
}

#[derive(Clone, Debug)]
pub enum ModelCategory {
    Npc,
    Obj,
    Loc,
    Spotanim,
    IdkMan,
    IdkWoman,
}

pub struct UnpackedPacks {
    pub model_names: HashMap<u16, String>,
    pub model_categories: HashMap<u16, ModelCategory>,
    pub existing_model_names: HashMap<u16, String>,
    pub existing_config_names: HashMap<String, PackFile>,
    pub anim_ids: BTreeSet<u16>,
    pub texture_ids: BTreeSet<u16>,
    pub category_ids: BTreeSet<PackId>,
    pub cert_objs: HashMap<u16, u16>,
    pub cert_template_id: Option<u16>,
    pub flo_names: HashMap<u16, String>,
    #[cfg(since_530)]
    pub transmit_varps: HashSet<u32>,
    #[cfg(since_530)]
    pub param_types: HashMap<u32, String>,
    #[cfg(since_530)]
    pub component_names: HashMap<(u32, u32), String>,
    pub model_textures: Rc<HashMap<u16, HashSet<u16>>>,
    pub leftovers: Vec<RecordLeftover>,
    pub dat_trailing: Vec<(String, usize)>,
}

#[allow(clippy::new_without_default)]
impl UnpackedPacks {
    pub fn new() -> Self {
        Self {
            model_names: HashMap::new(),
            model_categories: HashMap::new(),
            existing_model_names: HashMap::new(),
            existing_config_names: HashMap::new(),
            anim_ids: BTreeSet::new(),
            texture_ids: BTreeSet::new(),
            category_ids: BTreeSet::new(),
            cert_objs: HashMap::new(),
            cert_template_id: None,
            flo_names: HashMap::new(),
            #[cfg(since_530)]
            transmit_varps: HashSet::new(),
            #[cfg(since_530)]
            param_types: HashMap::new(),
            #[cfg(since_530)]
            component_names: HashMap::new(),
            model_textures: Rc::new(HashMap::new()),
            leftovers: Vec::new(),
            dat_trailing: Vec::new(),
        }
    }

    pub fn load_existing_names(&mut self, pack_dir: &Path) {
        #[cfg(before_530)]
        {
            self.existing_model_names = load_existing_pack(pack_dir, "model");
        }
        self.existing_config_names = load_committed_config_names(pack_dir);
        #[cfg(since_530)]
        {
            let interfaces =
                fs::read_to_string(pack_dir.join("interface.pack")).unwrap_or_default();
            for line in interfaces.lines() {
                if let Some((id, name)) = line.split_once('=')
                    && let Some((interface, component)) = id.split_once(':')
                    && let (Ok(interface), Ok(component)) = (interface.parse(), component.parse())
                {
                    self.component_names
                        .insert((interface, component), name.trim().to_owned());
                }
            }
        }
    }

    #[cfg(since_530)]
    pub fn config_id(&self, name: &str, value: &str) -> Option<u32> {
        self.existing_config_names
            .get(name)?
            .get_by_debugname(value)
    }

    /// A config's name for an id another config refers to, if the name leads
    /// back to that id: registries can repeat a name.
    #[cfg(since_530)]
    pub fn reference(&self, kind: &str, id: TypeId) -> String {
        if id.is_null() {
            return "null".to_owned();
        }
        self.named_id(kind, id.raw())
    }

    /// As [`Self::reference`], for an id held as an `i32` where -1 is null.
    #[cfg(since_647)]
    pub fn id_ref(&self, kind: &str, id: i32) -> String {
        if id < 0 {
            "null".to_owned()
        } else {
            self.named_id(kind, id as u32)
        }
    }

    /// As [`Self::reference`], where the highest id is an id like any other:
    /// a retexture can name it.
    #[cfg(since_530)]
    pub fn named(&self, kind: &str, id: u16) -> String {
        self.named_id(kind, id as u32)
    }

    #[cfg(since_530)]
    fn named_id(&self, kind: &str, id: u32) -> String {
        let name = self
            .config_name(kind, id)
            .filter(|name| *name != "null" && self.config_id(kind, name) == Some(id))
            .map(str::to_owned)
            .unwrap_or_else(|| {
                let placeholder = format!("{}_{id}", placeholder_prefix(kind));
                assert!(
                    self.config_id(kind, &placeholder).is_none(),
                    "{kind}.pack: {placeholder} already names a different id"
                );
                placeholder
            });
        if name.contains(',') {
            format!("\"{name}\"")
        } else {
            name
        }
    }

    #[cfg(since_530)]
    pub fn cursor(&self, id: TypeId) -> String {
        self.reference("cursor", id)
    }

    /// A value of a script type as the dumps print it.
    #[cfg(since_530)]
    pub fn typed_value(&mut self, ty: &str, value: i32) -> String {
        if ty == "category" && value >= 0 {
            self.category_ids.insert(value as u32);
        }
        match ty {
            "int" | "long" => value.to_string(),
            "boolean" => match value {
                0 => "false".to_owned(),
                1 => "true".to_owned(),
                -1 => "null".to_owned(),
                other => other.to_string(),
            },
            _ if ty.starts_with("byte:") => value.to_string(),
            _ if value == -1 => "null".to_owned(),
            "coord" => {
                let (x, z) = ((value >> 14) & 0x3fff, value & 0x3fff);
                format!(
                    "{}_{}_{}_{}_{}",
                    (value >> 28) & 0x3,
                    x >> 6,
                    z >> 6,
                    x & 0x3f,
                    z & 0x3f
                )
            }
            "component" => {
                let (interface, component) = ((value as u32) >> 16, (value as u32) & 0xffff);
                let name = self
                    .config_name("interface", interface)
                    .map_or_else(|| format!("interface_{interface}"), identifier_form);
                match self.component_names.get(&(interface, component)) {
                    Some(component) => format!("{name}:{}", identifier_form(component)),
                    None => format!("{name}:com_{component}"),
                }
            }
            "texture" => format!("{ty}_{value}"),
            _ => {
                let kind = match ty {
                    "graphic" => "sprites",
                    "idkit" => "idk",
                    "mapelement" => "mel",
                    "maparea" => "wma",
                    "namedobj" => "obj",
                    other => other,
                };
                #[cfg(before_742)]
                let name = self.reference(kind, TypeId::from_int(value));
                #[cfg(since_742)]
                let name = self.id_ref(kind, value);
                name
            }
        }
    }

    pub fn config_name(&self, name: &str, id: u32) -> Option<&str> {
        #[cfg(before_530)]
        if name == "model"
            && let Some(value) = self.model_names.get(&(id as u16))
        {
            return Some(value);
        }
        self.existing_config_names
            .get(name)?
            .get_by_id(id as PackId)
    }

    #[cfg(before_530)]
    fn name_model(&mut self, id: u16, name: String, category: ModelCategory) -> String {
        if let Entry::Vacant(e) = self.model_names.entry(id) {
            let name = self.existing_model_names.get(&id).cloned().unwrap_or(name);
            e.insert(name);
            self.model_categories.insert(id, category);
        }
        self.model_names.get(&id).unwrap().clone()
    }

    #[cfg(before_530)]
    pub fn write_pack_files(&self, pack_dir: &Path) -> anyhow::Result<()> {
        write_model_pack(pack_dir, &self.model_names)?;
        write_pack_file(pack_dir, "anim", &self.anim_ids, "anim")?;
        write_pack_file(pack_dir, "texture", &self.texture_ids, "texture")?;
        write_pack_file(pack_dir, "category", &self.category_ids, "category")?;
        Ok(())
    }
}

#[cfg(before_530)]
fn write_model_pack(pack_dir: &Path, names: &HashMap<u16, String>) -> anyhow::Result<()> {
    if names.is_empty() {
        return Ok(());
    }
    let max_id = names.keys().copied().max().unwrap_or(0);
    let mut lines = Vec::new();
    for id in 0..=max_id {
        let name = names
            .get(&id)
            .cloned()
            .unwrap_or_else(|| format!("model_{id}"));
        lines.push(format!("{id}={name}"));
    }
    fs::write(pack_dir.join("model.pack"), lines.join("\n") + "\n")?;
    Ok(())
}

#[cfg(before_530)]
fn write_pack_file(
    pack_dir: &Path,
    filename: &str,
    ids: &BTreeSet<u16>,
    prefix: &str,
) -> anyhow::Result<()> {
    if ids.is_empty() {
        return Ok(());
    }
    let max_id = ids.iter().copied().max().unwrap_or(0);
    let mut lines = Vec::new();
    for id in 0..=max_id {
        lines.push(format!("{id}={prefix}_{id}"));
    }
    fs::write(
        pack_dir.join(format!("{filename}.pack")),
        lines.join("\n") + "\n",
    )?;
    Ok(())
}

pub(crate) fn load_committed_config_names(pack_dir: &Path) -> HashMap<String, PackFile> {
    let mut names = HashMap::new();
    if let Ok(files) = fs::read_dir(pack_dir) {
        for entry in files.flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|ext| ext == "pack") {
                let name = path.file_stem().unwrap().to_string_lossy().into_owned();
                if let Ok(pack) = PackFile::load(&path) {
                    names.insert(name, pack);
                }
            }
        }
    }
    names
}

#[cfg(since_530)]
pub(crate) fn format_colour(colour: i32) -> String {
    if colour as u32 > 0xFFFFFF {
        format!("0x{:08x}", colour as u32)
    } else {
        format!("0x{colour:06x}")
    }
}

/// A config's name for a big-smart id, or its kind and number when unnamed.
pub(crate) fn bigid_name(packs: &UnpackedPacks, kind: &str, id: TypeId) -> String {
    #[cfg(since_742)]
    if id.is_null() {
        return "null".to_owned();
    }
    packs
        .config_name(kind, id.raw())
        .map(str::to_owned)
        .unwrap_or_else(|| format!("{kind}_{}", id.raw()))
}

/// The set bits of a recol/retex index mask, lowest first.
#[cfg(since_742)]
pub(crate) fn mask_indices(mask: u16) -> String {
    (0..16)
        .filter(|bit| mask & (1 << bit) != 0)
        .map(|bit| bit.to_string())
        .collect::<Vec<_>>()
        .join(",")
}

/// A recolour pair as the dumps print it: as rgb15 when both colours have one,
/// otherwise as the raw hsl16 values.
#[cfg(since_530)]
fn recol_pair(
    index: usize,
    source: u16,
    dest: u16,
    rgb15: &HashMap<u16, u16>,
) -> [(String, String); 2] {
    match (rgb15.get(&source), rgb15.get(&dest)) {
        (Some(source), Some(dest)) => [
            (format!("recol{index}s"), source.to_string()),
            (format!("recol{index}d"), dest.to_string()),
        ],
        _ => [
            (format!("recolhsl{index}s"), source.to_string()),
            (format!("recolhsl{index}d"), dest.to_string()),
        ],
    }
}

/// The `multivar` line and a line per target. The last id is the default,
/// printed when `has_default` says the record carries one.
#[cfg(since_530)]
fn multi_lines(
    (code, key): (u8, &str),
    kind: &str,
    has_default: bool,
    (varpbit, varp): (TypeId, TypeId),
    ids: &[TypeId],
    packs: &UnpackedPacks,
) -> Vec<(u8, String, String)> {
    let mut lines = Vec::new();
    if !varpbit.is_null() {
        lines.push((
            code,
            "multivar".to_owned(),
            packs.reference("varpbit", varpbit),
        ));
    }
    if !varp.is_null() {
        lines.push((code, "multivar".to_owned(), packs.reference("varp", varp)));
    }
    let (default, entries) = ids
        .split_last()
        .map_or((TypeId::NULL, ids), |(&d, e)| (d, e));
    if has_default {
        lines.push((
            code,
            key.to_owned(),
            format!("default,{}", packs.reference(kind, default)),
        ));
    }
    for (index, &id) in entries.iter().enumerate() {
        if !id.is_null() || index + 1 == entries.len() {
            lines.push((
                code,
                key.to_owned(),
                format!("{index},{}", packs.reference(kind, id)),
            ));
        }
    }
    lines
}

#[cfg(since_530)]
fn emit_param_list(
    params: &[(TypeId, ParamValue)],
    packs: &mut UnpackedPacks,
) -> Vec<(u8, String, String)> {
    params
        .iter()
        .map(|(key, value)| {
            let name = packs
                .config_name("param", key.raw())
                .map(str::to_owned)
                .unwrap_or_else(|| format!("param_{}", key.raw()));
            let value = match value {
                ParamValue::Int(value) => {
                    let ty = packs.param_types.get(&key.raw()).cloned();
                    packs.typed_value(ty.as_deref().unwrap_or("int"), *value)
                }
                ParamValue::String(value) => value.to_string(),
            };
            (249, "param".to_owned(), format!("{name},{value}"))
        })
        .collect()
}

fn entry_name(config_type: &str, id: u32, packs: &UnpackedPacks) -> String {
    if config_type == "flo"
        && let Some(name) = packs.flo_names.get(&(id as u16))
    {
        return name.clone();
    }
    #[cfg(since_530)]
    let kind = match config_type {
        "quickchatcat" => "chatcat",
        "quickchatphrase" => "chatphrase",
        other => other,
    };
    #[cfg(before_530)]
    let kind = config_type;
    if let Some(name) = packs
        .existing_config_names
        .get(kind)
        .and_then(|names| names.get_by_id(id as PackId))
    {
        return name.to_string();
    }
    #[cfg(since_530)]
    let config_type = placeholder_prefix(config_type);
    format!("{config_type}_{id}")
}

#[cfg(before_530)]
pub fn write_config_pack_file(
    pack_dir: &Path,
    config_type: &str,
    count: u16,
    packs: &UnpackedPacks,
) -> anyhow::Result<()> {
    let mut lines = Vec::new();
    for id in 0..count {
        if config_type == "obj" {
            if let Some(&linked_id) = packs.cert_objs.get(&id) {
                lines.push(format!(
                    "{id}=cert_{}",
                    entry_name("obj", linked_id as u32, packs)
                ));
                continue;
            }
            if packs.cert_template_id == Some(id) {
                lines.push(format!("{id}=template_for_cert"));
                continue;
            }
        }
        lines.push(format!(
            "{id}={}",
            entry_name(config_type, id as u32, packs)
        ));
    }
    fs::write(
        pack_dir.join(format!("{config_type}.pack")),
        lines.join("\n") + "\n",
    )?;
    Ok(())
}

#[cfg(before_530)]
pub fn unpack_config(
    jag: &JagFile,
    output_dir: &Path,
    pack_dir: &Path,
    model_textures: Rc<HashMap<u16, HashSet<u16>>>,
) -> anyhow::Result<UnpackedPacks> {
    fs::create_dir_all(pack_dir)?;
    let reverse_hsl = build_reverse_hsl_table();
    let mut packs = UnpackedPacks::new();
    packs.load_existing_names(Path::new(PACK_DIR));
    packs.model_textures = model_textures;

    let types = config_decoders();

    for (name, decoder) in &types {
        let wire_name = config_jag_name(name);
        let dat_name = format!("{wire_name}.dat");
        let idx_name = format!("{wire_name}.idx");

        let Some(dat) = jag.read(&dat_name) else {
            continue;
        };
        let Some(idx) = jag.read(&idx_name) else {
            continue;
        };

        let entries = decode_records(
            name,
            read_entries(&dat.data, &idx.data),
            &reverse_hsl,
            &mut packs,
            *decoder,
        );

        let trailing = config_dat_trailing(&dat.data, &idx.data);
        if trailing > 0 {
            packs.dat_trailing.push((name.to_string(), trailing));
        }

        let count = {
            let mut idx_buf = Packet::from(idx.data.clone());
            idx_buf.g2()
        };
        write_config_pack_file(pack_dir, name, count, &packs)?;
        if *name == "mesanim" {
            let order: String = (0..count).map(|id| format!("{id}\n")).collect();
            fs::write(pack_dir.join("mesanim.order"), order)?;
        }

        write_config_text_file(output_dir, name, count, &entries, &packs)?;
        debug!("  Unpacked {} {name} entries", entries.len());
    }

    packs.write_pack_files(pack_dir)?;
    Ok(packs)
}

#[cfg(before_530)]
fn write_config_text_file(
    output_dir: &Path,
    config_type: &str,
    count: u16,
    entries: &[(u32, Vec<(String, String)>)],
    packs: &UnpackedPacks,
) -> anyhow::Result<()> {
    let entry_map: HashMap<u32, &Vec<(String, String)>> =
        entries.iter().map(|(id, props)| (*id, props)).collect();

    let mut output = Vec::new();
    for id in 0..count {
        if config_type == "obj"
            && (packs.cert_objs.contains_key(&id) || packs.cert_template_id == Some(id))
        {
            continue;
        }
        write_config_section(
            &mut output,
            &entry_name(config_type, id as u32, packs),
            entry_map
                .get(&(id as u32))
                .map_or(&[], |props| props.as_slice()),
        )?;
    }

    fs::write(
        output_dir.join(format!("all.{config_type}")),
        if output.is_empty() {
            b"\n".as_slice()
        } else {
            &output
        },
    )?;
    Ok(())
}

#[cfg(before_530)]
pub(crate) fn build_reverse_hsl_table() -> HashMap<u16, u16> {
    let mut table = HashMap::new();
    for rgb15 in 0..32768u16 {
        let hsl16 = rgb15_to_hsl16(rgb15);
        table.entry(hsl16).or_insert(rgb15);
    }
    table
}

#[cfg(before_530)]
pub(crate) fn read_entries(dat: &[u8], idx: &[u8]) -> Vec<(u32, Vec<u8>)> {
    PackedData::entries(dat, idx)
        .expect("Invalid config data/index")
        .map(|(id, data)| (id, data.to_vec()))
        .collect()
}

#[cfg(before_530)]
fn config_dat_trailing(dat: &[u8], idx: &[u8]) -> usize {
    if dat.len() < 2 || idx.len() < 2 {
        return 0;
    }
    let count = u16::from_be_bytes([dat[0], dat[1]]) as usize;
    let mut consumed = 2;
    for k in 0..count {
        let off = 2 + k * 2;
        if off + 2 > idx.len() {
            break;
        }
        consumed += u16::from_be_bytes([idx[off], idx[off + 1]]) as usize;
    }
    dat.len().saturating_sub(consumed)
}

#[cfg(before_530)]
fn model_ref(
    id: TypeId,
    suffix: &str,
    category: ModelCategory,
    packs: &mut UnpackedPacks,
) -> String {
    let id = id.g2();
    let name = if suffix.is_empty() {
        format!("model_{id}")
    } else {
        format!("model_{id}_{suffix}")
    };
    packs.name_model(id, name, category)
}

#[cfg(before_530)]
fn seq_ref(id: TypeId, packs: &UnpackedPacks) -> String {
    entry_name("seq", id.raw(), packs)
}

#[cfg(before_530)]
fn obj_ref(id: TypeId, packs: &UnpackedPacks) -> String {
    entry_name("obj", id.raw(), packs)
}

#[cfg(since_289)]
#[cfg(before_530)]
fn loc_ref(id: TypeId, packs: &UnpackedPacks) -> String {
    entry_name("loc", id.raw(), packs)
}

#[cfg(since_289)]
#[cfg(before_530)]
fn varpbit_ref(id: TypeId, packs: &UnpackedPacks) -> String {
    entry_name("varpbit", id.raw(), packs)
}

#[cfg(before_530)]
fn obj_ref_to_id(value: &str, packs: &UnpackedPacks) -> Option<u16> {
    if let Some(id) = value
        .strip_prefix("obj_")
        .and_then(|s| s.parse::<u16>().ok())
    {
        return Some(id);
    }
    packs.existing_config_names.get("obj").and_then(|names| {
        names
            .id_to_debugname
            .iter()
            .find(|(_, name)| name.as_str() == value)
            .map(|(id, _)| *id)
    })
}

#[cfg(before_530)]
fn anim_ref(id: u16, packs: &mut UnpackedPacks) -> String {
    packs.anim_ids.insert(id);
    format!("anim_{id}")
}

#[cfg(before_530)]
fn texture_ref(id: u16, packs: &mut UnpackedPacks) -> String {
    packs.texture_ids.insert(id);
    TEXTURE_NAMES
        .get(id as usize)
        .map(|s| s.to_string())
        .unwrap_or_else(|| format!("texture_{id}"))
}

pub fn decode_record<T: CacheType>(
    buf: &mut Packet,
    id: u32,
    hsl: &HashMap<u16, u16>,
    packs: &mut UnpackedPacks,
    emit: impl Fn(&T, u8, &[u8], &mut UnpackedPacks, &HashMap<u16, u16>) -> Vec<(String, String)>,
) -> Vec<(String, String)> {
    let start = buf.pos;
    let mut def = T::new(TypeId::try_from(id).expect("type id"));
    // Resolve types and flags that can follow the properties they describe.
    def.decode(buf);
    def.rewind();
    buf.pos = start;
    let mut props = Vec::new();
    while buf.get_space() > 0 {
        let code = buf.g1();
        if code == 0 {
            break;
        }
        let start = buf.pos;
        def.decode_opcode(buf, code);
        props.extend(emit(&def, code, &buf.data[start..buf.pos], packs, hsl));
    }
    props
}

fn decode_entry(
    name: &'static str,
    id: u32,
    data: Vec<u8>,
    reverse_hsl: &HashMap<u16, u16>,
    packs: &mut UnpackedPacks,
    decoder: ConfigDecoder,
) -> Vec<(String, String)> {
    let mut buf = Packet::from(data);
    let props = decoder(&mut buf, id, reverse_hsl, packs);
    if buf.get_space() > 0 {
        packs.leftovers.push(RecordLeftover {
            config_type: name,
            id,
            bytes: buf.get_space() as usize,
        });
    }
    #[cfg(before_530)]
    if name == "obj"
        && props.len() == 2
        && props
            .iter()
            .all(|(key, _)| key == "certlink" || key == "certtemplate")
    {
        for (key, value) in &props {
            if let Some(value) = obj_ref_to_id(value, packs) {
                if key == "certlink" {
                    packs.cert_objs.insert(id as u16, value);
                } else {
                    packs.cert_template_id = Some(value);
                }
            }
        }
    }
    props
}

#[cfg(before_530)]
pub(crate) fn decode_records(
    name: &'static str,
    entries: Vec<(u32, Vec<u8>)>,
    hsl: &HashMap<u16, u16>,
    packs: &mut UnpackedPacks,
    decoder: ConfigDecoder,
) -> ConfigEntries {
    entries
        .into_iter()
        .filter(|(_, data)| !data.is_empty())
        .map(|(id, data)| (id, decode_entry(name, id, data, hsl, packs, decoder)))
        .collect()
}

#[cfg(since_274)]
fn decode_empty_record(name: &str, buf: &mut Packet) -> Vec<(String, String)> {
    let code = buf.g1();
    assert_eq!(code, 0, "Error unrecognised .{name} config code: {code}");
    Vec::new()
}

fn write_config_section(
    out: &mut impl Write,
    section: &str,
    props: &[(String, String)],
) -> io::Result<()> {
    writeln!(out, "[{section}]")?;
    for (key, value) in props {
        writeln!(out, "{key}={value}")?;
    }
    writeln!(out)
}

#[cfg(since_530)]
pub(super) fn unpack_config(
    cache_dir: &Path,
    output_dir: &Path,
    pack_dir: &Path,
    results: &mut Vec<StepResult>,
) -> anyhow::Result<BTreeSet<u32>> {
    let mut store = Js5LocalCache::open(cache_dir)?;
    let mut packs = UnpackedPacks::new();
    packs.load_existing_names(pack_dir);
    packs.transmit_varps = varp::transmit_varps(&mut store)?;
    if let Some(group) = store.read_group(archive::CONFIG, archive::CONFIG_GROUP_PARAM)? {
        for entry in &group.entries {
            let mut param = ParamTypeRaw::new(TypeId::try_from(entry.id).expect("type id"));
            param.decode(&mut Packet::from(entry.data().to_vec()));
            packs
                .param_types
                .insert(entry.id, param::char_to_type_name(param.var_type as u8));
        }
    }
    let mut hsl = HashMap::new();
    for rgb15 in 0..32768u16 {
        hsl.insert(rgb15_to_hsl16(rgb15), rgb15);
    }
    for (name, decoder) in config_decoders() {
        step(results, name, || {
            let (archive_id, stride) = match name {
                "loc" => (archive::CONFIG_LOC, 256),
                "enum" => (archive::CONFIG_ENUM, 256),
                "npc" => (archive::CONFIG_NPC, 128),
                "obj" => (archive::CONFIG_OBJ, 256),
                "seq" => (archive::CONFIG_SEQ, 128),
                "spotanim" => (archive::CONFIG_SPOTANIM, 256),
                "varpbit" => (archive::CONFIG_VARPBIT, 1024),
                #[cfg(since_647)]
                "billboard" => (archive::BILLBOARDS, 256),
                "particleemitter" | "particleeffector" => (archive::PARTICLES, 0),
                "quickchatcat" | "quickchatphrase" => (archive::QUICKCHAT, 0),
                _ => (archive::CONFIG, 0),
            };
            let groups = if stride == 0 {
                let group = match name {
                    "particleemitter" | "quickchatcat" => 0,
                    "particleeffector" | "quickchatphrase" => 1,
                    _ => {
                        archive::CONFIG_GROUPS
                            .iter()
                            .find(|(kind, _)| *kind == name)
                            .unwrap()
                            .1
                    }
                };
                group..group + 1
            } else {
                0..store.group_id_limit(archive_id).unwrap_or(0)
            };
            let mut seen = HashSet::new();
            let merged = match name {
                "varcstr" => Some("varc"),
                "varpstr" => Some("varp"),
                "varsstr" => Some("vars"),
                _ => None,
            };
            let mut file = BufWriter::new(if let Some(kind) = merged {
                File::options()
                    .append(true)
                    .open(output_dir.join(format!("all.{kind}")))?
            } else {
                File::create(output_dir.join(format!("all.{name}")))?
            });
            // The global quickchat archive's ids carry on past the first's.
            let mut sources = vec![(archive_id, groups, 0)];
            if archive_id == archive::QUICKCHAT {
                let group = sources[0].1.clone();
                sources.push((
                    archive::QUICKCHAT_GLOBAL,
                    group,
                    archive::QUICKCHAT_GLOBAL_FIRST as u32,
                ));
            }
            let mut count = 0;
            for (archive_id, groups, first) in sources {
                for group_id in groups {
                    let Some(mut group) = store.read_group(archive_id, group_id)? else {
                        continue;
                    };
                    group.entries.sort_by_key(|entry| entry.id);
                    for entry in group.entries {
                        if entry.data().is_empty() {
                            continue;
                        }
                        let id = first + group_id * stride + entry.id;
                        let props = decode_entry(
                            name,
                            id,
                            entry.data().to_vec(),
                            &hsl,
                            &mut packs,
                            decoder,
                        );
                        let mut section = entry_name(name, id, &packs);
                        if !seen.insert(section.clone()) {
                            section = format!("{section}__{id}");
                            seen.insert(section.clone());
                        }
                        writeln!(file, "// {id}")?;
                        write_config_section(&mut file, &section, &props)?;
                        count += 1;
                    }
                }
            }
            file.flush()?;
            Ok(format!("{count} configs"))
        });
    }
    Ok(packs.category_ids)
}
#[cfg(before_530)]
fn rename_loc_model(name: &str, shape: u8) -> &str {
    let base = name.strip_suffix("_ld").unwrap_or(name);
    LocShape::try_from(shape)
        .ok()
        .and_then(|s| base.strip_suffix(s.suffix()))
        .unwrap_or(base)
}

#[cfg(before_530)]
fn push_loc_model_refs(
    loc_id: u32,
    pairs: &[(u16, u8)],
    packs: &mut UnpackedPacks,
    props: &mut Vec<(String, String)>,
) {
    let mut bases: Vec<String> = Vec::new();
    for &(mid, shape) in pairs {
        let suffix = LocShape::try_from(shape)
            .expect("unknown loc shape")
            .suffix();
        let name = packs.name_model(mid, format!("loc_{loc_id}{suffix}"), ModelCategory::Loc);
        let base = rename_loc_model(&name, shape).to_string();
        if !bases.contains(&base) {
            bases.push(base);
        }
    }
    for base in bases {
        props.push(("model".into(), base));
    }
}

#[cfg(before_530)]
fn models_have_texture(
    model_ids: &[TypeId],
    texture: u16,
    model_textures: &HashMap<u16, HashSet<u16>>,
) -> bool {
    model_ids.iter().any(|m| {
        model_textures
            .get(&m.g2())
            .is_some_and(|t| t.contains(&texture))
    })
}

#[cfg(before_530)]
fn recol_value(value: u16, other: u16, reverse_hsl: &HashMap<u16, u16>) -> u16 {
    if value >= 100 || other >= 100 {
        return reverse_hsl.get(&value).copied().unwrap_or(value);
    }
    value
}

#[cfg(since_530)]
fn emit_params(data: &[u8], packs: &mut UnpackedPacks) -> Vec<(u8, String, String)> {
    let mut buf = Packet::from(data.to_vec());
    let params: Vec<_> = (0..buf.g1())
        .map(|_| ParamType::decode_param(&mut buf))
        .collect();
    emit_param_list(&params, packs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rs_ver::STRING_TERMINATOR;

    fn unpack(
        name: &'static str,
        data: Vec<u8>,
        packs: &mut UnpackedPacks,
        hsl: &HashMap<u16, u16>,
    ) -> Vec<(String, String)> {
        let decoder = config_decoders()
            .into_iter()
            .find(|(kind, _)| *kind == name)
            .unwrap()
            .1;
        decode_entry(name, 7, data, hsl, packs, decoder)
    }

    #[test]
    fn repeated_values_and_trailing_bytes_survive_unpacking() {
        let mut packs = UnpackedPacks::new();
        let props = unpack(
            "npc",
            vec![
                2,
                b'a',
                STRING_TERMINATOR,
                2,
                b'b',
                STRING_TERMINATOR,
                0,
                0xaa,
            ],
            &mut packs,
            &HashMap::new(),
        );
        assert_eq!(
            props,
            vec![("name".into(), "a".into()), ("name".into(), "b".into())]
        );
        assert_eq!(packs.leftovers.len(), 1);
        assert_eq!((packs.leftovers[0].id, packs.leftovers[0].bytes), (7, 1));
    }

    #[cfg(before_530)]
    #[test]
    fn repeated_loc_fields_keep_texture_detection() {
        let mut packs = UnpackedPacks::new();
        packs.model_textures = Rc::new(HashMap::from([(5, HashSet::from([1]))]));
        let hsl = HashMap::from([(1, 1000), (2, 2000)]);
        let props = unpack(
            "loc",
            vec![
                40,
                1,
                0,
                1,
                0,
                2,
                1,
                1,
                0,
                5,
                10,
                2,
                b'a',
                STRING_TERMINATOR,
                2,
                b'b',
                STRING_TERMINATOR,
                0,
            ],
            &mut packs,
            &hsl,
        );
        assert_eq!(props.iter().filter(|(key, _)| key == "name").count(), 2);
        assert_eq!(props[0].0, "retex1s");
        assert_eq!(props[1].0, "retex1d");
    }

    #[test]
    fn count_opcode_100_is_the_first_obj_variant() {
        let props = unpack(
            "obj",
            vec![100, 0, 2, 0, 5, 0],
            &mut UnpackedPacks::new(),
            &HashMap::new(),
        );
        assert_eq!(props, vec![("count1".into(), "obj_2,5".into())]);
    }

    #[cfg(all(since_254, before_530))]
    #[test]
    fn varpbit_zero_values_and_legacy_debugname_are_preserved() {
        let props = unpack(
            "varpbit",
            vec![1, 0, 0, 0, 0, 10, b'x', STRING_TERMINATOR, 0],
            &mut UnpackedPacks::new(),
            &HashMap::new(),
        );
        assert_eq!(
            props,
            vec![
                ("basevar".into(), "varp_0".into()),
                ("startbit".into(), "0".into()),
                ("endbit".into(), "0".into()),
                ("debugname".into(), "x".into())
            ]
        );
    }

    #[cfg(since_530)]
    #[test]
    fn world_map_values_use_the_area_registry() {
        let mut packs = UnpackedPacks::new();
        packs
            .existing_config_names
            .insert("wma".into(), PackFile::parse("12=zanaris\n"));
        assert_eq!(packs.typed_value("wma", 12), "zanaris");
        assert_eq!(packs.typed_value("maparea", 12), "zanaris");
    }

    #[cfg(since_530)]
    #[test]
    fn overlapping_loc_opcodes_keep_their_original_values() {
        let props = unpack(
            "loc",
            vec![27, 22, 17, 22, 0],
            &mut UnpackedPacks::new(),
            &HashMap::new(),
        );
        assert_eq!(
            props,
            vec![
                ("blockwalk".into(), "yes".into()),
                ("sharelight".into(), "yes".into()),
                ("blockwalk".into(), "no".into()),
                ("sharelight".into(), "yes".into()),
            ]
        );
    }

    #[cfg(since_530)]
    #[test]
    fn params_keep_repeated_keys_without_reemitting_stale_values() {
        let props = unpack(
            "npc",
            vec![
                249,
                2,
                0,
                0,
                0,
                1,
                0,
                0,
                0,
                7,
                0,
                0,
                0,
                1,
                0,
                0,
                0,
                8,
                249,
                0,
                249,
                1,
                1,
                0,
                0,
                2,
                b'a',
                STRING_TERMINATOR,
                0,
            ],
            &mut UnpackedPacks::new(),
            &HashMap::new(),
        );
        assert_eq!(
            props,
            vec![
                ("param".into(), "param_1,7".into()),
                ("param".into(), "param_1,8".into()),
                ("param".into(), "param_2,a".into()),
            ]
        );
    }
}
