# The newer Draynor (the May 2011 rework) at 647: what it was, and how to switch back

Since this change, 647's Draynor is build 645's map, the village as it was before the 25 May 2011 graphical update (see `l48_50.md`). This file covers the rework we had before, so we can go back to it quickly if we choose to.

## What the rework is

- **The update:** Jagex's Draynor Village rework went live on 25 May 2011, in build 648, a week after 647. It has the new bank, the new jail, new market stalls and lamp posts.
- **What 647 ran before this change:**
  - `content/647/maps/l48_50.jm2` was l48_50 **version 63**: the reworked village, 2,529 locs. The same content is in OpenRS2 cache 1456 (build 652). Version 62 (builds 648 and 650, caches 1907 and 262) differs from it by 4 locs.
  - `content/647/maps/m48_50.jm2` was a later build's terrain, not 647's own (cache 274 group 616).
- **Why it was wrong for 647:** 647's own l48_50 is version 59, encrypted with no public key. The rework came after 647, and 647's own world map shows the old village (see `l48_50.md`).

## What we had with the rework, and what didn't work

1,124 of the rework's 2,529 locs exist only in donor caches, so they were defined in `content/647/scripts/donor/configs/donor.loc` with names in `content/647/pack/loc.pack`. A 647 client draws them from those overlays. At 647:

| Place | Rework loc | What happened |
|---|---|---|
| Bank counters | `counter_2012`, `counter_2015`, `counter_2019` (donor) | No script handles them, so banking at Draynor did nothing. |
| Bank deposit box | `deposit_box` (donor) | No script. |
| Prince Ali's cell door (3123,3243) | `cell_door`, loc 3436 (donor) | Nothing opened it until PR #68's first commit `6df404680c` gave it 289's `alidoor` rules at 647. #68 is now 742-only (`d61c1cc5ef`). |
| Jail entrance (3128,3247) | `door_3434` (donor) | No script, so it didn't open. |
| Wise Old Man's stairs | `stairs_2347`/`stairs_2348` (donor), one tile east at 3091,3251 | `loc_tele_2011.dbrow` row 801 expects `narrowstairs_wooden_bottom` at 3090,3251, so climbing failed. |
| Lamp posts | `lamp_post` (donor) | Scenery only. |

`rs-engine/rs-test/tests/draynor_647.rs` fails on the rework in all 5 cases (map state, cell door, jail door, stairs, bank booth). That's how this change was tested, red then green.

## How to switch back to the rework

The quick way is to revert this PR's commit. That undoes everything in one step: the maps, donor.loc, loc.pack, the CRCs, the crc gate lists, `draynor_647.rs` and these notes:

```sh
git revert <the commit PR #92 merged as>
```

Done by hand, the steps are:

1. **Maps.** Restore both squares from main before this change:
   ```sh
   git show 90b39c62b0:content/647/maps/l48_50.jm2 > content/647/maps/l48_50.jm2
   git show 90b39c62b0:content/647/maps/m48_50.jm2 > content/647/maps/m48_50.jm2
   ```
2. **Donor definitions.** Put back the 63 donor locs this change removed: their `[name]` blocks in `donor.loc` and their `id=name` lines in `loc.pack`. Their ids are listed in `l48_50.md`, "The change made", step 3.
   - The easiest way: `git show <PR #92's commit> -- content/647/scripts/donor/configs/donor.loc content/647/pack/loc.pack | git apply -R`.
   - The ids are fixed donor-cache ids, so re-adding them doesn't move anything else.
   - If the later PR for the other audit squares (#99) has also merged, reverse its `donor.loc` and `loc.pack` changes the same way. 153 of the 156 definitions it removes are rework locs that Draynor's instance copy (l33_76) also used, including `cell_door`, `counter_2012`, `door_3434`, `lamp_post` and `stairs_2347`.
3. **CRCs.** Run the crc gate and take its values:
   ```sh
   cargo test -p rs-pack --release --test crc_gate -- --include-ignored
   ```
   - If nothing else has changed maps or loc configs since, they return to main's values from before this change:

     | Value | Main before this change |
     |---|---|
     | `rs-pack/src/archive.rs` `EXPECTED_CRCS[5]` (maps) | `0x364bc307` |
     | `EXPECTED_CRCS[16]` (config_loc) | `0x5749b077` |
     | `rs-pack/src/lib.rs` 647 `config_crc::LOC` | `538701052` |

   - In `rs-pack/tests/crc_gate.rs` `KNOWN`: maps gets group 616 back (m48_50), and config_loc gets groups 6 and 35 back.
   - A new rs-server binary is needed, because the client cache CRCs change.
4. **Prince Ali's cell door.** Re-apply the 647 half of PR #68's first commit, which gives `cell_door` 289's `alidoor` rules at 647:
   ```sh
   git show 6df404680c -- content/647/scripts/quests/quest_prince | git apply
   ```
   - In `rs-engine/rs-test/tests/prince_ali_rescue.rs`, turn the cell-door cases' `#[cfg(since_742)]` back into `#[cfg(since_647)]`. `d61c1cc5ef` limited them to 742.
5. **Tests.** `draynor_647.rs` checks the old village, so remove it or rewrite it for the rework. A revert removes it.
6. **The rework's gaps.** These need their own fixes, or the rework stays broken at 647:
   - **Bank:** a bank script for the donor counters, so banking works.
   - **Jail entrance:** a door script for `door_3434`.
   - **Wise Old Man's stairs:** a `loc_tele_2011.dbrow` row for `stairs_2347` at 3091,3251.
   - **Deposit box:** a `deposit_box` script.
