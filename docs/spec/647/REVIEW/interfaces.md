# REVIEW: interfaces (values not from May 2011)

None. Every value in `docs/spec/647/interfaces/` comes from the 647 cache (`content/647/interfaces/*.if3`), our scripts and engine (impl pointers only), or a 2011 wiki revision on or before 2011-05-23. No Void, 289 or OSRS value is used.

Judgement calls for Tyler:
- interface | blank-label options (whitespace-only `opN=`, 10,407 of them) | if3 | treated as no-ops (frames, borders, click blockers), not build tasks. Say if a 2011 source shows one doing something.
- interface | wiki pages chosen by hand (table `WIKI` in gen_interfaces.py) | wiki | a page is only a lead; an option gets a wiki outcome only when the page names it in quotes.
