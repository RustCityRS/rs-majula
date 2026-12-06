# Beyond dialogue: closing the other gaps from the same recordings

Commands use `PY=~/src/rs-majula-refs/bin/python` and `S=.claude/skills/recordings-matrix/scripts`, from the repo root (see SKILL.md).

- **Where a player stands.** Use this for start tiles, item spots and arrival tiles.
  `$PY $S/minimap_match.py <ours.mp4>@<s> <cx,cy> <recording>@<s> <cx,cy> dbg.png --tile x,z`
  - It fits the recording's minimap (rotation, scale, shift) onto our north-up minimap recorded
    at a known tile.
  - `cx,cy` are the player's dot in each video.
  - A ground item's tile is where the player stands as it enters the inventory.
  - Confirm the answer by recording ours at that tile: the shift comes back (0,0).
- **Where npcs and items stand.** With the fit's theta and scale,
  `$PY $S/minimap_dots.py <recording>@<s> <cx,cy> <theta> <scale> --tile x,z` turns the
  recording's minimap north-up at our scale and lists each yellow (npc) dot's tile.
  - Use offsets from the player's dot. Item dots (red) are drawn at tile corners, so check them
    against an item whose tile you know.
  - Fit the frame where the player stops beside an npc to talk: the npc is one tile away, and the
    3D view shows which npc is which.
- **Cutscene beats.**
  - `$PY $S/shots.py <video> <t0> <t1> <x0,y0,x1,y1> sheet.png` finds cuts and fades.
  - `$PY $S/frames_at.py out.png <video>@<s>@<label> ...` tiles chosen frames. Tile one
    frame a second, so pans show too.
  - Overhead lines (yellow text over heads) turn up in the whole-frame OCR (`frames.sh`).
- **Music.** Record each candidate track from our client, audio only. Then run
  `$PY $S/music_match.py <video> <t0> <t1> name=ref.wav ...`.
  - Chroma tells tunes apart; `--spectrum` tells two arrangements of one tune apart.
  - Self-test first: each reference against itself should score about 0.9.
  - Expect many recordings to carry the uploader's own music. Use one where character creation
    or another known track scores high.
- **Voice-over.**
  - The cache's vorbis clips (`content/647/vorbis/vorbis_<id>.ogg`) are the voiced lines.
  - Enums with `outputtype=vorbis` list each speaker's lines alphabetically, one clip each: the
    take the game used.
  - Transcribe with `$PY $S/whisper_clips.py <wav dir> <out.tsv>`: Whisper through
    transformers. The model download needs the user's go-ahead.
  - `$PY $S/voice_table.py <all.enum> <canon.tsv> <out.md> <transcripts...>` lays out every
    enum with its transcripts and the matching recorded lines.
  - Recordings rarely carry the voices: the client plays speech only when the player's voice
    volume is on.
- **Forced line breaks.** Run `$PY $S/br_check.py <q8_full.fontmetrics> <canon.tsv> <states.tsv>
  <high-res labels>`, and check every line it can't settle by eye. A break where the next word
  would still fit is a `<br>`.
  - Chat and item boxes wrap at 380 px; message boxes at 470.
