# REVIEW: systems

Values taken from Void (634), OSRS or any source outside May 2011: none.

Every sourced claim in docs/spec/647/systems/ comes from the cache (the 2011 client data), a wiki
revision on or before 2011-05-23 (mirror, revid in each source), or a 2011 Wayback capture of the
RuneScape Game Guide (runescape.com/kbase). The checker rejects any dated source after the cutoff.

For Tyler to decide:
- bank slot count: the cache has 516 slots for inv bank; the wiki page "Bank" gives a different count. It is a conflict in bank.toml (inv-bank-size-vs-wiki-bank).
- lodestones: not in May 2011. lodestones.toml says so and stops. Evidence is negative (no wiki page before the cutoff, only puzzle lodestone locs in the cache).
- Wiki rule sentences are mined by a script and may mix in later rule changes written on the same page before the cutoff. They are `single` until a second 2011 source agrees.
