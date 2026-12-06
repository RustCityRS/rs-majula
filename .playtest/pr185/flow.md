# Play-test PR 185 (Duel Arena end), World 2, ptc647x and ptb647a
Friendly duels set up as in #182.
1. Logout forfeit: ptc logs out mid-fight; ptb sees "Well done! Ptc647x resigned!" and win screen 633 (win_logout_forfeit.png).
2. Scoreboard: View on duel_arena_scoreboard opens 632 "Last fifty duels on this world: Ptb647a (129) beat Ptc647x (101)" (scoreboard.png).
3. Death: ptc at 1 hit point is killed; ptb gets "Well done! You have defeated Ptc647x!" and 633; ptc "Oh dear, you are dead!" and is sent to the hospital (win_death.png, loser_hospital.png).
4. Trapdoor: "Forfeit Trapdoor" asks "Do you wish to forfeit?"; Yes ends the duel, ptc gets "Well done! Ptb647a resigned!" and 633 (forfeit_prompt.png, win_trapdoor_forfeit.png).
5. Staked: type Staked opens 631 + stake panel 628, 1 coin each shows on the other side, confirm 626 lists both stakes; after the kill the winner gets 634 with The Spoils and a Claim! button (staked_*.png).
