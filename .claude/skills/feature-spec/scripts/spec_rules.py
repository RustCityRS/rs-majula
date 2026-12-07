#!/usr/bin/env python3
"""Data rules for the 647 specs (docs/spec/647/PLAN.md section 3). Each rule is a function that
takes cache blocks and returns the failures, so a generator can write them as IMPL GAP facts.

  rule1_weapon_attack_anim(objs) -> {debugname: reason}
        a righthand weapon with any combat bonus param, or the staff style set (param_686 = 1), and
        none of the stabattack_anim / slashattack_anim / crushattack_anim / rangeattack_anim params
        punches. 190 on 2026-12-07; the 119 found that day (punching-weapons.tsv) are all in it.

Run it directly to list the failures: python3 spec_rules.py
"""
ATTACK_BONUS = ("stabattack", "slashattack", "crushattack", "rangeattack")
ANY_BONUS = ATTACK_BONUS + ("magicattack", "strengthbonus", "rangebonus", "stabdefence", "slashdefence",
                            "crushdefence", "magicdefence", "rangedefence", "prayerbonus")
STAFF_STYLE = "1"  # param_686 style set 1 (Bash/Pound/Focus: staffs and wands)
ATTACK_ANIMS = ("stabattack_anim", "slashattack_anim", "crushattack_anim", "rangeattack_anim")


def _int(v):
    try:
        return int(v)
    except (TypeError, ValueError):
        return 0


def weapon_without_attack_anim(block):
    """None if the obj is fine, else why it punches."""
    p = block.params()
    if block.get("wearpos") != "righthand":
        return None
    has_bonus = any(_int(p.get(k)) != 0 for k in ANY_BONUS)
    if not has_bonus and p.get("param_686") != STAFF_STYLE:
        return None
    if any(k in p for k in ATTACK_ANIMS):
        return None
    what = ", ".join(f"{k}={p[k]}" for k in ATTACK_BONUS if _int(p.get(k)) > 0) or f"staff style set param_686={p['param_686']}"
    return f"has {what} but none of {'/'.join(ATTACK_ANIMS)}; combat.rs2 falls back to the unarmed punch"


def rule1_weapon_attack_anim(objs):
    out = {}
    for key, b in objs.items():
        if b.get("certtemplate") or b.get("lenttemplate") or b.get("dummyitem") or not b.get("name"):
            continue
        why = weapon_without_attack_anim(b)
        if why:
            out[key] = why
    return out


if __name__ == "__main__":
    from speclib import cache
    r = rule1_weapon_attack_anim(cache("obj"))
    print(len(r), "weapons punch")
    for k, v in sorted(r.items()):
        print(k, "-", v)
