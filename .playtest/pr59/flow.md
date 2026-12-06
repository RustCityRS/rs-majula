PR 59 flow (World 2, ptc647x attacker, ptb647a target, Wilderness 3094,3560 / 3097,3560)
1. ptc647x wields magic shortbow + rune arrows; both combat levels raised so the Wilderness level check passes.
2. Right-click ptb647a, Attack (PvP ranged: ~player_projectile -> projanim_pl with a second player's uid).
3. Poll the client projectile list: arrow projectile (id 15) targets player index 180 (ptb647a); hitsplat and health bars appear.
