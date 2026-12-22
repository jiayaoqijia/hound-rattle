// SPDX-License-Identifier: GPL-3.0-only
use super::{Error, Result, SampleFormat, WavSpec};
use std::io::{Read, Write};

const GUID_SUFFIX: [u8; 12] = [0, 0, 16, 0, 128, 0, 0, 170, 0, 56, 155, 113];
pub(super) fn format(s: WavSpec) -> Result<(u16, u32)> {
    wave_layout::layout(
        s.channels,
        s.sample_rate,
        s.bits_per_sample,
        s.sample_format == SampleFormat::Float,
    )
    .ok_or(Error::Format)
}
fn half(v: &[u8]) -> u16 {
    u16::from_le_bytes([v[0], v[1]])
}
fn word(v: &[u8]) -> u32 {
    wave_word::word(v[0], v[1], v[2], v[3])
}
fn spec(buf: &[u8]) -> Result<WavSpec> {
    let bits = half(&buf[14..]);
    let mut format_tag = half(buf) as u32;
    if format_tag == 65534 {
        if buf.len() != 40
            || half(&buf[16..]) != 22
            || half(&buf[18..]) != bits
            || buf[28..] != GUID_SUFFIX
        {
            return Err(Error::Unsupported);
        }
        format_tag = word(&buf[24..]);
    } else if buf.len() != 16 && (buf.len() != 18 || half(&buf[16..]) != 0) {
        return Err(Error::Unsupported);
    }
    let sample_format = match format_tag {
        1 => SampleFormat::Int,
        3 => SampleFormat::Float,
        _ => return Err(Error::Unsupported),
    };
    let s = WavSpec {
        channels: half(&buf[2..]),
        sample_rate: word(&buf[4..]),
        bits_per_sample: bits,
        sample_format,
    };
    if format(s)? != (half(&buf[12..]), word(&buf[8..])) {
        return Err(Error::Format);
    }
    Ok(s)
}
pub(super) fn parse(r: &mut impl Read, mut budget: u32, max_data: u32) -> Result<(WavSpec, u32)> {
    budget = budget.checked_sub(12).ok_or(Error::Limit)?;
    let mut riff = [0; 12];
    r.read_exact(&mut riff)?;
    if &riff[0..4] != b"RIFF" || &riff[8..] != b"WAVE" {
        return Err(Error::Format);
    }
    let mut rest = word(&riff[4..]).checked_sub(4).ok_or(Error::Format)?;
    let mut seen = None;
    let mut scratch = [0; 2048];
    while rest >= 8 {
        budget = budget.checked_sub(8).ok_or(Error::Limit)?;
        let mut head = [0; 8];
        r.read_exact(&mut head)?;
        let n = word(&head[4..]);
        let next = wave_layout::chunk(rest, n);
        if &head[..4] == b"data" {
            // Hound can omit a final pad for an odd-length sample payload.
            if next.is_none() && !(n % 2 == 1 && n == rest - 8) {
                return Err(Error::Format);
            }
            if n > max_data {
                return Err(Error::Limit);
            }
            let s = seen.ok_or(Error::Format)?;
            let (align, _) = format(s)?;
            if !wave_cursor::ready(rest, n, max_data, align) {
                return Err(Error::IncompleteFrame);
            }
            return Ok((s, n / (s.bits_per_sample as u32 / 8)));
        }
        let after = next.ok_or(Error::Format)?;
        let mut size = rest - after - 8;
        budget = budget.checked_sub(size).ok_or(Error::Limit)?;
        if &head[..4] == b"fmt " {
            if seen.is_some() || !matches!(n, 16 | 18 | 40) {
                return Err(Error::Format);
            }
            r.read_exact(&mut scratch[..n as usize])?;
            seen = Some(spec(&scratch[..n as usize])?);
        } else {
            while size != 0 {
                let take = scratch.len().min(size as usize);
                r.read_exact(&mut scratch[..take])?;
                size -= take as u32;
            }
        }
        rest = after;
    }
    Err(Error::Format)
}
pub(super) fn header(
    w: &mut impl Write,
    s: WavSpec,
    wide: bool,
    align: u16,
    rate: u32,
) -> Result<()> {
    w.write_all(b"RIFF\0\0\0\0WAVEfmt ")?;
    w.write_all(&(if wide { 40u32 } else { 16 }).to_le_bytes())?;
    let t = if s.sample_format == SampleFormat::Float {
        3u16
    } else {
        1
    };
    w.write_all(&(if wide { 65534 } else { t }).to_le_bytes())?;
    w.write_all(&s.channels.to_le_bytes())?;
    w.write_all(&s.sample_rate.to_le_bytes())?;
    w.write_all(&rate.to_le_bytes())?;
    w.write_all(&align.to_le_bytes())?;
    w.write_all(&s.bits_per_sample.to_le_bytes())?;
    if wide {
        w.write_all(&22u16.to_le_bytes())?;
        w.write_all(&s.bits_per_sample.to_le_bytes())?;
        let mask = if s.channels <= 18 {
            (1u32 << s.channels) - 1
        } else {
            0
        };
        w.write_all(&mask.to_le_bytes())?;
        w.write_all(&(t as u32).to_le_bytes())?;
        w.write_all(&GUID_SUFFIX)?;
    }
    w.write_all(b"data\0\0\0\0")?;
    Ok(())
}
