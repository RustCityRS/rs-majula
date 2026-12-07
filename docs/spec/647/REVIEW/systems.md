# REVIEW: systems

Values taken from Void (634), OSRS or any source outside May 2011: none.

Every sourced claim in docs/spec/647/systems/ comes from the cache (the 2011 client data), a wiki
revision on or before 2011-05-23 (mirror, revid in each source), or a 2011 Wayback capture of the
RuneScape Game Guide (runescape.com/kbase). The checker rejects any dated source after the cutoff.

For Tyler to decide:
- bank slot count: settled at 516, the cache value. The Game Guide page controls_banks (Wayback
  2011-01-03) gives 516 for members with a registered email address (line 72) and 506 otherwise
  (line 69: 68 free + 438 members). The wiki "Bank" page (revid 520675, line 217) also says 516.
  The 506 figure is the no-email case, not a conflict.
- lodestones: not in May 2011. lodestones.toml says so and stops. Evidence is negative (no wiki page before the cutoff, only puzzle lodestone locs in the cache).
- Wiki rule sentences are mined by a script and may mix in later rule changes written on the same page before the cutoff. They are `single` until a second 2011 source agrees.

Source conflicts the checker found (both sides are 2011; the facts stay as they are, marked here):
- Glow1 colours (public_chat, private_chat, rule-f28e4e19): a mined sentence says Glow1 shows the
  most colours of any effect. The same page's own list (wiki Chat revid 525270, lines 293-297)
  gives Glow1 five colours, Glow2 seven and Glow3 six. The list wins; the sentence is wrong.
- Grand Exchange trade restrictions (rule-6d932908): wiki Grand Exchange revid 535135 line 54 says
  there are no trade restrictions since 1 February 2011; line 80 of the same revision says price
  restrictions went but "not necessarily trade" ones. Decide whether trade limits stay in May 2011.
- Recipe for Disaster sub-quests (quest_journal, rule-eef7f0a4): wiki Quest List revid 548783
  line 25 says 9 sub-quests; wiki Quests revid 548838 line 10 says 8. The cache quest list sets
  the journal rows; only the count in text is open.
- Duel Arena "all combat styles are always allowed" (rule-7ec10f02, wiki revid 529635 line 235):
  the same page and the Game Guide (2011-01-04, lines 52-57) list No Melee, No Ranged and No Magic
  as duel options. The sentence probably describes one arena only; it is not used as a rule.
- Familiar special moves (minimap_orbs, rule-75af05c4): wiki Summoning revid 556111 lines 12, 38
  and 133 say every familiar's special move uses a scroll; line 52 says some abilities come from
  talking, a right-click option or just summoning. Each familiar's own page decides its ability.
- Trade confirm screen Decline (trade, if-tradeconfirm-trade2decline-op1): no 2011 source names
  the red Decline button on the second window. The Game Guide (controls_trading 2011-01-03,
  line 102) names it for the first window only; wiki Trading revid 558882 line 41 says the second
  window "can be declined". The button is in the cache interface; its outcome is taken from the
  first window's.
- Gravestone in one world only (death, rule-5ceeb48f): wiki Gravestone revid 535305 (2011-05-12)
  line 7 says a gravestone is only present in one world; its Trivia, line 158, says hopping worlds
  leaves the grave and two graves can exist, with the first losing its arrow and timer ("unknown if
  this is a glitch"). Decide which 2011 did.
- Duel stake limit (duel_arena, rule-a010cea4): the sentence "the limit will reset if one
  accidentally removes the friend from their list. However, Jagex has lifted the limit of dueling
  for members." sits under the page's Trade Limit section (wiki Duel Arena revid 529635 line 269),
  so it is about the trade limit between friends, not duel stakes. The checker marked it wrong as
  a duel rule; it is not used as one.
- Magic as a Combat skill (skill_guide): wiki Skills revid 553750 line 135 lists Magic under Combat;
  the footnote on line 136 says it "could be" Production or Character Development. The footnote is
  now dropped from rule sentences (it was glued onto the list as "MagicMagic ...").
