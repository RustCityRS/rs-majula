use crate::CONTENT_DIR;
use crate::archive;
use crate::cache::ScriptVarType;
use crate::cache::param::ParamTypeRaw;
use crate::cache::provider::CacheType;
use crate::pack::names::AssetNames;
use crate::pack::pack_dir::PrivatePack;
use crate::pack::pack_registry::PackFile;
use crate::unpack::interface::{decode_interfaces, write_interfaces};
use anyhow::{Context, Result, bail, ensure};
use rs_io::Packet;
use rs_io::js5::Js5LocalCache;
use rs_ver::TypeId;
use runec::bytecode::Opcode;
use runec::clientscript;
use runec::clientscript::decode::Script;
use runec::clientscript::decompile::{decompile, infer_signatures};
use runec::lexer::Lexer;
use runec::sources::{Scope, engine_file, script_files, target_config_files};
use runec::symbol::{SymbolKind, SymbolRegistry};
use runec::token::Kind;
use runec::types::Type;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

fn script_path(dir: &Path, template: &Path, name: &str, scope: Scope) -> PathBuf {
    let key = clientscript::script_key(name);
    let (_, name) = key[1..key.len() - 1].split_once(',').unwrap();
    let folder = if name
        .strip_prefix("clientscript_")
        .is_some_and(|id| id.parse::<u32>().is_ok())
    {
        dir.join("unpack")
    } else {
        let name = name.trim_start_matches(['_', '.']);
        let prefix = name.split_once('_').map_or(name, |(prefix, _)| prefix);
        let candidates = [
            prefix.to_owned(),
            format!("skill_{prefix}"),
            format!("interface_{prefix}"),
            format!("{prefix}s"),
        ];
        let matches = candidates
            .iter()
            .filter(|name| template.join(name).is_dir() || dir.join(name).is_dir())
            .collect::<Vec<_>>();
        dir.join(if matches.len() == 1 {
            matches[0].as_str()
        } else {
            prefix
        })
    };
    folder
        .join(if scope == Scope::Global {
            "global"
        } else {
            "client"
        })
        .join(format!("{key}.{}", scope.extension()))
}

fn template_script_paths(
    dir: &Path,
    template: &Path,
    registry: &mut SymbolRegistry,
) -> Result<HashMap<String, PathBuf>> {
    let mut paths = HashMap::new();
    for path in script_files(template, "cs2")? {
        if path
            .file_name()
            .is_some_and(|name| name == "engine.cs2" || name == "engine.gs2")
        {
            continue;
        }
        let source = clientscript::Source::parse(&fs::read_to_string(&path)?, &path)?;
        let target = dir.join(path.strip_prefix(template)?);
        for script in &source.file.scripts {
            if !script.return_types.is_empty()
                && let Some(id) = registry.script_id_for_trigger(&script.trigger, &script.name)
            {
                registry.set_script_id(&script.trigger, &script.name, id);
                registry.register_script(
                    script.name.clone(),
                    script.trigger.clone(),
                    script.params.iter().map(|p| p.param_type).collect(),
                    script.return_types.clone(),
                );
            }
            let key = format!("[{},{}]", script.trigger, script.name);
            let path = if source.file.scripts.len() == 1 {
                target.clone()
            } else {
                target.with_file_name(format!(
                    "{key}.{}",
                    path.extension().unwrap().to_string_lossy()
                ))
            };
            paths.insert(key, path);
        }
    }
    Ok(paths)
}

fn inferred_var_type(registry: &SymbolRegistry, kind: &str, name: &str) -> Option<&'static str> {
    let SymbolKind::GameVar {
        var_type, category, ..
    } = &registry.lookup_game_var(name)?.kind
    else {
        return None;
    };
    if category != kind || (kind == "varc" && cfg!(since_592)) {
        return None;
    }
    // Only persist types with a real script type byte in this revision.
    let ty = ScriptVarType::try_from(u8::try_from(var_type.to_char()).ok()?).ok()?;
    match ty {
        ScriptVarType::Int | ScriptVarType::String => None,
        ScriptVarType::NamedObj => Some("namedobj"),
        ScriptVarType::NpcStat => Some("npc_stat"),
        _ => Some(ty.type_name()),
    }
}

fn with_inferred_types(
    text: &str,
    kind: &str,
    registry: &SymbolRegistry,
    packed: &HashSet<&str>,
) -> String {
    let mut output = String::with_capacity(text.len());
    let mut lines = text.split_inclusive('\n');
    while let Some(line) = lines.next() {
        output.push_str(line);
        let Some(name) = line
            .trim()
            .strip_prefix('[')
            .and_then(|s| s.strip_suffix(']'))
        else {
            continue;
        };
        if kind == "varp" && packed.contains(name) {
            continue;
        }
        let Some(ty) = inferred_var_type(registry, kind, name) else {
            continue;
        };
        let declared = lines
            .clone()
            .take_while(|line| !line.trim_start().starts_with('['))
            .any(|line| {
                line.split_once('=')
                    .is_some_and(|(key, _)| key.trim() == "type")
            });
        if !declared {
            let newline = if line.ends_with("\r\n") { "\r\n" } else { "\n" };
            if !line.ends_with('\n') {
                output.push_str(newline);
            }
            output.push_str(&format!("type={ty}{newline}"));
        }
    }
    output
}

fn inferred_var_tables(dir: &Path, registry: &SymbolRegistry) -> Result<Vec<(PathBuf, String)>> {
    let bits = fs::read_to_string(dir.join("all.varpbit"))?;
    let packed = bits
        .lines()
        .filter_map(|line| {
            let (key, value) = line.split_once('=')?;
            (key.trim() == "basevar").then_some(value.trim())
        })
        .collect();
    let mut tables = Vec::new();
    for kind in ["varp", "varc"] {
        // Since 592 the client cache itself specifies varc types.
        if kind == "varc" && cfg!(since_592) {
            continue;
        }
        let path = dir.join(format!("all.{kind}"));
        let text = fs::read_to_string(&path)?;
        let typed = with_inferred_types(&text, kind, registry, &packed);
        if typed != text {
            tables.push((path, typed));
        }
    }
    Ok(tables)
}

pub fn unpack_cs2_scripts(cache_dir: &Path, output_dir: &Path, pack_dir: &Path) -> Result<u32> {
    super::prepare_pack(pack_dir)?;
    let mut store = Js5LocalCache::open(cache_dir)?;
    let names = AssetNames::load(pack_dir)?;
    let scripts_dir = output_dir.join("scripts");
    // The standalone clientscript importer also needs the declarations that
    // grant scripts access to cache configs. The full importer writes these first.
    if !scripts_dir.join("_unpack/all.varc").is_file() {
        fs::create_dir_all(scripts_dir.join("_unpack"))?;
        let mut results = Vec::new();
        super::unpack_configs(&mut results, cache_dir, pack_dir, &scripts_dir);
        super::report::write_report(&results, &output_dir.join("unpack_report.txt"))?;
    }
    let template = pack_dir.with_file_name("scripts");
    let (template, template_engine) = if let Some(engine) = engine_file(&template, Scope::Client)? {
        (template, engine)
    } else {
        let template = Path::new(CONTENT_DIR).join("scripts");
        let engine = engine_file(&template, Scope::Client)?
            .with_context(|| format!("Missing engine.cs2 under {}", template.display()))?;
        (template, engine)
    };
    fs::create_dir_all(&scripts_dir)?;
    let engine = if let Some(engine) = engine_file(&scripts_dir, Scope::Client)? {
        engine
    } else {
        let target = scripts_dir.join(template_engine.strip_prefix(&template)?);
        fs::create_dir_all(target.parent().unwrap())?;
        fs::copy(&template_engine, &target).with_context(|| {
            format!(
                "Copying {} to {}",
                template_engine.display(),
                target.display()
            )
        })?;
        target
    };
    for source in target_config_files(&template, Scope::Client)? {
        if source.extension().is_none_or(|ext| ext != "constant") {
            continue;
        }
        let target = scripts_dir.join(source.strip_prefix(&template)?);
        if !target.exists() {
            fs::create_dir_all(target.parent().unwrap())?;
            fs::copy(&source, &target)
                .with_context(|| format!("Copying {} to {}", source.display(), target.display()))?;
        }
    }
    let groups = store
        .index(archive::CLIENTSCRIPT)
        .context("Missing clientscript table")?
        .groups
        .clone();
    let mut original = HashMap::new();
    let mut scripts = HashMap::new();
    let format = clientscript::format::Format::load(&pack_dir.join("cs2_command.pack"))?;
    for info in &groups {
        let Some(data) = store.read_group_raw_decompressed(archive::CLIENTSCRIPT, info.id)? else {
            continue;
        };
        scripts.insert(info.id, Script::decode(&data, &format)?);
        original.insert(info.id, data);
    }
    let mut params = HashMap::new();
    let mut registry = clientscript::registry(&scripts_dir, pack_dir)?;
    let template_paths = template_script_paths(&scripts_dir, &template, &mut registry)?;
    if let Some(group) = store.read_group(archive::CONFIG, archive::CONFIG_GROUP_PARAM)? {
        for entry in &group.entries {
            let mut param = ParamTypeRaw::new(TypeId::try_from(entry.id).expect("type id"));
            param.decode(&mut Packet::from(entry.data().to_vec()));
            params.insert(entry.id as i32, param.var_type == ScriptVarType::String);
            registry.register_param_type(
                entry.id as i32,
                Type::from_char(param.var_type.to_char()).unwrap_or(Type::Int),
            );
        }
    }
    let commands = clientscript::load_commands(&pack_dir.join("cs2_command.pack"), &engine)?;
    let interfaces = decode_interfaces(&mut store)?;
    let hooks: Vec<_> = interfaces
        .iter()
        .flat_map(|interface| &interface.components)
        .flat_map(|component| component.hooks.iter().flatten().cloned())
        .collect();
    let signatures = infer_signatures(&scripts, &hooks, &names, &params, &commands, &mut registry)?;
    let mut sources = Vec::new();
    let mut texts = inferred_var_tables(&scripts_dir.join("_unpack"), &registry)?;
    let mut paths = HashMap::new();
    let mut updates = BTreeMap::new();
    for info in &groups {
        let text = decompile(
            &scripts[&info.id],
            info.id,
            &names,
            &signatures,
            &params,
            &commands,
            &registry,
        )
        .with_context(|| format!("Decompiling clientscript {}", info.id))?;
        let text = format!("// {}\n{text}", info.id);
        let name = names.name("clientscript", info.id);
        let mut source = clientscript::Source::parse(&text, &scripts_dir)
            .with_context(|| format!("Parsing clientscript {}", info.id))?;
        let [script] = source.file.scripts.as_slice() else {
            bail!("Expected one declaration for clientscript {}", info.id);
        };
        let key = format!("[{},{}]", script.trigger, script.name);
        let previous = clientscript::script_key(&name);
        ensure!(
            name.starts_with('[') || previous == name,
            "Unregistered script {} requires a compiler with CS2 trigger inference",
            info.id
        );
        if key != previous {
            updates.insert(info.id, key.clone());
        }
        let path = template_paths
            .get(&key)
            .cloned()
            .unwrap_or_else(|| script_path(&scripts_dir, &template, &key, Scope::Client));
        if text.contains("__") {
            let tokens = Lexer::new(&text, &path).tokenize()?;
            if let Some(pair) = tokens.windows(2).find(|pair| {
                pair[0].kind == Kind::Identifier
                    && pair[0].value.starts_with("__")
                    && pair[1].kind == Kind::LParen
            }) {
                bail!(
                    "Clientscript {} still requires helper {} at line {}; cannot export ordinary source",
                    info.id,
                    pair[0].value,
                    pair[0].line
                );
            }
        }
        source.path = path.clone();
        sources.push(source);
        paths.insert(info.id, path.clone());
        texts.push((path, text));
    }
    // Compile against runec's declarations before publishing any new labels.
    let private = if updates.is_empty() {
        None
    } else {
        let private = PrivatePack::copy(pack_dir)?;
        let path = private.path().join("clientscript.pack");
        for (&id, name) in &PackFile::load(&path)?.id_to_debugname {
            updates.entry(id).or_insert_with(|| name.clone());
        }
        let text: String = updates
            .into_iter()
            .map(|(id, key)| format!("{id}={key}\n"))
            .collect();
        fs::write(path, text)?;
        Some(private)
    };
    let compile_pack = private.as_ref().map_or(pack_dir, PrivatePack::path);
    let ids = clientscript::script_ids(compile_pack)?;
    for source in &sources {
        clientscript::register(&source.file, &ids, &mut registry)?;
    }
    // Variable declarations make client-only ownership explicit, including
    // unnamed variables recovered from bytecode rather than the pack registry.
    let mut variables = BTreeMap::new();
    for (name, symbol) in registry.game_variables() {
        if let SymbolKind::GameVar {
            category, var_id, ..
        } = &symbol.kind
            && matches!(category.as_str(), "varc" | "varcstr")
        {
            variables.insert((category.as_str(), *var_id), name);
        }
    }
    let table = fs::read_to_string(scripts_dir.join("_unpack/all.varc"))?;
    let path = scripts_dir.join("client/all.varc");
    let mut text = fs::read_to_string(&path).unwrap_or_default();
    let existing: HashSet<String> = table
        .lines()
        .chain(text.lines())
        .filter_map(|line| line.trim().strip_prefix('[')?.strip_suffix(']'))
        .map(str::to_owned)
        .collect();
    for ((category, id), name) in variables {
        if !existing.contains(name) {
            let ty = if category == "varcstr" {
                Some("string")
            } else {
                inferred_var_type(&registry, category, name)
            };
            text.push_str(&format!("// {id}\n[{name}]\n"));
            if let Some(ty) = ty {
                text.push_str(&format!("type={ty}\n"));
            }
            text.push('\n');
        }
    }
    if !text.is_empty() {
        if !path.exists() {
            text.insert_str(0, "// @scope(client)\n");
        }
        fs::create_dir_all(path.parent().unwrap())?;
        fs::write(path, text)?;
    }
    registry.load_visibility(&scripts_dir);
    let mut aliases = Vec::new();
    for source in clientscript::load_sources(&scripts_dir)? {
        for script in &source.file.scripts {
            let key = format!("[{},{}]", script.trigger, script.name);
            let id = ids
                .get(&key)
                .copied()
                .map(|id| id as u32)
                .or_else(|| script.name.strip_prefix("clientscript_")?.parse().ok());
            let Some((id, path)) = id.and_then(|id| paths.get_key_value(&id)) else {
                continue;
            };
            if source.path == *path {
                continue;
            }
            ensure!(
                source.file.scripts.len() == 1
                    && source
                        .compile(&registry, &format)?
                        .into_iter()
                        .all(|(_, bytes)| original.get(id) == Some(&bytes)),
                "Cannot replace authored script {} with generated source",
                source.path.display()
            );
            aliases.push(source.path.clone());
        }
    }
    write_interfaces(&interfaces, output_dir, &signatures, &names, &registry)?;
    let compiled = clientscript::compile_registered_sources(&sources, compile_pack, registry)?;
    let mut changed: Vec<_> = original
        .iter()
        .filter(|(id, bytes)| compiled.get(id) != Some(bytes))
        .map(|(id, _)| *id)
        .collect();
    changed.sort_unstable();
    ensure!(
        changed.is_empty(),
        "Clientscripts {changed:?} source round trip changed bytes"
    );
    for (path, text) in texts {
        fs::create_dir_all(path.parent().unwrap())?;
        fs::write(path, text)?;
    }
    if let Some(private) = private {
        private.pin(pack_dir, "clientscript.pack", false)?;
    }
    for path in aliases {
        fs::remove_file(path)?;
    }
    Ok(groups.len() as u32)
}

pub fn scan_cs2_varp_refs(store: &mut Js5LocalCache) -> Result<(HashSet<u32>, HashSet<u32>)> {
    let format =
        clientscript::format::Format::load(&Path::new(CONTENT_DIR).join("pack/cs2_command.pack"))?;
    let mut varps = HashSet::new();
    let mut varpbits = HashSet::new();
    let groups = store
        .index(archive::CLIENTSCRIPT)
        .context("Missing clientscript table")?
        .groups
        .clone();
    for info in groups {
        let Some(data) = store.read_group_raw_decompressed(archive::CLIENTSCRIPT, info.id)? else {
            continue;
        };
        let script = Script::decode(&data, &format)?;
        for (&operation, &operand) in script.operations.iter().zip(&script.int_operands) {
            match operation {
                Opcode::PushVarp | Opcode::PopVarp | Opcode::PushVarPlayer => {
                    varps.insert(operand as u32);
                }
                Opcode::PushVarpBit | Opcode::PopVarpBit | Opcode::PushVarPlayerBit => {
                    varpbits.insert(operand as u32);
                }
                _ => {}
            }
        }
    }
    Ok((varps, varpbits))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{env, process};

    #[test]
    fn inferred_types_fill_only_missing_unpacked_declarations() {
        let mut registry = SymbolRegistry::new();
        for (id, (name, ty)) in [
            ("selected", Type::Obj),
            ("explicit", Type::Obj),
            ("bits", Type::Npc),
            ("counter", Type::Int),
            ("tint", Type::Colour),
        ]
        .into_iter()
        .enumerate()
        {
            registry.register_game_var(name.into(), ty, id as i32, "varp".into());
        }
        let text = "// 0\n[selected]\ntransmit=yes\n\n[explicit]\nscope=perm\ntype=int\n\n[bits]\n\n[counter]\n\n[tint]\n";
        let packed = HashSet::from(["bits"]);
        let result = with_inferred_types(text, "varp", &registry, &packed);
        assert_eq!(result, text.replace("[selected]", "[selected]\ntype=obj"));
        assert_eq!(
            with_inferred_types(&result, "varp", &registry, &packed),
            result
        );
    }

    #[test]
    fn only_server_side_varc_types_can_be_inferred() {
        let mut registry = SymbolRegistry::new();
        registry.register_game_var("item".into(), Type::Obj, 0, "varc".into());
        let text = "[item]\n\n";
        let expected = if cfg!(before_592) {
            "[item]\ntype=obj\n\n"
        } else {
            text
        };
        assert_eq!(
            with_inferred_types(text, "varc", &registry, &HashSet::new()),
            expected
        );
    }

    #[test]
    fn unpack_preserves_existing_feature_paths_and_uses_matching_server_folders() {
        struct Fixture(PathBuf);
        impl Drop for Fixture {
            fn drop(&mut self) {
                let path = self.0.canonicalize().unwrap();
                let temp = env::temp_dir().canonicalize().unwrap();
                assert!(path != temp && path.starts_with(temp));
                fs::remove_dir_all(path).unwrap();
            }
        }
        let fixture = Fixture(env::temp_dir().join(format!("rs-unpack-layout-{}", process::id())));
        let template = fixture.0.join("template");
        let output = fixture.0.join("output");
        for (path, text) in [
            (
                "interface_bank/client/custom.cs2",
                "[proc,bank_a]()(obj) return(null);",
            ),
            (
                "skill_combat/global/bundle.gs2",
                "[proc,combat_a]() return;\n[proc,combat_b]() return;",
            ),
        ] {
            let path = template.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        fs::create_dir_all(template.join("tasks")).unwrap();
        let mut registry = SymbolRegistry::new();
        registry.set_script_id("proc", "bank_a", 42);
        let paths = template_script_paths(&output, &template, &mut registry).unwrap();
        assert!(matches!(
            &registry.lookup_script_by_trigger("proc", "bank_a").unwrap().kind,
            SymbolKind::Script { id: 42, return_types, .. } if return_types == &[Type::Obj]
        ));
        assert_eq!(
            paths["[proc,bank_a]"],
            output.join("interface_bank/client/custom.cs2")
        );
        for name in ["combat_a", "combat_b"] {
            assert_eq!(
                paths[&format!("[proc,{name}]")],
                output.join(format!("skill_combat/global/[proc,{name}].gs2"))
            );
        }
        for (name, folder) in [
            ("bank_new", "interface_bank"),
            (".bank_new", "interface_bank"),
            ("combat_new", "skill_combat"),
            ("task_new", "tasks"),
            ("fresh_new", "fresh"),
            ("clientscript_42", "unpack"),
        ] {
            assert_eq!(
                script_path(&output, &template, &format!("[proc,{name}]"), Scope::Client),
                output.join(format!("{folder}/client/[proc,{name}].cs2")),
            );
        }
        fs::create_dir_all(template.join("combat")).unwrap();
        assert_eq!(
            script_path(&output, &template, "[proc,combat_new]", Scope::Client),
            output.join("combat/client/[proc,combat_new].cs2"),
        );
    }
}
