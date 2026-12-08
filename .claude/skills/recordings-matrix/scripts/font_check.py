#!/usr/bin/env python3
"""Check the exact ending of each matched dialogue line with the game's own font (no tokens).

usage: font_check.py <work dir> [--font q8_full] [--content content/647]

OCR only says which spec line is on screen; it can't see a one-pixel full stop. For every
matched state in out/states.tsv this renders the line's last wrapped row in the cache font
(sprites/<font>.tga + .sprite, fontmetrics widths) with each possible ending (none . ! ? ...),
scales it to the video, and template-matches it in the dialogue crop. All candidates share one
padded width, so a missing or extra mark costs score. Writes out/endings.tsv:

    label  t  id  spec_ending  seen_ending  margin  seen_text

seen_ending is the candidate whose pixels after the row's known part fit best (paper and ink
levels fitted on the known part); margin is its relative lead over the runner-up (under 0.15
means the frame can't tell, so seen_ending is "?"). The text in seen_text is the spec text with the seen
ending. Check any disagreement by eye on the crop before writing it down.
"""
import os
import pathlib
import re
import struct
import sys

import cv2
import numpy as np

ROOT = pathlib.Path(__file__).resolve().parents[4]
ENDINGS = ["", ".", "!", "?", "...", ","]
WRAP = 380  # chat box text width in px (see SKILL.md, forced line breaks)


def load_font(content, name):
    b = (content / "sprites" / f"{name}.tga").read_bytes()
    idl, clen, cbits = b[0], struct.unpack("<H", b[5:7])[0], b[7]
    w, h = struct.unpack("<HH", b[12:16])
    px = np.frombuffer(b[18 + idl + clen * (cbits // 8):][:w * h], np.uint8).reshape(h, w)
    if not b[17] & 0x20:
        px = px[::-1]
    meta = (content / "sprites" / f"{name}.sprite").read_text().splitlines()
    cw, ch = int(meta[0].split("=")[1]), int(meta[1].split("=")[1])
    cols = w // cw
    cells = [(px[(i // cols) * ch:(i // cols + 1) * ch, (i % cols) * cw:(i % cols + 1) * cw] > 0) for i in range(256)]
    fm = (content / "fontmetrics" / f"{name}.fontmetrics").read_text()
    widths = [int(x) for x in re.search(r"glyph_widths=([\d,]+)", fm).group(1).strip(",").split(",")]
    return cells, widths, cw, ch


class Font:
    def __init__(self, content, name):
        self.cells, self.widths, self.cw, self.ch = load_font(content, name)

    def width(self, s):
        return sum(self.widths[ord(c)] if ord(c) < 256 else 0 for c in s)

    def render(self, s, pad_to=0):
        w = max(self.width(s), pad_to) + self.cw
        img = np.zeros((self.ch, w), bool)
        x = 0
        for c in s:
            o = ord(c) if ord(c) < 256 else 32
            img[:, x:x + self.cw] |= self.cells[o][:, :min(self.cw, w - x)]
            x += self.widths[o]
        return img

    def wrap(self, text):
        lines, cur = [], ""
        for word in text.split(" "):
            t = (cur + " " + word).strip()
            if cur and self.width(t) > WRAP:
                lines.append(cur)
                cur = word
            else:
                cur = t
        return lines + [cur]


def split_ending(text):
    for e in sorted(ENDINGS, key=len, reverse=True):
        if e and text.endswith(e):
            return text[:-len(e)], e
    return text, ""


def as_template(ink, scale):
    t = (1.0 - ink.astype(np.float32)) * 255  # dark text on light parchment
    t = cv2.resize(t, None, fx=scale, fy=scale, interpolation=cv2.INTER_AREA)
    return cv2.GaussianBlur(t, (3, 3), 0.6)


def best(gray, ink, scales):
    out = (-1.0, 1.0)
    for s in scales:
        t = as_template(ink, s)
        if t.shape[0] >= gray.shape[0] or t.shape[1] >= gray.shape[1]:
            continue
        v = cv2.matchTemplate(gray, t, cv2.TM_CCOEFF_NORMED).max()
        out = max(out, (float(v), s))
    return out


def ending_seen(gray, font, stem, s):
    """Find the row (stem without its ending), then its last word near there (refining position
    and scale on that word alone), fit paper/ink levels on the word, and compare only the pixels
    after it against each ending. Returns (ending or "?", relative margin)."""
    ts = as_template(font.render(stem), s)
    if ts.shape[0] >= gray.shape[0] or ts.shape[1] >= gray.shape[1]:
        return "?", 0.0
    _, _, _, (x, y) = cv2.minMaxLoc(cv2.matchTemplate(gray, ts, cv2.TM_CCOEFF_NORMED))
    word = stem.rsplit(" ", 1)[-1]
    wx = x + int((font.width(stem) - font.width(word)) * s)
    big = cv2.copyMakeBorder(gray, 8, 8 + ts.shape[0], 12, 12 + ts.shape[1], cv2.BORDER_REPLICATE)
    found = (-2.0, 0, 0, s)
    for s2 in np.arange(s * 0.97, s * 1.031, s * 0.005):
        tw = as_template(font.render(word), s2)
        win = big[y:y + tw.shape[0] + 16, wx:wx + tw.shape[1] + 24]
        if win.shape[0] < tw.shape[0] or win.shape[1] < tw.shape[1]:
            continue
        _, v, _, (dx, dy) = cv2.minMaxLoc(cv2.matchTemplate(win, tw, cv2.TM_CCOEFF_NORMED))
        found = max(found, (v, wx + dx, y + dy, s2))
    _, X, Y, s2 = found  # X, Y are in padded coordinates of big
    pad = max(font.width(word + e) for e in ENDINGS)
    cands = {e: as_template(font.render(word + e, pad), s2) for e in ENDINGS}
    tw = as_template(font.render(word), s2)
    h, w = cands[""].shape
    patch = big[Y:Y + h, X:X + w]
    if patch.shape != (h, w):
        return "?", 0.0
    k = tw.shape[1] - int(font.cw * s2)
    A = np.stack([tw[:, :k].ravel(), np.ones(tw[:, :k].size)], 1)
    ga, gb = np.linalg.lstsq(A, patch[:, :k].ravel(), rcond=None)[0]
    t0 = max(0, int(font.width(word) * s2) - 1)
    err = sorted((float(np.mean((ga * c[:, t0:] + gb - patch[:, t0:]) ** 2)), e) for e, c in cands.items())
    (e1, best_e), (e2, _) = err[0], err[1]
    margin = (e2 - e1) / e2 if e2 else 0.0
    return (best_e if margin >= 0.15 else "?"), margin


def main():
    a = sys.argv[1:]
    if not a:
        sys.exit(__doc__)
    work = pathlib.Path(a[0])
    font = Font(pathlib.Path(a[a.index("--content") + 1]) if "--content" in a else ROOT / "content/647",
                a[a.index("--font") + 1] if "--font" in a else "q8_full")
    canon = {}
    for line in open(work / "canon.tsv", encoding="utf-8"):
        cid, kind, who, text = line.rstrip("\n").split("\t", 3)
        if kind in ("chatnpc", "chatplayer", "mesbox", "objbox"):
            canon[cid] = text
    dirs = {l.split("\t")[0]: l.split("\t")[1] for l in open(work / "manifest.tsv", encoding="utf-8")}
    scale_of, rows = {}, []
    for line in open(work / "out/states.tsv", encoding="utf-8"):
        label, t, cid, _, _ = line.rstrip("\n").split("\t", 4)
        if cid not in canon:
            continue
        crop = cv2.imread(os.path.join(work, dirs[label], f"{float(t):07.2f}.png"), cv2.IMREAD_GRAYSCALE)
        if crop is None:
            continue
        gray = crop.astype(np.float32)
        base, ending = split_ending(canon[cid])
        last = font.wrap(base + ending)[-1]
        stem = last[:len(last) - len(ending)] if ending else last
        if label not in scale_of:  # find the video's scale once, on the longest row
            row = max(font.wrap(canon[cid]), key=font.width)
            s0 = best(gray, font.render(row), np.arange(0.55, 1.45, 0.02))[1]
            scale_of[label] = best(gray, font.render(row), np.arange(s0 - 0.02, s0 + 0.021, 0.005))[1]
        s = scale_of[label]
        seen, margin = ending_seen(gray, font, stem, s)
        rows.append(f"{label}\t{t}\t{cid}\t{ending or '-'}\t{seen or '-'}\t{margin:.3f}\t"
                    f"{base + (seen if seen != '?' else ending)}")
    (work / "out").mkdir(exist_ok=True)
    (work / "out/endings.tsv").write_text("\n".join(rows) + "\n", encoding="utf-8")
    diff = [r for r in rows if r.split("\t")[3] != r.split("\t")[4] and r.split("\t")[4] != "?"]
    print(f"{len(rows)} lines checked, {len(diff)} endings differ from the spec, scales "
          + " ".join(f"{k[:8]}={v:.3f}" for k, v in scale_of.items()))
    for r in diff:
        print("  " + r)


if __name__ == "__main__":
    main()
