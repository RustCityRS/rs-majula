---
name: testing-647
description: Test rev-647 content and engine changes - red-then-green rs-test cases on the shared headless engine, the full gate list before a push, and checks in the real client. Use when adding or fixing a test, before committing, or when a suite fails only in a full run.
---

# Testing at 647

## A headless case (crates/rs-engine/rs-test/tests/members/<area>.rs)

rs-test has two test binaries, one per kind of world: `tests/members/` (a members' world) and
`tests/free/` (a free-to-play one, as World 1 runs). A suite is a module of its binary's
`main.rs`. The world loads once per binary. Each case then runs in its own fork of that loaded
engine, so cases never see each other's changes, and they run in parallel.

1. **Add the suite.** A new file goes in `tests/members/`, and that is all: rs-test's
   `build.rs` declares every file there as a module of the `members` binary. A suite that runs on a free world as well is also a module of
   `tests/free/main.rs` (a `#[path]` module, like `random_events`), and passes `crate::MEMBERS`
   to `runner::on_loaded_world`.
2. **Take turns.** Each case starts with `let _turn = runner::take_turn(&TURN);`. It only locks
   when there is no fork (`RS_TEST_ENGINE=fresh|shared`, or Windows).
3. **Get the engine.** Use `runner::on_loaded_engine(|engine| { ... })`.
4. **Set the scene:**
   - log in with `engine.harness_login(...)`;
   - set vars and stats on `engine.harness_player_mut(pid)`;
   - give items with the inventory's `set(slot, obj, count)`;
   - move with `engine.harness_telejump(pid, x, level, z)`, onto a walkable tile.
5. **Act as the client:** send the real packet (`client.send(ClientProt::OpLoc1, ...)` etc.) and
   step with `engine.tick()`.
6. **Assert what 2011 shows**: the exact line (`HarnessClient::game_messages(&client.packets())`),
   the item, the var, the loc. Assert `engine.script_errors.take().is_empty()` too.
7. **Run it red, then green:** `REV=647 cargo test-fast -p rs-test --test members <area>::`.
   The closure's return value goes back to the test from the fork, so it must implement
   `runner::EngineOutput` (`()` and `bool` do).

`cargo test-fast` is `cargo test --profile test-fast` (opt-level 1, debug assertions on), as CI
runs it. The whole rs-test run at 647 takes about five minutes on 6 threads.

## Deterministic, always

- **Test the trigger, not the dice.** Set life points and defence so the first hit lands; protect
  the player if dying isn't the point.
- **No leaked state.** Each case forks the freshly loaded world, so a case that passes alone
  passes in the full run. If one doesn't, look for process state outside the engine (statics,
  files, the database), and fix it in the harness or the test, never with a retry.
- **Prove it holds.** Run the suite three times in a row before calling a fix done.

## Gates before every push

```sh
cargo fmt --all --check
REV=647 cargo clippy --workspace --all-targets -- -D warnings -A clippy::nonminimal_bool -A clippy::vec_init_then_push
REV=289 cargo check --workspace && REV=225 cargo check --workspace
REV=289 cargo test -q -p rs-protocol
runec lint --source content/647/scripts --pack content/647/pack
REV=647 cargo test -p rs-pack --release --no-fail-fast -- --include-ignored    # with the CRC gate
REV=647 cargo test -q -p rs-protocol --test wire_647
REV=647 cargo test-fast -q -p rs-test --no-fail-fast
```

- **During a step**, run only the touched suites.
- **Failures on the base.** A failure that also fails on the base commit isn't yours: show it by
  running the same test there, and say so in the PR.
- **The CRC gate's known list is exact.** Remove a group from it once it matches cache 786.
- **Heavy jobs one at a time.** Run builds and servers one at a time on a shared machine.

## In the client

1. Drive it by action (an option on a named npc, loc or item, or a button), not by hovering the
   mouse over the screen.
2. Check the state itself (inventory, open interface, menu, chat), not only a screenshot.
3. Verify it yourself before asking a person to test.
