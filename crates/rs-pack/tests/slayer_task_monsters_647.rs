//! A master gives only tasks that can be finished: some placed npc counts for every task in a
//! weight table. Tasks without one are listed below and must stay out of the tables.
//!
//! ```text
//! cargo test -p rs-pack --test slayer_task_monsters_647
//! ```

#![cfg(all(since_647, before_742))]

#[path = "support/npcs_placed_647.rs"]
mod npcs_placed;

use npcs_placed::{Sections, placed, sections, words};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::Path;

/// Tasks of `enum_1563` that no placed npc counts for.
const UNCOVERED: &[(u32, &str)] = &[
    (3, "Rats: no master gives it in May 2011"),
    (61, "Wall beasts"),
    (67, "Mogres"),
    (74, "Mutated zygomites"),
    (86, "Terror dogs: cutscene only"),
    (87, "Molanisks"),
    (
        102,
        "Volcanic creatures: not in the May 2011 assignment table",
    ),
    (103, "Jungle strykewyrms: not placed"),
    (104, "Desert strykewyrms: not placed"),
    (105, "Ice strykewyrms: not placed"),
];

/// Tasks with a placed npc that no player can reach.
const UNREACHABLE: &[(u32, &str)] = &[(33, "Werewolves: God Wars Dungeon has no entrance")];

/// The names of every row of Slayer.wiki "Slayer assignment" (revision 553903, 2011-04-27), the
/// monster and its alternatives, under the task id of `enum_1563`. The Ghosts row's "Revenants"
/// is every `Revenant ...` that no other row names.
const ROWS: &[(u32, &[&str])] = &[
    (
        1,
        &[
            "Monkey",
            "Monkey guard",
            "Monkey archer",
            "Zombie monkey",
            "Padulah",
        ],
    ),
    (2, &["Goblin", "Goblin champion"]),
    (
        4,
        &[
            "Spider",
            "Giant spider",
            "Shadow spider",
            "Jungle spider",
            "Deadly red spider",
            "Poison spider",
            "Blessed spider",
            "Kalrag",
            "Crypt spider",
        ],
    ),
    (
        5,
        &[
            "Bird",
            "Chicken",
            "Mounted terrorbird gnome",
            "Rooster",
            "Tenacious toucan",
            "Terrorbird",
            "Vulture",
            "Undead chicken",
        ],
    ),
    (6, &["Cow"]),
    (
        7,
        &[
            "Scorpion",
            "King scorpion",
            "Poison scorpion",
            "Pit scorpion",
        ],
    ),
    (8, &["Bat", "Giant bat", "Warped bat"]),
    (
        9,
        &[
            "Wolf",
            "Big wolf",
            "Dire wolf",
            "Fenris wolf",
            "Jungle wolf",
            "Desert wolf",
            "Ice wolf",
        ],
    ),
    (
        10,
        &[
            "Zombie",
            "Armoured zombie",
            "Dried zombie",
            "Summoned zombie",
            "Undead one",
        ],
    ),
    (11, &["Skeleton", "Skeleton champion"]),
    (
        12,
        &[
            "Ghost",
            "Tortured soul",
            "Ghostly warrior",
            "Tormented wraith",
        ],
    ),
    (13, &["Bear", "Black bear", "Grizzly bear"]),
    (14, &["Hill giant", "Giant champion", "Cyclops"]),
    (15, &["Ice giant"]),
    (16, &["Fire giant"]),
    (17, &["Moss giant"]),
    (
        18,
        &[
            "Mountain troll",
            "Troll general",
            "Ice troll",
            "Ice troll grunt",
            "Ice troll runt",
            "Ice troll male",
            "Ice troll female",
            "River troll",
            "Undead troll",
        ],
    ),
    (19, &["Ice warrior"]),
    (20, &["Ogre"]),
    (
        21,
        &["Hobgoblin", "Hobgoblin champion", "Revenant hobgoblin"],
    ),
    (22, &["Dog", "Guard dog", "Wild dog", "Jackal"]),
    (23, &["Ghoul", "Ghoul champion"]),
    (24, &["Green dragon", "Brutal green dragon"]),
    (25, &["Blue dragon", "Baby blue dragon"]),
    (26, &["Red dragon", "Baby red dragon"]),
    (
        27,
        &["Black dragon", "Baby black dragon", "King black dragon"],
    ),
    (
        28,
        &[
            "Lesser demon",
            "K'ril Tsutsaroth",
            "Lesser demon champion",
            "Zakl'n Gritch",
            "Balfrug Kreeyath",
            "Tstanon Karlak",
        ],
    ),
    // K'ril's own page (revid 539049): a Greater demon since late 2010, though the row lags.
    (29, &["Greater demon", "K'ril Tsutsaroth"]),
    (30, &["Black demon"]),
    (31, &["Hellhound"]),
    (32, &["Shadow warrior"]),
    (33, &["Werewolf", "Revenant werewolf"]),
    (34, &["Vampire"]),
    (
        35,
        &[
            "Dagannoth",
            "Dagannoth fledgeling",
            "Dagannoth fledgling",
            "Dagannoth spawn",
            "Dagannoth Prime",
            "Dagannoth Rex",
            "Dagannoth Supreme",
        ],
    ),
    (36, &["Turoth", "Mightiest turoth"]),
    (37, &["Cave crawler"]),
    (38, &["Banshee", "Mighty banshee"]),
    (39, &["Crawling Hand", "Skeletal hand", "Zombie hand"]),
    (40, &["Infernal Mage"]),
    (41, &["Aberrant spectre"]),
    (42, &["Abyssal demon"]),
    (43, &["Basilisk"]),
    (44, &["Cockatrice"]),
    (45, &["Kurask", "Kurask overlord"]),
    (46, &["Gargoyle"]),
    (47, &["Pyrefiend", "Revenant pyrefiend"]),
    (48, &["Bloodveld", "Mutated bloodveld"]),
    (49, &["Dust devil"]),
    (50, &["Jelly"]),
    (51, &["Rockslug"]),
    (52, &["Nechryael"]),
    (
        53,
        &[
            "Kalphite Queen",
            "Kalphite worker",
            "Kalphite soldier",
            "Kalphite guardian",
        ],
    ),
    (54, &["Earth warrior"]),
    (55, &["Otherworldly being"]),
    (56, &["Elf", "Elf warrior"]),
    (
        57,
        &[
            "Dwarf",
            "Black guard",
            "Chaos dwarf",
            "Dwarf gang member",
            "Dwarven gang member",
            "Trade floor guard",
        ],
    ),
    (58, &["Bronze dragon"]),
    (59, &["Iron dragon"]),
    (60, &["Steel dragon"]),
    (61, &["Wall beast"]),
    (62, &["Cave slime"]),
    (63, &["Cave bug"]),
    (
        64,
        &[
            "Shade",
            "Loar shade",
            "Phryn shade",
            "Riyl shade",
            "Asyn shade",
            "Fiyr shade",
        ],
    ),
    (65, &["Crocodile"]),
    (66, &["Dark beast"]),
    (67, &["Mogre"]),
    (68, &["Desert lizard"]),
    (69, &["Fever spider"]),
    (70, &["Harpie bug swarm"]),
    (
        71,
        &[
            "Sea snake",
            "Sea snake hatchling",
            "Sea snake young",
            "Giant sea snake",
        ],
    ),
    (72, &["Skeletal Wyvern"]),
    (73, &["Killerwatt"]),
    (74, &["Zygomite"]),
    (75, &["Icefiend"]),
    (76, &["Minotaur"]),
    (77, &["Flesh crawler"]),
    (78, &["Catablepon"]),
    (79, &["Ankou"]),
    (80, &["Cave horror"]),
    (81, &["Jungle horror"]),
    (82, &["Gorak"]),
    (83, &["Suqah"]),
    (84, &["Brine rat"]),
    (
        85,
        &[
            "Scabarite",
            "Locust lancer",
            "Locust ranger",
            "Locust rider",
            "Scabaras lancer",
            "Scabaras mage",
            "Scabaras ranger",
            "Scarab mage",
            "Small scarab",
            "Scarab swarm",
        ],
    ),
    (86, &["Terror dog"]),
    (87, &["Molanisk"]),
    (88, &["Waterfiend"]),
    (89, &["Spiritual warrior"]),
    (90, &["Spiritual ranger"]),
    (91, &["Spiritual mage"]),
    (92, &["Warped tortoise"]),
    (93, &["Warped terrorbird"]),
    (94, &["Mithril dragon"]),
    (95, &["Aquanite"]),
    (
        101,
        &["TzHaar-Ket", "TzHaar-Xil", "TzHaar-Mej", "TzHaar-Hur"],
    ),
    (
        106,
        &[
            "Living rock creature",
            "Living rock patriarch",
            "Living rock protector",
            "Living rock striker",
        ],
    ),
    (108, &["Cyclops"]),
];

/// "Undead" (revision 559612, 2011-05-20), "The following monsters are undead". Revenants are
/// every `Revenant ...`, shades every `... shade`.
const UNDEAD: &[&str] = &[
    "Aberrant spectre",
    "Armoured zombie",
    "Ankou",
    "Banshee",
    "Crawling Hand",
    "Dried zombie",
    "Ghost",
    "Ghast",
    "Mummy",
    "Mighty banshee",
    "Shade",
    "Skeleton",
    "Skeleton brute",
    "Skeleton thug",
    "Skeleton warlord",
    "Summoned zombie",
    "Skogre",
    "Tortured soul",
    "Undead chicken",
    "Undead cow",
    "Undead one",
    "Undead troll",
    "Zombie rat",
    "Zombie",
    "Zogre",
];

/// Monsters that page leaves out, whose own page names Crumble Undead as working.
const NAMED_UNDEAD: &[&str] = &[
    "Boneguard",               // revid 522817
    "General malpractitioner", // revid 533952
    "Ghostly warrior",         // revid 534059
    "Monkey Zombie",           // revid 543998
    "Skeleton fremennik",      // revid 553665
    "Skeleton hero",           // revid 553670
    "Slash Bash",              // revid 553858
    "Strongbones",             // revid 555941
    "Tormented wraith",        // revid 558728
    "Treus Dayth",             // revid 559062
];

/// Npcs of a row's name that do not count, or give no experience. Only shrinks: an entry that
/// is no longer missing fails the test too.
const NOT_IN_TABLES: &[(&str, &[&str])] = &[
    (
        "one row per npc: it is in for Spiders, and slayer_npc_death counts it for task 69",
        &["deal_fever_spiders1"],
    ),
    (
        "counts for the task, its page gives 0 experience (revid 527559)",
        &["jb_baby_dagganoth"],
    ),
    (
        "the tutorial's own goblin, no task is held there",
        &["tutorial3_goblin"],
    ),
];

/// Npcs of an undead name that Crumble Undead does not work on. Only shrinks.
const NOT_UNDEAD: &[(&str, &[&str])] = &[(
    "Crumble Undead does not work on mummies (revid 527079)",
    &[
        "scab_mummy_2",
        "scab_mummy_3",
        "scab_mummy_4",
        "scab_mummy_5",
        "scab_mummy_5_on_fire",
    ],
)];

/// Placed npcs with an Attack option, by lower-case display name.
fn monsters<'a>(npcs: &'a Sections, placed: &HashSet<String>) -> Vec<(String, &'a str)> {
    npcs.iter()
        .filter(|(npc, keys)| {
            placed.contains(*npc)
                && keys
                    .iter()
                    .any(|(k, v)| k.starts_with("op") && v == "Attack")
        })
        .filter_map(|(npc, keys)| {
            let (_, name) = keys.iter().rev().find(|(k, _)| k == "name")?;
            Some((name.to_lowercase(), npc.as_str()))
        })
        .collect()
}

fn listed(list: &[(&str, &[&str])]) -> BTreeSet<String> {
    list.iter()
        .flat_map(|(_, npcs)| npcs.iter().map(|n| n.to_string()))
        .collect()
}

#[test]
fn every_monster_of_an_assignment_row_is_in_both_tables() {
    let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/647");
    let scripts = content.join("scripts");
    let enums = sections(&scripts, "enum");
    let npcs = sections(&scripts, "npc");
    let placed = placed(&content, &npcs);
    let task: HashMap<&str, u32> = values(&enums, "slayer_npc_task")
        .map(|(npc, task)| (npc, task.parse().unwrap()))
        .collect();
    let xp: HashSet<&str> = values(&enums, "slayer_npc_xp")
        .map(|(npc, _)| npc)
        .collect();
    let given = given(&scripts);

    let named: HashSet<String> = ROWS
        .iter()
        .flat_map(|(_, names)| names.iter().map(|n| n.to_lowercase()))
        .collect();
    let mut missing = BTreeSet::new();
    for (name, npc) in monsters(&npcs, &placed) {
        let rows: Vec<u32> = ROWS
            .iter()
            .filter(|(id, names)| {
                names.iter().any(|n| n.eq_ignore_ascii_case(&name))
                    || (*id == 12 && name.starts_with("revenant ") && !named.contains(&name))
            })
            .map(|(id, _)| *id)
            .collect();
        // A name no master gives a task for counts for nothing.
        if rows.iter().any(|id| given.contains(id))
            && !(task.get(npc).is_some_and(|t| rows.contains(t)) && xp.contains(npc))
        {
            missing.insert(npc.to_string());
        }
    }
    let listed = listed(NOT_IN_TABLES);
    let unlisted: Vec<&String> = missing.difference(&listed).collect();
    assert!(unlisted.is_empty(), "not in the tables: {unlisted:?}");
    let stale: Vec<&String> = listed.difference(&missing).collect();
    assert!(stale.is_empty(), "take off NOT_IN_TABLES: {stale:?}");
}

#[test]
fn every_undead_monster_can_be_crumbled() {
    let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/647");
    let npcs = sections(&content.join("scripts"), "npc");
    let placed = placed(&content, &npcs);
    let mut missing = BTreeSet::new();
    for (name, npc) in monsters(&npcs, &placed) {
        let undead = UNDEAD
            .iter()
            .chain(NAMED_UNDEAD)
            .any(|n| n.eq_ignore_ascii_case(&name))
            || name.starts_with("revenant ")
            || name.ends_with(" shade");
        let marked = npcs[npc]
            .iter()
            .any(|(k, v)| k == "param" && v == "undead,^true");
        if undead && !marked {
            missing.insert(npc.to_string());
        }
    }
    let listed = listed(NOT_UNDEAD);
    let unlisted: Vec<&String> = missing.difference(&listed).collect();
    assert!(unlisted.is_empty(), "no param=undead: {unlisted:?}");
    let stale: Vec<&String> = listed.difference(&missing).collect();
    assert!(stale.is_empty(), "take off NOT_UNDEAD: {stale:?}");
}

fn values<'a>(configs: &'a Sections, name: &str) -> impl Iterator<Item = (&'a str, &'a str)> {
    configs[name]
        .iter()
        .filter(|(key, _)| key == "val")
        .map(|(_, value)| value.split_once(',').unwrap())
}

/// The task ids of the `case` lines of every master's weight proc.
fn given(scripts: &Path) -> BTreeSet<u32> {
    let mut out = BTreeSet::new();
    for file in ["masters.rs2", "turael.rs2"] {
        let text = fs::read_to_string(scripts.join("skill_slayer/scripts").join(file)).unwrap();
        let mut in_weights = false;
        for line in text.lines().map(str::trim) {
            if line.starts_with('[') {
                in_weights = line.contains("_weight]") && !line.contains(",slayer_master_weight]");
            } else if let Some(cases) = line.strip_prefix("case ")
                && in_weights
            {
                let cases = cases.split(':').next().unwrap();
                out.extend(words(cases).filter_map(|w| w.parse::<u32>().ok()));
            }
        }
    }
    out
}

#[test]
fn every_task_a_master_gives_has_a_placed_monster() {
    let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/647");
    let scripts = content.join("scripts");
    let enums = sections(&scripts, "enum");
    let placed: HashSet<String> = placed(&content, &sections(&scripts, "npc"));

    let tasks: BTreeSet<u32> = values(&enums, "enum_1563")
        .map(|(id, _)| id.parse().unwrap())
        .collect();
    let mut twice = Vec::new();
    for name in ["slayer_npc_task", "slayer_npc_xp"] {
        let mut seen = HashSet::new();
        twice.extend(
            values(&enums, name)
                .filter(|(npc, _)| !seen.insert(*npc))
                .map(|(npc, _)| format!("{name}: {npc}")),
        );
    }
    assert!(twice.is_empty(), "rows written twice: {twice:?}");

    let mut covered: BTreeSet<u32> = values(&enums, "slayer_npc_task")
        .filter(|(npc, _)| placed.contains(*npc))
        .map(|(_, task)| task.parse().unwrap())
        .collect();
    // slayer_npc_death counts a fever spider for task 69, whatever its row says.
    if placed.contains("deal_fever_spiders1") {
        covered.insert(69);
    }

    let listed: BTreeSet<u32> = UNCOVERED.iter().map(|(id, _)| *id).collect();
    let uncovered: BTreeSet<u32> = tasks.difference(&covered).copied().collect();
    let given = given(&scripts);
    assert!(given.len() > 20, "weight tables not read: {given:?}");
    let stuck: Vec<u32> = given.difference(&covered).copied().collect();
    assert!(
        stuck.is_empty(),
        "given, but nothing placed counts: {stuck:?}"
    );
    assert_eq!(uncovered, listed, "tasks without a placed monster");
    let unreachable: Vec<u32> = UNREACHABLE
        .iter()
        .map(|(id, _)| *id)
        .filter(|id| given.contains(id))
        .collect();
    assert!(
        unreachable.is_empty(),
        "given, but out of reach: {unreachable:?}"
    );
}
