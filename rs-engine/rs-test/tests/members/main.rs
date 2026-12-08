//! Every headless suite on a members' world, as one test binary: one build,
//! one link, and one world loaded per run, each test running on a fork of it
//! (see `rs_test::runner::on_loaded_world`). A suite is a module, so
//! `cargo test -p rs-test --test members demon_slayer::` runs one suite.
//!
//! The free-to-play suites are the `free` binary: the collision map is the
//! process's, so a binary keeps to one kind of world.

/// This binary's worlds are members' worlds.
#[allow(dead_code)]
const MEMBERS: bool = true;

/// The client's packet encoders, shared by the suites that send raw packets.
#[cfg(since_530)]
#[allow(dead_code)]
#[path = "../../../../rs-protocol/tests/support/client_packet.rs"]
mod client_packet;

mod admin_varp;
mod agility;
mod al_kharid;
mod anvil_crossbow_parts;
mod anvil_walk_away;
mod area_flags;
mod bank;
mod barcrawl;
mod black_knights_fortress;
mod bob;
mod brimhaven_dungeon;
mod chat_procs;
mod clans;
mod combat_fight;
mod combat_tab;
mod content;
mod cooking;
mod crafting;
mod death;
mod demon_slayer;
mod dialogue;
mod doors;
mod doric;
mod dragon_slayer;
mod draynor_manor;
mod druidic_ritual;
mod edgeville;
mod elemental_workshop;
mod equip;
mod ernest_the_chicken;
mod examine;
mod f2p_tools_2011;
mod falador;
mod falador_guards;
mod firemaking;
mod fishing;
mod fletching;
mod general_procs;
mod general_stores;
mod general_use;
mod goblin_diplomacy;
mod ground_spawns_asgarnia_members;
mod ground_spawns_desert;
mod ground_spawns_fremennik;
mod ground_spawns_misthalin;
mod held_ops;
mod herblore;
mod hunt;
mod imp_catcher;
mod input_dialogs;
mod interface_clicks;
mod interfaces;
mod inventory_drag;
mod jungle_potion;
mod knights_sword;
mod ladders;
mod levelup;
mod lletya_range;
mod lumbridge_npcs;
mod lumbridge_tasks;
mod magic;
mod make_x;
mod map_build_complete;
mod mill;
mod mining;
mod monastery;
mod music;
mod npc_clones;
mod npc_scripts;
mod npc_wander;
mod options_controls;
mod pathfinding;
mod pickables;
mod pirates_treasure;
mod port_sarim_karamja;
mod prayer;
mod prince_ali_rescue;
mod quest_intro;
mod quest_varps_saved;
mod quests;
mod random_events;
mod recoil;
mod reflection_checks;
mod regions;
mod report_abuse;
mod restless_ghost;
mod rune_mysteries;
mod runecraft;
mod scorpion_catcher;
mod script_opcodes;
mod server_types;
mod shear_sheep;
mod sheep_shearer;
mod shield_of_arrav;
mod shops;
mod smithing;
mod social;
mod speech;
mod targeted_ops;
mod task_system;
mod task_varps_saved;
mod taverley_burthorpe;
mod taverley_dungeon;
mod thieving;
mod trade;
mod trail;
mod trail_search;
mod trail_spots;
mod tutorial_island;
mod ufoundations;
mod vampire_slayer;
mod varrock;
mod varrock_doors;
mod weapon_stats;
mod witchs_house;
mod witchs_potion;
mod woodcutting;
mod world_map;
mod zone_updates;
