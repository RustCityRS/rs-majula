<div align="center">
<pre>
██████╗ ██╗   ██╗███████╗████████╗ ██████╗██╗████████╗██╗   ██╗
██╔══██╗██║   ██║██╔════╝╚══██╔══╝██╔════╝██║╚══██╔══╝╚██╗ ██╔╝
██████╔╝██║   ██║███████╗   ██║   ██║     ██║   ██║    ╚████╔╝ 
██╔══██╗██║   ██║╚════██║   ██║   ██║     ██║   ██║     ╚██╔╝  
██║  ██║╚██████╔╝███████║   ██║   ╚██████╗██║   ██║      ██║   
╚═╝  ╚═╝ ╚═════╝ ╚══════╝   ╚═╝    ╚═════╝╚═╝   ╚═╝      ╚═╝   
</pre>
</div>

# rs-majula

> **The first fully feature-complete, multi-revision RuneScape private server engine written in Rust.**
> It's also the first private server to build its game cache from source assets, with CRCs that
> match the original Jagex cache exactly.

`rs-majula` is a from-scratch Rust rewrite of a **RuneScape 2** game server. The protocol and
content match the original byte for byte, the game loop is single-threaded and deterministic,
and an async `tokio` host runs everything around it. The original client connects and plays
against unmodified cache content.

## Contents

- [What's in the repo](#whats-in-the-repo)
- [What you need](#what-you-need)
- [Quick start](#quick-start)
- [Playing](#playing)
- [The website](https://github.com/RustCityRS/rs-majula/wiki/The-website)
- [The staff console](https://github.com/RustCityRS/rs-majula/wiki/The-staff-console)
- [Session replays and anti-cheat](https://github.com/RustCityRS/rs-majula/wiki/Session-replays-and-anti%E2%80%90cheat)
- [Server options](https://github.com/RustCityRS/rs-majula/wiki/Server-options)
- [Build profiles](https://github.com/RustCityRS/rs-majula/wiki/Build-profiles)
- [Supported revisions](#supported-revisions)
- [Deploying](https://github.com/RustCityRS/rs-majula/wiki/Deploying)
- [Contributing](#contributing)

----

## What's in the repo

| Folder                                            | What it is                                                                                                                          |
|---------------------------------------------------|-------------------------------------------------------------------------------------------------------------------------------------|
| [`crates/rs-engine/`](crates/rs-engine/README.md) | The game engine and its sub-crates. Its README is the full technical write-up.                                                      |
| [`crates/rs-pack/`](crates/rs-pack/README.md)     | The content and cache compiler. The server also runs it at startup.                                                                 |
| `crates/rs-protocol/`                             | The wire codec, with no game logic in it.                                                                                           |
| `crates/rs-server/`                               | The game server: startup, sockets, the web client's HTTP server and the terminal dashboard.                                         |
| `crates/rs-lobby/`                                | The 647 and 742 lobby engine, session lifecycle and LS2 runtime.                                                                    |
| `crates/rs-funorb/`                               | The FunOrb server and session handling.                                                                                             |
| `crates/rs-db/`                                   | The database layer and its migrations.                                                                                              |
| `crates/rs-web/`                                  | The website, templates, public files and local world list.                                                                          |
| `crates/rs-console/`                              | The staff console, plus `api/`, the admin API it shares with the worlds and the website.                                            |
| `crates/rs-ver/`                                  | Picks the game revision at build time.                                                                                              |
| [`rs-ether/`](rs-ether/README.md)                 | An Elixir sidecar for cross-world social features. It's a **git submodule**, and logins need it.                                    |
| `content/`, `.keys/`, `public/`                   | Game content (packed at startup), the RSA key pairs (`classic/` for 225-592, `js5/` for 647 and 742) and the clients. All included. |

----

## What you need

| Tool                    | Version                                 | Why                                                                                                                                                              |
|-------------------------|-----------------------------------------|------------------------------------------------------------------------------------------------------------------------------------------------------------------|
| **Rust** (via `rustup`) | stable, **1.95 or newer**, edition 2024 | `rust-toolchain.toml` pins it, so `rustup` installs the right one for you. Builds use `-C target-cpu=native`, so a binary is tuned to the machine that built it. |
| **A C linker**          | any                                     | Every Rust build needs one: MSVC Build Tools on Windows, `cc` or `clang` on Linux and macOS.                                                                     |
| **Docker** with Compose | any                                     | **Needed to log in.** It runs Postgres 17 (`docker-compose.yml`), where accounts live.                                                                           |
| **Elixir** with `mix`   | `~> 1.20`                               | **Needed to log in.** It runs the `rs-ether` sidecar, which checks logins across worlds. The server starts it from source for you.                               |
| **Git**                 | any                                     | `rs-ether` is a submodule, so clone with `--recursive`.                                                                                                          |

> [!NOTE]
> Without Postgres or the ether sidecar, the server still starts and serves the web client,
> but every login says **"login server offline"**.

----

## Quick start

Get the code:

```bash
git clone --recursive https://github.com/RustCityRS/rs-majula.git
cd rs-majula

# cloned without --recursive? fetch the submodule now
git submodule update --init --recursive
```

Run one world:

```bash
docker compose up -d       # start Postgres (its data survives restarts)
cargo run -p rs-server     # build and run world 1 (node 10)
```

Then open http://localhost:8080/ and log in with any name. Debug builds create the
account on first login and set up the database tables when they start, which is why Postgres
has to be up first. The RSA keys and game content are already in the repo, so there's nothing
to generate.

When you're done, `docker compose down` stops Postgres. Add `-v` to wipe the database too.

> [!TIP]
> The first build compiles everything and takes a while. For a busy world on your own machine,
> `cargo run --profile dev-opt -p rs-server` runs close to release speed and keeps debug info.

> [!TIP]
> `cargo run --release -p rs-server` is the fastest build, for production and benchmarks, but
> takes longest to compile. Release builds have no development defaults: set `RS_DB_PASS`,
> `RS_PEPPER` and `RS_COOKIE`, and run `rs-server migrate` once (see [Deploying](#deploying)).

### Two worlds at once

The `cargo world1` and `cargo world2` shortcuts start a two-world cluster on the `dev-opt`
profile. Each starts its own ether sidecar, and they find each other through the shared
`--cluster` list:

```bash
docker compose up -d
cargo world1   # node 10, in one terminal
cargo world2   # node 11, in a second terminal
```

See [`rs-ether/README.md`](rs-ether/README.md) for more on the sidecar.

----

## Playing

Open http://localhost:8080/ in any browser with WebAssembly, phones included. Every revision (225–742) plays in the
browser: `public/<REV>/` holds the
[rs-lazarus](https://github.com/RustCityRS/rs-lazarus) client's dist (`client.html`, `client.js`,
`jav_config.ws` and any splash image it names), and the world serves that config with its own
world id, lobby and membership filled in, as RuneScape's world pages did.

**Lobbies for revisions 647 and 742.** Start the world and lobby in separate terminals with the
same revision, content, login key, password pepper, cluster cookie and PostgreSQL database.

For world 2 (node 11), use port 8081. Each world supplies its configured world and lobby endpoints.

----

## Supported revisions

The engine supports several revisions of the game. Pick one by changing `REV` in
`.cargo/config.toml`, then rebuild:

```toml
[env]
REV = "289"
```

| Revision  | Date        | Updates it includes                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
|-----------|-------------|-----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------|
| **225**   | 18 May 2004 | [Big Chompy Bird Hunting](https://runescape.wiki/w/Update:Big_Chompy_Bird_Hunting)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| **244**   | 28 Jun 2004 | [New game update system](https://runescape.wiki/w/Update:New_game_update_system), [Agility improved and bug fixes](https://runescape.wiki/w/Update:Agility_improved_and_bug_fixes), [New in-game Player Moderators](https://runescape.wiki/w/Update:New_In-Game_Player_Moderators), [Special Attacks](https://runescape.wiki/w/Update:Special_Attacks), [Various tweaks to the game](https://runescape.wiki/w/Update:Various_tweaks_to_the_game), [Lots more improvements](https://runescape.wiki/w/Update:Lots_more_improvements)                                                                                                                                                                                                                                                                                                                                                                                                                              |
| **245.2** | 13 Jul 2004 | [Easier to rearrange bank](https://runescape.wiki/w/Update:Easier_to_rearrange_bank), [Priest In Peril](https://runescape.wiki/w/Update:Priest_In_Peril_Quest), [Nature Spirit](https://runescape.wiki/w/Update:Nature_Spirit_Quest)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| **254**   | 7 Sep 2004  | [Quest Journals and Chompy Hats](https://runescape.wiki/w/Update:Quest_Journals_and_Chompy_Hats), [Agility, Potions and Parties!](https://runescape.wiki/w/Update:Agility,_Potions_and_Parties!), [New Random Events!](https://runescape.wiki/w/Update:New_Random_Events!), [Death Plateau](https://runescape.wiki/w/Update:Death_Plateau_Quest), [Troll Stronghold](https://runescape.wiki/w/Update:Troll_Stronghold_Quest), [Herblore Additions](https://runescape.wiki/w/Update:Herblore_Additions), [Situation in the Sands](https://runescape.wiki/w/Update:Situation_in_the_Sands)                                                                                                                                                                                                                                                                                                                                                                        |
| **274**   | 24 Nov 2004 | [Tai Bwo Wannai Trio](https://runescape.wiki/w/Update:Tai_Bwo_Wannai_Trio), [Plague City Part 4](https://runescape.wiki/w/Update:Plague_City_Part_4_Released), [Skills, Duels and the Kalphite](https://runescape.wiki/w/Update:Skills,_Duels_and_the_Kalphite), [Eadgar's Ruse](https://runescape.wiki/w/Update:Eadgars_Ruse), [Morytania Expansion](https://runescape.wiki/w/Update:Morytania_Expansion), [Mort'ton, Shades and Mage Armour](https://runescape.wiki/w/Update:Mortton_Shades_and_Mage_Armour), [Mage Armour Updated](https://runescape.wiki/w/Update:Mage_Armour_Updated), [Treasure Trails and Changes](https://runescape.wiki/w/Update:Treasure_Trails_and_Changes), [The Fremennik Trials](https://runescape.wiki/w/Update:The_Fremennik_Trials), [Horror From The Deep](https://runescape.wiki/w/Update:Horror_From_The_Deep), [Burthorpe Games Room](https://runescape.wiki/w/Update:Burthorpe_Games_Room)                                |
| **289**   | 17 Jan 2005 | [Throne Of Miscellania](https://runescape.wiki/w/Update:Throne_Of_Miscellania), [Monkey Madness](https://runescape.wiki/w/Update:Monkey_Madness), [Various Small Changes](https://runescape.wiki/w/Update:Various_Small_Changes.), [More Small Changes](https://runescape.wiki/w/Update:More_Small_Changes), [Castle Wars](https://runescape.wiki/w/Update:Castle_Wars), [Changes to Castle Wars](https://runescape.wiki/w/Update:Changes_to_Castle_Wars), [Santa, Flax and Castlewars](https://runescape.wiki/w/Update:Santa,_Flax_and_Castlewars), [The Haunted Mine](https://runescape.wiki/w/Update:The_Haunted_Mine), [Troll Romance, Banks and Chat](https://runescape.wiki/w/Update:Troll_Romance,_Banks_and_Chat), [In Search Of The Myreque](https://runescape.wiki/w/Update:In_Search_Of_The_Myreque), [Trawler Game Update](https://runescape.wiki/w/Update:Trawler_Game_Update), [Karamja Dungeon](https://runescape.wiki/w/Update:Karamja_Dungeon) |
| **291**   | 31 Jan 2005 | [Lost City cache 9](https://archive2.lostcity.rs/caches/9) with [LostCity 291 gameplay](https://github.com/LostCityRS/Content/tree/291), including Slayer. Content packing and sync are supported. Play and replays are disabled until a client is recovered.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| **530**   | 1 Feb 2009  | The early 2009 game, from [OpenRS2 cache 254](https://archive.openrs2.org/caches/runescape/254), with 647's server content carried back to it.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| **592**   | 25 Feb 2010 | [OpenRS2 cache 261](https://archive.openrs2.org/caches/runescape/261) and the [592 client](https://github.com/RustCityRS/rs-lazarus/tree/rs2/592), with server content adapted from 530.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| **647**   | 17 May 2011 | The 2011 game, from [OpenRS2 cache 786](https://archive.openrs2.org/caches/runescape/786), with 289's content ported to it and 2011's changes made where they are known.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| **742**   | 7 Nov 2012  | The last RuneScape 2 game, before the Evolution of Combat, from [OpenRS2 cache 544](https://archive.openrs2.org/caches/runescape/544), with 647's content ported to it.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         |

----

## Contributing

Everyone's welcome to help. I'm especially keen on performance work, whether that's CPU or
memory.

- If your PR improves performance, please include benchmarks from before and after.
- If your PR changes the engine or content, please include your sources.
- I'm on Windows and can't test on Linux or macOS myself, so I rely on GitHub Actions for those.

> [!TIP]
> Every PR runs a GitHub Action that checks every revision builds, compiles its content and
> passes its tests, so you don't need to test each revision yourself.

----

*Bearer of the curse, seek misery.*
