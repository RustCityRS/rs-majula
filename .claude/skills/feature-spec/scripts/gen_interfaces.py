#!/usr/bin/env python3
"""Generate one 647 interface spec per content/647/interfaces/*.if3 (docs/spec/647/interfaces/<name>.toml).

usage: gen_interfaces.py [--all | <interface>...] [--out DIR] [--no-wiki] [--summary]

No model tokens. From the if3 cache, the scripts and the engine it writes, per interface:
- facts: identity (group, component counts by type), static text of every text component,
  client-script hooks grouped by (hook, script), where our scripts open it, and a lead fact
  when the 2011 wiki has a page for the feature (the wiki page is cached, newest revision on
  or before 2011-05-23);
- interactions, one per thing a player can click:
    op1..op10 of a component (label from the if3, or "unlabelled click" when only transmitop
    names it, or an op that `if_setevents` enables at run time),
    one per condition branch (a `mes(...)` reached from the handler, 3 calls deep),
    pausebutton, onclick/onhold/onrelease/onop client hooks, drag, use-on (targetverb), if_close.
  Each carries `impl` (the [if_buttonN,iface:comp] / [inv_buttond] / [opXt] script line, the engine
  handler, or the if3 line of a client script) or `impl_gap`.
Handlers that name a component the interface doesn't have are still listed ("orphan").
Outcomes that no source gives are `unknown`; nothing is guessed.
"""
import importlib.util
import pathlib
import re
import sys
import time
from collections import Counter, defaultdict

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import speclib  # noqa: E402
from speclib import ROOT, SCRIPTS, SPEC, SpecWriter, toml_str  # noqa: E402

IF3 = speclib.C647 / "interfaces"
OUT = SPEC / "interfaces"
RUNNER = "gen_interfaces.py"
ENGINE = {
    "pausebutton": "rs-engine/src/handlers/resume_pause_button.rs:38",
    "drag": "rs-engine/src/handlers/if_buttond.rs:27",
    "button": "rs-engine/src/handlers/if_button.rs:97",
    "close": "rs-engine/src/handlers/close_modal.rs:29",
    "opnpct": "rs-engine/src/handlers/opnpct.rs",
    "opplayert": "rs-engine/src/handlers/opplayert.rs",
    "oploct": "rs-engine/src/handlers/oploct.rs",
    "opobjt": "rs-engine/src/handlers/opobjt.rs",
    "opheldt": "rs-engine/src/handlers/opheldt.rs",
    "opcoordt": "rs-engine/src/handlers/apcoordt.rs",
}
TARGET_TRIGGERS = {"npc": ("opnpct", "apnpct"), "player": ("opplayert", "applayert"), "loc": ("oploct", "aploct"),
                   "obj": ("opobjt", "apobjt"), "com": ("opheldt",), "coord": ("opcoordt", "apcoordt")}
IF_TRIGGERS = {"if_button", *(f"if_button{n}" for n in range(1, 11)), "inv_buttond", "if_close",
               *(t for ts in TARGET_TRIGGERS.values() for t in ts)}

# interface -> 2011 wiki page used as a lead for outcomes (only pages that exist before the cutoff are used)
WIKI = {
    "bank_v2_main": "Bank", "bank_v2_side": "Bank", "bank_deposit_box": "Bank deposit box",
    "bankpin_main": "Bank PIN", "bankpin_numbers": "Bank PIN", "bankpin_settings": "Bank PIN",
    "trademain": "Trade", "tradeconfirm": "Trade", "tradeside": "Trade",
    "options": "Options", "sound_options": "Options", "graphics_options": "Options",
    "magic": "Magic", "prayer": "Prayer", "emotes": "Emotes", "friends2": "Friends list",
    "clan_chat": "Clan Chat", "friendschat": "Friends Chat", "inventory": "Inventory",
    "wornitems": "Equipment", "equip_screen2": "Equipment", "worldmap": "World Map",
    "summoning_side": "Summoning", "deathkeep_info": "Death", "deathkeep_select": "Death",
    "logout": "Logout", "notes": "Notes", "ignore": "Ignore list", "music_v3": "Music player",
    "trade_pricechecker": "Price checker", "duel2_side": "Duel Arena", "stats": "Skills",
    "magic_lunar": "Lunar spellbook", "magic_zaros": "Ancient Magicks", "staff_spells": "Magic",
    "exchange_interface_experts": "Grand Exchange", "stockmarket": "Grand Exchange",
    "skill_guide_v2": "Skill guide", "questlist_v4": "Quests", "shop_template": "Shop",
    "combat_side": "Combat options", "smithing_new": "Smithing", "crafting_gold": "Crafting",
    "tanner": "Tanner", "canoe": "Canoe", "glidermap": "Gnome Glider", "spirittree": "Spirit tree",
}


def load_mod(name):
    spec = importlib.util.spec_from_file_location(name, HERE / f"{name}.py")
    m = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(m)
    return m


# ---------------------------------------------------------------- if3 parsing
class Comp:
    __slots__ = ("name", "gid", "line", "f", "fl")

    def __init__(self, name, gid, line):
        self.name, self.gid, self.line = name, gid, line
        self.f, self.fl = {}, {}

    def get(self, k, d=""):
        return self.f.get(k, d)

    def transmit(self):
        v = self.f.get("transmitop", "")
        return [int(x) for x in v.split(",") if x.strip().isdigit()]


def parse_if3(path):
    comps, cur, gid = [], None, None
    for n, line in enumerate(path.read_text(errors="replace").splitlines(), 1):
        if line.startswith("//"):
            m = re.match(r"//\s*(\d+):(\d+)", line)
            gid = f"{m.group(1)}:{m.group(2)}" if m else None
        elif line.startswith("[") and line.rstrip().endswith("]"):
            cur = Comp(line.strip()[1:-1], gid, n)
            comps.append(cur)
        elif cur is not None and "=" in line:
            k, _, v = line.partition("=")
            if k not in cur.f:
                cur.f[k], cur.fl[k] = v.strip("\r\n"), n
    return comps


# ---------------------------------------------------------------- scripts index
class Scripts:
    """Bodies of every rs2 block, and references to interface names."""

    def __init__(self, ifaces):
        self.body = {}      # (trigger, subject) -> (rel, start, end, lines)
        self.refs = defaultdict(list)       # iface -> [(rel, line, text)]   opener lines
        self.setevents = defaultdict(dict)  # (iface, comp) -> {op: (rel, line)}
        self.mentions = Counter()           # iface -> number of script lines naming it
        head = re.compile(r"^\[([a-z_0-9]+),([^\]]+)\]")
        tok = re.compile(r"\b([a-z0-9_]+)(?::([a-z0-9_]+))?")
        for p in sorted(SCRIPTS.rglob("*.rs2")):
            if "/_unpack/" in str(p):
                continue
            rel = str(p.relative_to(ROOT))
            lines = p.read_text(errors="replace").splitlines()
            start = None
            for n, line in enumerate(lines, 1):
                m = head.match(line)
                if m:
                    if start:
                        self._close(start, n - 1, lines)
                    start = (m.group(1), m.group(2), rel, n)
                if line.lstrip().startswith("//"):
                    continue
                if "if_" not in line and ":" not in line and not any(w in ifaces for w in re.findall(r"[a-z0-9_]+", line)):
                    continue
                seen = set()
                for t in tok.finditer(line):
                    name = t.group(1)
                    if name in ifaces and name not in seen:
                        seen.add(name)
                        self.mentions[name] += 1
                        if re.search(r"\bif_(open\w*|settab\w*)\(", line):
                            self.refs[name].append((rel, n, line.strip()))
                if "if_setevents(" in line:
                    m2 = re.search(r"if_setevents\(([a-z0-9_]+):([a-z0-9_]+)", line)
                    if m2:
                        ops = [int(x) for x in re.findall(r"\^if_op(\d+)", line)]
                        mi = re.search(r"inv_ops\(([^)]*)\)", line)
                        if mi:
                            args = [a.strip() for a in mi.group(1).split(",")]
                            ops = [i + 1 for i, a in enumerate(args) if a and a != "^no_op"]
                        d = self.setevents[(m2.group(1), m2.group(2))]
                        for o in ops:
                            d.setdefault(o, (rel, n))
                        if not ops:
                            d.setdefault(0, (rel, n))
            if start:
                self._close(start, len(lines), lines)

    def _close(self, start, end, lines):
        trig, subj, rel, n = start
        self.body.setdefault((trig, subj), (rel, n, end, lines[n - 1:end]))

    def branches(self, trig, subj, cap=6):
        """[(cond, mes_text, rel, line)] for the mes(...) calls reachable from a handler, 3 calls deep."""
        out, seen = [], set()

        def walk(key, depth, prefix):
            if key in seen or key not in self.body or depth > 3 or len(out) >= cap:
                return
            seen.add(key)
            rel, n0, _, lines = self.body[key]
            cond = ""
            for i, line in enumerate(lines):
                s = line.strip()
                if s.startswith("//"):
                    continue
                m = re.match(r"(?:\}\s*)?(?:else\s+)?if\s*\((.*)\)\s*\{?$", s)
                if m:
                    cond = m.group(1)
                for mm in re.finditer(r'(?<![a-z_])mes\("([^"]*)"', s):
                    if len(out) < cap:
                        out.append(((prefix + cond)[:120], mm.group(1), rel, n0 + i))
                for cm in re.finditer(r"([@~])([a-z0-9_]+)\(", s):
                    walk(("label" if cm.group(1) == "@" else "proc", cm.group(2)), depth + 1, prefix)

        walk((trig, subj), 0, "")
        return out


# ---------------------------------------------------------------- the generator
def clean(s, n=140):
    s = re.sub(r"\s+", " ", s).strip()
    return s if len(s) <= n else s[: n - 1] + "..."


def sentence_with(text, label):
    # the wiki must name the option in quotes ('Collapse tab'): a bare word match is not evidence
    pat = re.compile(r"[\"'\u2018\u201c]\s*" + re.escape(label) + r"\b", re.I)
    for sent in re.split(r"(?<=[.!?])\s+", text):
        if pat.search(sent):
            return clean(sent, 220)
    return None


class Gen:
    def __init__(self, wiki=True):
        self.ifaces = {p.stem: p for p in sorted(IF3.glob("*.if3"))}
        self.H = speclib.handlers()
        self.S = Scripts(set(self.ifaces))
        self.wiki_on = wiki
        self.gs = load_mod("gen_spec") if wiki else None
        self.consumed = set()   # handler keys used by an interaction
        self.totals = Counter()
        self.gaps = Counter()
        self.comp_names = {}
        self.blank = 0
        for name, p in self.ifaces.items():
            self.comp_names[name] = None

    def wiki(self, name):
        title = WIKI.get(name)
        if not title or not self.gs:
            return None
        try:
            return self.gs.wiki_page(title)
        except Exception as e:  # mirror down: no lead, no guess
            print(f"  wiki {title}: {e}", file=sys.stderr)
            return None

    # ---- one interface
    def spec(self, name):
        comps = parse_if3(self.ifaces[name])
        cnames = {c.name for c in comps}
        self.comp_names[name] = cnames
        rel_if3 = f"content/647/interfaces/{name}.if3"
        w = SpecWriter(f"interface-{name}", name, "interface", members=False, generator=RUNNER)
        csrc = w.source(f"cache-if-{name}", "cache", ref=f"interface:{name}")
        wk = self.wiki(name)
        wsrc, wtext = None, ""
        if wk:
            title, revid, date, text = wk
            wsrc = w.source("wiki-page", "wiki", ref=f"{title}, revid {revid}", date=date,
                            url=f"https://wiki.runescape.tylertelis.com/index.php?oldid={revid}")
            wtext = self.gs.strip_wiki(text)

        # identity
        types = Counter(c.get("type", "?") for c in comps)
        gid = comps[0].gid.split(":")[0] if comps and comps[0].gid else "?"
        w.fact("identity", "interfaces",
               f"Interface {name} (group {gid}) has {len(comps)} components: "
               + ", ".join(f"{n} {t}" for t, n in types.most_common()) + ".",
               [csrc], "settled", impl=rel_if3 + ":1" if comps else None)
        # where it opens
        refs = self.S.refs.get(name, [])
        if refs:
            r = refs[0]
            more = f"; also {len(refs) - 1} more: " + ", ".join(f"{x[0]}:{x[1]}" for x in refs[1:4]) if len(refs) > 1 else ""
            w.fact("opened-by", "interfaces", "Where this interface opens in 2011 (trigger, parent, modal or overlay).", [], "unknown",
                   impl=f"{r[0]}:{r[1]}", note=f"Our scripts open it with {clean(r[2], 100)}{more}.",
                   needs="a 2011 source for the trigger (wiki page, recording of opening it)")
        else:
            refs_any = self.S.mentions.get(name, 0)
            w.fact("opened-by", "interfaces", "Where this interface opens in 2011 (trigger, parent, modal or overlay).", [], "unknown",
                   impl="IMPL GAP: no script calls if_open*/if_settab on this interface",
                   note=f"{refs_any} script line(s) name it (setters or handlers) but none opens it. It may be a toplevel layer or a child of another interface.",
                   needs="a 2011 source for the trigger (wiki page, recording of opening it)")
        if wsrc:
            w.fact("wiki-lead", "interfaces", f"The 2011 wiki page '{wk[0]}' (revid {wk[1]}) describes the feature this interface belongs to.",
                   [wsrc], "single", needs="a second dated source (recording or Wayback) and a per-option check",
                   note="Lead only: the page names options; each interaction below quotes it where the label appears.")

        # static text
        for c in comps:
            t = c.get("text")
            if t.strip():
                hid = " (hidden at load)" if c.get("hide") == "yes" else ""
                w.fact(f"text-{c.name}", "interfaces", f'[{c.name}] static text: "{clean(t, 200)}"{hid}.', [csrc], "settled",
                       impl=f"{rel_if3}:{c.fl['text']}")
        # client scripts grouped
        hooks = defaultdict(list)
        for c in comps:
            for k in ("onload", "onvartransmit", "onvarctransmit", "onvarcstrtransmit", "oninvtransmit", "onstattransmit", "ontimer",
                      "onclickrepeat", "onscrollwheel", "onsubchange"):
                if c.get(k):
                    hooks[(k, c.get(k))].append(c)
        for (k, scr), cs in sorted(hooks.items()):
            names = ", ".join(c.name for c in cs[:6]) + (f" and {len(cs) - 6} more" if len(cs) > 6 else "")
            w.fact(f"cs-{k}-{re.sub(r'[^a-z0-9_]+', '_', scr.split('(')[0].lower())}", "interfaces",
                   f"Client script hook {k}={clean(scr, 100)} on {len(cs)} component(s): {names}.", [csrc], "settled",
                   impl=f"{rel_if3}:{cs[0].fl[k]}", note="client-side: runs in the client, no server effect needed")
        # cosmetic hooks counted once
        cosm = sum(1 for c in comps for k in ("onmouseover", "onmouseleave", "onmouserepeat") if c.get(k))
        if cosm:
            w.fact("cs-hover", "interfaces", f"{cosm} hover hook(s) (onmouseover/onmouseleave/onmouserepeat: tooltips and highlights), client-side.",
                   [csrc], "settled", note="client-side: no server effect needed")

        # interactions
        for c in comps:
            self.comp_interactions(w, name, c, csrc, wsrc, wtext, rel_if3)
        self.close_interaction(w, name, csrc, rel_if3)
        # handlers naming components the interface doesn't have
        for (trig, subj), loc in sorted(self.H.idx.items()):
            if trig in IF_TRIGGERS and ":" in subj and subj.split(":")[0] == name and (trig, subj) not in self.consumed:
                comp = subj.split(":")[1]
                note = "handler names a component this interface does not declare" if comp not in cnames else \
                    "handler is on a component whose op is not in the if3 (set by if_setevents/targeting at run time)"
                w.interaction(f"orphan-{trig}-{comp}", f"if:{name}:{comp}", f"{trig} (handler without a declared option)",
                              "unknown", [], "unknown", impl=loc, note=note,
                              needs="a 2011 source showing the click that reaches this handler")
                self.consumed.add((trig, subj))
        return w

    def handler_for(self, trig_names, subject):
        for t in trig_names:
            loc = self.H.exact(t, subject)
            if loc:
                self.consumed.add((t, subject))
                return t, loc
        return None, None

    def add_branches(self, w, base_id, element, action, trig, subject, wsrc, csrc):
        for i, (cond, text, rel, line) in enumerate(self.S.branches(trig, subject), 1):
            w.interaction(f"{base_id}-b{i}", element, f"{action} (branch: nearest condition {cond or 'none'})", "unknown", [], "unknown",
                          impl=f"{rel}:{line}", note=f'our outcome: mes("{clean(text, 160)}")',
                          needs="a 2011 recording or wiki line showing this branch's message")

    def comp_interactions(self, w, iface, c, csrc, wsrc, wtext, rel_if3):
        el = f"if:{iface}:{c.name}"
        subject = f"{iface}:{c.name}"
        cid = c.name
        ops = {}
        for k in range(1, 11):
            label = c.get(f"op{k}").strip()
            ops[k] = label
        tx = set(c.transmit())
        runtime = self.S.setevents.get((iface, c.name), {})
        onop = c.get("onop")
        opbase = c.get("opbase").strip()
        keys = set(k for k, v in ops.items() if v) | tx | {k for k in runtime if k}
        for k in sorted(keys):
            label = ops.get(k, "")
            server = k in tx or k in runtime
            shown = label or ("unlabelled click" if k in tx else "item option set at run time")
            action = f"op{k} {shown}" + (f" ({opbase})" if opbase else "")
            line = c.fl.get(f"op{k}", c.fl.get("transmitop", c.line))
            kw = {}
            trig, loc = (None, None)
            if server:
                trig, loc = self.handler_for((f"if_button{k}", "if_button") if k == 1 else (f"if_button{k}",), subject)
            outcome, sources, status, note = "unknown", [], "unknown", ""
            if wsrc and len(label) >= 5:
                s = sentence_with(wtext, label)
                if s:
                    outcome, sources, status = f"wiki: {s}", [wsrc], "single"
                    kw["needs"] = "a second dated source or recording confirming this option's effect"
            if server and loc:
                kw["impl"] = loc
                kw["note"] = f"our handler: [{trig},{subject}]" + (f"; also client script onop={onop}" if onop else "")
            elif server and runtime.get(k):
                self.gaps[f"no [if_button{k},..] handler for an if_setevents option"] += 1
                kw["impl_gap"] = f"no [if_button{k},{subject}] handler (op enabled at {runtime[k][0]}:{runtime[k][1]})"
            elif server and not label and (onop or c.get("onclick")):
                kw["impl"] = f"{rel_if3}:{c.fl.get('onop', c.fl.get('onclick'))}"
                kw["note"] = (f"client-side: unlabelled op{k} is transmitted but this component's effect is the client script "
                              f"{clean(onop or c.get('onclick'), 60)}; no server handler")
            elif server and not label and f"op{k}" in c.f:
                self.blank += 1
                kw["impl"] = f"{rel_if3}:{line}"
                kw["note"] = (f"blank option: op{k} is whitespace only, so the menu entry has no verb text (a frame, border or "
                              "click-blocker graphic); treated as a no-op. A handler is needed only if a 2011 source shows an effect")
            elif server:
                self.gaps[f"no [if_button{k},..] handler for a transmitted if3 option"] += 1
                kw["impl_gap"] = f"no [if_button{k},{subject}] (nor [if_button,{subject}] for op1) handler; the client transmits op{k}"
            else:
                kw["impl"] = f"{rel_if3}:{line}"
                kw["note"] = ("client-side: option shown by the client" +
                              (f", onop={onop} runs in the client" if onop else "; the if3 has no transmitop for it, so no server packet"))
            if status == "unknown":
                kw.setdefault("needs", "a 2011 source showing the effect")
            iid = f"{cid}-op{k}"
            w.interaction(iid, el, action, outcome, sources, status, **kw)
            if trig:
                self.add_branches(w, iid, el, action, trig, subject, wsrc, csrc)
        # pause button (Continue)
        if c.get("pausebutton") == "yes":
            w.interaction(f"{cid}-pause", el, "pausebutton (Continue click)",
                          "Resumes the script waiting on this button (the component is a pause button in the cache).",
                          [csrc], "settled", impl=ENGINE["pausebutton"],
                          note=f"engine ResumePauseButton handler; the dialogue script must wait on it. if3 line {rel_if3}:{c.fl['pausebutton']}")
        # client hooks that react to clicks
        for k in ("onclick", "onhold", "onrelease", "onop", "ondrag", "ondragcomplete", "ontargetenter", "ontargetleave"):
            v = c.get(k)
            if not v:
                continue
            note = "client-side: runs in the client, no server effect needed"
            kw = {"impl": f"{rel_if3}:{c.fl[k]}", "note": note}
            if "closebutton" in v:
                kw["note"] = "client-side close button; the client then closes the interface (server side: CloseModal, " + ENGINE["close"] + ")"
            w.interaction(f"{cid}-{k}", el, f"{k} client script {clean(v, 80)}",
                          f"Runs client script {clean(v, 80)} (cache: {k}=).", [csrc], "settled", **kw)
        # drag
        if any(c.get(k) for k in ("dragdeadzone", "dragdeadtime", "dragdepth", "ondrag", "ondragcomplete")) or c.get("candrop") == "yes":
            trig, loc = self.handler_for(("inv_buttond",), subject)
            role = "drop target" if c.get("candrop") == "yes" and not c.get("dragdepth") else "draggable"
            kw = {}
            if loc:
                kw["impl"], kw["note"] = loc, f"our handler [inv_buttond,{subject}] (engine {ENGINE['drag']})"
            elif c.get("ondragcomplete") or c.get("ondrag"):
                kw["impl"] = f"{rel_if3}:{c.fl.get('ondragcomplete', c.fl.get('ondrag'))}"
                kw["note"] = "client-side drag script; no server [inv_buttond] handler"
            elif (iface, c.name) in self.S.setevents:
                self.gaps["no [inv_buttond,..] handler for a draggable component"] += 1
                kw["impl_gap"] = f"no [inv_buttond,{subject}] handler; engine drag handler is {ENGINE['drag']}"
            else:
                kw["impl"] = f"{rel_if3}:{c.fl.get('candrop', c.fl.get('dragdepth', c.line))}"
                kw["note"] = f"client-side only: the component is a {role} but no script enables server drag events (no if_setevents)"
            w.interaction(f"{cid}-drag", el, f"drag ({role})", "unknown", [], "unknown",
                          needs="a 2011 source showing the effect", **kw)
        # use-on (spells, cannon, etc.)
        if c.get("targetverb") or c.get("targetmask"):
            verb = c.get("targetverb", "Use")
            masks = [m for m in c.get("targetmask").split(",") if m] or ["com"]
            for m in masks:
                trigs = TARGET_TRIGGERS.get(m, ())
                trig, loc = self.handler_for(trigs, subject) if trigs else (None, None)
                # an approach handler may exist next to the op handler
                kw = {}
                if loc:
                    kw["impl"] = loc
                    kw["note"] = f"our handler [{trig},{subject}]"
                elif trigs:
                    self.gaps[f"no [{trigs[0]},..] handler for a '{verb}' target"] += 1
                    kw["impl_gap"] = f"no [{'|'.join(trigs)},{subject}] handler (engine {ENGINE.get(trigs[0], 'rs-engine/src/handlers')})"
                else:
                    self.gaps[f"no server path for target kind {m}"] += 1
                    kw["impl_gap"] = f"no trigger known for target kind '{m}'; if3 targetmask={c.get('targetmask')}"
                iid = f"{cid}-target-{m}"
                w.interaction(iid, el, f"{verb} on {m}", "unknown", [], "unknown",
                              needs="a 2011 source showing the effect of using this on a " + m, **kw)
                if trig:
                    self.add_branches(w, iid, el, f"{verb} on {m}", trig, subject, wsrc, csrc)

    def close_interaction(self, w, iface, csrc, rel_if3):
        t, loc = self.handler_for(("if_close",), iface)
        if loc:
            w.interaction("close-script", f"if:{iface}:@close", "if_close (the interface closes)", "unknown", [], "unknown",
                          impl=loc, note="our [if_close] handler runs when the interface closes",
                          needs="a 2011 source for what closing this did")

    # ---- output
    def run(self, names, out):
        t0 = time.time()
        out.mkdir(parents=True, exist_ok=True)
        written = skipped = 0
        for n, name in enumerate(names, 1):
            w = self.spec(name)
            if w.write(out / f"{name}.toml"):
                written += 1
            else:
                skipped += 1
            if n % 100 == 0:
                print(f"  {n}/{len(names)} interfaces, {time.time() - t0:.0f}s", file=sys.stderr)
        print(f"wrote {written}, skipped {skipped} hand-written, {time.time() - t0:.0f}s")
        print(f"blank-label options treated as no-ops: {self.blank}")
        print("biggest gap kinds:")
        for k, v in self.gaps.most_common(8):
            print(f"  {v:6d}  {k}")


def main():
    args = sys.argv[1:]
    out = OUT
    if "--out" in args:
        i = args.index("--out")
        out = pathlib.Path(args[i + 1])
        del args[i:i + 2]
    wiki = "--no-wiki" not in args
    names = [a for a in args if not a.startswith("--")]
    g = Gen(wiki=wiki)
    if not names or "--all" in args:
        names = list(g.ifaces)
    g.run(names, out)


if __name__ == "__main__":
    main()
