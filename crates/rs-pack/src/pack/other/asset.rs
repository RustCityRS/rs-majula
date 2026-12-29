use crate::archive;
use crate::pack::names::AssetNames;
#[cfg(since_647)]
use crate::pack::other::loading;
#[cfg(all(since_530, before_592))]
use crate::pack::other::worldmap_layers;
#[cfg(since_592)]
use crate::pack::other::{defaults, worldmap_source};
use crate::pack::sound::instrument;
use crate::pack::text::{Number, TextCodec};
use anyhow::{Context, Result, bail, ensure};
use rs_io::js5::encode_group_entries;
use std::fs;
use std::path::Path;

pub fn pack_file(
    aid: u8,
    gid: u32,
    path: &Path,
    names: &AssetNames,
) -> Result<Vec<(u32, Vec<u8>)>> {
    let text = fs::read_to_string(path).with_context(|| path.display().to_string())?;
    pack_sections(aid, gid, &text, names, |body| match aid {
        #[cfg(since_592)]
        archive::WORLDMAP => worldmap_source::pack_squares(path, body, names),
        #[cfg(all(since_530, before_592))]
        archive::WORLDMAP => worldmap_layers::pack(path, body, names),
        _ => pack(aid, gid, body, names),
    })
}

pub fn entry_kind(aid: u8, gid: u32) -> Option<&'static str> {
    match (aid, gid) {
        #[cfg(rev = "647")]
        (archive::LOADING_SCREENS, 1) => Some("screen"),
        (archive::WORLDMAP, _) => Some("worldmap_file"),
        _ => None,
    }
}

pub fn pack_group(aid: u8, gid: u32, text: &str, names: &AssetNames) -> Result<Vec<u8>> {
    let entries = pack_entries(aid, gid, text, names)?;
    let refs: Vec<_> = entries
        .iter()
        .map(|(id, data)| (*id, data.as_slice()))
        .collect();
    Ok(encode_group_entries(&refs))
}

pub fn pack_entries(
    aid: u8,
    gid: u32,
    text: &str,
    names: &AssetNames,
) -> Result<Vec<(u32, Vec<u8>)>> {
    pack_sections(aid, gid, text, names, |body| pack(aid, gid, body, names))
}

fn pack_sections(
    aid: u8,
    gid: u32,
    text: &str,
    names: &AssetNames,
    mut encode: impl FnMut(&str) -> Result<Vec<u8>>,
) -> Result<Vec<(u32, Vec<u8>)>> {
    if !has_sections(aid) {
        return Ok(vec![(0, encode(text)?)]);
    }
    let mut entries = Vec::new();
    let mut start = 0;
    let mut offset = 0;
    let mut current = None;
    for line in text.split_inclusive('\n') {
        let end = offset + line.len();
        let line = line.trim_end_matches(['\r', '\n']);
        if let Some(header) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            if let Some(id) = current {
                entries.push((id, encode(&text[start..offset])?));
            }
            start = end;
            current = Some(if let Some(kind) = entry_kind(aid, gid) {
                names.id(kind, header)?
            } else {
                0
            });
        }
        offset = end;
    }
    if let Some(id) = current {
        entries.push((id, encode(&text[start..])?));
    }
    ensure!(!entries.is_empty(), "Asset has no sections");
    entries.sort_by_key(|(id, _)| *id);
    Ok(entries)
}

/// Whether an asset's file holds a section for each of its group's files.
pub fn has_sections(aid: u8) -> bool {
    match aid {
        #[cfg(since_592)]
        archive::DEFAULTS => false,
        _ => true,
    }
}

pub fn extension(aid: u8) -> Option<&'static str> {
    Some(match aid {
        archive::BINARY => "huffman",
        archive::FONTMETRICS => "fontmetrics",
        #[cfg(since_592)]
        archive::DEFAULTS => "defaults",
        archive::SYNTH => "synth",
        archive::INSTRUMENTS => "instrument",
        #[cfg(since_647)]
        archive::LOADING_SCREENS => "screen",
        #[cfg(since_592)]
        archive::WORLDMAP => "fm",
        #[cfg(all(since_530, before_592))]
        archive::WORLDMAP => worldmap_layers::EXTENSION,
        _ => return None,
    })
}

pub fn unpack(aid: u8, gid: u32, data: &[u8], names: &AssetNames) -> Result<String> {
    #[cfg(since_592)]
    if aid == archive::DEFAULTS {
        return defaults::unpack(gid, data, names);
    }
    let mut codec = TextCodec::unpack(data, names);
    transcode(aid, gid, &mut codec)?;
    Ok(codec.finish()?.0)
}

pub fn pack(aid: u8, gid: u32, text: &str, names: &AssetNames) -> Result<Vec<u8>> {
    #[cfg(since_592)]
    if aid == archive::DEFAULTS {
        return defaults::pack(gid, text, names);
    }
    let mut codec = TextCodec::pack(text, names)?;
    transcode(aid, gid, &mut codec)?;
    Ok(codec.finish()?.1)
}

fn transcode(aid: u8, gid: u32, c: &mut TextCodec<'_>) -> Result<()> {
    match aid {
        archive::BINARY => {
            c.array("code_lengths", Number::U8, 256)?;
            Ok(())
        }
        archive::FONTMETRICS => font(c),
        archive::SYNTH => synth(c),
        archive::INSTRUMENTS => instrument::transcode(c),
        #[cfg(since_647)]
        archive::LOADING_SCREENS => loading::transcode(gid, c),
        #[cfg(since_592)]
        archive::WORLDMAP => worldmap_source::transcode(c),
        _ => bail!("Unsupported text asset {aid}/{gid}"),
    }
}

fn font(c: &mut TextCodec<'_>) -> Result<()> {
    #[cfg(since_592)]
    c.number("version", Number::U8)?;
    #[cfg(since_592)]
    let spacing = c.number("has_spacing", Number::U8)? == 1;
    c.array("glyph_widths", Number::U8, 256)?;
    // Without a header, only the length tells the short form from the spaced one.
    #[cfg(all(since_530, before_592))]
    let spacing = match c.source_len() {
        Some(len) => len != 257,
        None => !c.more("space_height"),
    };
    if spacing {
        let heights = c.array("glyph_heights", Number::U8, 256)?;
        c.array("glyph_spacings", Number::U8, 256)?;
        for side in ["left", "right"] {
            for (i, &height) in heights.iter().enumerate() {
                if height != 0 {
                    c.array(&format!("{side}_bearing{i}"), Number::I8, height as usize)?;
                }
            }
        }
    } else {
        c.number("space_height", Number::U8)?;
    }
    #[cfg(since_592)]
    {
        c.array("padding", Number::U8, 2)?;
        c.number("baseline_adjust", Number::U8)?;
        c.number("ascent_adjust", Number::U8)?;
    }
    Ok(())
}

fn envelope(c: &mut TextCodec<'_>, prefix: &str, optional: bool) -> Result<()> {
    let form = c.number(&format!("{prefix}.form"), Number::U8)?;
    if optional && form == 0 {
        return Ok(());
    }
    c.number(&format!("{prefix}.start"), Number::I32)?;
    c.number(&format!("{prefix}.end"), Number::I32)?;
    segments(c, prefix)
}

fn segments(c: &mut TextCodec<'_>, prefix: &str) -> Result<()> {
    let count = c.number(&format!("{prefix}.segments"), Number::U8)? as usize;
    c.array(&format!("{prefix}.points"), Number::U16, count * 2)?;
    Ok(())
}

fn synth(c: &mut TextCodec<'_>) -> Result<()> {
    for tone in 0..10 {
        let prefix = format!("tone{tone}");
        let form = c.number(&format!("{prefix}.frequency.form"), Number::U8)?;
        if form == 0 {
            continue;
        }
        c.number(&format!("{prefix}.frequency.start"), Number::I32)?;
        c.number(&format!("{prefix}.frequency.end"), Number::I32)?;
        segments(c, &format!("{prefix}.frequency"))?;
        envelope(c, &format!("{prefix}.amplitude"), false)?;
        for (rate, range) in [
            ("frequency_mod_rate", "frequency_mod_range"),
            ("amplitude_mod_rate", "amplitude_mod_range"),
            ("release", "attack"),
        ] {
            let rate = format!("{prefix}.{rate}");
            let form = c.number(&format!("{rate}.form"), Number::U8)?;
            if form != 0 {
                c.number(&format!("{rate}.start"), Number::I32)?;
                c.number(&format!("{rate}.end"), Number::I32)?;
                segments(c, &rate)?;
                envelope(c, &format!("{prefix}.{range}"), false)?;
            }
        }
        for i in 0..10 {
            let volume = c.number(&format!("{prefix}.harmonic{i}.volume"), Number::Smart)?;
            if volume == 0 {
                break;
            }
            c.number(
                &format!("{prefix}.harmonic{i}.semitone"),
                Number::SignedSmart,
            )?;
            c.number(&format!("{prefix}.harmonic{i}.delay"), Number::Smart)?;
        }
        for key in ["reverb_delay", "reverb_volume"] {
            c.number(&format!("{prefix}.{key}"), Number::Smart)?;
        }
        for key in ["length", "start"] {
            c.number(&format!("{prefix}.{key}"), Number::U16)?;
        }
        let filter = c.number(&format!("{prefix}.filter.pairs"), Number::U8)?;
        if filter != 0 {
            let start = c.number(&format!("{prefix}.filter.start"), Number::U16)?;
            let end = c.number(&format!("{prefix}.filter.end"), Number::U16)?;
            let migrated = c.number(&format!("{prefix}.filter.migrated"), Number::U8)?;
            let counts = [filter >> 4, filter & 15];
            ensure!(counts.iter().all(|&n| n <= 4), "Too many filter pairs");
            for phase in 0..2 {
                for (channel, &count) in counts.iter().enumerate() {
                    for i in 0..count {
                        if phase == 0 || migrated & (1 << (channel * 4 + i as usize)) != 0 {
                            c.array(
                                &format!("{prefix}.filter{channel}.{phase}.{i}"),
                                Number::U16,
                                2,
                            )?;
                        }
                    }
                }
            }
            if migrated != 0 || start != end {
                segments(c, &format!("{prefix}.filter"))?;
            }
        }
    }
    c.number("loop_start", Number::U16)?;
    c.number("loop_end", Number::U16)?;
    Ok(())
}
