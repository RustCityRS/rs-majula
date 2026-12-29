#[cfg(before_530)]
use crate::archive::{JAG_ARCHIVES, JagArchive};
#[cfg(before_530)]
use crate::cache::CacheStore;
use crate::cache::StaticAssets;
#[cfg(before_530)]
use crate::cache::category::CategoryType;
#[cfg(before_530)]
use crate::cache::dbrow::DbRowType;
#[cfg(before_530)]
use crate::cache::dbtable::{DbTableIndex, DbTableType};
#[cfg(before_530)]
use crate::cache::r#enum::{EnumType, EnumTypeRaw};
#[cfg(before_530)]
use crate::cache::flo::{FloType, FloTypeRaw};
#[cfg(before_530)]
use crate::cache::font::FontTypeProvider;
#[cfg(before_530)]
use crate::cache::hunt::HuntType;
#[cfg(before_530)]
use crate::cache::idk::{IdkType, IdkTypeRaw};
#[cfg(before_530)]
use crate::cache::r#if::IfTypeProvider;
#[cfg(before_530)]
use crate::cache::inv::{InvType, InvTypeRaw};
#[cfg(before_530)]
use crate::cache::loc::{LocType, LocTypeRaw};
#[cfg(before_530)]
use crate::cache::mesanim::MesAnimType;
#[cfg(before_530)]
use crate::cache::midi::MidiProvider;
#[cfg(before_530)]
use crate::cache::npc::{NpcType, NpcTypeRaw};
#[cfg(before_530)]
use crate::cache::obj::{ObjContext, ObjType, ObjTypeRaw};
#[cfg(before_530)]
use crate::cache::param::{ParamType, ParamTypeRaw};
#[cfg(before_530)]
use crate::cache::provider::{CacheType, TypeProvider};
use crate::cache::script::ScriptProvider;
#[cfg(before_530)]
use crate::cache::seq::{SeqType, SeqTypeRaw};
#[cfg(rev = "225")]
use crate::cache::seq_frame::SeqFrameProvider;
#[cfg(all(since_244, before_530))]
use crate::cache::seq_frame::anim_frame_delays;
#[cfg(before_530)]
use crate::cache::spotanim::{SpotAnimType, SpotAnimTypeRaw};
#[cfg(before_530)]
use crate::cache::r#struct::{StructType, StructTypeRaw};
#[cfg(before_530)]
use crate::cache::varn::VarnType;
#[cfg(before_530)]
use crate::cache::varp::{VarPlayerType, VarPlayerTypeRaw};
#[cfg(all(since_254, before_530))]
use crate::cache::varpbit::VarpBitType;
#[cfg(before_530)]
use crate::cache::vars::VarsType;
#[cfg(before_530)]
use crate::cache::wordenc::WordEncProvider;
use crate::pack::incremental::{self, Session};
#[cfg(before_530)]
use crate::pack::incremental::{Hash, Key, remember};
#[cfg(before_530)]
use crate::pack::incremental::{Stage, files_under};
#[cfg(before_530)]
use crate::pack::media::pack_media_jag;
#[cfg(before_530)]
use crate::pack::model::pack_models;
use crate::pack::names::AssetNames;
#[cfg(all(since_244, before_530))]
use crate::pack::ondemand::{OndemandArtifacts, build_ondemand_artifacts};
#[cfg(before_530)]
use crate::pack::other::map::{self, pack_maps};
#[cfg(before_530)]
use crate::pack::other::song::pack_midis;
#[cfg(before_530)]
use crate::pack::pack::{ConfigFiles, check_configs, pack_config_files};
#[cfg(before_530)]
use crate::pack::pack_registry::{PackRegistry, PackedFile};
use crate::pack::script::compile as compile_runescript;
#[cfg(since_647)]
use crate::pack::script::compile_lobby;
#[cfg(before_530)]
use crate::pack::sound::pack_sounds;
#[cfg(before_530)]
use crate::pack::texture::pack_textures_jag;
#[cfg(before_530)]
use crate::pack::title::pack_title_jag;
#[cfg(before_530)]
use crate::pack::wordenc::pack_wordenc;
#[cfg(before_530)]
use crate::types::MapSquares;
#[cfg(all(since_244, before_530))]
use crate::types::OndemandBlobs;
#[cfg(all(since_244, before_530))]
use crate::unpack::model::load_existing_pack;
use anyhow::Result;
#[cfg(since_530)]
use png as _;
#[cfg(since_530)]
use rayon::ThreadPoolBuilder;
#[cfg(before_530)]
use rs_io::crc;
#[cfg(before_530)]
use rs_io::jag::JagFile;
#[cfg(before_530)]
use std::collections::HashMap;
use std::fs;
#[cfg(before_530)]
use std::mem::take;
use std::path::Path;
#[cfg(before_530)]
use std::path::PathBuf;
use std::sync::Arc;
use std::thread;
#[cfg(all(since_244, before_274))]
use std::time::{SystemTime, UNIX_EPOCH};
use tracing::{debug, warn};
#[cfg(since_530)]
use zip as _;

pub mod archive;
pub mod back;
pub mod cache;
pub mod pack;
#[cfg(before_530)]
pub mod pyxel;
pub mod sheet;
#[cfg(since_530)]
pub mod startup;
pub mod tga;
pub mod types;
pub mod unpack;
#[cfg(all(since_244, before_530))]
pub mod versionlist;
pub mod zone_csv;

pub use crate::types::ParamValue;

macro_rules! rev_content_path {
    ($suffix:literal) => {
        concat!("content/", env!("REV"), $suffix)
    };
}

pub const CONTENT_DIR: &str = rev_content_path!("");
pub const PACK_DIR: &str = rev_content_path!("/pack");
/// What packs made, reused while their sources are unchanged.
pub const PACK_CACHE_DIR: &str = concat!("data/pack-cache/", env!("REV"));

fn open_cache(dir: Option<&Path>) -> Option<Session> {
    let dir = dir?;
    incremental::open(dir)
        .inspect_err(|e| warn!("Packing without the cache in {}: {e:#}", dir.display()))
        .ok()
}

fn finish_cache(session: Option<Session>) {
    if let Some(session) = session
        && let Err(e) = session.finish()
    {
        warn!("Couldn't keep the pack cache: {e:#}");
    }
}

#[cfg(rev = "225")]
pub(crate) mod config_crc {
    pub const SEQ: i32 = 1638136604;
    pub const LOC: i32 = 891497087;
    pub const FLO: i32 = 1976597026;
    pub const IDK: i32 = -359342366;
    pub const VARP: i32 = 705633567;
    pub const NPC: i32 = -2140681882;
    pub const OBJ: i32 = -840233510;
    pub const SPOTANIM: i32 = -1279835623;
    pub const INTERFACE: i32 = -2146838800;
}

#[cfg(rev = "244")]
pub(crate) mod config_crc {
    pub const SEQ: i32 = 1405403166;
    pub const LOC: i32 = 1195428820;
    pub const FLO: i32 = 1976597026;
    pub const IDK: i32 = -359342366;
    pub const VARP: i32 = -1961744050;
    pub const NPC: i32 = -997428438;
    pub const OBJ: i32 = 1589810970;
    pub const SPOTANIM: i32 = 117013845;
    pub const INTERFACE: i32 = 316858560;
}

#[cfg(rev = "245.2")]
pub(crate) mod config_crc {
    pub const SEQ: i32 = -1858954999;
    pub const LOC: i32 = 626415911;
    pub const FLO: i32 = -532285888;
    pub const IDK: i32 = -359342366;
    pub const VARP: i32 = 1480086078;
    pub const NPC: i32 = 417024969;
    pub const OBJ: i32 = 344600333;
    pub const SPOTANIM: i32 = 96621343;
    pub const INTERFACE: i32 = 587792799;
}

#[cfg(rev = "254")]
pub(crate) mod config_crc {
    pub const SEQ: i32 = -716271600;
    pub const LOC: i32 = -826309209;
    pub const FLO: i32 = -1566957964;
    pub const IDK: i32 = -359342366;
    pub const VARP: i32 = 1039564548;
    pub const NPC: i32 = 1077655221;
    pub const OBJ: i32 = 535204494;
    pub const SPOTANIM: i32 = -555849646;
    pub const INTERFACE: i32 = 1728499832;
    pub const VARPBIT: i32 = -1387031023;
}

#[cfg(rev = "274")]
pub(crate) mod config_crc {
    pub const SEQ: i32 = -753410077;
    pub const LOC: i32 = 452815002;
    pub const FLO: i32 = 960212554;
    pub const IDK: i32 = -359342366;
    pub const VARP: i32 = 703279713;
    pub const NPC: i32 = -1249602232;
    pub const OBJ: i32 = 128627047;
    pub const SPOTANIM: i32 = -1587698939;
    pub const INTERFACE: i32 = 2041671134;
    pub const VARPBIT: i32 = -234977015;
    pub const MESANIM: i32 = 1747166838;
    pub const MES: i32 = 1145177955;
    pub const PARAM: i32 = 254004952;
    pub const HUNT: i32 = 1104745215;
}

#[cfg(rev = "289")]
pub(crate) mod config_crc {
    pub const SEQ: i32 = -2029399626;
    pub const LOC: i32 = -795412965;
    pub const FLO: i32 = 960212554;
    pub const IDK: i32 = -359342366;
    pub const VARP: i32 = 266133304;
    pub const NPC: i32 = 424938091;
    pub const OBJ: i32 = 1565507783;
    pub const SPOTANIM: i32 = 1145838588;
    pub const INTERFACE: i32 = 1940627269;
    pub const VARPBIT: i32 = -1746090972;
    pub const MESANIM: i32 = 1747166838;
    pub const MES: i32 = 1145177955;
    pub const PARAM: i32 = -918994068;
    pub const HUNT: i32 = 1104745215;
}

#[cfg(rev = "291")]
pub(crate) mod config_crc {
    pub const SEQ: i32 = 917635080;
    pub const LOC: i32 = -2138603040;
    pub const FLO: i32 = 960212554;
    pub const IDK: i32 = -359342366;
    pub const VARP: i32 = 922686970;
    pub const NPC: i32 = 840076973;
    pub const OBJ: i32 = -1058901751;
    pub const SPOTANIM: i32 = -1877311792;
    pub const INTERFACE: i32 = 488095622;
    pub const VARPBIT: i32 = 1971565050;
    pub const MESANIM: i32 = 1747166838;
    pub const MES: i32 = 1145177955;
    pub const PARAM: i32 = -918994068;
    pub const HUNT: i32 = 1104745215;
}

#[cfg(rev = "530")]
pub(crate) mod config_crc {
    pub const SEQ: i32 = 1836234074;
    pub const LOC: i32 = 1894477728;
    pub const FLO: i32 = -307464293;
    pub const SPOTANIM: i32 = -1542107969;
    pub const OBJ: i32 = -1307997824;
    pub const NPC: i32 = -1016108905;
    pub const IDK: i32 = 1761448388;
    pub const VARP: i32 = -1455560908;
    pub const VARPSTR: i32 = 1481820782;
    pub const VARPBIT: i32 = 1696381996;
    pub const PARAM: i32 = -1326052345;
    pub const ENUM: i32 = 993097790;
    pub const INV: i32 = 807130584;
    pub const STRUCT: i32 = -949987784;
    pub const FLU: i32 = -826416919;
    pub const HUNT: i32 = -1674061915;
    pub const MESANIM: i32 = 1517653961;
    pub const VARS: i32 = 1512484603;
    pub const VARSSTR: i32 = 356599140;
    pub const VARN: i32 = 2129060492;
    pub const BAS: i32 = 1409643251;
    pub const MSI: i32 = 88732081;
    pub const VARC: i32 = -851348263;
    pub const VARCSTR: i32 = 777134514;
    pub const AREA: i32 = 810376230;
    pub const VAROBJ: i32 = 368092874;
}

#[cfg(rev = "592")]
pub(crate) mod config_crc {
    pub const SEQ: i32 = 2102989998;
    pub const LOC: i32 = -2109254065;
    pub const FLO: i32 = 976425951;
    pub const SPOTANIM: i32 = -951801182;
    pub const OBJ: i32 = 2146473852;
    pub const NPC: i32 = -296922439;
    pub const IDK: i32 = -1265798724;
    pub const VARP: i32 = 560383110;
    pub const VARPSTR: i32 = 1481820782;
    pub const VARPBIT: i32 = 783844402;
    pub const PARAM: i32 = 202829526;
    pub const ENUM: i32 = -1129687330;
    pub const INV: i32 = -1175996686;
    pub const STRUCT: i32 = -732081805;
    pub const FLU: i32 = 585671037;
    pub const HUNT: i32 = 1517653961;
    pub const MESANIM: i32 = -314080488;
    pub const VARS: i32 = 911004005;
    pub const VARSSTR: i32 = 1476628207;
    pub const VARN: i32 = 2129060492;
    pub const DBTABLE: i32 = 583011186;
    pub const DBROW: i32 = 1785821863;
    pub const BAS: i32 = -1895158160;
    pub const CURSOR: i32 = -1421545887;
    pub const PARTICLEEFFECTOR: i32 = 520817220;
    pub const PARTICLEEMITTER: i32 = -966257513;
    pub const BILLBOARD: i32 = -57466342;
    pub const MEL: i32 = 506429828;
    pub const MSI: i32 = -1445738561;
    pub const QUEST: i32 = 1307411177;
    pub const VARC: i32 = -1456400804;
    pub const VARCSTR: i32 = 807332561;
    pub const AREA: i32 = -258249756;
    pub const VAROBJ: i32 = 1642637819;
}

#[cfg(rev = "647")]
pub(crate) mod config_crc {
    pub const SEQ: i32 = -66602266;
    // Includes the restored loc definitions covered by the group CRC gate.
    pub const LOC: i32 = 176979575;
    pub const FLO: i32 = 321707212;
    pub const SPOTANIM: i32 = 1788539353;
    pub const OBJ: i32 = 896458165;
    pub const NPC: i32 = -1000029806;
    pub const IDK: i32 = 50920008;
    pub const VARP: i32 = 1704792051;
    pub const VARPSTR: i32 = -1751999962;
    pub const VARPBIT: i32 = 763651066;
    pub const PARAM: i32 = 1671102909;
    pub const ENUM: i32 = -2002672615;
    pub const INV: i32 = -331361170;
    pub const STRUCT: i32 = 293771491;
    pub const FLU: i32 = -1744098420;
    pub const HUNT: i32 = 1389808433;
    pub const MESANIM: i32 = -1012851422;
    pub const VARS: i32 = -1236602203;
    pub const VARSSTR: i32 = -1095511195;
    pub const VARN: i32 = 2129060492;
    pub const DBTABLE: i32 = 1145177955;
    pub const DBROW: i32 = 2013865111;
    pub const BAS: i32 = -1911964791;
    pub const CURSOR: i32 = -719985808;
    pub const HITMARK: i32 = 313095873;
    pub const PARTICLEEFFECTOR: i32 = 907423376;
    pub const PARTICLEEMITTER: i32 = -1058173084;
    pub const BILLBOARD: i32 = -1519818244;
    pub const LIGHT: i32 = -1541305497;
    pub const MEL: i32 = 1237876085;
    pub const MSI: i32 = 390525203;
    pub const QUEST: i32 = -824626290;
    pub const VARC: i32 = 57638886;
    pub const VARCSTR: i32 = -1218318004;
    pub const VARCLANSETTING: i32 = -904846536;
    pub const AREA: i32 = 402829966;
    pub const VAROBJ: i32 = -1949850762;
}

#[cfg(rev = "742")]
pub(crate) mod config_crc {
    pub const SEQ: i32 = 822424184;
    pub const LOC: i32 = 591428126;
    pub const FLO: i32 = -1927731403;
    pub const SPOTANIM: i32 = 1914635226;
    pub const OBJ: i32 = 684382992;
    pub const NPC: i32 = 1397148603;
    pub const IDK: i32 = -1771042825;
    pub const VARP: i32 = -1008474832;
    pub const VARPSTR: i32 = 856957251;
    pub const VARPBIT: i32 = 715464995;
    pub const PARAM: i32 = 1642273378;
    pub const ENUM: i32 = 1232165464;
    pub const INV: i32 = 86456445;
    pub const STRUCT: i32 = 1482465779;
    pub const FLU: i32 = 1267222278;
    pub const HUNT: i32 = 1893771613;
    pub const MESANIM: i32 = -1355666276;
    pub const VARS: i32 = -793941846;
    pub const VARSSTR: i32 = -864816207;
    pub const VARN: i32 = 144793752;
    pub const DBTABLE: i32 = -1868400215;
    pub const DBROW: i32 = -1319056745;
    pub const BAS: i32 = -11826152;
    pub const CURSOR: i32 = 288743627;
    pub const HITMARK: i32 = 127691160;
    pub const PARTICLEEFFECTOR: i32 = -1496366599;
    pub const PARTICLEEMITTER: i32 = -655130601;
    pub const BILLBOARD: i32 = -1819247011;
    pub const LIGHT: i32 = 579995304;
    pub const MEL: i32 = -261720288;
    pub const MSI: i32 = 2128927486;
    pub const QUEST: i32 = 260670437;
    pub const VARC: i32 = -1574236957;
    pub const VARCSTR: i32 = 781678318;
    pub const VARCLANSETTING: i32 = -26763671;
    pub const AREA: i32 = -859085337;
    pub const VAROBJ: i32 = 618822531;
}

pub(crate) const CONFIG_TYPE_CRCS: &[(&str, i32)] = &[
    ("seq", config_crc::SEQ),
    ("loc", config_crc::LOC),
    ("flo", config_crc::FLO),
    ("spotanim", config_crc::SPOTANIM),
    ("obj", config_crc::OBJ),
    ("npc", config_crc::NPC),
    ("idk", config_crc::IDK),
    ("varp", config_crc::VARP),
    #[cfg(since_254)]
    ("varpbit", config_crc::VARPBIT),
    #[cfg(since_274)]
    ("mesanim", config_crc::MESANIM),
    #[cfg(all(since_274, before_530))]
    ("mes", config_crc::MES),
    #[cfg(since_274)]
    ("param", config_crc::PARAM),
    #[cfg(since_274)]
    ("hunt", config_crc::HUNT),
    #[cfg(since_530)]
    ("enum", config_crc::ENUM),
    #[cfg(since_530)]
    ("inv", config_crc::INV),
    #[cfg(since_530)]
    ("struct", config_crc::STRUCT),
    #[cfg(since_530)]
    ("flu", config_crc::FLU),
    #[cfg(since_530)]
    ("vars", config_crc::VARS),
    #[cfg(since_530)]
    ("varpstr", config_crc::VARPSTR),
    #[cfg(since_530)]
    ("varsstr", config_crc::VARSSTR),
    #[cfg(since_530)]
    ("varn", config_crc::VARN),
    #[cfg(since_592)]
    ("dbtable", config_crc::DBTABLE),
    #[cfg(since_592)]
    ("dbrow", config_crc::DBROW),
    #[cfg(since_530)]
    ("bas", config_crc::BAS),
    #[cfg(since_592)]
    ("cursor", config_crc::CURSOR),
    #[cfg(since_647)]
    ("hitmark", config_crc::HITMARK),
    #[cfg(since_592)]
    ("billboard", config_crc::BILLBOARD),
    #[cfg(since_592)]
    ("particleeffector", config_crc::PARTICLEEFFECTOR),
    #[cfg(since_592)]
    ("particleemitter", config_crc::PARTICLEEMITTER),
    #[cfg(since_647)]
    ("light", config_crc::LIGHT),
    #[cfg(since_592)]
    ("mel", config_crc::MEL),
    #[cfg(since_530)]
    ("msi", config_crc::MSI),
    #[cfg(since_592)]
    ("quest", config_crc::QUEST),
    #[cfg(since_530)]
    ("varc", config_crc::VARC),
    #[cfg(since_530)]
    ("varcstr", config_crc::VARCSTR),
    #[cfg(since_647)]
    ("varclansetting", config_crc::VARCLANSETTING),
    #[cfg(since_530)]
    ("area", config_crc::AREA),
    #[cfg(since_530)]
    ("varobj", config_crc::VAROBJ),
];

#[cfg(before_530)]
fn insert_jag(
    crcs: &mut HashMap<&'static str, i32>,
    packs: &mut HashMap<&'static str, Arc<[u8]>>,
    kind: JagArchive,
    data: Vec<u8>,
    verify: bool,
) {
    let name = kind.name();
    if data.is_empty() {
        panic!("Jag file is empty");
    }
    if let (true, Some(expected)) = (verify, kind.expected_crc()) {
        let actual = crc::getcrc(&data, 0, data.len());
        if actual != expected {
            panic!("CRC mismatch ['{name}']: Got: {actual}, Expected: {expected}");
        }
        crcs.insert(name, expected);
    } else {
        crcs.insert(name, crc::getcrc(&data, 0, data.len()));
    }
    packs.insert(name, Arc::from(data));
}

/// A builder's output, reused while its sources and `deps` are as an earlier
/// pack found them.
#[cfg(before_530)]
fn cached(
    name: &str,
    sources: Vec<PathBuf>,
    deps: Vec<(String, Key)>,
    build: impl FnOnce() -> Vec<u8>,
) -> Vec<u8> {
    let stage = Stage::new(name, deps);
    let output = stage.unit(0, &sources, || anyhow::Ok(build()));
    stage.finish(Vec::new());
    output.unwrap_or_else(|e| panic!("{name}: {e:#}"))
}

fn unwrap_thread<T>(name: &str, result: thread::Result<T>) -> T {
    result.unwrap_or_else(|e| {
        let msg = if let Some(s) = e.downcast_ref::<&str>() {
            s.to_string()
        } else if let Some(s) = e.downcast_ref::<String>() {
            s.clone()
        } else {
            "unknown panic".to_string()
        };
        panic!("{name} thread panicked: {msg}");
    })
}

/// Compiles the RuneScript sources under `source` alone, for swapping into
/// a running world: the cache it already serves stays as it is. Errors are
/// the compiler's, as it reports them.
pub fn compile_scripts(source: &Path, pack: &Path) -> Result<ScriptProvider> {
    let (dat, idx) = compile_runescript(source, pack)?;
    load_scripts(&dat, &idx, pack)
}

/// Loads compiled scripts, keying component scripts by the component ids
/// the names in `pack` give: see [`ScriptProvider::resolve_components`].
pub fn load_scripts(dat: &[u8], idx: &[u8], pack: &Path) -> Result<ScriptProvider> {
    let mut scripts = ScriptProvider::from_bytes(dat, idx);
    resolve_script_components(&mut scripts, &AssetNames::load(pack)?);
    Ok(scripts)
}

fn resolve_script_components(scripts: &mut ScriptProvider, names: &AssetNames) {
    scripts.resolve_components(|iface, com| {
        let group = names.id("interface", iface).ok()?;
        let file = names.component_id(group, com).ok()?;
        Some(((group << 16) | file) as i32)
    });
}

#[cfg(since_647)]
pub fn compile_lobby_scripts(source: &Path, pack: &Path) -> Result<ScriptProvider> {
    let (dat, idx) = compile_lobby(source, pack)?;
    load_scripts(&dat, &idx, pack)
}

/// Packs `source` for the server. With a `cache` directory, what an earlier
/// pack made from sources that haven't changed since is reused.
#[cfg(since_530)]
pub fn pack_all(
    source: &Path,
    pack: &Path,
    cache: Option<&Path>,
    verify: bool,
    members: bool,
) -> Result<startup::PackResult> {
    let session = open_cache(cache);
    let result = ThreadPoolBuilder::new()
        .build()?
        .install(|| startup::pack_all(source, pack, verify, members))?;
    finish_cache(session);
    Ok(result)
}

/// Packs `source` for the server. With a `cache` directory, what an earlier
/// pack made from sources that haven't changed since is reused.
#[cfg(before_530)]
pub fn pack_all(
    source: &Path,
    pack: &Path,
    cache: Option<&Path>,
    verify: bool,
    members: bool,
) -> Result<(Box<CacheStore>, ScriptProvider)> {
    let session = open_cache(cache);
    debug!("Packing assets...");
    debug!("  source: {}", source.display());
    debug!("  pack:   {}", pack.display());
    if verify {
        debug!("  mode:   VERIFY (strict)");
    }

    let config_files = ConfigFiles::new(&source.join("scripts"));
    check_configs(&config_files, pack, verify)?;
    let registry = PackRegistry::load(pack)?;
    let names = AssetNames::load(pack)?;
    let map_dirs = map::source_dirs(source);
    let npc_spawns = map::pack_spawns(&map_dirs, &names)?;
    let obj_spawns = map::pack_obj_spawns(&map_dirs, &names)?;
    let mut spawns = MapSquares::default();
    map::load_spawns(&npc_spawns, 'n', &mut spawns)?;
    map::load_spawns(&obj_spawns, 'o', &mut spawns)?;

    // Run independent packing tasks in parallel using scoped threads.
    // Script compilation runs alongside asset packing - it's only needed
    // at the end for ScriptProvider construction.

    #[cfg(since_244)]
    let mut ondemand: Option<OndemandArtifacts> = None;

    let (
        script_dat,
        script_idx,
        mut assets,
        media,
        textures,
        title,
        models,
        sounds,
        wordenc,
        jingles,
        songs,
        mapsquares,
        mapcrcs,
        multimap,
        freemap,
        worldmap,
    ) = thread::scope(|s| {
        let h_scripts = s.spawn(|| {
            debug!("Compiling RuneScript sources...");
            match compile_runescript(source, pack) {
                Ok(bytes) => bytes,
                Err(e) => panic!("RuneScript compilation failed: {}", e),
            }
        });
        let h_assets = s.spawn(|| pack_config_files(&config_files, pack, verify));
        let h_media = s.spawn(|| {
            let sources = files_under(&[source.join("sprites")]);
            cached("media", sources, Vec::new(), || pack_media_jag(source))
        });
        let h_textures = s.spawn(|| {
            let mut sources = files_under(&[source.join("textures")]);
            sources.push(pack.join("texture.pack"));
            cached("textures", sources, Vec::new(), || {
                pack_textures_jag(&registry, source)
            })
        });
        let h_title = s.spawn(|| {
            let mut sources = files_under(&[source.join("title"), source.join("fonts")]);
            sources.push(source.join("binary").join("title.jpg"));
            cached("title", sources, Vec::new(), || pack_title_jag(source))
        });
        let h_models = s.spawn(|| {
            let mut sources = files_under(&[source.join("models")]);
            for name in ["model", "anim", "base"] {
                sources.push(pack.join(format!("{name}.order")));
                sources.push(pack.join(format!("{name}.pack")));
            }
            cached("models", sources, Vec::new(), || {
                pack_models(&registry, source, pack)
            })
        });
        let h_sounds = s.spawn(|| {
            let mut sources = files_under(&[source.join("synth")]);
            sources.extend([pack.join("synth.order"), pack.join("synth.pack")]);
            cached("sounds", sources, Vec::new(), || {
                pack_sounds(&registry, source, pack)
            })
        });
        let h_wordenc = s.spawn(|| {
            let sources = files_under(&[source.join("wordenc")]);
            cached("wordenc", sources, Vec::new(), || pack_wordenc(source))
        });
        let h_jingles = s.spawn(|| pack_midis(source, "jingles"));
        let h_songs = s.spawn(|| pack_midis(source, "songs"));
        let h_maps = s.spawn(|| pack_maps(source));
        #[cfg(since_244)]
        let h_ondemand = s.spawn(|| build_ondemand_artifacts(source, pack));

        let assets = unwrap_thread("assets", h_assets.join()).unwrap();
        let (mapsquares, mapcrcs, multimap, freemap, worldmap) =
            unwrap_thread("maps", h_maps.join());
        // The world map needs packed configs, so it starts once they are done
        // and overlaps the rest (script compilation is the long pole).
        let h_worldmap = {
            let dat = |name: &str| assets[name].server.dat.clone();
            let (flo, loc, npc) = (dat("flo"), dat("loc"), dat("npc"));
            let (multimap, freemap) = (multimap.clone(), freemap.clone());
            let (npc_spawns, obj_spawns, spawns) = (&npc_spawns, &obj_spawns, &spawns);
            s.spawn(move || {
                let dirs = ["maps", "worldmap", "sprites", "fonts"].map(|dir| source.join(dir));
                let configs = Hash::new("configs")
                    .bytes(&flo)
                    .bytes(&loc)
                    .bytes(&npc)
                    .bytes(&npc_spawns.dat)
                    .bytes(&obj_spawns.dat)
                    .key();
                let deps = vec![("configs".to_owned(), configs)];
                cached("worldmap", files_under(&dirs), deps, || {
                    worldmap.build(source, &flo, &loc, &npc, spawns, &multimap, &freemap)
                })
            })
        };
        let (script_dat, script_idx) = unwrap_thread("scripts", h_scripts.join());
        let media = unwrap_thread("media", h_media.join());
        let textures = unwrap_thread("textures", h_textures.join());
        let title = unwrap_thread("title", h_title.join());
        let models = unwrap_thread("models", h_models.join());
        let sounds = unwrap_thread("sounds", h_sounds.join());
        let wordenc = unwrap_thread("wordenc", h_wordenc.join());
        let jingles = unwrap_thread("jingles", h_jingles.join());
        let songs = unwrap_thread("songs", h_songs.join());
        let worldmap = unwrap_thread("worldmap", h_worldmap.join());
        #[cfg(since_244)]
        {
            ondemand = Some(unwrap_thread("ondemand", h_ondemand.join()));
        }

        (
            script_dat, script_idx, assets, media, textures, title, models, sounds, wordenc,
            jingles, songs, mapsquares, mapcrcs, multimap, freemap, worldmap,
        )
    });

    #[cfg(since_244)]
    let ondemand = ondemand.expect("ondemand thread did not run");

    let mut crcs = HashMap::new();
    let mut jags = HashMap::new();

    debug!("Packing config...");
    insert_jag(
        &mut crcs,
        &mut jags,
        JagArchive::Config,
        assemble_config_jag(&mut assets, pack),
        verify,
    );

    debug!("Packing interface...");
    insert_jag(
        &mut crcs,
        &mut jags,
        JagArchive::Interface,
        assemble_interface_jag(&mut assets),
        verify,
    );

    insert_jag(&mut crcs, &mut jags, JagArchive::Media, media, verify);
    // Served for the website's map viewer; not in the client's CRC table.
    jags.insert("worldmap", Arc::from(worldmap));
    insert_jag(&mut crcs, &mut jags, JagArchive::Textures, textures, verify);
    insert_jag(&mut crcs, &mut jags, JagArchive::Title, title, verify);
    insert_jag(&mut crcs, &mut jags, JagArchive::Models, models, verify);
    insert_jag(&mut crcs, &mut jags, JagArchive::Sounds, sounds, verify);
    insert_jag(&mut crcs, &mut jags, JagArchive::Wordenc, wordenc, verify);

    #[cfg(since_244)]
    insert_jag(
        &mut crcs,
        &mut jags,
        JagArchive::VersionList,
        ondemand.version_list,
        verify,
    );
    #[cfg(all(since_244, before_274))]
    let ondemand_zip: Arc<[u8]> = Arc::from(ondemand.zip);
    #[cfg(since_244)]
    let ondemand: OndemandBlobs = ondemand.blobs;

    debug!("Pack complete.");

    // Build CRC table
    let mut crctable = [0; 9];
    for (i, kind) in JAG_ARCHIVES.iter().enumerate() {
        if let Some(&data) = crcs.get(kind.name()) {
            crctable[i + 1] = data;
        }
    }
    let crc_bytes: Vec<u8> = crctable.iter().flat_map(|n| n.to_be_bytes()).collect();
    let crc_buffer32 = crc::getcrc(&crc_bytes, 0, crc_bytes.len());
    #[cfg(since_274)]
    let crc_bytes = {
        let mut bytes = crc_bytes;
        bytes.extend_from_slice(&crc_table_footer(&crctable).to_be_bytes());
        bytes
    };
    let crctable_bytes = Arc::from(crc_bytes);

    let params = build_type_provider_into::<ParamTypeRaw, ParamType>(&assets, "param", ());
    let objs = build_type_provider_into::<ObjTypeRaw, ObjType>(
        &assets,
        "obj",
        ObjContext {
            members,
            autodisable_params: params.types.iter().map(|p| p.autodisable).collect(),
        },
    );
    let invs = build_type_provider_into::<InvTypeRaw, InvType>(&assets, "inv", ());
    let varps = build_type_provider_into::<VarPlayerTypeRaw, VarPlayerType>(&assets, "varp", ());
    #[cfg(since_254)]
    let varpbits = build_type_provider::<VarpBitType>(&assets, "varpbit", ());
    let dbrows = build_type_provider::<DbRowType>(&assets, "dbrow", ());
    let dbtables = build_type_provider::<DbTableType>(&assets, "dbtable", ());
    let db_index = DbTableIndex::build(&dbtables, &dbrows);
    let enums = build_type_provider_into::<EnumTypeRaw, EnumType>(&assets, "enum", ());
    let flos = build_type_provider_into::<FloTypeRaw, FloType>(&assets, "flo", ());
    let hunts = build_type_provider::<HuntType>(&assets, "hunt", ());
    let idks = build_type_provider_into::<IdkTypeRaw, IdkType>(&assets, "idk", ());
    let locs = build_type_provider_into::<LocTypeRaw, LocType>(&assets, "loc", ());
    let mesanims = build_type_provider::<MesAnimType>(&assets, "mesanim", ());
    let npcs = build_type_provider_into::<NpcTypeRaw, NpcType>(&assets, "npc", ());
    #[cfg(rev = "225")]
    let seq_frames = SeqFrameProvider::from_jag(
        jags.get("models")
            .expect("Missing models JAG for seq frames"),
    );
    #[cfg(rev = "225")]
    let seq_frame_delays = seq_frames.delays.clone();
    #[cfg(since_244)]
    let seq_frame_delays = anim_frame_delays(source);
    let seqs = build_type_provider_into::<SeqTypeRaw, SeqType>(&assets, "seq", seq_frame_delays);
    let spotanims =
        build_type_provider_into::<SpotAnimTypeRaw, SpotAnimType>(&assets, "spotanim", ());
    let structs = build_type_provider_into::<StructTypeRaw, StructType>(&assets, "struct", ());
    let varns = build_type_provider::<VarnType>(&assets, "varn", ());
    let varss = build_type_provider::<VarsType>(&assets, "vars", ());
    let categories = build_type_provider::<CategoryType>(&assets, "category", ());
    let interfaces = {
        let packed_file = assets
            .get("interface")
            .expect("Missing packed data for interface");
        IfTypeProvider::from_bytes(&packed_file.server.dat)
    };
    let fonts = {
        let title_jag = jags.get("title").expect("Missing title JAG for fonts");
        FontTypeProvider::from_jag(title_jag)
    };
    let wordenc = {
        let wordenc_jag = jags.get("wordenc").expect("Missing wordenc JAG");
        WordEncProvider::from_jag(wordenc_jag)
    };
    let midi_songs = MidiProvider::from_compressed(songs);
    let midi_jingles = MidiProvider::from_compressed(jingles);

    #[cfg(since_244)]
    let midi_ids: HashMap<Box<str>, u16> = load_existing_pack(pack, "midi")
        .into_iter()
        .map(|(id, name)| (name.into_boxed_str(), id))
        .collect();

    #[cfg(since_244)]
    let (midi_tick_lengths, midi_lengths_ms) = {
        let size = midi_ids
            .values()
            .map(|&id| id as usize + 1)
            .max()
            .unwrap_or(0);
        let mut lengths: Vec<Option<u16>> = vec![None; size];
        let mut lengths_ms: Vec<Option<u32>> = vec![None; size];
        for (name, &id) in &midi_ids {
            if let Some(midi) = midi_songs
                .get_by_name(name)
                .or_else(|| midi_jingles.get_by_name(name))
            {
                lengths[id as usize] = Some(midi.tick_length() as u16);
                lengths_ms[id as usize] = Some(midi.length_ms);
            }
        }
        (lengths.into_boxed_slice(), lengths_ms.into_boxed_slice())
    };

    debug!(
        "TypeProviders: objs={} invs={} varps={} dbrows={} dbtables={} enums={} flos={} hunts={} idks={} locs={} mesanims={} npcs={} params={} seqs={} spotanims={} structs={} varns={} varss={} categories={} interfaces={} fonts={} wordenc=bad:{}/frag:{}/tld:{}/dom:{} songs={} jingles={}",
        objs.count(),
        invs.count(),
        varps.count(),
        dbrows.count(),
        dbtables.count(),
        enums.count(),
        flos.count(),
        hunts.count(),
        idks.count(),
        locs.count(),
        mesanims.count(),
        npcs.count(),
        params.count(),
        seqs.count(),
        spotanims.count(),
        structs.count(),
        varns.count(),
        varss.count(),
        categories.count(),
        interfaces.count(),
        fonts.count(),
        wordenc.bads.len(),
        wordenc.fragments.len(),
        wordenc.tlds.len(),
        wordenc.domains.len(),
        midi_songs.count(),
        midi_jingles.count(),
    );

    // Script bytecode -> ScriptProvider
    let mut scripts = ScriptProvider::from_bytes(&script_dat, &script_idx);
    resolve_script_components(&mut scripts, &names);
    debug!("Scripts: {} loaded", scripts.count());

    #[cfg(all(since_244, before_274))]
    let build: Arc<[u8]> = {
        let secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as u32)
            .unwrap_or(0);
        Arc::from(secs.to_be_bytes().to_vec())
    };

    let store = Box::new(CacheStore {
        crctable_bytes,
        crc_buffer32,
        #[cfg(all(since_244, before_274))]
        ondemand_zip,
        #[cfg(all(since_244, before_274))]
        build,
        #[cfg(since_244)]
        ondemand,
        crcs,
        jags,
        mapsquares,
        mapcrcs,
        spawns,
        objs,
        invs,
        varps,
        #[cfg(since_254)]
        varpbits,
        dbrows,
        dbtables,
        db_index,
        enums,
        flos,
        hunts,
        idks,
        locs,
        mesanims,
        npcs,
        params,
        #[cfg(rev = "225")]
        seq_frames,
        seqs,
        spotanims,
        structs,
        varns,
        varss,
        categories,
        interfaces,
        fonts,
        wordenc,
        songs: midi_songs,
        jingles: midi_jingles,
        #[cfg(rev = "225")]
        midi_names: registry.midi,
        #[cfg(since_244)]
        midi_ids,
        #[cfg(since_244)]
        midi_tick_lengths,
        #[cfg(since_244)]
        midi_lengths_ms,
        static_assets: load_static_assets(),
        multimap,
        freemap,
    });

    debug!("CacheStore built successfully");
    finish_cache(session);
    Ok((store, scripts))
}

#[cfg(rev = "530")]
fn error_page_name(path: &str) -> Option<&str> {
    let name = path.rsplit(['/', '\\']).next()?;
    (name.starts_with("error_game_") && name.ends_with(".ws")).then_some(name)
}

pub fn static_asset_content_type(path: &str) -> Option<&'static str> {
    match path.rsplit_once('.')?.1 {
        "js" | "mjs" => Some("application/javascript"),
        #[cfg(rev = "530")]
        "ws" if error_page_name(path).is_some() => Some("text/html; charset=UTF-8"),
        _ => None,
    }
}

fn load_static_assets() -> StaticAssets {
    let dir = Path::new("public");
    let mut assets = StaticAssets::new();
    if !dir.exists() {
        return assets;
    }
    // The shared files at the top, then only this revision's folder: a world
    // never serves another revision's client.
    load_assets_recursive(dir, dir, false, &mut assets);
    load_assets_recursive(dir, &dir.join(env!("REV")), true, &mut assets);
    debug!("Loaded {} static assets into memory", assets.len());
    assets
}

fn load_assets_recursive(base: &Path, dir: &Path, recurse: bool, assets: &mut StaticAssets) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if recurse {
                load_assets_recursive(base, &path, recurse, assets);
            }
        } else if static_asset_content_type(&path.to_string_lossy()).is_some()
            && let Ok(data) = fs::read(&path)
        {
            let key = path
                .strip_prefix(base)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            // The 530 client opens error pages beside its page.
            #[cfg(rev = "530")]
            let key = error_page_name(&key).unwrap_or(&key);
            let key = format!("/{key}");
            assets.insert(Box::from(key), Arc::from(data));
        }
    }
}

#[cfg(all(test, rev = "530"))]
#[test]
fn serves_game_error_pages_at_the_client_codebase() {
    let public = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../public");
    let mut assets = StaticAssets::new();
    load_assets_recursive(&public, &public.join("530"), true, &mut assets);
    for reason in [
        "alreadyloaded",
        "crash",
        "invalidhost",
        "js5connect",
        "js5connect_full",
        "js5connect_outofdate",
        "js5crc",
        "js5io",
        "wrongjava",
    ] {
        let url = format!("/error_game_{reason}.ws");
        assert_eq!(
            static_asset_content_type(&url),
            Some("text/html; charset=UTF-8")
        );
        assert_eq!(
            &*assets[url.as_str()],
            fs::read(public.join("530").join(&url[1..])).unwrap()
        );
    }
    assert_eq!(static_asset_content_type("/clienterror.ws"), None);
}

#[cfg(before_530)]
fn build_type_provider<T: CacheType>(
    assets: &HashMap<String, PackedFile>,
    name: &str,
    ctx: T::Context,
) -> TypeProvider<T> {
    build_type_provider_into::<T, T>(assets, name, ctx)
}

#[cfg(before_530)]
fn build_type_provider_into<Raw, Stored>(
    assets: &HashMap<String, PackedFile>,
    name: &str,
    ctx: Raw::Context,
) -> TypeProvider<Stored>
where
    Raw: CacheType,
    Stored: From<Raw>,
{
    let packed_file = assets
        .get(name)
        .unwrap_or_else(|| panic!("Missing packed data for {name}"));
    TypeProvider::from_indexed_bytes::<Raw>(&packed_file.server.dat, &packed_file.server.idx, ctx)
        .unwrap_or_else(|error| panic!("Invalid {name} configs: {error}"))
}

#[cfg(before_530)]
fn assemble_config_jag(assets: &mut HashMap<String, PackedFile>, pack_dir: &Path) -> Vec<u8> {
    let order: Vec<String> = fs::read_to_string(pack_dir.join("config.order"))
        .expect("Missing config.order")
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(str::to_string)
        .collect();

    let mut clients: HashMap<&str, _> = HashMap::new();
    for entry in &order {
        let kind = entry.split_once('.').map_or(entry.as_str(), |(k, _)| k);
        let config = if kind == "varbit" { "varpbit" } else { kind };
        if !clients.contains_key(kind)
            && let Some(client) = assets.get_mut(config).and_then(|pf| pf.client.take())
        {
            clients.insert(kind, client);
        }
    }

    let mut jag = JagFile::new();
    let mut inputs = Hash::new("config.jag");
    let mut has_data = false;
    for entry in &order {
        let Some((kind, ext)) = entry.split_once('.') else {
            continue;
        };
        if let Some(client) = clients.get_mut(kind) {
            let data = if ext == "idx" {
                take(&mut client.idx)
            } else {
                take(&mut client.dat)
            };
            inputs.bytes(entry.as_bytes()).bytes(&data);
            jag.write(entry, data);
            has_data = true;
        }
    }
    if has_data {
        remember(inputs.key(), || jag.build(JagArchive::Config.compression()))
    } else {
        Vec::new()
    }
}

#[cfg(before_530)]
fn assemble_interface_jag(assets: &mut HashMap<String, PackedFile>) -> Vec<u8> {
    if let Some(packed_file) = assets.get_mut("interface")
        && let Some(client) = packed_file.client.take()
    {
        let mut jag = JagFile::new();
        let key = Hash::new("interface.jag").bytes(&client.dat).key();
        jag.write("data", client.dat);
        return remember(key, || jag.build(JagArchive::Interface.compression()));
    }
    Vec::new()
}

#[cfg(all(since_274, before_530))]
fn crc_table_footer(crctable: &[i32]) -> i32 {
    let mut acc: i32 = 1234;
    for &c in crctable {
        acc = (acc << 1).wrapping_add(c);
    }
    acc
}
